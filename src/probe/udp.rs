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
use super::Result;

pub fn probe_udp(ip: &str, port: u16, timeout: Duration) -> Result {
    match exchange(ip, port, timeout) {
        Ok(()) => Result::reachable(ip, port, "UDP"),
        Err(err) => Result::unreachable(ip, port, "UDP", err.to_string()),
    }
}

fn exchange(ip: &str, port: u16, timeout: Duration) -> io::Result<()> {
    let addrs = super::tcp::resolve(ip, port)?;
    // `connect(2)` on a UDP socket only records the peer (and can surface
    // routing errors); it sends nothing and does not consume the timeout.
    let socket = UdpSocket::bind(if addrs[0].is_ipv4() {
        "0.0.0.0:0"
    } else {
        "[::]:0"
    })?;
    socket.connect(addrs[0])?;

    socket.set_write_timeout(Some(timeout))?;
    socket.send(PROBE_MESSAGE.as_bytes())?;

    socket.set_read_timeout(Some(timeout))?;
    let mut buf = [0u8; 1024];
    let n = socket.recv(&mut buf)?;

    let expected = RESPONSE_MESSAGE.as_bytes();
    if n >= expected.len() && &buf[..n] == expected {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "no valid response received",
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
