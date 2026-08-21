# 密码学与私密便签安全设计规范 (Security & Cryptography)

本文档系统性地介绍 **Zen Sticky** 中“私密备忘 (Secret Note)”功能的底层密码学实现、安全威胁模型、密钥派生机制与内存防护策略。

---

## 1. 威胁模型与安全目标

Zen Sticky 坚持 **Local-First（本地优先）** 隐私理念，私密便签模块针对以下攻击场景提供工业级安全防护：

| 攻击威胁 | 防护目标与应对策略 |
| :--- | :--- |
| **磁盘静态分析 (At-Rest Inspection)** | 即使攻击者获取了硬盘中的 `zen_data.json` 或备份文件，也无法读取任何私密文本。 |
| **暴力穷举攻击 (Brute-Force Attack)** | 针对 PIN 码/短口令，采用高计算与内存成本的 **Argon2id** 算法，使 GPU/ASIC 离线破解极其昂贵。 |
| **密文篡改与比特翻转 (Tampering)** | 采用具备强认证能力的 **AEAD（带认证数据的关联加密）** 算法，任何微小篡改都会导致解密失败并拒绝输出。 |
| **内存残留与内存转储 (Memory Dump)** | 明文及派生密钥在离开作用域或锁定状态时，主动触发物理内存覆写清零（**Zeroize**）。 |

---

## 2. 密码学技术栈规范

```mermaid
flowchart TD
    subgraph Key_Derivation ["1. 密钥派生层 (Key Derivation)"]
        UserPIN["用户输入 PIN 码 (如: 8391)"]
        Salt["加密安全随机盐 Salt (16 字节, OsRng)"]
        Argon["Argon2id 密钥派生函数\n(RFC 9106 推荐标准)"]
        DerivedKey["256 位对称密钥 (32 字节, DerivedKey)"]
        
        UserPIN & Salt --> Argon --> DerivedKey
    end

    subgraph AEAD_Encryption ["2. 认证加密层 (AEAD Encryption)"]
        Plaintext["私密备忘明文 (UTF-8)"]
        Nonce["扩展随机数 XNonce (24 字节, OsRng)"]
        XChaCha["XChaCha20-Poly1305 认证加密器"]
        Ciphertext["加密密文 + Poly1305 认证标签 (MAC)"]
        
        DerivedKey & Nonce & Plaintext --> XChaCha --> Ciphertext
    end

    subgraph Disk_Envelope ["3. 落盘信封 (SecretBox JSON)"]
        SecretBox["SecretBox {\n  salt: Base64(Salt),\n  nonce: Base64(XNonce),\n  ciphertext: Base64(Ciphertext)\n}"]
        Ciphertext & Salt & Nonce --> SecretBox
    end
```

### 2.1 核心算法规格
1. **KDF（密钥派生）**：`Argon2id` (Argon2 0.5 crate)
   - 盐长度（Salt）：16 字节（128 bits），由系统安全熵源 `OsRng` 生成；
   - 输出密钥长度：32 字节（256 bits）；
   - 特性：结合了数据独立内存访问（抗侧信道攻击）与数据依赖内存访问（抗 GPU 暴力破解）。
2. **AEAD（认证加密）**：`XChaCha20-Poly1305` (chacha20poly1305 0.10 crate)
   - Nonce 长度：24 字节（192 bits），极长随机数空间，彻底免除重放与 Nonce 碰撞风险；
   - 认证标签：16 字节（128 bits）Poly1305 MAC，保障数据的绝对完整性与真实性。

---

## 3. 密文信封与核心流程 (`crypto.rs`)

### 3.1 密文信封定义 (`SecretBox`)

落盘时私密数据被封装为一个轻量安全的 JSON 信封，不存储任何密钥、明文或 PIN 校验哈希：

```rust
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct SecretBox {
    pub salt: String,       // Base64 编码的 16 字节 Salt
    pub nonce: String,      // Base64 编码的 24 字节 Nonce
    pub ciphertext: String, // Base64 编码的密文与 Poly1305 认证标签
}
```

### 3.2 首次加密与设置 PIN (`seal`)
1. 通过 `OsRng` 生成全新 16 字节 Salt；
2. 利用 `Argon2id` 从用户 PIN 和 Salt 派生出 32 字节密钥；
3. 生成全新 24 字节 Nonce，使用 `XChaCha20-Poly1305` 执行加密；
4. 将 Salt、Nonce 与密文编码为 Base64 并封装为 `SecretBox`。

### 3.3 内容修改与再加密 (`reseal`)
当用户在解锁状态下编辑私密文本时，为了避免不必要的密钥重复重算：
1. **复用原 Salt**（保持 PIN 码不变）；
2. **强制生成全新 24 字节 Nonce**（保障 AEAD 密码学安全性，杜绝 Nonce 复用）；
3. 加密新文本并持久化。

### 3.4 解密与开锁 (`open`)
1. 解码信封中的 Salt、Nonce 及 Ciphertext；
2. 依据输入 PIN 与 Salt 重新派生密钥；
3. 尝试调用 `XChaCha20-Poly1305::decrypt`；
4. **认证检验**：若 PIN 不正确或密文被任何第三方修改，Poly1305 校验将失败，统一返回 `CryptoError::WrongPin`，绝不泄露解密失败的具体内部细节。

---

## 4. 内存卫生与防泄漏机制 (Memory Hygiene)

为防止敏感明文在操作系统内存中长期驻留或被 Core Dump 捕获，Zen Sticky 实施了以下严格机制：

```rust
/// 派生出的 32 字节密钥，离开作用域时通过 Drop 自动调用 zeroize 清零
struct DerivedKey([u8; KEY_LEN]);

impl Drop for DerivedKey {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}
```

- **离开作用域自动清零**：临时密钥结构体 `DerivedKey` 实现 `Drop` 特征，在计算完成后立即清空缓冲区。
- **主动锁定擦除**：调用 `lock_secret` 时，系统对内存中的 `unlocked_text` 和 `session_pin` 显式执行 `Zeroize::zeroize`，然后置为 `None`。
- **落盘自动脱敏**：在执行 `storage::save_app_state` 写入文件之前，调用 `state.sanitized_for_disk()` 强制剥离所有解密明文字段，确保明文绝不写入硬盘。
