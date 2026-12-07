// SPDX-License-Identifier: MIT
// Copyright (c) 2025 WU GUOHAI

//! UDP listener: answers probe packets, echoes everything else.
//!
//! * a packet starting with `IPCK_PROBE_V2` gets `IPCK_RESPONSE_V2`;
//! * a packet starting with `0x12 0x34` (DNS-like) is echoed with its flags
//!   bytes set to `0x81 0x80`;
//! * any other packet is echoed back unchanged (used for plain port checks).

use std::io;
use std::net::{SocketAddr, UdpSocket};

use crate::probe::protocol::{
    DNS_HEADER1, DNS_HEADER2, DNS_RESPONSE_FLAG1, DNS_RESPONSE_FLAG2, PROBE_MESSAGE,
    RESPONSE_MESSAGE,
};

const MAX_DATAGRAM: usize = 65_507;

pub fn start(addr: &str) -> io::Result<()> {
    let socket = UdpSocket::bind(addr)?;
    eprintln!("[UDP] Service started on {}", socket.local_addr()?);


    let mut buf = [0u8; MAX_DATAGRAM];
    loop {
        let (n, client) = match socket.recv_from(&mut buf) {
            Ok(received) => received,
            Err(err) => {
                eprintln!("[UDP] Read error: {err}");
                continue;
            }
        };
        // Handle inline: UDP replies are single-packet, non-blocking send_to
        // calls, avoiding per-packet socket clone and thread-spawn overhead.
        handle(&socket, client, &buf[..n]);
    }
}

fn handle(socket: &UdpSocket, client: SocketAddr, data: &[u8]) {
    eprintln!("[UDP] Received {} bytes from {client}", data.len());

    let kind = classify(data);
    let send_res = match kind {
        Kind::Probe => socket.send_to(RESPONSE_MESSAGE.as_bytes(), client),
        Kind::DnsLike => {
            let mut response = data.to_vec();
            response[2] = DNS_RESPONSE_FLAG1;
            response[3] = DNS_RESPONSE_FLAG2;
            socket.send_to(&response, client)
        }
        Kind::Other => socket.send_to(data, client),
    };

    if let Err(err) = send_res {
        if matches!(kind, Kind::Other) {
            eprintln!("[UDP] Echo failed: {err}");
        } else {
            eprintln!("[UDP] Failed to send response: {err}");
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Kind {
    Probe,
    DnsLike,
    Other,
}

fn classify(packet: &[u8]) -> Kind {
    if packet.starts_with(PROBE_MESSAGE.as_bytes()) {
        Kind::Probe
    } else if is_dns_like(packet) {
        Kind::DnsLike
    } else {
        Kind::Other
    }
}

fn is_dns_like(packet: &[u8]) -> bool {
    packet.len() >= 4 && packet[0] == DNS_HEADER1 && packet[1] == DNS_HEADER2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_packets() {
        assert_eq!(classify(PROBE_MESSAGE.as_bytes()), Kind::Probe);
        assert_eq!(classify(b"IPCK_PROBE_V2 extra"), Kind::Probe);
        assert_eq!(classify(&[0x12, 0x34, 0x01, 0x00]), Kind::DnsLike);
        // Short 2-3 byte packets with 0x12 0x34 prefix must NOT panic when
        // writing flags at [2..4]; they fall back to plain echo.
        assert_eq!(classify(&[0x12, 0x34]), Kind::Other);
        assert_eq!(classify(&[0x12, 0x34, 0x01]), Kind::Other);
        assert_eq!(classify(&[0x12]), Kind::Other);
        assert_eq!(classify(b"hello"), Kind::Other);
        assert_eq!(classify(b""), Kind::Other);
    }

    #[test]
    fn responds_to_probe_echoes_others_and_answers_dns_like() {
        let server = UdpSocket::bind("127.0.0.1:0").unwrap();
        let addr = server.local_addr().unwrap();
        let client = UdpSocket::bind("127.0.0.1:0").unwrap();
        client
            .set_read_timeout(Some(std::time::Duration::from_secs(2)))
            .unwrap();

        // Drive the handler directly for each packet kind.
        for (packet, expected) in [
            (PROBE_MESSAGE.as_bytes(), RESPONSE_MESSAGE.as_bytes()),
            (b"ping".as_slice(), b"ping".as_slice()),
            (&[0x12, 0x34, 0x00, 0x00], &[0x12u8, 0x34, 0x81, 0x80]),
        ] {
            client.send_to(packet, addr).unwrap();
            let mut buf = [0u8; 512];
            let (n, from) = server.recv_from(&mut buf).unwrap();
            handle(&server, from, &buf[..n]);

            let mut reply = [0u8; 512];
            let (n, _) = client.recv_from(&mut reply).unwrap();
            assert_eq!(&reply[..n], expected);
        }
    }
}
