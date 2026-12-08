use crate::commands::AppStateWrapper;
use crate::crypto;
use crate::models::{AppState, CategoryType};
use tauri::State;

/// 判定调用方是否有权改写私密分类的 PIN，顺带校验新 PIN 本身是否合规。
pub fn authorize_pin_change(
    existing: Option<&crypto::SecretBox>,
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

#[tauri::command]
pub async fn unlock_secret(
    pin: String,
    app_state: State<'_, AppStateWrapper>,
) -> Result<String, String> {
    app_state.check_unlock_allowed()?;

    let (cat_id, sealed) = {
        let guard = app_state.state.lock().unwrap();
        let cat = guard
            .categories
            .get(guard.active_index)
            .ok_or("找不到当前分类")?;
        if cat.cat_type != CategoryType::Secret {
            return Err("当前不是私密分类".to_string());
        }
        let sealed = cat.secret.clone().ok_or("尚未设置 PIN")?;
        (cat.id.clone(), sealed)
    };

    let pin_for_kdf = pin.clone();
    let kdf_result =
        tauri::async_runtime::spawn_blocking(move || crypto::open_and_keep(&pin_for_kdf, &sealed))
            .await
            .map_err(|e| format!("后台解密任务异常：{e}"))?;

    let (plaintext, key) = match kdf_result {
        Ok(opened) => opened,
        Err(err) => {
            if err == crypto::CryptoError::WrongPin {
                app_state.note_unlock_failure();
            }
            return Err(err.to_string());
        }
    };
    app_state.note_unlock_success();

    let mut guard = app_state.state.lock().unwrap();
    let still_active = guard
        .categories
        .get(guard.active_index)
        .is_some_and(|cat| cat.id == cat_id);
    if !still_active {
        return Err("已切换分类，请重新解锁".to_string());
    }
    let idx = guard.active_index;
    if let Some(cat) = guard.categories.get_mut(idx) {
        cat.unlocked_text = Some(plaintext.clone());
        cat.session_pin = Some(pin);
    }
    app_state.remember_session_key(&cat_id, key);
    Ok(plaintext)
}

#[tauri::command]
pub fn get_secret_text(app_state: State<'_, AppStateWrapper>) -> Result<String, String> {
    let guard = app_state.state.lock().unwrap();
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

#[tauri::command]
pub async fn set_secret_pin(
    pin: String,
    text: String,
    old_pin: Option<String>,
    app_state: State<'_, AppStateWrapper>,
) -> Result<AppState, String> {
    let (cat_id, existing, session_pin) = {
        let guard = app_state.state.lock().unwrap();
        let cat = guard
            .categories
            .get(guard.active_index)
            .ok_or("找不到当前分类")?;
        if cat.cat_type != CategoryType::Secret {
            return Err("当前不是私密分类".to_string());
        }
        (cat.id.clone(), cat.secret.clone(), cat.session_pin.clone())
    };

    let pin_for_kdf = pin.clone();
    let text_for_kdf = text.clone();
    let (sealed, key) = tauri::async_runtime::spawn_blocking(move || {
        authorize_pin_change(
            existing.as_ref(),
            session_pin.as_deref(),
            old_pin.as_deref(),
            &pin_for_kdf,
        )?;
        crypto::seal_and_keep(&pin_for_kdf, &text_for_kdf).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("后台加密任务异常：{e}"))??;

    let wire = {
        let mut guard = app_state.state.lock().unwrap();
        let still_active = guard
            .categories
            .get(guard.active_index)
            .is_some_and(|cat| cat.id == cat_id);
        if !still_active {
            return Err("已切换分类，请重新设置 PIN".to_string());
        }
        let idx = guard.active_index;
        if let Some(cat) = guard.categories.get_mut(idx) {
            cat.secret = Some(sealed);
            cat.unlocked_text = Some(text);
            cat.session_pin = Some(pin);
            cat.memo_text.clear();
        }
        app_state.remember_session_key(&cat_id, key);
        guard.for_ipc()
    };

    app_state.schedule_persist();
    Ok(wire)
}

#[tauri::command]
pub async fn update_secret_memo(
    cat_id: String,
    text: String,
    app_state: State<'_, AppStateWrapper>,
) -> Result<(), String> {
    let (pin, prev_secret) = {
        let guard = app_state.state.lock().unwrap();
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

    let cached = app_state.session_key(&cat_id);
    let text_for_seal = text.clone();
    let sealed =
        tauri::async_runtime::spawn_blocking(move || match (cached, prev_secret.as_ref()) {
            (Some(key), Some(prev)) if key.fits(prev) => {
                crypto::seal_with_session(&key, &text_for_seal).map_err(|e| e.to_string())
            }
            (_, Some(prev)) => {
                crypto::reseal(&pin, prev, &text_for_seal).map_err(|e| e.to_string())
            }
            (_, None) => crypto::seal(&pin, &text_for_seal).map_err(|e| e.to_string()),
        })
        .await
        .map_err(|e| format!("后台加密任务异常：{e}"))??;

    {
        let mut guard = app_state.state.lock().unwrap();
        let cat = guard
            .categories
            .iter_mut()
            .find(|c| c.id == cat_id)
            .ok_or("找不到这条便签")?;
        if cat.cat_type != CategoryType::Secret || cat.session_pin.is_none() {
            return Err("尚未解锁或会话已过期".to_string());
        }
        cat.secret = Some(sealed);
        cat.unlocked_text = Some(text);
    }

    app_state.schedule_persist();
    Ok(())
}

#[tauri::command]
pub fn lock_secret(app_state: State<'_, AppStateWrapper>) -> AppState {
    let mut guard = app_state.state.lock().unwrap();
    let idx = guard.active_index;
    let mut locked_id = None;
    if let Some(cat) = guard.categories.get_mut(idx) {
        cat.lock();
        locked_id = Some(cat.id.clone());
    }
    if let Some(id) = locked_id {
        app_state.forget_session_key(&id);
    }
    guard.for_ipc()
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD_PIN: &str = "hunter2!";

    fn sealed(pin: &str) -> crypto::SecretBox {
        crypto::seal(pin, "机密正文").unwrap()
    }

    #[test]
    fn first_time_setup_needs_no_proof() {
        assert!(authorize_pin_change(None, None, None, GOOD_PIN).is_ok());
    }

    #[test]
    fn a_short_pin_is_refused() {
        let err = authorize_pin_change(None, None, None, "123").unwrap_err();
        assert!(
            err.contains("至少"),
            "错误信息应说明长度要求，实际是：{err}"
        );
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
