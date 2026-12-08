# Zen Sticky 原生版性能与产物测量记录

> 测试环境：Windows 10/11 x64，Release 编译配置（`opt-level = 3`、`lto = true`、`codegen-units = 1`、`panic = "abort"`、`strip = true`、`+crt-static`）。

| 指标 | 原生版实测 (Slint + femtovg) | 说明 |
|---|---|---|
| 运行时依赖 | **无**（零 WebView2 / 零 VC++ 运行库） | 静态链接 CRT，Windows Sandbox 双击可直接启动 |
| 单文件体积 | **12.79 MB** | `dist_release/zen_sticky_0.1.0_native_portable_x64.exe` |
| 启动状态 | 正常起窗、托盘常驻、无报错 | — |
| 内存占用（含 GPU OpenGL 驱动映射） | Working Set 145.7 MB | `femtovg` 渲染器会加载显卡 OpenGL ICD 驱动 |
| IPC 序列化开销 | **0 ms** | UI 层直接读取 `zen-core` `Store` 内存状态并按 id 增量更新 `VecModel` |
| KDF / 磁盘落盘阻塞 | **0 ms**（主线程） | Argon2id 跑在独立 worker 线程，磁盘写入由 `zen-persist-worker` 150ms 合并后原子 `fsync` |
