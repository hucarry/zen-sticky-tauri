//! 私密分类的真加密：Argon2id 派生密钥 + XChaCha20-Poly1305 认证加密。

use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use chacha20poly1305::aead::rand_core::RngCore;
use chacha20poly1305::aead::{Aead, KeyInit, OsRng};
use chacha20poly1305::{XChaCha20Poly1305, XNonce};
use serde::{Deserialize, Serialize};
use zeroize::Zeroize;

const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 24;
const KEY_LEN: usize = 32;

/// 落盘的密文信封。三个字段都是 base64，保证 JSON 可读。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct SecretBox {
    pub salt: String,
    pub nonce: String,
    pub ciphertext: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CryptoError {
    /// PIN 不对，或密文被改动过 —— 两者从认证标签上无法区分。
    WrongPin,
    /// 信封字段不是合法 base64 或长度不对。
    Corrupted(&'static str),
    /// 明文不是合法 UTF-8（正常流程不会出现）。
    NotUtf8,
    KeyDerivation,
    /// 新设的 PIN 太短。
    WeakPin,
}

impl std::fmt::Display for CryptoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CryptoError::WrongPin => write!(f, "PIN 不正确"),
            CryptoError::Corrupted(what) => write!(f, "加密数据已损坏（{what}）"),
            CryptoError::NotUtf8 => write!(f, "解密结果不是合法文本"),
            CryptoError::KeyDerivation => write!(f, "密钥派生失败"),
            CryptoError::WeakPin => write!(f, "PIN 至少需要 {MIN_PIN_LEN} 位"),
        }
    }
}

impl std::error::Error for CryptoError {}

/// 设置 PIN 时的最小长度。
///
/// 只在「设置 / 修改 PIN」时校验，**解锁时不校验** —— 用更短 PIN 设过的数据必须仍然
/// 能打开，否则这条策略就变成了数据丢失。
///
/// 4 位、纯数字是明确允许的：这是便签上的私密备忘，不是密码库，很多人只想挡住同事路过
/// 时的一眼，为此每次都敲一长串并不划算。代价要写明白 —— 4 位纯数字只有一万种组合，
/// 拿到密文之后离线枚举是分钟级的事。所以真正在护着它的是另外两道，而不是长度：
///
/// - 本机的冷却门（`commands::unlock_cooldown`）让"一次次猜"付出指数级的等待；
/// - 导出备份默认不带密文信封（`AppState::without_secrets`），密文不出这台机器，
///   离线枚举就无从下手。
///
/// 想要更强的保护就用更长的 PIN，这里不拦着，也不替用户决定。
pub const MIN_PIN_LEN: usize = 4;

/// 校验一个将要被设置的新 PIN。
///
/// 只看长度。不拒"1234"这类弱 PIN，也不要求混入字母 —— 拒绝弱 PIN 换不来多少安全
/// （一万和一万零几种组合对离线枚举没有区别），却会把想用简单 PIN 的用户挡在门外。
pub fn validate_new_pin(pin: &str) -> Result<(), CryptoError> {
    if pin.chars().count() < MIN_PIN_LEN {
        return Err(CryptoError::WeakPin);
    }
    Ok(())
}

/// 会话内缓存的派生密钥，离开作用域时自动清零。
///
/// 一轮 Argon2id（m=19MiB, t=2）要几十毫秒并分配 19MB。编辑私密正文此前每次落盘都走
/// `reseal`，也就是每 600ms 完整跑一遍 KDF —— 而密钥只取决于 PIN 和 salt，编辑期间
/// 两者都不变，跑出来的每次都是同一把钥匙。解锁时派生一次、之后复用即可。
pub struct SessionKey {
    key: [u8; KEY_LEN],
    /// 派生所用的 salt 原始字节。改 PIN 会换 salt，那时这把钥匙就作废了。
    salt: Vec<u8>,
}

impl SessionKey {
    /// 这把钥匙是否还配得上这个信封。
    ///
    /// 缓存的钥匙必须在使用前对着信封核一遍：salt 不同意味着密文来自另一次 seal，
    /// 拿旧钥匙封装出去，正确的 PIN 从此打不开这份数据。
    pub fn fits(&self, sealed: &SecretBox) -> bool {
        B64.decode(sealed.salt.as_bytes())
            .map(|s| s == self.salt)
            .unwrap_or(false)
    }
}

impl Clone for SessionKey {
    fn clone(&self) -> Self {
        SessionKey {
            key: self.key,
            salt: self.salt.clone(),
        }
    }
}

impl Drop for SessionKey {
    fn drop(&mut self) {
        self.key.zeroize();
        self.salt.zeroize();
    }
}

/// 不打印密钥字节：派生结果进了日志或 panic 信息，等同于 PIN 泄露。
impl std::fmt::Debug for SessionKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SessionKey(<已隐藏>)")
    }
}

fn derive(pin: &str, salt: &[u8]) -> Result<SessionKey, CryptoError> {
    if salt.len() < 8 {
        return Err(CryptoError::Corrupted("salt 过短"));
    }
    let mut key = [0u8; KEY_LEN];
    argon2::Argon2::default()
        .hash_password_into(pin.as_bytes(), salt, &mut key)
        .map_err(|_| CryptoError::KeyDerivation)?;
    Ok(SessionKey {
        key,
        salt: salt.to_vec(),
    })
}

/// 首次设置 PIN：生成新 salt 并加密。
pub fn seal(pin: &str, plaintext: &str) -> Result<SecretBox, CryptoError> {
    seal_and_keep(pin, plaintext).map(|(sealed, _)| sealed)
}

/// 同 [`seal`]，但把这次派生出的密钥交还给调用方缓存。
pub fn seal_and_keep(pin: &str, plaintext: &str) -> Result<(SecretBox, SessionKey), CryptoError> {
    let mut salt = [0u8; SALT_LEN];
    OsRng.fill_bytes(&mut salt);
    let session = derive(pin, &salt)?;
    let sealed = seal_with_session(&session, plaintext)?;
    Ok((sealed, session))
}

/// 内容变更时重新加密：**复用原 salt**（PIN 不变），但换新 nonce。
///
/// 会跑一整轮 KDF；手上有 [`SessionKey`] 时应该用 [`seal_with_session`]。
pub fn reseal(pin: &str, previous: &SecretBox, plaintext: &str) -> Result<SecretBox, CryptoError> {
    let salt = B64
        .decode(previous.salt.as_bytes())
        .map_err(|_| CryptoError::Corrupted("salt"))?;
    let session = derive(pin, &salt)?;
    seal_with_session(&session, plaintext)
}

/// 用已派生好的会话密钥加密：不跑 KDF，只换 nonce。
pub fn seal_with_session(session: &SessionKey, plaintext: &str) -> Result<SecretBox, CryptoError> {
    let salt: &[u8] = &session.salt;
    let cipher = XChaCha20Poly1305::new((&session.key).into());
    let mut nonce_bytes = [0u8; NONCE_LEN];
    OsRng.fill_bytes(&mut nonce_bytes);
    let nonce = XNonce::from_slice(&nonce_bytes);
    let ciphertext = cipher
        .encrypt(nonce, plaintext.as_bytes())
        .map_err(|_| CryptoError::KeyDerivation)?;
    Ok(SecretBox {
        salt: B64.encode(salt),
        nonce: B64.encode(nonce_bytes),
        ciphertext: B64.encode(ciphertext),
    })
}

/// 用 PIN 解开信封。PIN 错误时返回 [`CryptoError::WrongPin`]。
pub fn open(pin: &str, sealed: &SecretBox) -> Result<String, CryptoError> {
    open_and_keep(pin, sealed).map(|(text, _)| text)
}

/// 同 [`open`]，但把这次派生出的密钥交还给调用方缓存，供后续重新封装复用。
pub fn open_and_keep(pin: &str, sealed: &SecretBox) -> Result<(String, SessionKey), CryptoError> {
    let salt = B64
        .decode(sealed.salt.as_bytes())
        .map_err(|_| CryptoError::Corrupted("salt"))?;
    let nonce_bytes = B64
        .decode(sealed.nonce.as_bytes())
        .map_err(|_| CryptoError::Corrupted("nonce"))?;
    if nonce_bytes.len() != NONCE_LEN {
        return Err(CryptoError::Corrupted("nonce 长度"));
    }
    let data = B64
        .decode(sealed.ciphertext.as_bytes())
        .map_err(|_| CryptoError::Corrupted("ciphertext"))?;

    let key = derive(pin, &salt)?;
    let cipher = XChaCha20Poly1305::new((&key.key).into());
    let mut plain = cipher
        .decrypt(XNonce::from_slice(&nonce_bytes), data.as_ref())
        .map_err(|_| CryptoError::WrongPin)?;
    let text = String::from_utf8(plain.clone()).map_err(|_| CryptoError::NotUtf8);
    plain.zeroize();
    Ok((text?, key))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_four_digit_numeric_pin_is_allowed() {
        // 这是刻意允许的：便签上的私密备忘不需要密码库级别的门槛。
        assert_eq!(validate_new_pin("1234"), Ok(()));
        assert_eq!(validate_new_pin("831902"), Ok(()));
    }

    #[test]
    fn a_pin_shorter_than_the_minimum_is_still_refused() {
        assert_eq!(validate_new_pin("123"), Err(CryptoError::WeakPin));
        assert_eq!(validate_new_pin(""), Err(CryptoError::WeakPin));
    }

    #[test]
    fn a_short_pin_that_was_already_set_still_opens_its_data() {
        // 长度只在设置时校验。解锁若也校验，任何一次门槛调整都会变成数据丢失。
        let sealed = seal("12", "老数据").unwrap();
        assert_eq!(open("12", &sealed).unwrap(), "老数据");
    }

    #[test]
    fn correct_pin_roundtrips() {
        let sealed = seal("8391", "重要账号备用密码").unwrap();
        assert_eq!(open("8391", &sealed).unwrap(), "重要账号备用密码");
    }

    #[test]
    fn wrong_pin_is_rejected() {
        let sealed = seal("8391", "私密内容").unwrap();
        assert_eq!(open("0000", &sealed), Err(CryptoError::WrongPin));
        assert_eq!(open("", &sealed), Err(CryptoError::WrongPin));
    }

    #[test]
    fn empty_plaintext_still_verifies_the_pin() {
        let sealed = seal("1379", "").unwrap();
        assert_eq!(open("1379", &sealed).unwrap(), "");
        assert_eq!(open("1380", &sealed), Err(CryptoError::WrongPin));
    }

    #[test]
    fn ciphertext_does_not_leak_plaintext_or_pin() {
        let sealed = seal("2468", "银行卡尾号 8842").unwrap();
        let json = serde_json::to_string(&sealed).unwrap();
        assert!(!json.contains("8842"));
        assert!(!json.contains("银行卡"));
        assert!(!json.contains("2468"));
    }

    #[test]
    fn reseal_keeps_the_same_pin_but_changes_the_nonce() {
        let first = seal("5150", "第一版").unwrap();
        let second = reseal("5150", &first, "第二版").unwrap();
        assert_eq!(first.salt, second.salt);
        assert_ne!(first.nonce, second.nonce);
        assert_eq!(open("5150", &second).unwrap(), "第二版");
    }

    #[test]
    fn each_seal_uses_a_fresh_salt() {
        let a = seal("1111", "x").unwrap();
        let b = seal("1111", "x").unwrap();
        assert_ne!(a.salt, b.salt);
        assert_ne!(a.ciphertext, b.ciphertext);
    }

    #[test]
    fn tampered_ciphertext_is_detected() {
        let mut sealed = seal("4242", "原文").unwrap();
        let mut raw = B64.decode(sealed.ciphertext.as_bytes()).unwrap();
        raw[0] ^= 0xff;
        sealed.ciphertext = B64.encode(raw);
        assert_eq!(open("4242", &sealed), Err(CryptoError::WrongPin));
    }

    #[test]
    fn a_session_key_reseals_without_rerunning_the_kdf() {
        // 解锁时派生一次，之后的每次保存都复用这把钥匙：salt 不变、nonce 每次换新，
        // 原 PIN 仍然能打开。这是把每 600ms 一轮 Argon2id 降成零的依据。
        let first = seal("6543210", "第一版").unwrap();
        let (text, key) = open_and_keep("6543210", &first).unwrap();
        assert_eq!(text, "第一版");

        let second = seal_with_session(&key, "第二版").unwrap();
        assert_eq!(second.salt, first.salt);
        assert_ne!(second.nonce, first.nonce);
        assert_eq!(open("6543210", &second).unwrap(), "第二版");
        assert_eq!(open("6543211", &second), Err(CryptoError::WrongPin));
    }

    #[test]
    fn a_cached_key_refuses_an_envelope_it_does_not_belong_to() {
        // 改 PIN 会换 salt。若缓存的旧钥匙被拿去封装新信封，正确的 PIN 从此打不开
        // 这份数据 —— 静默的、不可恢复的数据损坏。fits 是使用前的那道核对。
        let (mine, key) = seal_and_keep("6543210", "内容").unwrap();
        let after_pin_change = seal("newpin789", "内容").unwrap();
        assert!(key.fits(&mine));
        assert!(!key.fits(&after_pin_change));

        let mut broken_salt = mine.clone();
        broken_salt.salt = "!!!not base64!!!".into();
        assert!(!key.fits(&broken_salt));
    }

    #[test]
    fn debug_output_never_carries_key_material() {
        let (_, key) = seal_and_keep("6543210", "内容").unwrap();
        assert_eq!(format!("{key:?}"), "SessionKey(<已隐藏>)");
    }

    #[test]
    fn malformed_envelope_reports_corruption() {
        let sealed = SecretBox {
            salt: "!!!not base64!!!".into(),
            nonce: String::new(),
            ciphertext: String::new(),
        };
        assert!(matches!(
            open("1234", &sealed),
            Err(CryptoError::Corrupted(_))
        ));
    }
}
