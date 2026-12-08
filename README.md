# IP Checker (ipck) 🔍

轻量、无运行时依赖的 TCP/UDP 端口探测与监听工具（Rust 实现，接替原 Go 版 [ipck](https://github.com/GitHub-hai/ipck) 作为主力维护版本）。

![Rust](https://img.shields.io/badge/Rust-1.75+-000000?logo=rust)
[![License](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

## 🌟 核心功能
- **双协议探测**：TCP 全连接测试 / UDP 请求-响应探测
- **多模式运行**：单次探测 / 循环拨测（`-loop`） / 配置文件批量测试（标准 & 批量模式） / TCP & UDP 监听服务
- **抖动容错**：支持 `-retries` 仅对超时做指数退避重试，避免在必然失败目标上浪费时间
- **跨平台**：支持 Linux / Windows / macOS，单二进制分发，无运行时依赖

## 🚀 构建

```bash
# 本机 Release 构建 → bin/
make build

# 单元测试
make test

# 所有交叉目标（需先 rustup target add …）
make all

# 一键构建 Linux AMD64/ARM64 静态版 + Windows 版 → bin/
./scripts/build_bin.sh

# 打包 → dist/*.tar.gz|zip + sha256sums.txt
make package

# 格式检查 + clippy + 测试（需 rustup component add clippy rustfmt）
make check
```

也可以直接使用 `cargo`：

```bash
IPCK_VERSION=v1.0.0 IPCK_UPDATE_TIME=2025-01-01 cargo build --release
```

`IPCK_VERSION` / `IPCK_UPDATE_TIME` 用于编译期注入版本信息；未设置时自动取自 `git describe --tags --always` 与当天日期。

## 📜 命令大全

### 🔍 基础命令
| 命令               | 说明         | 示例            |
|--------------------|--------------|-----------------|
| `-v` / `--version` | 显示版本信息 | `ipck -v`       |
| `-h` / `--help`    | 显示帮助信息 | `ipck --help`   |

### 🖥️ 服务模式
| 命令                  | 说明                                                | 示例                     |
|-----------------------|-----------------------------------------------------|--------------------------|
| `-listen-tcp <:PORT>` | 启动 TCP 监听服务（连接后回写 `TCP Service Ready`） | `ipck -listen-tcp :8080` |
| `-listen-udp <:PORT>` | 启动 UDP 监听服务（应答探测包，其余原样回显）       | `ipck -listen-udp :9090` |

### 🧪 单次探测
| 命令                     | 说明          | 示例                          |
|--------------------------|---------------|-------------------------------|
| `<IP> <PORT>`            | TCP 端口探测  | `ipck 192.168.1.1 22`         |
| `-probe-tcp <IP> <PORT>` | 显式 TCP 探测 | `ipck -probe-tcp 8.8.8.8 53`  |
| `-probe-udp <IP> <PORT>` | UDP 端口探测  | `ipck -probe-udp 8.8.8.8 53`  |

### 🔁 循环监控（`-loop`）
用于替代 `while true` 风格的定时端口拨测（默认每 5 秒一次）：

| 命令                    | 说明                             | 示例                                            |
|-------------------------|----------------------------------|-------------------------------------------------|
| `-loop <IP> <PORT>`     | 每 5 秒探测一次，Ctrl-C 停止     | `ipck -loop 192.0.2.10 22`                      |
| `-interval <dur>`       | 间隔时长（默认 `5s`）            | `ipck -loop -interval 10s 192.0.2.10 22`        |
| `-count <N>`            | 探测 N 次后退出（`0` = 一直跑）  | `ipck -loop -count 3 192.0.2.10 22`             |
| `-timeout` / `-retries` | 与其它模式一致                   | `ipck -loop -timeout 3s -retries 1 10.0.0.1 22` |
| `-probe-udp`            | 循环 UDP 探测                    | `ipck -loop -probe-udp 10.0.0.1 55554`          |

每行输出带本地时间戳，终端里可直接配合 `tee` 落盘：

```text
2025-12-03 11:40:39 192.0.2.10:22 [TCP] - REACHABLE (OK)
2025-12-03 11:40:44 192.0.2.10:22 [TCP] - UNREACHABLE (Connection refused (os error 111))
```

### 📁 批量测试
| 命令                    | 说明                            | 示例                           |
|-------------------------|---------------------------------|--------------------------------|
| `-c <FILE>`             | 批量测试（≤3000 行走标准模式）  | `ipck -c targets.conf`         |
| `-c <FILE> -batch`      | 强制批量模式（JSON 输出）       | `ipck -c tcp.conf -batch`      |
| `-probe-udp -c <FILE>`  | 批量 UDP 测试                   | `ipck -probe-udp -c udp.conf`  |

### 🔧 全部参数
| 参数         | 默认值      | 说明                                                                   |
|--------------|-------------|------------------------------------------------------------------------|
| `-c`         | `./ip.conf` | 配置文件路径                                                           |
| `-probe-tcp` | `true`      | TCP 探测                                                               |
| `-probe-udp` | `false`     | UDP 探测（优先于 `-probe-tcp`）                                        |
| `-save-csv`  | `false`     | 标准模式额外输出 CSV                                                   |
| `-batch`     | `false`     | 强制批量模式（与 `-save-csv` 互斥；超过 3000 条自动启用）              |
| `-workers`   | `100`       | 批量模式 worker 数                                                     |
| `-timeout`   | `5s`        | 单次探测超时，支持 `ms`/`s`/`m`/`h` 组合（如 `500ms`、`5s`、`1m30s`）  |
| `-loop`      | `false`     | 对 `<IP> <PORT>` 循环探测                                              |
| `-interval`  | `5s`        | `-loop` 模式下两次探测的间隔                                           |
| `-count`     | `0`         | `-loop` 探测次数上限，`0` = 直到 Ctrl-C                                |
| `-retries`   | `0`         | **仅超时**失败后的额外重试次数，`0` = 不重试；退避 500ms→1s→2s…≤30s    |

参数支持 `-flag`、`--flag`、`-flag=value`、`-flag value`；布尔标志可写 `-probe-udp=1|0|t|f|true|false`。未知参数报错并以状态码 `2` 退出。

### 🔁 关于偶发不通（`-retries`）
开启 `-retries` 后，**仅对超时（timed out / no valid response）重试**：

- `Connection refused`、`Network unreachable` 等确定性失败**不重试**，不拖慢批量任务；
- 成功探测无额外开销；重试后成功时输出与普通成功一致，最终仍失败则在 message 末尾标注 `(after N retries)`。

```bash
ipck -probe-udp -retries 2 -timeout 3s 10.0.0.1 55554
ipck -c targets.conf -retries 2 -workers 50
```

### 📋 配置文件格式
```ini
# 基础格式 (ip.conf)
192.168.1.1 22
10.0.0.1    80
8.8.8.8     53
```
- `#` 开头的行与空行跳过；
- 每行必须恰好两列（`<IP> <PORT>`），不支持行尾注释，端口非合法 `0–65535` 整数时该行被忽略。

## 📤 输出

| 模式     | 屏幕/日志                                          | 落盘文件                                                               |
|----------|----------------------------------------------------|------------------------------------------------------------------------|
| 单次探测 | `IP:PORT (TCP) is OK` / `... is unreachable[: msg]` | —                                                                      |
| 循环监控 | `<ts> IP:PORT [PROTO] - STATUS (MSG)`              | —（前台逐行输出）                                                      |
| 标准模式 | `IP:PORT,[PROTO],msg:('...')`                      | `ipck_result.log`（带时间戳），`-save-csv` 时另有 `ipck_result.csv`    |
| 批量模式 | 同上，按完成顺序                                   | `ipck_result_batch.log`、`ipck_result_batch.json`                      |

CSV 格式为 `IP,PORT,PROTOCOL,STATUS,MESSAGE`（可达记录 MESSAGE 为 `OK`）；JSON 为缩进数组，可达记录省略 `message` 字段。

## 🧱 代码结构

| 路径 | 说明 |
|------|------|
| `src/main.rs` + `src/cli.rs` | 入口分发与命令行参数解析 |
| `src/version.rs` | 版本元信息与帮助文本 |
| `src/probe/{mod,tcp,udp,protocol,retry}.rs` | TCP/UDP 探测、协议常量与超时重试退避 |
| `src/runner/{mod,config,standard,batch}.rs` | 配置解析、标准模式与批量 worker 池 |
| `src/watch.rs` | `-loop` 循环拨测 |
| `src/output.rs` | 屏幕、日志、CSV 与 JSON 输出 |
| `src/server/{mod,tcp,udp}.rs` | TCP/UDP 监听服务 |

© 2025 WU GUOHAI (GitHub: @GitHub-hai)
