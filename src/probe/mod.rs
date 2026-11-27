// SPDX-License-Identifier: MIT
// Copyright (c) 2025 WU GUOHAI

//! Port probing: TCP full-connect and UDP request/response checks.

pub mod protocol;
pub mod tcp;
pub mod udp;

use serde::Serialize;

pub use tcp::probe_tcp;
pub use udp::probe_udp;

/// Outcome of a single probe.
///
/// `message` is omitted from JSON when empty/`None` (`omitempty` in the Go
/// original), but CSV output always prints it — empty for REACHABLE results.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Result {
    pub ip: String,
    pub port: u16,
    pub protocol: String,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

impl Result {
    pub fn reachable(ip: &str, port: u16, protocol: &str) -> Self {
        Self {
            ip: ip.into(),
            port,
            protocol: protocol.into(),
            status: "REACHABLE".into(),
            message: None,
        }
    }

    pub fn unreachable(ip: &str, port: u16, protocol: &str, message: String) -> Self {
        Self {
            ip: ip.into(),
            port,
            protocol: protocol.into(),
            status: "UNREACHABLE".into(),
            message: Some(message),
        }
    }

    pub fn is_reachable(&self) -> bool {
        self.status == "REACHABLE"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_omits_empty_message() {
        let r = Result::reachable("1.1.1.1", 53, "TCP");
        assert_eq!(
            serde_json::to_string(&r).unwrap(),
            r#"{"ip":"1.1.1.1","port":53,"protocol":"TCP","status":"REACHABLE"}"#
        );
        let r = Result::unreachable("1.1.1.1", 53, "TCP", "boom".into());
        assert_eq!(
            serde_json::to_string(&r).unwrap(),
            r#"{"ip":"1.1.1.1","port":53,"protocol":"TCP","status":"UNREACHABLE","message":"boom"}"#
        );
    }
}
