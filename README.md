# IP Checker (ipck-rust) 🔍

Rust rewrite of [ipck](https://github.com/GitHub-hai/ipck) — TCP/UDP port checker with single-probe, batch-test and listener modes.
行为、命令行参数、输出文件格式与 Go 版一致，可平替使用。

![Rust](https://img.shields.io/badge/Rust-1.75+-000000?logo=rust)
[![License](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

## 🌟 核心功能
- **双协议支持**：TCP 全连接测试 / UDP 请求-响应探测
- **多模式运行**：单次探测 / 配置文件批量测试（标准模式 & 批量模式）/ 服务监听
- **配置驱动**：`IP PORT` 配置文件，`#` 注释、空行、非法行自动忽略
- **跨平台**：Linux / Windows / macOS，无运行时依赖

## 🚀 构建

```bash
# 本机 Release 构建 → bin/
make build

# 单元测试
make test

# 所有交叉目标（需先 rustup target add …）
make all

# 打包 → dist/*.tar.gz|zip + sha256sums.txt
make package

# 格式检查 + clippy + 测试（需 rustup component add clippy rustfmt）
make check
```

也可以直接用 cargo：

```bash
IPCK_VERSION=v1.0.0 IPCK_UPDATE_TIME=2025-01-01 cargo build --release
```

`IPCK_VERSION` / `IPCK_UPDATE_TIME` 用于注入版本信息（对应 Go 版的
`-ldflags -X`）；未设置时取自 `git describe --tags --always` 和当天日期。

## 📜 命令大全

### 🔍 基础命令
| 命令               | 说明                     | 示例                          |
|--------------------|--------------------------|-------------------------------|
| `-v` / `--version` | 显示版本信息             | `ipck -v`                     |
| `-h` / `--help`    | 显示帮助信息             | `ipck --help`                 |

### 🖥️ 服务模式
| 命令                     | 说明                  | 示例                          |
|--------------------------|-----------------------|-------------------------------|
| `-listen-tcp <:PORT>`   | 启动TCP服务监听（连接后回写 `TCP Service Ready`） | `ipck -listen-tcp :8080` |
| `-listen-udp <:PORT>`   | 启动UDP服务监听（应答探测包，其余原样回显） | `ipck -listen-udp :9090` |

### 🧪 单次探测
| 命令                     | 说明                  | 示例                          |
|--------------------------|-----------------------|-------------------------------|
| `<IP> <PORT>`           | TCP端口探测           | `ipck 192.168.1.1 22`        |
| `-probe-tcp <IP> <PORT>` | 显式TCP探测           | `ipck -probe-tcp 8.8.8.8 53` |
| `-probe-udp <IP> <PORT>` | UDP端口探测           | `ipck -probe-udp 8.8.8.8 53` |

### 🔁 循环监控（`-loop`）
替代这样的 shell 循环拨测（默认间隔同为 5 秒）：

```bash
while true; do timeout 3 bash -c 'echo > /dev/tcp/192.0.2.10/22' \
  && echo "$(date '+%F %T') 192.0.2.10:22 OK" \
  || echo "$(date '+%F %T') 192.0.2.10:22 FAIL"; sleep 5; done
```

| 命令 | 说明 | 示例 |
|------|------|------|
| `-loop <IP> <PORT>` | 每 5 秒探测一次，Ctrl-C 停止 | `ipck -loop 192.0.2.10 22` |
| `-interval <dur>` | 间隔（Go duration，默认 `5s`） | `ipck -loop -interval 10s 192.0.2.10 22` |
| `-count <N>` | 探测 N 次后退出（`0` = 一直跑） | `ipck -loop -count 3 192.0.2.10 22` |
| `-timeout` / `-retries` | 与其它模式一致 | `ipck -loop -timeout 3s -retries 1 10.0.0.1 22` |
| `-probe-udp` | 循环 UDP 探测 | `ipck -loop -probe-udp 10.0.0.1 55554` |

每行输出沿用项目日志格式（带时间戳），终端里可直接 `tee` 落盘：

```
2025-12-03 11:40:39 192.0.2.10:22 [TCP] - REACHABLE (OK)
2025-12-03 11:40:44 192.0.2.10:22 [TCP] - UNREACHABLE (Connection refused (os error 111))
```

### 📁 批量测试
| 命令                     | 说明                     | 示例                          |
|--------------------------|--------------------------|-------------------------------|
| `-c <FILE>`             | 批量测试（≤3000 行走标准模式） | `ipck -c targets.conf`   |
| `-c <FILE> -batch`      | 强制批量模式（JSON 输出）| `ipck -c tcp.conf -batch`    |
| `-probe-udp -c <FILE>`  | 批量UDP测试              | `ipck -probe-udp -c udp.conf`|

### 🔧 全部参数
| 参数 | 默认值 | 说明 |
|------|--------|------|
| `-c` | `./ip.conf` | 配置文件路径 |
| `-probe-tcp` | `true` | TCP 探测 |
| `-probe-udp` | `false` | UDP 探测（优先于 `-probe-tcp`） |
| `-save-csv` | `false` | 标准模式额外输出 CSV |
| `-batch` | `false` | 强制批量模式（批量模式不支持 `-save-csv`） |
| `-workers` | `100` | 批量模式 worker 数 |
| `-timeout` | `5s` | 单次探测超时，Go duration 语法（`5s`、`1m30s`、`500ms`） |
| `-loop` | `false` | 对 `<IP> <PORT>` 循环探测 |
| `-interval` | `5s` | `-loop` 模式下两次探测的间隔 |
| `-count` | `0` | `-loop` 探测次数上限，`0` = 直到 Ctrl-C |
| `-retries` | `0` | **仅超时**失败后的额外重试次数，`0` = 不重试（与 Go 版一致）；退避 500ms→1s→2s…≤30s |

### 🔁 关于偶发不通（`-retries`）

单次探测只尝试一次，链路上偶发丢包/服务端瞬时过载会表现为"这次不通，再测就通"。
开启 `-retries` 后，**只有超时（timed out / no valid response）会重试**：

- `Connection refused`、`Network unreachable` 等确定性失败**不重试**（重试也不会好，白等）；
- 成功的探测**不额外耗时**，所以 `-retries` 对大文件批量的影响取决于"超时行"的数量，
  而不是行数本身；
- 重试后成功，输出与普通成功完全一致；最终仍失败时，message 末尾标注
  ` (after N retries)`，方便识别抖动目标。

```bash
ipck -probe-udp -retries 2 -timeout 3s 10.0.0.1 55554
ipck -c targets.conf -retries 2 -workers 50
```

参数语法与 Go `flag` 一致：`-flag`、`--flag`、`-flag=value`、`-flag value`；
布尔标志可写 `-probe-udp=1|0|t|f|true|false`。未知参数报错并以状态码 `2` 退出。

### 📋 配置文件格式
```ini
# 基础格式 (ip.conf)
192.168.1.1 22
10.0.0.1    80
8.8.8.8     53
```
- `#` 开头的行、空行跳过；
- 必须恰好两列（IP 与端口），行尾注释同样会使该行失效（与 Go 版一致）；
- 端口不是合法 0–65535 数字时该行被忽略。

## 📤 输出

| 模式 | 屏幕/日志 | 文件 |
|------|-----------|------|
| 单次探测 | `IP:PORT (TCP) is OK` / `... is unreachable[: msg]` | — |
| 标准模式 | `IP:PORT,[PROTO],msg:('...')` | `ipck_result.log`（带时间戳），`-save-csv` 时另有 `ipck_result.csv` |
| 批量模式 | 同上，按完成顺序 | `ipck_result_batch.log`、`ipck_result_batch.json` |

CSV 格式：`IP,PORT,PROTOCOL,STATUS,MESSAGE`，可达结果 MESSAGE 为 `OK`。
JSON 为缩进数组，`message` 字段为空时省略（`omitempty`）。

## 🧱 代码结构（与 Go 包一一对应）

| Go | Rust | 说明 |
|----|------|------|
| `main.go` | `src/main.rs` + `src/cli.rs` | 入口与 Go `flag` 兼容的参数解析 |
| `version/` | `src/version.rs` | 版本信息与 usage 文本 |
| `probe/` | `src/probe/{mod,tcp,udp,protocol}.rs` | 探测结果、TCP/UDP 探测、协议常量 |
| `runner/` | `src/runner/{mod,config,standard,batch}.rs` | 配置解析、标准模式、批量模式 |
| `output/` | `src/output.rs` | 屏幕/日志/CSV/JSON 输出 |
| `server/` | `src/server/{mod,tcp,udp}.rs` | TCP/UDP 监听服务 |

## ⚠️ 与原 Go 版的差异

逻辑保持等价，以下为实现层面的必要差异，均为有意为之：

0. **新增 `-retries` / `-loop` / `-interval` / `-count`（默认关闭）**：Go 版没有这些参数。默认值下不做任何重试，
   输出与 Go 版逐字一致；只有显式指定非 0 值时才会在超时后重试。

1. **并发模型**：Go 标准模式为每条目一个 goroutine；Rust 使用线程（`std::thread::scope`），
   超过 `MAX_STANDARD_THREADS`(3000) 条时自动降级为线程池并打印提示（此时多半已进入批量模式）。
2. **TCP 拨号**：Go `net.DialTimeout` 会 Happy-Eyeballs 遍历所有解析地址；Rust 对每个地址
   使用**剩余时间**作为超时重试，整体超时语义一致。
3. **UDP 探测**：Go 写包不受 timeout 约束；Rust 使用 `SO_SNDTIMEO/SO_RCVTIMEO`，
   UDP 发送通常不阻塞，行为等价。
4. **错误信息文本**：TCP 失败时 `Message` 为 Rust `io::Error` 文本
   （如 `Connection refused (os error 111)`），Go 为 `dial tcp ...: connect: connection refused`。
   文件/协议/CSV/JSON 格式不受影响。
5. **负超时**：`-timeout=-1s` 在 Go 中会导致所有探测失败；Rust 中负号被忽略（宽松处理）。
6. **监听端**：Rust `std::net` 无 `SetReadBuffer`，未设置 1 MiB 接收缓冲（内核默认值）。
7. **日志时间戳**：`YYYY-MM-DD HH:MM:SS` 本地时间，时区偏移通过系统 `date +%z` 获取一次并缓存。
8. **`-v` 联系方式**：Go 版输出版权邮箱；Rust 版改为 `GitHub: https://github.com/GitHub-hai/ipck-rust`，
   避免把个人邮箱写进仓库和二进制。

## ✅ 已做验证
- `cargo test`：47 个单元/集成风格测试（配置解析、协议、CSV/JSON 字节格式、参数解析、
  duration 解析、探测与监听互操作、线程池分发）全部通过。
- 真实二进制端到端：单次 TCP/UDP、标准/批量模式、`-save-csv`、自动切换批量、缺省/非法参数、
  3005 行文件自动批量、1500 行标准模式、与 Python 参考客户端互操作。
- `-retries` 专项：模拟"先丢包后应答"的服务验证重试能救回；模拟"永不应答"验证
  退避总耗时（≈1.8s）与 `(after N retries)` 文案；确认 `Connection refused`
  在 `-retries 5` 下仍 1ms 内返回；标准/批量模式参数透传均生效。
- 未能验证：与 Go 版 binutils 级别的逐字节输出对比（本机无 Go 工具链）。

© 2025 WU GUOHAI (GitHub: @GitHub-hai)
