# AGENTS.md

本文件给在本仓库工作的编码代理（以及新加入的开发者）提供上下文。**先读完再动手。**

## 项目定位

`ipck` 是 Go 项目 [`ipck`](https://github.com/GitHub-hai/ipck) 的 Rust 重写：TCP/UDP 端口探测器，支持
单次探测 / 配置文件批量测试（标准、批量两种模式）/ TCP、UDP 监听服务。
**目标是与 Go 版行为一致**，不是"借机优化"。参数语义、配置文件格式、
屏幕输出、CSV/JSON 文件格式都必须与 Go 版保持字节级兼容，除非有明确理由并在
[README.md](README.md) 的「与原 Go 版的差异」一节登记。

## 代码地图

| 路径 | 职责 |
|------|------|
| `src/main.rs` | 入口：按 `-v` → `-listen-*` → 单次探测 → 配置文件模式的顺序分发 |
| `src/cli.rs` | 命令行解析，**复刻 Go `flag` 语义**（`-x`/`--x`/`-x=v`/`-x v`、`ParseBool`、`ParseDuration`）；错误文案也要对齐 |
| `src/version.rs` | 作者/版本元信息（编译期注入）+ usage 文本 |
| `src/probe/mod.rs` | `Result` / `ProbeError` 结构体 |
| `src/probe/{tcp,udp,protocol}.rs` | TCP 全连接探测、UDP 请求-响应探测、协议常量 |
| `src/probe/retry.rs` | `-retries` 重试策略（只重试超时）与退避 |
| `src/runner/{mod,config,standard,batch}.rs` | 配置解析、模式选择、标准模式（线程）与批量模式（worker 池） |
| `src/output.rs` | 屏幕输出、带时间戳日志、CSV/JSON 落盘 |
| `src/watch.rs` | `-loop` 循环监控（前台逐行输出，`-interval`/`-count`） |
| `src/server/{mod,tcp,udp}.rs` | TCP 问候 / UDP 探测应答 + 回显 + DNS-like 应答 |
| `build.rs` | 注入 `IPCK_VERSION` / `IPCK_UPDATE_TIME` |
| `.cargo/config.toml` | 交叉编译 linker 配置（aarch64 musl 用 zig，windows 用 mingw gcc） |
| `scripts/build_bin.sh` | 一键构建 Linux x86_64/ARM64 + Windows，产物落 `bin/` |
| `Makefile` | 开发封装（**本机未装 make**，见下文） |
| `.github/workflows/release.yml` | tag 推送自动出全平台包 |

## 必须守住的兼容性契约

改这些之前先想清楚，改了就要同步更新 README 的差异表：

1. **CLI**：默认值 `-c ./ip.conf`、`-probe-tcp=true`、`-probe-udp=false`、
   `-workers 100`、`-timeout 5s`、`-retries 0`、`-loop=false`、`-interval 5s`、`-count 0`；`-probe-udp` 优先于 `-probe-tcp`；
   未知参数退出码 `2`，`log.Fatal` 类错误退出码 `1`。
2. **配置文件**：`#` 开头的行、空行跳过；必须**恰好两列**；端口必须能解析为 `u16`，
   否则整行忽略。行尾注释会让该行失效——这是 Go 版行为，不要"修复"。
3. **阈值**：条目数 `> 3000`（`AUTO_BATCH_THRESHOLD`）自动进批量模式；
   `-batch` 强制批量；**批量模式与 `-save-csv` 互斥**（直接报错退出）。
4. **输出文件**：`ipck_result.log`（标准）、`ipck_result.csv`（`-save-csv` 时）、
   `ipck_result_batch.log` + `ipck_result_batch.json`（批量）。
   - CSV 文件头固定为 `IP,PORT,PROTOCOL,STATUS,MESSAGE`，字段**不做转义**（Go 行为）。
   - REACHABLE 记录的 message 在屏幕/日志/CSV 中显示为 `OK`；JSON 中省略 `message` 字段。
   - 空结果时 JSON 输出 `null`（Go 的 nil slice 行为），不是 `[]`。
5. **协议**：UDP 探测发 `IPCK_PROBE_V2`，只有收到**完全等于** `IPCK_RESPONSE_V2`
   的应答才算 REACHABLE；其他回显一律 UNREACHABLE。服务端另需处理
   `0x12 0x34` 开头的 DNS-like 包（改写 flags 为 `0x81 0x80`）和普通包原样回显。

## 开发工作流

```bash
export PATH=$HOME/.cargo/bin:$PATH   # 若本机同时有系统 rustc（Rocky 系默认没有 rustup）

cargo build --release                                  # 本机 Release 构建
cargo test                                             # 全部单元测试，必须全绿
cargo build --release --target x86_64-pc-windows-gnu   # 需要 x86_64-w64-mingw32-gcc
```

- **本机没有 `make`**（Rocky Linux 默认不带），`make build` 会报 `command not found`。
  不要建议用户 `make`，要么先 `dnf install make`，要么直接给 `cargo` 命令。
- 本机**没有 `cc`/`gcc`**，本机默认目标（glibc）会因找不到链接器而失败；
  已确认可用的路径是：Windows 版用本机现成的 `x86_64-w64-mingw32-gcc`，
  Linux 静态版用 rustup 的 musl 目标（本机已验证 x86_64 可用，aarch64 需 zig，见 `scripts/build_bin.sh`）。
- 本机 rustup 的 Rust 版本较新（1.100），但 `Cargo.toml` 声明 `rust-version = "1.75"`，
  **不要引入需要更新版本的语言特性**；新增依赖前先确认必要性和 MSRV。
- `clippy`/`rustfmt` 组件可能未安装；`make check` 依赖它们，跑不了就只用 `cargo test`。

### 验证标准（改完必须做）

1. `cargo test` 全绿（当前 47 个测试）。
2. 涉及 CLI/输出的改动，用真实二进制跑一遍：`-v`、错误参数、单次 TCP/UDP、
   标准模式、`-save-csv`、`-batch`，并检查生成文件内容。
3. 涉及协议的改动，用 `-listen-udp`/`-listen-tcp` 起服务再自探测，确认互通。
4. **本机没有 Go 工具链**，因此无法与 Go 版做逐字节对比；不要把"与 Go 一致"
   写成"已验证"。需要在 README 里如实标注。

## `-retries` 的设计约束（改动前必读）

- 默认 `0` = 单次尝试，输出必须与"无重试版本"逐字一致；任何重试相关文案都不能
  泄漏到默认路径里。
- **只对超时重试**：`ProbeError::is_timeout()` 为真才重试；`Connection refused`、
  `Network unreachable`、`no valid response`（非超时）一律不重试，避免大文件批量
  在必然失败的目标上白白多等 `超时×重试次数`。
- 退避见 `probe::retry::backoff`（500ms 起翻倍，封顶 30s），防止 `-retries` 很大时
  单个死目标把整体拖死。
- 最终失败时 message 追加 ` (after N retries)`；重试后成功的输出与普通成功完全一致。

## `-loop` 的行为约束

- 只在"恰好两个位置参数 + `-loop`"时生效；输出格式与 `ipck_result*.log` 一致
  （`<ts> <ip>:<port> [PROTO] - STATUS (MSG)`），前台打印、不写文件。
- `-count 0` = 无限循环（Ctrl-C 退出）；`-interval` 复用 Go duration 解析，`0` 表示不等待。
- 每轮尝试都走 `-timeout`/`-retries`，与单次探测语义相同。

## 已知的刻意偏差（别"改回去"）

这些是有意为之，已在 README 差异表中说明：
标准模式用 OS 线程而非 goroutine（超 `MAX_STANDARD_THREADS=3000` 降级为线程池）；
TCP 失败信息用 Rust `io::Error` 文本；TCP 多地址用剩余超时逐个重试；
`-timeout` 负号被忽略；监听端未设 UDP 接收缓冲；日志时间戳靠系统 `date +%z` 取时区；
`-v` 输出用 GitHub 链接替代原 Go 版的邮箱（不在仓库/二进制中写个人邮箱）。

## 约定

- 每个源文件保留 `// SPDX-License-Identifier: MIT` + `// Copyright (c) 2025 WU GUOHAI` 头。
- 改动小而聚焦；不要顺手重构无关代码、不要删除既有注释。
- 二进制产物（`bin/`、`dist/`、`target/`）与运行产物（`ipck_result*`）已在
  `.gitignore` 中忽略，**不要提交**。`Cargo.lock`、`test.conf`、`.cargo/config.toml` 需要入库。
- 提交信息用一句话说明改了什么，不要混入多个不相关的改动。
