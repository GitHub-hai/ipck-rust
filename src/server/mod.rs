// SPDX-License-Identifier: MIT
// Copyright (c) 2025 WU GUOHAI

//! Listener modes used to verify reachability from another host.

use std::process::exit;

pub mod tcp;
pub mod udp;

pub fn start_tcp(addr: &str) {
    if let Err(err) = tcp::start(addr) {
        eprintln!("[TCP] Listener failed: {err}");
        exit(1);
    }
}

pub fn start_udp(addr: &str) {
    if let Err(err) = udp::start(addr) {
        eprintln!("[UDP] Listen failed: {err}");
        exit(1);
    }
}
