use crate::crypto::{self, CryptoError, SecretBox, SessionKey};
use crate::models::CategoryType;
use crate::store::Store;

/// 判定调用方是否有权改写私密分类的 PIN，顺带校验新 PIN 本身是否合规。
pub fn authorize_pin_change(
    existing: Option<&SecretBox>,
    session_pin: Option<&str>,
    old_pin: Option<&str>,
    new_pin: &str,
) -> Result<(), String> {
    crypto::validate_new_pin(new_pin).map_err(|e| e.to_string())?;

    if let Some(prev) = existing {
        let proof = session_pin.or(old_pin).ok_or("请先解锁，或提供原 PIN")?;
        crypto::open(proof, prev).map_err(|_| "原 PIN 不正确".to_string())?;
    }
    Ok(())
}

// —— 三段式异步/后台安全操作：prepare（UI 线程） → run（worker 线程） → commit（UI 线程） ——

pub struct UnlockJob {
    pub cat_id: String,
    pub sealed: SecretBox,
    pub pin: String,
}

pub struct UnlockOutcome {
    pub cat_id: String,
    pub pin: String,
    pub result: Result<(String, SessionKey), CryptoError>,
}

impl UnlockJob {
    pub fn run(self) -> UnlockOutcome {
        let result = crypto::open_and_keep(&self.pin, &self.sealed);
        UnlockOutcome {
            cat_id: self.cat_id,
            pin: self.pin,
            result,
        }
    }
}

pub struct SetPinJob {
    pub cat_id: String,
    pub existing: Option<SecretBox>,
    pub session_pin: Option<String>,
    pub old_pin: Option<String>,
    pub new_pin: String,
    pub text: String,
}

pub struct SetPinOutcome {
    pub cat_id: String,
    pub new_pin: String,
    pub text: String,
    pub result: Result<(SecretBox, SessionKey), String>,
}

impl SetPinJob {
    pub fn run(self) -> SetPinOutcome {
        let res = authorize_pin_change(
            self.existing.as_ref(),
            self.session_pin.as_deref(),
            self.old_pin.as_deref(),
            &self.new_pin,
        )
        .and_then(|_| crypto::seal_and_keep(&self.new_pin, &self.text).map_err(|e| e.to_string()));
        SetPinOutcome {
            cat_id: self.cat_id,
            new_pin: self.new_pin,
            text: self.text,
            result: res,
        }
    }
}

pub struct SecretSaveJob {
    pub cat_id: String,
    pub pin: String,
    pub prev_secret: Option<SecretBox>,
    pub cached_key: Option<SessionKey>,
    pub text: String,
}

pub struct SecretSaveOutcome {
    pub cat_id: String,
    pub text: String,
    pub result: Result<SecretBox, String>,
}

impl SecretSaveJob {
    pub fn run(self) -> SecretSaveOutcome {
        let result = match (self.cached_key, self.prev_secret.as_ref()) {
            (Some(key), Some(prev)) if key.fits(prev) => {
                crypto::seal_with_session(&key, &self.text).map_err(|e| e.to_string())
            }
            (_, Some(prev)) => {
                crypto::reseal(&self.pin, prev, &self.text).map_err(|e| e.to_string())
            }
            (_, None) => crypto::seal(&self.pin, &self.text).map_err(|e| e.to_string()),
        };
        SecretSaveOutcome {
            cat_id: self.cat_id,
            text: self.text,
            result,
        }
    }
}

impl Store {
    pub fn prepare_unlock(&self, pin: String) -> Result<UnlockJob, String> {
        self.check_unlock_allowed()?;
        let guard = self.state.lock().unwrap();
        let cat = guard
            .categories
            .get(guard.active_index)
            .ok_or("找不到当前分类")?;
        if cat.cat_type != CategoryType::Secret {
            return Err("当前不是私密分类".to_string());
        }
        let sealed = cat.secret.clone().ok_or("尚未设置 PIN")?;
        Ok(UnlockJob {
            cat_id: cat.id.clone(),
            sealed,
            pin,
        })
    }

    pub fn commit_unlock(&self, outcome: UnlockOutcome) -> Result<String, String> {
        let (plaintext, key) = match outcome.result {
            Ok(opened) => opened,
            Err(err) => {
                if err == CryptoError::WrongPin {
                    self.note_unlock_failure();
                }
                return Err(err.to_string());
            }
        };
        self.note_unlock_success();

        let mut guard = self.state.lock().unwrap();
        let still_active = guard
            .categories
            .get(guard.active_index)
            .is_some_and(|cat| cat.id == outcome.cat_id);
        if !still_active {
            return Err("已切换分类，请重新解锁".to_string());
        }
        let idx = guard.active_index;
        if let Some(cat) = guard.categories.get_mut(idx) {
            cat.unlocked_text = Some(plaintext.clone());
            cat.session_pin = Some(outcome.pin);
        }
        self.remember_session_key(&outcome.cat_id, key);
        Ok(plaintext)
    }

    pub fn prepare_set_pin(
        &self,
        new_pin: String,
        text: String,
        old_pin: Option<String>,
    ) -> Result<SetPinJob, String> {
        let guard = self.state.lock().unwrap();
        let cat = guard
            .categories
            .get(guard.active_index)
            .ok_or("找不到当前分类")?;
        if cat.cat_type != CategoryType::Secret {
            return Err("当前不是私密分类".to_string());
        }
        Ok(SetPinJob {
            cat_id: cat.id.clone(),
            existing: cat.secret.clone(),
            session_pin: cat.session_pin.clone(),
            old_pin,
            new_pin,
            text,
        })
    }

    pub fn commit_set_pin(&self, outcome: SetPinOutcome) -> Result<(), String> {
        let (sealed, key) = outcome.result?;
        {
            let mut guard = self.state.lock().unwrap();
            let still_active = guard
                .categories
                .get(guard.active_index)
                .is_some_and(|cat| cat.id == outcome.cat_id);
            if !still_active {
                return Err("已切换分类，请重新设置 PIN".to_string());
            }
            let idx = guard.active_index;
            if let Some(cat) = guard.categories.get_mut(idx) {
                cat.secret = Some(sealed);
                cat.unlocked_text = Some(outcome.text);
                cat.session_pin = Some(outcome.new_pin);
                cat.memo_text.clear();
            }
            self.remember_session_key(&outcome.cat_id, key);
        }
        self.schedule_persist();
        Ok(())
    }

    pub fn prepare_secret_save(&self, cat_id: &str, text: String) -> Result<SecretSaveJob, String> {
        let (pin, prev_secret) = {
            let guard = self.state.lock().unwrap();
            let cat = guard
                .categories
                .iter()
                .find(|c| c.id == cat_id)
                .ok_or("找不到这条便签")?;
            if cat.cat_type != CategoryType::Secret {
                return Err("当前不是私密分类".to_string());
            }
            let Some(pin) = cat.session_pin.clone() else {
                return Err("尚未解锁或会话已过期".to_string());
            };
            (pin, cat.secret.clone())
        };
        let cached_key = self.session_key(cat_id);
        Ok(SecretSaveJob {
            cat_id: cat_id.to_string(),
            pin,
            prev_secret,
            cached_key,
            text,
        })
    }

    pub fn commit_secret_save(&self, outcome: SecretSaveOutcome) -> Result<(), String> {
        let sealed = outcome.result?;
        {
            let mut guard = self.state.lock().unwrap();
            let cat = guard
                .categories
                .iter_mut()
                .find(|c| c.id == outcome.cat_id)
                .ok_or("找不到这条便签")?;
            if cat.cat_type != CategoryType::Secret || cat.session_pin.is_none() {
                return Err("尚未解锁或会话已过期".to_string());
            }
            cat.secret = Some(sealed);
            cat.unlocked_text = Some(outcome.text);
        }
        self.schedule_persist();
        Ok(())
    }

    pub fn lock_active_secret(&self) {
        let mut guard = self.state.lock().unwrap();
        let idx = guard.active_index;
        let mut locked_id = None;
        if let Some(cat) = guard.categories.get_mut(idx) {
            cat.lock();
            locked_id = Some(cat.id.clone());
        }
        if let Some(id) = locked_id {
            self.forget_session_key(&id);
        }
    }

    pub fn lock_all_secrets(&self) {
        let mut guard = self.state.lock().unwrap();
        for cat in &mut guard.categories {
            if cat.cat_type == CategoryType::Secret {
                cat.lock();
            }
        }
        self.forget_all_session_keys();
    }

    pub fn secret_text(&self) -> Result<String, String> {
        let guard = self.state.lock().unwrap();
        let cat = guard
            .categories
            .get(guard.active_index)
            .ok_or("找不到当前分类")?;
        if cat.cat_type != CategoryType::Secret {
            return Err("当前不是私密分类".to_string());
        }
        cat.unlocked_text
            .clone()
            .ok_or_else(|| "尚未解锁或会话已过期".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD_PIN: &str = "hunter2!";

    fn sealed(pin: &str) -> SecretBox {
        crypto::seal(pin, "机密正文").unwrap()
    }

    #[test]
    fn first_time_setup_needs_no_proof() {
        assert!(authorize_pin_change(None, None, None, GOOD_PIN).is_ok());
    }

    #[test]
    fn a_short_pin_is_refused() {
        let err = authorize_pin_change(None, None, None, "123").unwrap_err();
        assert!(err.contains("至少"), "实际是：{err}");
    }

    #[test]
    fn overwriting_an_existing_secret_without_any_proof_is_refused() {
        let existing = sealed("原始PIN123");
        let err = authorize_pin_change(Some(&existing), None, None, GOOD_PIN).unwrap_err();
        assert!(err.contains("解锁"), "实际是：{err}");
    }

    #[test]
    fn a_wrong_old_pin_is_refused() {
        let existing = sealed("原始PIN123");
        let err =
            authorize_pin_change(Some(&existing), None, Some("猜错了吧"), GOOD_PIN).unwrap_err();
        assert!(err.contains("原 PIN 不正确"), "实际是：{err}");
    }

    #[test]
    fn the_correct_old_pin_authorizes_the_change() {
        let existing = sealed("原始PIN123");
        assert!(authorize_pin_change(Some(&existing), None, Some("原始PIN123"), GOOD_PIN).is_ok());
    }

    #[test]
    fn an_unlocked_session_authorizes_the_change() {
        let existing = sealed("原始PIN123");
        assert!(authorize_pin_change(Some(&existing), Some("原始PIN123"), None, GOOD_PIN).is_ok());
    }

    #[test]
    fn a_stale_session_pin_does_not_authorize_the_change() {
        let existing = sealed("原始PIN123");
        let err =
            authorize_pin_change(Some(&existing), Some("过期的PIN"), None, GOOD_PIN).unwrap_err();
        assert!(err.contains("原 PIN 不正确"), "实际是：{err}");
    }

    #[test]
    fn the_length_check_runs_before_the_proof_check() {
        let existing = sealed("原始PIN123");
        let err = authorize_pin_change(Some(&existing), None, None, "1").unwrap_err();
        assert!(err.contains("至少"), "实际是：{err}");
    }
}
