// SPDX-License-Identifier: MIT
// Copyright (c) 2025 WU GUOHAI

//! Result output: console, a timestamped log file, and optional CSV / JSON files.
//!
//! File formats are byte-compatible with the Go version so existing consumers
//! keep working. Two Go behaviours are deliberately reproduced rather than
//! "fixed":
//! * CSV fields are **not** escaped (`%s,%s,...` in Go), so a message that
//!   contains a comma yields extra columns.
//! * The CSV header is written when the file is created, so a run that dies
//!   early leaves a header-only file.

use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::probe::Result;

const CSV_HEADER: &str = "IP,PORT,PROTOCOL,STATUS,MESSAGE\n";
const IO_BUF_CAPACITY: usize = 64 * 1024;

pub struct Writer {
    log: BufWriter<File>,
    csv: Option<BufWriter<File>>,
    json: Option<BufWriter<File>>,
    results: Vec<Result>,
}

impl Writer {
    /// `csv_path` / `json_path` are `None` when that format is not requested.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn new(log_path: &str, csv_path: Option<&str>, json_path: Option<&str>) -> io::Result<Self> {
        Self::with_capacity(log_path, csv_path, json_path, 0)
    }

    /// Same as [`Self::new`], pre-allocating `results` when CSV or JSON output
    /// is enabled so large batches avoid repeated vector reallocations.
    pub fn with_capacity(
        log_path: &str,
        csv_path: Option<&str>,
        json_path: Option<&str>,
        expected_results: usize,
    ) -> io::Result<Self> {
        let log = File::create(log_path)
            .map_err(|e| io::Error::new(e.kind(), format!("create log file: {e}")))?;

        let csv = match csv_path {
            Some(path) => {
                let mut buf = BufWriter::with_capacity(
                    IO_BUF_CAPACITY,
                    File::create(path)
                        .map_err(|e| io::Error::new(e.kind(), format!("create CSV file: {e}")))?,
                );
                buf.write_all(CSV_HEADER.as_bytes())
                    .map_err(|e| io::Error::new(e.kind(), format!("write CSV header: {e}")))?;
                Some(buf)
            }
            None => None,
        };

        let json = match json_path {
            Some(path) => Some(BufWriter::with_capacity(
                IO_BUF_CAPACITY,
                File::create(path)
                    .map_err(|e| io::Error::new(e.kind(), format!("create JSON file: {e}")))?,
            )),
            None => None,
        };

        let cap = if csv.is_some() || json.is_some() {
            expected_results
        } else {
            0
        };

        Ok(Self {
            log: BufWriter::with_capacity(IO_BUF_CAPACITY, log),
            csv,
            json,
            results: Vec::with_capacity(cap),
        })
    }

    /// Sends one result to `console`, the log file and (when CSV/JSON is
    /// enabled) the buffered result list.
    pub fn write_to(&mut self, console: &mut impl Write, r: Result) -> io::Result<()> {
        let msg = display_message(&r);
        writeln!(console, "{}:{},[{}],msg:('{}')", r.ip, r.port, r.protocol, msg)?;
        writeln!(
            self.log,
            "{} {}:{} [{}] - {} ({})",
            log_timestamp(),
            r.ip,
            r.port,
            r.protocol,
            r.status,
            msg
        )?;
        if self.csv.is_some() || self.json.is_some() {
            self.results.push(r);
        }
        Ok(())
    }

    /// Writes every buffered result as a CSV row and flushes.
    pub fn flush_csv(&mut self) -> io::Result<()> {
        let Some(csv) = self.csv.as_mut() else {
            return Ok(());
        };
        for r in &self.results {
            writeln!(
                csv,
                "{},{},{},{},{}",
                r.ip,
                r.port,
                r.protocol,
                r.status,
                display_message(r)
            )?;
        }
        csv.flush()
    }

    /// Writes the buffered results as a pretty-printed JSON array (`null` when
    /// there are none, as Go's encoder does for a nil slice).
    pub fn flush_json(&mut self) -> io::Result<()> {
        let Some(json) = self.json.as_mut() else {
            return Ok(());
        };
        if self.results.is_empty() {
            json.write_all(b"null")?;
        } else {
            serde_json::to_writer_pretty(&mut *json, &self.results)?;
        }
        json.write_all(b"\n")?;
        json.flush()
    }

}

impl Drop for Writer {
    fn drop(&mut self) {
        // Errors on close are not actionable; make sure buffers reach disk.
        let _ = self.log.flush();
        if let Some(csv) = self.csv.as_mut() {
            let _ = csv.flush();
        }
        if let Some(json) = self.json.as_mut() {
            let _ = json.flush();
        }
    }
}

/// Message shown to humans: `OK` for reachable results, else the raw message.
pub fn display_message(r: &Result) -> &str {
    if r.is_reachable() {
        "OK"
    } else {
        r.message.as_deref().unwrap_or("")
    }
}

/// One CSV data row. Intentionally unescaped, matching the Go implementation.
#[cfg_attr(not(test), allow(dead_code))]
pub fn csv_row(r: &Result) -> String {
    format!(
        "{},{},{},{},{}\n",
        r.ip,
        r.port,
        r.protocol,
        r.status,
        display_message(r)
    )
}

/// `YYYY-MM-DD HH:MM:SS` for the current local time (Go's `log.LstdFlags`).
/// Cached per-second in thread-local storage so high-throughput batches do not
/// recompute civil date math thousands of times within the same second.
pub fn log_timestamp() -> String {
    use std::cell::RefCell;
    thread_local! {
        static CACHED: RefCell<(i64, String)> = const { RefCell::new((i64::MIN, String::new())) };
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or_default();
    CACHED.with(|cell| {
        let mut cache = cell.borrow_mut();
        if cache.0 != now {
            cache.0 = now;
            cache.1 = format_timestamp(now);
        }
        cache.1.clone()
    })
}

/// Formats a Unix timestamp as `YYYY-MM-DD HH:MM:SS` using the local UTC offset.
pub fn format_timestamp(unix_secs: i64) -> String {
    let (y, mo, d, h, mi, s) = civil_from_unix(unix_secs + local_utc_offset());
    format!("{y:04}-{mo:02}-{d:02} {h:02}:{mi:02}:{s:02}")
}

/// Local UTC offset in seconds for the current time.
///
/// Rust's std exposes no `localtime`, and the alternative is a timezone crate.
/// The offset is taken from the system's `TZ` handling via `date` once per
/// process (cached); if that is unavailable we fall back to UTC.
fn local_utc_offset() -> i64 {
    use std::sync::OnceLock;
    static OFFSET: OnceLock<i64> = OnceLock::new();
    *OFFSET.get_or_init(|| {
        let output = std::process::Command::new("date").arg("+%z").output();
        match output {
            Ok(out) if out.status.success() => parse_utc_offset(String::from_utf8_lossy(&out.stdout).trim()),
            _ => 0,
        }
    })
}

/// Parses a `+0800` / `-0530` offset into seconds.
fn parse_utc_offset(s: &str) -> i64 {
    let bytes = s.as_bytes();
    if bytes.len() != 5 || !(bytes[0] == b'+' || bytes[0] == b'-') {
        return 0;
    }
    let (Ok(hh), Ok(mm)) = (s[1..3].parse::<i64>(), s[3..5].parse::<i64>()) else {
        return 0;
    };
    let offset = hh * 3600 + mm * 60;
    if bytes[0] == b'-' {
        -offset
    } else {
        offset
    }
}

/// Converts Unix seconds to a civil date-time (Howard Hinnant's algorithm).
fn civil_from_unix(secs: i64) -> (i64, u32, u32, u32, u32, u32) {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (
        y,
        m,
        d,
        (rem / 3600) as u32,
        (rem % 3600 / 60) as u32,
        (rem % 60) as u32,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn message_is_ok_for_reachable_and_raw_otherwise() {
        let ok = Result::reachable("10.0.0.1", 80, "TCP");
        assert_eq!(display_message(&ok), "OK");
        let bad = Result::unreachable("10.0.0.1", 80, "TCP", "i/o timeout");
        assert_eq!(display_message(&bad), "i/o timeout");
    }

    #[test]
    fn csv_rows_keep_go_format() {
        let ok = Result::reachable("10.0.0.1", 80, "TCP");
        assert_eq!(csv_row(&ok), "10.0.0.1,80,TCP,REACHABLE,OK\n");
        let bad = Result::unreachable("2.2.2.2", 22, "UDP", "no valid response received");
        assert_eq!(
            csv_row(&bad),
            "2.2.2.2,22,UDP,UNREACHABLE,no valid response received\n"
        );
    }

    #[test]
    fn civil_dates_match_reference_points() {
        assert_eq!(civil_from_unix(0), (1970, 1, 1, 0, 0, 0));
        // 1_763_237_400 = 2025-11-15T20:10:00Z
        assert_eq!(civil_from_unix(1_763_237_400), (2025, 11, 15, 20, 10, 0));
        assert_eq!(civil_from_unix(1_800_000_000), (2027, 1, 15, 8, 0, 0));
        assert_eq!(civil_from_unix(951_782_400), (2000, 2, 29, 0, 0, 0));
    }

    #[test]
    fn utc_offsets_parse() {
        assert_eq!(parse_utc_offset("+0800"), 8 * 3600);
        assert_eq!(parse_utc_offset("-0530"), -(5 * 3600 + 30 * 60));
        assert_eq!(parse_utc_offset(""), 0);
        assert_eq!(parse_utc_offset("+08:00"), 0);
    }

    #[test]
    fn json_flush_writes_pretty_array() {
        let dir = std::env::temp_dir().join(format!("ipck_writer_test_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("r.log");
        let json = dir.join("r.json");
        let csv = dir.join("r.csv");
        {
            let mut w = Writer::new(
                log.to_str().unwrap(),
                Some(csv.to_str().unwrap()),
                Some(json.to_str().unwrap()),
            )
            .unwrap();
            let mut console = Vec::new();
            w.write_to(&mut console, Result::reachable("1.1.1.1", 22, "TCP"))
                .unwrap();
            w.write_to(
                &mut console,
                Result::unreachable("2.2.2.2", 23, "TCP", "refused"),
            )
            .unwrap();
            w.flush_csv().unwrap();
            w.flush_json().unwrap();
            assert_eq!(
                String::from_utf8(console).unwrap(),
                "1.1.1.1:22,[TCP],msg:('OK')\n2.2.2.2:23,[TCP],msg:('refused')\n"
            );
        }
        let json_text = std::fs::read_to_string(&json).unwrap();
        assert_eq!(
            json_text,
            "[\n  {\n    \"ip\": \"1.1.1.1\",\n    \"port\": 22,\n    \"protocol\": \"TCP\",\n    \"status\": \"REACHABLE\"\n  },\n  {\n    \"ip\": \"2.2.2.2\",\n    \"port\": 23,\n    \"protocol\": \"TCP\",\n    \"status\": \"UNREACHABLE\",\n    \"message\": \"refused\"\n  }\n]\n"
        );
        let csv_text = std::fs::read_to_string(&csv).unwrap();
        assert_eq!(
            csv_text,
            "IP,PORT,PROTOCOL,STATUS,MESSAGE\n1.1.1.1,22,TCP,REACHABLE,OK\n2.2.2.2,23,TCP,UNREACHABLE,refused\n"
        );
        let log_text = std::fs::read_to_string(&log).unwrap();
        assert!(log_text.contains("1.1.1.1:22 [TCP] - REACHABLE (OK)"));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn empty_json_result_is_null() {
        let dir = std::env::temp_dir().join(format!("ipck_writer_null_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("e.log");
        let json = dir.join("e.json");
        {
            let mut w =
                Writer::new(log.to_str().unwrap(), None, Some(json.to_str().unwrap())).unwrap();
            w.flush_json().unwrap();
        }
        assert_eq!(std::fs::read_to_string(&json).unwrap(), "null\n");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn log_only_writer_skips_buffering_results_in_memory() {
        let dir = std::env::temp_dir().join(format!("ipck_writer_logonly_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("only.log");
        {
            let mut w = Writer::with_capacity(log.to_str().unwrap(), None, None, 100).unwrap();
            let mut console = Vec::new();
            w.write_to(&mut console, Result::reachable("1.1.1.1", 80, "TCP"))
                .unwrap();
            assert!(w.results.is_empty());
        }
        let log_text = std::fs::read_to_string(&log).unwrap();
        assert!(log_text.contains("1.1.1.1:80 [TCP] - REACHABLE (OK)"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
