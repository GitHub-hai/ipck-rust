# AGENTS.md

`ipck` 是 TCP/UDP 端口探测与监听工具（用法见 [README.md](README.md)）。本仓库现为唯一维护版本（原 Go 版已停更，无需再迁就 Go 版限制或维护差异表），迭代时注意保持既有 CLI、输出与协议向后兼容即可：

- **CLI 与模式**：`src/cli.rs` 为手写参数解析（兼容 `-flag` 等既有调用习惯），未知参数退出码 `2`，运行错误退出码 `1`；配置 `> 3000` 条自动进批量模式，批量模式与 `-save-csv` 互斥。
- **协议与重试**：UDP 探测发 `IPCK_PROBE_V2`、仅收到精确的 `IPCK_RESPONSE_V2` 判为可达；`-retries` **仅对超时重试**（确定性失败不重试）。

## 开发与验证

- **依赖与版本**：遵守 `Cargo.toml` 的 `rust-version = "1.75"`；保持精简依赖（当前仅 `serde`/`serde_json`），非必要不引入新 crate。
- **代码规范**：新建源文件保留既有 SPDX MIT + Copyright 头；仓库与二进制中不写入个人邮箱。
- **构建与测试**：改动后跑通 `cargo test`（跨平台静态构建见 `scripts/build_bin.sh` 与 `.cargo/config.toml`）；涉及 CLI、输出或协议变更时用二进制实测并同步更新 [README.md](README.md)。
