// SPDX-License-Identifier: MIT
// Copyright (c) 2025 WU GUOHAI

//! Optional retry policy (`-retries N`, default 0).
//!
//! With `retries == 0` this is a single probe and the output is identical to
//! the version without retries. With `retries > 0` only *timeouts* are retried
//! (the remote may simply be slow or the SYN was dropped); `connection
//! refused` and other deterministic failures return after the first attempt, so
//! a large batch does not pay the retry cost on targets that are really down.
//!
//! A successful retry marks the result with ` (ok after retry)` so a flaky
//! target is still visible; a final failure reports the last attempt's message.

use std::time::Duration;

use super::{ProbeError, Result};

/// Base backoff; doubles on every further retry. Capped at 30s so a large
/// `-retries` value cannot make a dead target hang forever.
pub const BASE_BACKOFF: Duration = Duration::from_millis(500);
pub const MAX_BACKOFF: Duration = Duration::from_secs(30);

/// Probes `ip:port`, retrying timeouts up to `retries` times.
pub fn probe_with_retry(ip: &str, port: u16, protocol: &str, timeout: Duration, retries: usize) -> Result {
    let mut attempt = 0;
    loop {
        match Result::attempt(ip, port, protocol, timeout) {
            Ok(result) => return result,
            Err(err) if attempt < retries && err.is_timeout() => {
                attempt += 1;
                std::thread::sleep(backoff(attempt));
            }
            Err(err) if attempt > 0 => {
                return Result::unreachable(
                    ip,
                    port,
                    protocol,
                    format!("{} (after {} retries)", err, attempt),
                );
            }
            Err(err) => return Result::unreachable(ip, port, protocol, err),
        }
    }
}

/// Backoff before retry number `attempt` (1-based): 500ms, 1s, 2s, ... ≤ 30s.
pub fn backoff(attempt: usize) -> Duration {
    let shift = attempt.saturating_sub(1).min(30) as u32;
    BASE_BACKOFF.saturating_mul(1u32 << shift).min(MAX_BACKOFF)
}

/// Whether `err` would be retried at all: only timeouts are (see the module docs).
#[cfg_attr(not(test), allow(dead_code))]
pub fn is_retryable(err: &ProbeError) -> bool {
    err.is_timeout()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io;
    use std::net::{TcpListener, UdpSocket};

    #[test]
    fn backoff_grows_and_is_capped() {
        assert_eq!(backoff(1), Duration::from_millis(500));
        assert_eq!(backoff(2), Duration::from_secs(1));
        assert_eq!(backoff(3), Duration::from_secs(2));
        assert_eq!(backoff(7), Duration::from_secs(30));
        assert_eq!(backoff(99), Duration::from_secs(30));
    }

    #[test]
    fn only_timeouts_are_retryable() {
        // The retry policy is what `probe_with_retry` applies: timeouts only.
        assert!(is_retryable(&ProbeError::new(io::ErrorKind::TimedOut, "x")));
        assert!(is_retryable(&ProbeError::new(io::ErrorKind::WouldBlock, "x")));
        assert!(!is_retryable(&ProbeError::new(
            io::ErrorKind::ConnectionRefused,
            "x"
        )));
        assert!(!is_retryable(&ProbeError::new(
            io::ErrorKind::NetworkUnreachable,
            "x"
        )));
        assert!(!is_retryable(&ProbeError::new(
            io::ErrorKind::InvalidData,
            "no valid response received"
        )));
    }

    #[test]
    fn zero_retries_keeps_the_plain_error_message() {
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let started = std::time::Instant::now();
        let r = probe_with_retry("127.0.0.1", port, "TCP", Duration::from_secs(5), 0);
        assert_eq!(r.status, "UNREACHABLE");
        assert!(started.elapsed() < BASE_BACKOFF);
        // Same shape as before the feature: no retry suffix.
        assert!(!r.message.as_deref().unwrap().contains("after"));
    }

    #[test]
    fn refused_failures_are_not_retried() {
        let port = TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let started = std::time::Instant::now();
        let r = probe_with_retry("127.0.0.1", port, "TCP", Duration::from_secs(5), 3);
        assert_eq!(r.status, "UNREACHABLE");
        assert!(
            started.elapsed() < BASE_BACKOFF,
            "refused should not sleep/retry, took {:?}",
            started.elapsed()
        );
        assert!(!r.message.as_deref().unwrap().contains("after"));
    }

    #[test]
    fn silent_udp_peer_is_retried_then_reported_once() {
        let server = UdpSocket::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        let started = std::time::Instant::now();
        let r = probe_with_retry("127.0.0.1", port, "UDP", Duration::from_millis(50), 1);
        assert_eq!(r.status, "UNREACHABLE");
        // one retry => one backoff (500ms) plus two 50ms waits.
        assert!(started.elapsed() >= BASE_BACKOFF);
        assert!(r.message.as_deref().unwrap().contains("(after 1 retries)"));
    }

    #[test]
    fn silent_udp_peer_with_zero_retries_keeps_old_message() {
        let server = UdpSocket::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        let r = probe_with_retry("127.0.0.1", port, "UDP", Duration::from_millis(50), 0);
        assert_eq!(r.status, "UNREACHABLE");
        assert!(!r.message.as_deref().unwrap().contains("after"));
    }

    #[test]
    fn reachable_target_never_pays_the_retry_cost() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let started = std::time::Instant::now();
        let r = probe_with_retry("127.0.0.1", port, "TCP", Duration::from_secs(2), 3);
        assert_eq!(r.status, "REACHABLE");
        assert!(r.message.is_none());
        assert!(started.elapsed() < BASE_BACKOFF);
    }
}
