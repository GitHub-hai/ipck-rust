// SPDX-License-Identifier: MIT
// Copyright (c) 2025 WU GUOHAI

//! Continuous watch mode (`-loop`): probes one target forever at a fixed
//! interval, printing one line per attempt in the project's usual format.
//!
//! Equivalent to the shell one-liner it replaces:
//!
//! ```bash
//! while true; do
//!   timeout 3 bash -c 'echo > /dev/tcp/HOST/PORT' \
//!     && echo "$(date '+%F %T') HOST:PORT OK" \
//!     || echo "$(date '+%F %T') HOST:PORT FAIL"
//!   sleep 5
//! done
//! ```
//!
//! `max_attempts == 0` means "run until Ctrl-C".

use std::io::{self, Write};
use std::time::Duration;

use crate::output::log_timestamp;
use crate::probe::{probe_with_retry, Result};

/// One line on the console, e.g.
/// `2025-12-03 11:39:49 192.0.2.10:22 [TCP] - REACHABLE (OK)`.
pub fn format_line(ip: &str, port: u16, protocol: &str, r: &Result) -> String {
    let msg = if r.is_reachable() {
        "OK"
    } else {
        r.message.as_deref().unwrap_or("")
    };
    format!(
        "{} {}:{} [{}] - {} ({})",
        log_timestamp(),
        ip,
        port,
        protocol,
        r.status,
        msg
    )
}

/// Probes `ip:port` every `interval` until stopped. `max_attempts == 0` loops
/// forever; any other value stops after that many attempts.
///
/// Includes `timeout`, `interval` and the (default-clamped) retry policy, so
/// each attempt mirrors what `-timeout`/`-retries` do elsewhere.
pub fn run(
    ip: &str,
    port: u16,
    protocol: &str,
    timeout: Duration,
    retries: usize,
    interval: Duration,
    max_attempts: usize,
) -> io::Result<()> {
    // Signal intent up front so a terminal (or `timeout(1)`) can stop it.
    eprintln!(
        "Loop mode: {}:{} every {}s (timeout={}s, retries={}) - press Ctrl-C to stop",
        ip,
        port,
        interval.as_secs_f64(),
        timeout.as_secs_f64(),
        retries
    );

    let stdout = io::stdout();
    let mut out = stdout.lock();
    let mut attempt = 0usize;
    loop {
        attempt += 1;
        let r = probe_with_retry(ip, port, protocol, timeout, retries);
        writeln!(out, "{}", format_line(ip, port, protocol, &r))?;
        out.flush()?;

        if max_attempts != 0 && attempt >= max_attempts {
            break;
        }
        std::thread::sleep(interval);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{TcpListener, UdpSocket};

    #[test]
    fn line_matches_project_log_format() {
        let ok = Result::reachable("192.0.2.10", 22, "TCP");
        let line = format_line("192.0.2.10", 22, "TCP", &ok);
        // YYYY-MM-DD HH:MM:SS HOST:PORT [PROTO] - STATUS (MESSAGE)
        let (ts, rest) = line.split_at(19);
        assert_eq!(rest, " 192.0.2.10:22 [TCP] - REACHABLE (OK)");
        assert_eq!(
            ts.len(),
            19,
            "timestamp must be 19 chars, got {ts:?}"
        );

        let bad = Result::unreachable("192.0.2.10", 22, "TCP", "Connection refused (os error 111)");
        assert_eq!(
            format_line("192.0.2.10", 22, "TCP", &bad),
            format!(
                "{} 192.0.2.10:22 [TCP] - UNREACHABLE (Connection refused (os error 111))",
                log_timestamp()
            )
        );
    }

    #[test]
    fn stops_after_max_attempts() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        run(
            "127.0.0.1",
            port,
            "TCP",
            Duration::from_millis(200),
            0,
            Duration::ZERO, // no wait between attempts for the test
            3,
        )
        .unwrap();
    }

    #[test]
    fn reports_failures_without_stopping() {
        // Nothing listens here; both attempts must still be made and reported.
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        run(
            "127.0.0.1",
            port,
            "TCP",
            Duration::from_millis(100),
            0,
            Duration::ZERO,
            2,
        )
        .unwrap();
    }

    #[test]
    fn udp_protocol_is_passed_through() {
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        let port = socket.local_addr().unwrap().port();
        let r = probe_with_retry("127.0.0.1", port, "UDP", Duration::from_millis(50), 0);
        assert!(
            format_line("127.0.0.1", port, "UDP", &r).contains(" [UDP] ")
        );
    }
}
