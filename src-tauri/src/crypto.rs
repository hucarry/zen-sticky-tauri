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
/// 只在「设置 / 修改 PIN」时校验，**解锁时不校验** —— 历史上用 4 位 PIN 的用户
/// 必须仍然能打开自己的数据，否则这条策略就变成了数据丢失。
pub const MIN_PIN_LEN: usize = 6;

/// 校验一个将要被设置的新 PIN。
pub fn validate_new_pin(pin: &str) -> Result<(), CryptoError> {
    if pin.chars().count() < MIN_PIN_LEN {
        return Err(CryptoError::WeakPin);
    }
    Ok(())
}

/// 派生出的 32 字节密钥，离开作用域时自动清零。
struct DerivedKey([u8; KEY_LEN]);

impl Drop for DerivedKey {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

fn derive(pin: &str, salt: &[u8]) -> Result<DerivedKey, CryptoError> {
    let mut key = [0u8; KEY_LEN];
    argon2::Argon2::default()
        .hash_password_into(pin.as_bytes(), salt, &mut key)
        .map_err(|_| CryptoError::KeyDerivation)?;
    Ok(DerivedKey(key))
}

/// 首次设置 PIN：生成新 salt 并加密。
pub fn seal(pin: &str, plaintext: &str) -> Result<SecretBox, CryptoError> {
    let mut salt = [0u8; SALT_LEN];
    OsRng.fill_bytes(&mut salt);
    seal_with_salt(pin, &salt, plaintext)
}

/// 内容变更时重新加密：**复用原 salt**（PIN 不变），但换新 nonce。
pub fn reseal(pin: &str, previous: &SecretBox, plaintext: &str) -> Result<SecretBox, CryptoError> {
    let salt = B64
        .decode(previous.salt.as_bytes())
        .map_err(|_| CryptoError::Corrupted("salt"))?;
    seal_with_salt(pin, &salt, plaintext)
}

fn seal_with_salt(pin: &str, salt: &[u8], plaintext: &str) -> Result<SecretBox, CryptoError> {
    if salt.len() < 8 {
        return Err(CryptoError::Corrupted("salt 过短"));
    }
    let key = derive(pin, salt)?;
    let cipher = XChaCha20Poly1305::new((&key.0).into());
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
    let cipher = XChaCha20Poly1305::new((&key.0).into());
    let mut plain = cipher
        .decrypt(XNonce::from_slice(&nonce_bytes), data.as_ref())
        .map_err(|_| CryptoError::WrongPin)?;
    let text = String::from_utf8(plain.clone()).map_err(|_| CryptoError::NotUtf8);
    plain.zeroize();
    text
}

#[cfg(test)]
mod tests {
    use super::*;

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
