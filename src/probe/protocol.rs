// SPDX-License-Identifier: MIT
// Copyright (c) 2025 WU GUOHAI

//! Wire constants shared by the UDP probe client and the UDP server.
//!
//! The DNS_* / DEFAULT_RESPONSE constants are part of the original protocol
//! module; only the server currently uses them.

pub const PROBE_MESSAGE: &str = "IPCK_PROBE_V2";
pub const RESPONSE_MESSAGE: &str = "IPCK_RESPONSE_V2";

pub const DNS_HEADER1: u8 = 0x12;
pub const DNS_HEADER2: u8 = 0x34;
pub const DNS_RESPONSE_FLAG1: u8 = 0x81;
pub const DNS_RESPONSE_FLAG2: u8 = 0x80;

/// Reply for the "unknown probe" branch of `buildProbeResponse` in the Go
/// original. Unreachable there (every caller filters first), so it is kept for
/// reference only.
#[allow(dead_code)]
pub const DEFAULT_RESPONSE: &str = "DEFAULT_RESPONSE";
