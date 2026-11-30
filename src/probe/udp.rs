// SPDX-License-Identifier: MIT
// Copyright (c) 2025 WU GUOHAI

//! Probe over UDP: send the probe message, wait for the exact echo.
//!
//! The peer counts as REACHABLE only when it answers *exactly* with
//! [`RESPONSE_MESSAGE`] (same strict comparison as the Go version: the reply
//! length must equal the message length and the bytes must match), e.g. the
//! reply sent by `-listen-udp`.

use std::io;
use std::net::UdpSocket;
use std::time::Duration;

use super::protocol::{PROBE_MESSAGE, RESPONSE_MESSAGE};
use super::ProbeError;

/// Sends the probe and waits for the reply. `write_timeout` only needs to be
/// set when the retry path passes a shorter remaining budget; for the default
/// `None` the write is unbounded, exactly like the Go version.
pub(crate) fn exchange(
    ip: &str,
    port: u16,
    timeout: Duration,
    bound_write: bool,
) -> std::result::Result<(), ProbeError> {
    let addrs = super::tcp::resolve(ip, port).map_err(ProbeError::from)?;
    // `connect(2)` on a UDP socket only records the peer (and can surface
    // routing errors); it sends nothing and does not consume the timeout.
    let socket = UdpSocket::bind(if addrs[0].is_ipv4() {
        "0.0.0.0:0"
    } else {
        "[::]:0"
    })?;
    socket.connect(addrs[0]).map_err(ProbeError::from)?;

    if bound_write {
        socket.set_write_timeout(Some(timeout))?;
    }
    socket.send(PROBE_MESSAGE.as_bytes()).map_err(ProbeError::from)?;

    socket.set_read_timeout(Some(timeout))?;
    let mut buf = [0u8; 1024];
    let n = socket.recv(&mut buf).map_err(ProbeError::from)?;

    let expected = RESPONSE_MESSAGE.as_bytes();
    if n >= expected.len() && &buf[..n] == expected {
        Ok(())
    } else {
        Err(ProbeError::new(
            io::ErrorKind::InvalidData,
            "no valid response received",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::probe::Result;

    /// Single-attempt UDP probe (what the CLI does with the default `-retries 0`).
    fn probe_udp(ip: &str, port: u16, timeout: Duration) -> Result {
        exchange(ip, port, timeout, true)
            .map(|()| Result::reachable(ip, port, "UDP"))
            .unwrap_or_else(|err| Result::unreachable(ip, port, "UDP", err))
    }
    use std::net::UdpSocket;
    use std::thread;

    #[test]
    fn reachable_against_echoing_peer() {
        let server = UdpSocket::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        let handle = thread::spawn(move || {
            let mut buf = [0u8; 1500];
            let (n, from) = server.recv_from(&mut buf).unwrap();
            assert_eq!(&buf[..n], PROBE_MESSAGE.as_bytes());
            // Any other reply must not count as reachable.
            server.send_to(b"OTHER", from).unwrap();
            let (n, from) = server.recv_from(&mut buf).unwrap();
            assert_eq!(&buf[..n], PROBE_MESSAGE.as_bytes());
            server.send_to(RESPONSE_MESSAGE.as_bytes(), from).unwrap();
        });

        let bad = probe_udp("127.0.0.1", port, Duration::from_secs(2));
        assert_eq!(bad.status, "UNREACHABLE");
        assert_eq!(bad.message.as_deref(), Some("no valid response received"));

        let good = probe_udp("127.0.0.1", port, Duration::from_secs(2));
        assert_eq!(good.status, "REACHABLE");
        assert!(good.message.is_none());
        handle.join().unwrap();
    }

    #[test]
    fn timeout_without_response() {
        // A peer that swallows the packet: probe must report the OS timeout.
        let server = UdpSocket::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        let r = probe_udp("127.0.0.1", port, Duration::from_millis(200));
        assert_eq!(r.status, "UNREACHABLE");
        assert!(r.message.is_some());
    }

    #[test]
    fn silent_peer_is_reported_as_timed_out() {
        let server = UdpSocket::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        let err = exchange("127.0.0.1", port, Duration::from_millis(100), true).unwrap_err();
        assert!(err.is_timeout(), "{err:?}");
    }

    #[test]
    fn regular_echo_is_not_a_valid_probe_response() {
        let server = UdpSocket::bind("127.0.0.1:0").unwrap();
        let port = server.local_addr().unwrap().port();
        let handle = thread::spawn(move || {
            let mut buf = [0u8; 1500];
            let (n, from) = server.recv_from(&mut buf).unwrap();
            server.send_to(&buf[..n], from).unwrap(); // echo
        });
        let r = probe_udp("127.0.0.1", port, Duration::from_secs(2));
        assert_eq!(r.status, "UNREACHABLE");
        handle.join().unwrap();
    }
}
