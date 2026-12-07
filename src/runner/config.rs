// SPDX-License-Identifier: MIT
// Copyright (c) 2025 WU GUOHAI

//! Runner configuration, limits and config-file parsing.

use std::fs::File;
use std::io::{self, BufRead, BufReader};
use std::time::Duration;

/// Above this many entries the config run switches to batch mode automatically.
pub const AUTO_BATCH_THRESHOLD: usize = 3000;
pub const DEFAULT_WORKERS: usize = 100;
pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(5);
pub const DEFAULT_BATCH_SIZE: usize = 10_000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub ip: String,
    pub port: u16,
}

#[derive(Clone, Debug)]
pub struct Config {
    pub file_path: String,
    pub probe_tcp: bool,
    pub probe_udp: bool,
    pub save_csv: bool,
    pub force_batch: bool,
    pub workers: usize,
    pub timeout: Duration,
    /// Extra attempts after a *timeout*; 0 = single attempt (default, no retry).
    pub retries: usize,
    pub entries: Vec<Entry>,
}

/// Reads `path` and returns the valid `IP PORT` entries.
///
/// Same rules as the Go parser: lines starting with `#` and blank lines are
/// skipped; a line needs exactly two whitespace-separated fields with a numeric
/// port, otherwise it is silently ignored.
pub fn parse_config_file(path: impl AsRef<std::path::Path>) -> io::Result<Vec<Entry>> {
    let file = File::open(path)?;
    parse_entries(BufReader::new(file))
}

fn parse_entries<R: BufRead>(mut reader: R) -> io::Result<Vec<Entry>> {
    let mut entries = Vec::new();
    let mut line = String::new();
    loop {
        line.clear();
        let n = reader
            .read_line(&mut line)
            .map_err(|e| io::Error::new(e.kind(), format!("scan error: {e}")))?;
        if n == 0 {
            break;
        }
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let mut fields = line.split_whitespace();
        let (Some(ip), Some(port_str), None) = (fields.next(), fields.next(), fields.next()) else {
            continue;
        };
        let Ok(port) = port_str.parse::<u16>() else {
            continue;
        };
        entries.push(Entry {
            ip: ip.into(),
            port,
        });
    }
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skips_comments_blanks_and_malformed_lines() {
        let input = "\
# comment line
0.0.0.0 22
   # indented comment is NOT a comment in the original (3 fields) - ignored
1.1.1.1 53
only-one-field
1.1.1.1 notaport
1.1.1.1 80 extra
::1 8080
";
        let entries = parse_entries(input.as_bytes()).unwrap();
        assert_eq!(
            entries,
            vec![
                Entry { ip: "0.0.0.0".into(), port: 22 },
                Entry { ip: "1.1.1.1".into(), port: 53 },
                Entry { ip: "::1".into(), port: 8080 },
            ]
        );
    }

    #[test]
    fn trailing_comment_on_data_line_invalidates_it() {
        // "192.168.1.1 22    # SSH" => 4 fields => ignored, like the Go parser.
        let entries = parse_entries(b"192.168.1.1 22    # SSH\n".as_ref()).unwrap();
        assert!(entries.is_empty());
    }

    #[test]
    fn repo_test_conf_parses() {
        let entries = parse_config_file("test.conf").unwrap();
        assert_eq!(entries.len(), 8);
        assert_eq!(entries[0], Entry { ip: "0.0.0.0".into(), port: 22 });
        assert_eq!(entries[7], Entry { ip: "0.0.0.0".into(), port: 221 });
    }

    #[test]
    fn missing_file_is_an_error() {
        assert!(parse_config_file("/nonexistent/ip.conf").is_err());
    }
}
