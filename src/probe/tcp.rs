// SPDX-License-Identifier: MIT
// Copyright (c) 2025 WU GUOHAI

//! Probe over TCP: full-connect test (connect succeeds => REACHABLE).
//!
//! Deviation from Go: `net.DialTimeout` follows all resolved addresses
//! (Happy Eyeballs), but a single Rust `TcpStream::connect_timeout` needs one
//! address. To keep the effective timeout identical we retry each address with
//! the *remaining* budget and only give up once the whole timeout is used up.

use std::io;
use std::net::{IpAddr, SocketAddr, TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

use super::ProbeError;

/// Raw dial used by the retry-aware probe, keeping the failure kind.
pub(crate) fn dial(ip: &str, port: u16, timeout: Duration) -> std::result::Result<(), ProbeError> {
    dial_tcp(ip, port, timeout)
}

fn dial_tcp(ip: &str, port: u16, timeout: Duration) -> std::result::Result<(), ProbeError> {
    let addrs = resolve(ip, port).map_err(ProbeError::from)?;
    let deadline = Instant::now() + timeout;
    let mut last_err = None;
    for addr in addrs {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining == Duration::ZERO {
            break;
        }
        match TcpStream::connect_timeout(&addr, remaining) {
            Ok(_stream) => return Ok(()), // dropped immediately: we only care about reachability
            Err(err) => last_err = Some(ProbeError::from(err)),
        }
    }
    Err(last_err.unwrap_or_else(|| ProbeError::from(io::Error::from(io::ErrorKind::TimedOut))))
}

/// Resolves `ip:port`. A bare IP literal resolves without any lookup (same as
/// Go's `net.JoinHostPort` + dialer behaviour); host names are looked up too.
pub fn resolve(ip: &str, port: u16) -> io::Result<Vec<SocketAddr>> {
    let bracketed = ip.strip_prefix('[').and_then(|s| s.strip_suffix(']'));
    if let Ok(ip_addr) = (bracketed.unwrap_or(ip)).parse::<IpAddr>() {
        return Ok(vec![SocketAddr::new(ip_addr, port)]);
    }
    // `ToSocketAddrs` reads "a:b:port" as a port, so only join when unambiguous.
    let addrs: Vec<SocketAddr> = (ip, port).to_socket_addrs()?.collect();
    if addrs.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("no address resolved for {ip}"),
        ));
    }
    Ok(addrs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::probe::{probe_with_retry, Result};

    fn probe_tcp(ip: &str, port: u16, timeout: Duration) -> Result {
        probe_with_retry(ip, port, "TCP", timeout, 0)
    }
    use std::net::{TcpListener, UdpSocket};

    #[test]
    fn reachable_when_listening() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let r = probe_tcp("127.0.0.1", port, Duration::from_secs(2));
        assert_eq!(r.status, "REACHABLE");
        assert!(r.message.is_none());
    }

    #[test]
    fn unreachable_when_closed() {
        // Grab a free port, then release it before probing.
        let port = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let r = probe_tcp("127.0.0.1", port, Duration::from_millis(300));
        assert_eq!(r.status, "UNREACHABLE");
        assert!(r.message.is_some());
    }

    #[test]
    fn resolve_ipv4_and_ipv6_literals() {
        assert_eq!(
            resolve("0.0.0.0", 22).unwrap(),
            vec!["0.0.0.0:22".parse().unwrap()]
        );
        assert_eq!(
            resolve("::1", 80).unwrap(),
            vec!["[::1]:80".parse().unwrap()]
        );
        assert_eq!(
            resolve("[::1]", 80).unwrap(),
            vec!["[::1]:80".parse().unwrap()]
        );
    }

    #[test]
    fn udp_scoped_helper_is_not_used_for_tcp() {
        // Sanity: a UDP "listener" must not make the TCP probe reachable.
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        let port = socket.local_addr().unwrap().port();
        assert_eq!(
            probe_tcp("127.0.0.1", port, Duration::from_millis(200)).status,
            "UNREACHABLE"
        );
    }
}
