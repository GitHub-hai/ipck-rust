// SPDX-License-Identifier: MIT
// Copyright (c) 2025 WU GUOHAI

//! TCP listener: accepts connections, greets the client and closes.

use std::io;
use std::net::{TcpListener, TcpStream};
use std::thread;

const GREETING: &str = "TCP Service Ready\n";

pub fn start(addr: &str) -> io::Result<()> {
    let listener = TcpListener::bind(addr)?;
    eprintln!("[TCP] Service started on {}", listener.local_addr()?);

    for conn in listener.incoming() {
        let stream = match conn {
            Ok(stream) => stream,
            Err(err) => {
                eprintln!("[TCP] Accept error: {err}");
                continue;
            }
        };
        thread::spawn(move || handle(stream));
    }
    Ok(())
}

fn handle(mut stream: TcpStream) {
    let peer = match stream.peer_addr() {
        Ok(addr) => addr.to_string(),
        Err(_) => "unknown".to_string(),
    };
    eprintln!("[TCP] Connection from {peer}");
    if let Err(err) = io::Write::write_all(&mut stream, GREETING.as_bytes()) {
        eprintln!("[TCP] Write error to {peer}: {err}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;

    #[test]
    fn client_receives_greeting() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            handle(stream);
        });
        let mut client = TcpStream::connect(("127.0.0.1", port)).unwrap();
        let mut buf = String::new();
        client.read_to_string(&mut buf).unwrap();
        assert_eq!(buf, "TCP Service Ready\n");
        server.join().unwrap();
    }
}
