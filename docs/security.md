# 密码学与私密便签安全设计规范 (Security & Cryptography)

本文档系统性地介绍 **Zen Sticky** 中“私密备忘 (Secret Note)”功能的底层密码学实现、安全威胁模型、密钥派生机制、防爆破冷却门、会话密钥缓存优化与内存防护策略。

---

## 1. 威胁模型与安全目标

Zen Sticky 坚持 **Local-First（本地优先）** 隐私理念，私密便签模块针对以下多维攻击场景提供工业级安全防护：

| 攻击威胁 | 防护目标与应对策略 |
| :--- | :--- |
| **磁盘静态分析 (At-Rest Inspection)** | 即使攻击者获取了硬盘中的 `zen_data.json` 或备份文件，也无法读取任何私密文本。 |
| **离线字典与暴力破解 (Brute-Force Attack)** | 针对 PIN 码/短口令，采用高内存和计算成本的 **Argon2id** 算法，使 GPU/ASIC 离线破解极其昂贵。 |
| **在线自动解锁穷举 (Online Guessing)** | 通过 **`UnlockGate` 冷却门** 限制 PIN 输入频率，5 次免费容错后触发指数级等待（1s → 2s → 4s …），杜绝高速枚举。 |
| **密文篡改与重放 (Tampering & Replay)** | 采用具备强认证能力的 **AEAD (XChaCha20-Poly1305)** 算法与 24 字节长 Nonce，任何篡改直接导致认证失败并拒绝输出。 |
| **跨 IPC 载荷泄漏 (Webview Exfiltration)** | 密文信封（Salt/Nonce/Ciphertext）严格拦截在 Rust 原生层，IPC 仅传输 `pin_is_set` 布尔状态，Web 侧无离线爆破材料。 |
| **备份文件扩散泄漏 (Backup Leak)** | 导出备份时默认剔除密文信封（`without_secrets`），只有用户显式勾选包含私密时才允许导出。 |
| **内存转储与残留 (Memory Dump)** | 明文正文、临时密钥结构体及撤销快照均受 **Zeroize** 物理覆写清零保护，离开作用域或锁定瞬间立即销毁。 |

---

## 2. 密码学技术栈与加解密全景

```mermaid
flowchart TD
    subgraph Key_Derivation ["1. 密钥派生层 (Argon2id KDF)"]
        UserPIN["用户输入 PIN 码 (4~64 字符)"]
        Salt["加密安全随机盐 Salt (16 字节, OsRng)"]
        Argon["Argon2id 密钥派生函数\n(m_cost=19456 KB, t_cost=2, p_cost=1)"]
        DerivedKey["256 位对称密钥 (32 字节, DerivedKey)"]
        
        UserPIN & Salt --> Argon --> DerivedKey
    end

    subgraph AEAD_Encryption ["2. 认证加密层 (XChaCha20-Poly1305 AEAD)"]
        Plaintext["私密备忘明文 (UTF-8)"]
        Nonce["扩展随机数 XNonce (24 字节, OsRng)"]
        XChaCha["XChaCha20-Poly1305 认证加密器"]
        Ciphertext["加密密文 + Poly1305 认证标签 (16 字节 MAC)"]
        
        DerivedKey & Nonce & Plaintext --> XChaCha --> Ciphertext
    end

    subgraph Disk_Envelope ["3. 落盘信封 (SecretBox)"]
        SecretBox["SecretBox {\n  salt: Base64(Salt),\n  nonce: Base64(XNonce),\n  ciphertext: Base64(Ciphertext)\n}"]
        Ciphertext & Salt & Nonce --> SecretBox
    end

    subgraph Session_Cache ["4. 会话密钥缓存 (SessionKey)"]
        SessionKey["SessionKey (内存常驻，与 Salt 绑定)\n防抖打字保存时免跑 KDF"]
        DerivedKey --> SessionKey
    end
```

### 2.1 核心算法规格
1. **KDF（密钥派生）**：`Argon2id` (Argon2 0.5 crate)
   - 盐长度（Salt）：16 字节（128 bits），由系统安全熵源 `OsRng` 生成；
   - 输出密钥长度：32 字节（256 bits）；
   - 参数配置：19 MB 内存消耗、2 轮迭代、单线程，严格兼顾桌面端性能与抗 ASIC/GPU 爆破强度。
2. **AEAD（认证加密）**：`XChaCha20-Poly1305` (chacha20poly1305 0.10 crate)
   - Nonce 长度：24 字节（192 bits），超大随机数空间，彻底免除 Nonce 碰撞风险；
   - 认证标签：16 字节（128 bits）Poly1305 MAC，保障数据的完整性与防篡改。

---

## 3. 防爆破冷却门机制 (`UnlockGate`)

前端支持输入到达长度后自动发起解锁尝试。为防止攻击者利用该特性发起高频在线暴力猜测，Rust 端实现了 `UnlockGate` 速率限制器：

```
失败次数 (fails)      冷却等待时间
0 ~ 5 次             0 秒 (提供 5 次容错额度，避免误触或打字犹豫)
6 次                 1 秒
7 次                 2 秒
8 次                 4 秒
9 次                 8 秒
10 次                16 秒
11 次及以上           32 秒 (上限封顶，避免用户永久锁死)
```

- 只有返回 `CryptoError::WrongPin` 时才会累计失败计数；若信封损坏等非密码错误则不计入冷却。
- 一旦正确输入 PIN 解锁成功，冷却门立即重置归零。

---

## 4. 会话密钥缓存优化 (`SessionKey`)

在私密分类中编辑文本时，前端每 600ms 触发一次防抖落盘。若每次落盘均重新计算一整轮 Argon2id，会导致 CPU 持续占用并引发卡顿。

- **`SessionKey` 缓存**：解锁成功后，派生出的 32 字节密钥缓存在内存中的 `session_keys` 哈希表中，并记录对应的 Salt。
- **轻量再加密 (`seal_with_session`)**：
  - 复用原 Salt 与派生密钥；
  - **强制为每次写入生成全新 24 字节随机 Nonce**，保障 AEAD 密码学安全性；
  - 执行极速对称加密并落盘，完全跳过耗时的 Argon2id 运算。
- **密钥销毁**：用户点击上锁、切换到其他标签、窗口隐藏或退出时，触发 `forget_session_key` / `forget_all_session_keys`，立即从内存中清除密钥。

---

## 5. PIN 变更鉴权校验 (`authorize_pin_change`)

当用户尝试设置或修改私密便签的 PIN 码时，系统执行严格的双重鉴权：
1. **强度校验**：PIN 长度必须在 4 ~ 64 字符之间，拒绝空串或过短口令。
2. **所有权证明**：若分类中已存在密文信封，修改请求必须提供证明：
   - 当前会话已解锁且持有效 `session_pin`；或
   - 调用参数显式提供了正确的 `old_pin` 且能成功打开旧信封。
3. 杜绝任何第三方或未鉴权指令直接覆盖 `cat.secret` 造成用户数据不可逆销毁。

---

## 6. 内存卫生与防泄漏机制 (Memory Hygiene)

```rust
/// 派生出的 32 字节密钥，离开作用域时通过 Drop 自动调用 zeroize 物理覆写
struct DerivedKey([u8; KEY_LEN]);

impl Drop for DerivedKey {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}
```

1. **离开作用域物理清零**：临时密钥结构体 `DerivedKey` 实现 `Drop` 特征，在计算完成后立即清空缓冲区。
2. **主动锁定擦除**：调用 `lock_secret` 时，系统对内存中的 `unlocked_text` 和 `session_pin` 显式执行 `Zeroize::zeroize`，然后置为 `None`。
3. **撤销栈脱敏**：推入历史撤销栈（`undo_stack`）的所有快照均在入栈前调用 `sanitized_for_disk()` 抹除明文，防止密码常驻在撤销历史中。
4. **IPC 载荷剥离**：发往前端的快照（`for_ipc()`）中 `secret` 密文字段恒为 `None`，杜绝密文在 Webview 中被恶意脚本抓取。
