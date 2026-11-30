// SPDX-License-Identifier: MIT
// Copyright (c) 2025 WU GUOHAI

//! Port probing: TCP full-connect and UDP request/response checks.

pub mod protocol;
pub mod retry;
pub mod tcp;
pub mod udp;

use std::fmt;
use std::io;
use std::time::Duration;

use serde::Serialize;

pub use retry::probe_with_retry;

/// Failure kinds that the retry policy distinguishes.
///
/// `message` keeps the exact `Display` text of the original error, so output
/// without `-retries` is byte-identical to the pre-retry version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProbeError {
    kind: io::ErrorKind,
    message: String,
}

impl ProbeError {
    pub fn new(kind: io::ErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            message: message.into(),
        }
    }

    /// The OS timeout: worth retrying, the remote may simply be slow.
    pub fn is_timeout(&self) -> bool {
        self.kind == io::ErrorKind::TimedOut || self.kind == io::ErrorKind::WouldBlock
    }

}

impl From<io::Error> for ProbeError {
    fn from(err: io::Error) -> Self {
        Self {
            kind: err.kind(),
            message: err.to_string(),
        }
    }
}

impl fmt::Display for ProbeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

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

    pub fn unreachable(ip: &str, port: u16, protocol: &str, message: impl ToString) -> Self {
        Self {
            ip: ip.into(),
            port,
            protocol: protocol.into(),
            status: "UNREACHABLE".into(),
            message: Some(message.to_string()),
        }
    }

    pub fn is_reachable(&self) -> bool {
        self.status == "REACHABLE"
    }

    /// Probes `ip:port` once and classifies the failure (for the retry policy).
    pub(crate) fn attempt(ip: &str, port: u16, protocol: &str, timeout: Duration) -> std::result::Result<Self, ProbeError> {
        let outcome = if protocol == "UDP" {
            udp::exchange(ip, port, timeout, true)
        } else {
            tcp::dial(ip, port, timeout)
        };
        outcome.map(|()| Result::reachable(ip, port, protocol))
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
        let r = Result::unreachable("1.1.1.1", 53, "TCP", "boom");
        assert_eq!(
            serde_json::to_string(&r).unwrap(),
            r#"{"ip":"1.1.1.1","port":53,"protocol":"TCP","status":"UNREACHABLE","message":"boom"}"#
        );
    }
}
