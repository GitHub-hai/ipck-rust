// SPDX-License-Identifier: MIT
// Copyright (c) 2025 WU GUOHAI

//! Command-line parsing with the same semantics as Go's `flag` package
//! (accepts `-flag`, `--flag`, `-flag=value` and `-flag value`; a lone `-`
//! starts the positional arguments), plus Go-compatible `-timeout` parsing.

use std::process::exit;
use std::time::Duration;

use crate::runner::Config;

pub const DEFAULT_TIMEOUT: Duration = Duration::from_secs(5);
/// Default wait between attempts in `-loop` mode (matches the shell one-liner).
pub const DEFAULT_INTERVAL: Duration = Duration::from_secs(5);

#[derive(Debug, PartialEq, Eq)]
pub struct Args {
    pub version: bool,
    pub config_file: String,
    pub listen_tcp: String,
    pub listen_udp: String,
    pub probe_tcp: bool,
    pub probe_udp: bool,
    pub batch: bool,
    pub workers: usize,
    pub save_csv: bool,
    pub timeout: Duration,
    /// Extra attempts after a timeout; 0 disables retrying (default).
    pub retries: usize,
    /// `-loop`: probe `IP PORT` repeatedly instead of once.
    pub loop_mode: bool,
    /// Wait between `-loop` attempts.
    pub interval: Duration,
    /// `-loop` attempt cap; 0 = run until Ctrl-C (default).
    pub count: usize,
    pub positional: Vec<String>,
}

impl Args {
    fn defaults() -> Self {
        Self {
            version: false,
            config_file: "./ip.conf".to_string(),
            listen_tcp: String::new(),
            listen_udp: String::new(),
            probe_tcp: true,
            probe_udp: false,
            batch: false,
            workers: 100,
            save_csv: false,
            timeout: DEFAULT_TIMEOUT,
            retries: 0,
            loop_mode: false,
            interval: DEFAULT_INTERVAL,
            count: 0,
            positional: Vec::new(),
        }
    }

    /// Runner configuration for the config-file modes.
    pub fn runner_config(&self) -> Config {
        Config {
            file_path: self.config_file.clone(),
            probe_tcp: self.probe_tcp,
            probe_udp: self.probe_udp,
            save_csv: self.save_csv,
            force_batch: self.batch,
            workers: self.workers,
            timeout: self.timeout,
            retries: self.retries,
            entries: Vec::new(),
        }
    }
}

#[derive(Debug)]
pub struct ParseError(pub String);

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Parses `argv` (without the program name). `exec_name` is best-effort and
/// only used in error messages.
pub fn parse(exec_name: &str, argv: &[String]) -> Result<Args, ParseError> {
    let mut args = Args::defaults();
    let mut i = 0;

    while i < argv.len() {
        let arg = &argv[i];
        i += 1;

        // "-" alone or a non-flag token terminates flag parsing (Go's flag pkg).
        if !arg.starts_with('-') || arg == "-" {
            args.positional.push(arg.clone());
            args.positional.extend_from_slice(&argv[i..]);
            return Ok(args);
        }

        let name_value = arg.trim_start_matches('-');
        let (name, inline) = match name_value.split_once('=') {
            Some((n, v)) => (n, Some(v.to_string())),
            None => (name_value, None),
        };

        let bool_flag = matches!(
            name,
            "v" | "version" | "probe-tcp" | "probe-udp" | "batch" | "save-csv" | "loop"
        );
        let bool_value = match (bool_flag, inline.as_deref()) {
            (true, Some(v)) => Some(parse_bool(v).map_err(|_| {
                ParseError(format!(
                    "invalid boolean value \"{v}\" for -{name}: parse error"
                ))
            })?),
            _ => None,
        };

        match name {
            "v" | "version" => args.version = bool_value.unwrap_or(true),
            "c" => args.config_file = string_value(name, inline, argv, &mut i)?,
            "listen-tcp" => args.listen_tcp = string_value(name, inline, argv, &mut i)?,
            "listen-udp" => args.listen_udp = string_value(name, inline, argv, &mut i)?,
            "probe-tcp" => args.probe_tcp = bool_value.unwrap_or(true),
            "probe-udp" => args.probe_udp = bool_value.unwrap_or(true),
            "batch" => args.batch = bool_value.unwrap_or(true),
            "save-csv" => args.save_csv = bool_value.unwrap_or(true),
            "workers" => {
                let raw = string_value(name, inline, argv, &mut i)?;
                args.workers = parse_go_int(&raw).ok_or_else(|| {
                    ParseError(format!("invalid value \"{raw}\" for flag -workers: parse error"))
                })?;
            }
            "timeout" => {
                let raw = string_value(name, inline, argv, &mut i)?;
                args.timeout = parse_go_duration(&raw).ok_or_else(|| {
                    ParseError(format!(
                        "invalid value \"{raw}\" for flag -timeout: time: invalid duration \"{raw}\""
                    ))
                })?;
            }
            "retries" => {
                let raw = string_value(name, inline, argv, &mut i)?;
                args.retries = parse_go_int(&raw).ok_or_else(|| {
                    ParseError(format!("invalid value \"{raw}\" for flag -retries: parse error"))
                })?;
            }
            "loop" => args.loop_mode = bool_value.unwrap_or(true),
            "interval" => {
                let raw = string_value(name, inline, argv, &mut i)?;
                args.interval = parse_go_duration(&raw).ok_or_else(|| {
                    ParseError(format!(
                        "invalid value \"{raw}\" for flag -interval: time: invalid duration \"{raw}\""
                    ))
                })?;
            }
            "count" => {
                let raw = string_value(name, inline, argv, &mut i)?;
                args.count = parse_go_int(&raw).ok_or_else(|| {
                    ParseError(format!("invalid value \"{raw}\" for flag -count: parse error"))
                })?;
            }
            "h" | "help" => {
                // Go's flag package prints usage and exits 0 for -h/-help.
                crate::version::show_help(exec_name);
                exit(0);
            }
            _ => {
                return Err(ParseError(format!("flag provided but not defined: -{name}")));
            }
        }
    }
    Ok(args)
}

fn string_value(
    name: &str,
    inline: Option<String>,
    argv: &[String],
    i: &mut usize,
) -> Result<String, ParseError> {
    if let Some(v) = inline {
        return Ok(v);
    }
    match argv.get(*i) {
        Some(v) => {
            *i += 1;
            Ok(v.clone())
        }
        None => Err(ParseError(format!("flag needs an argument: -{name}"))),
    }
}

/// Go's `strconv.ParseBool` accepted spellings.
fn parse_bool(v: &str) -> Result<bool, ()> {
    match v.to_ascii_lowercase().as_str() {
        "1" | "t" | "true" => Ok(true),
        "0" | "f" | "false" => Ok(false),
        _ => Err(()),
    }
}

/// Parses a non-negative decimal integer, accepting a leading `+`.
/// Negative values are rejected (Go's `Atoi` allows them, but a negative worker
/// count has no meaning here; the runner would treat it as "use the default").
pub fn parse_go_int(s: &str) -> Option<usize> {
    let digits = match s.as_bytes().first()? {
        b'+' => &s[1..],
        b'-' => return None,
        _ => s,
    };
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

/// Go's `time.ParseDuration` (e.g. `5s`, `1m30s`, `500ms`, `1.5h`, `0`).
///
/// Accepted units: `ns`, `us`/`µs`/`μs`, `ms`, `s`, `m`, `h`. A bare `0` is
/// valid (it means "use the default"); any other unit-less number is not.
/// Signed inputs are parsed but the sign is dropped: Go would accept a negative
/// timeout (and fail every probe); here it becomes zero, i.e. the default.
pub fn parse_go_duration(s: &str) -> Option<Duration> {
    let rest = match s.as_bytes().first()? {
        b'-' | b'+' => &s[1..],
        _ => s,
    };
    if rest.is_empty() {
        return None;
    }
    if rest == "0" {
        return Some(Duration::ZERO);
    }
    if rest.bytes().all(|b| b.is_ascii_digit()) {
        return None; // "5" without a unit
    }

    let mut total_nanos: u128 = 0;
    let mut chars = rest.char_indices().peekable();
    while chars.peek().is_some() {
        // integer part
        let start = chars.peek().unwrap().0;
        let mut end = start;
        while let Some(&(idx, c)) = chars.peek() {
            if c.is_ascii_digit() {
                end = idx + c.len_utf8();
                chars.next();
            } else {
                break;
            }
        }
        if end == start {
            return None;
        }
        let int_part = &rest[start..end];

        // optional fraction
        let mut frac = "";
        if let Some(&(idx, '.')) = chars.peek() {
            chars.next();
            let frac_start = idx + 1;
            let mut frac_end = frac_start;
            while let Some(&(fidx, c)) = chars.peek() {
                if c.is_ascii_digit() {
                    frac_end = fidx + c.len_utf8();
                    chars.next();
                } else {
                    break;
                }
            }
            if frac_end == frac_start {
                return None;
            }
            frac = &rest[frac_start..frac_end];
        }

        // unit
        let unit_start = chars.peek().map(|&(idx, _)| idx)?;
        let mut unit_end = unit_start;
        while let Some(&(idx, c)) = chars.peek() {
            if c.is_ascii_alphabetic() || c == 'µ' || c == 'μ' {
                unit_end = idx + c.len_utf8();
                chars.next();
            } else {
                break;
            }
        }
        let unit_nanos: u64 = match &rest[unit_start..unit_end] {
            "ns" => 1,
            "us" | "µs" | "μs" => 1_000,
            "ms" => 1_000_000,
            "s" => 1_000_000_000,
            "m" => 60 * 1_000_000_000,
            "h" => 3_600 * 1_000_000_000,
            _ => return None,
        };

        // Go uses float64 for fractions and int64 accumulation; we use u128 so
        // precision is not lost, then clamp to int64 like Go does on overflow.
        let int_value: u128 = int_part.parse().ok()?;
        total_nanos = total_nanos.saturating_add(int_value.saturating_mul(unit_nanos as u128));
        if !frac.is_empty() {
            let frac_digits: u128 = frac.parse().ok()?;
            let scale = 10u128.saturating_pow(frac.len() as u32);
            total_nanos = total_nanos
                .saturating_add(frac_digits.saturating_mul(unit_nanos as u128) / scale);
        }
    }

    let nanos = total_nanos.min(i64::MAX as u128) as u64;
    Some(Duration::from_nanos(nanos))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn argv(items: &[&str]) -> Vec<String> {
        items.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn defaults_match_go_flags() {
        let a = parse("ipck", &[]).unwrap();
        assert_eq!(a, Args::defaults());
        assert_eq!(a.config_file, "./ip.conf");
        assert!(a.probe_tcp);
        assert!(!a.probe_udp);
        assert_eq!(a.workers, 100);
        assert_eq!(a.timeout, Duration::from_secs(5));
        assert_eq!(a.retries, 0);
        assert!(!a.loop_mode);
        assert_eq!(a.interval, Duration::from_secs(5));
        assert_eq!(a.count, 0);
    }

    #[test]
    fn loop_flags_parse() {
        let a = parse("ipck", &argv(&["-loop", "-interval", "10s", "-count", "3"])).unwrap();
        assert!(a.loop_mode);
        assert_eq!(a.interval, Duration::from_secs(10));
        assert_eq!(a.count, 3);

        let a = parse("ipck", &argv(&["-loop=false"])).unwrap();
        assert!(!a.loop_mode);

        assert!(parse("ipck", &argv(&["-interval=abc"])).is_err());
        assert!(parse("ipck", &argv(&["-count=-1"])).is_err());
    }

    #[test]
    fn retries_flag_parses() {
        let a = parse("ipck", &argv(&["-retries", "3"])).unwrap();
        assert_eq!(a.retries, 3);
        let a = parse("ipck", &argv(&["--retries=2"])).unwrap();
        assert_eq!(a.retries, 2);
        assert!(parse("ipck", &argv(&["-retries=abc"])).is_err());
        assert!(parse("ipck", &argv(&["-retries"])).is_err());
    }

    #[test]
    fn accepts_single_and_double_dash_with_inline_values() {
        let a = parse(
            "ipck",
            &argv(&["-probe-udp=1", "--workers=200", "-timeout=1m30s", "-c", "t.conf"]),
        )
        .unwrap();
        assert!(a.probe_udp);
        assert_eq!(a.workers, 200);
        assert_eq!(a.timeout, Duration::from_secs(90));
        assert_eq!(a.config_file, "t.conf");

        let a = parse("ipck", &argv(&["-probe-tcp=false"])).unwrap();
        assert!(!a.probe_tcp);
    }

    #[test]
    fn stop_at_first_positional() {
        let a = parse("ipck", &argv(&["-v", "1.1.1.1", "22"])).unwrap();
        assert!(a.version);
        assert_eq!(a.positional, argv(&["1.1.1.1", "22"]));

        let a = parse("ipck", &argv(&["1.1.1.1", "-probe-udp"])).unwrap();
        assert_eq!(a.positional, argv(&["1.1.1.1", "-probe-udp"]));
        assert!(!a.probe_udp);
    }

    #[test]
    fn unknown_flag_and_missing_value_fail() {
        assert_eq!(
            parse("ipck", &argv(&["-nope"])).unwrap_err().0,
            "flag provided but not defined: -nope"
        );
        assert_eq!(
            parse("ipck", &argv(&["-c"])).unwrap_err().0,
            "flag needs an argument: -c"
        );
        assert!(parse("ipck", &argv(&["-workers=abc"])).is_err());
        assert!(parse("ipck", &argv(&["-timeout=5"])).is_err());
        assert!(parse("ipck", &argv(&["-batch=maybe"])).is_err());
    }

    #[test]
    fn go_booleans() {
        for (text, expected) in [
            ("1", true),
            ("t", true),
            ("T", true),
            ("TRUE", true),
            ("true", true),
            ("0", false),
            ("f", false),
            ("FALSE", false),
        ] {
            assert_eq!(parse_bool(text), Ok(expected), "{text}");
        }
        assert!(parse_bool("yes").is_err());
    }

    #[test]
    fn go_durations() {
        let cases = [
            ("5s", Duration::from_secs(5)),
            ("1m", Duration::from_secs(60)),
            ("1m30s", Duration::from_secs(90)),
            ("500ms", Duration::from_millis(500)),
            ("1.5s", Duration::from_millis(1500)),
            ("0", Duration::ZERO),
            ("100us", Duration::from_micros(100)),
            ("100µs", Duration::from_micros(100)),
            ("2h", Duration::from_secs(7200)),
            ("+2s", Duration::from_secs(2)),
            ("-1s", Duration::from_secs(1)), // sign is dropped
            ("1.5h", Duration::from_secs(5400)),
        ];
        for (text, expected) in cases {
            assert_eq!(parse_go_duration(text), Some(expected), "{text}");
        }
        for bad in ["5", "", "s", "5x", ".5s", "1.s", "1e3s", "-", "5 s"] {
            assert_eq!(parse_go_duration(bad), None, "{bad}");
        }
    }

    #[test]
    fn go_ints() {
        assert_eq!(parse_go_int("100"), Some(100));
        assert_eq!(parse_go_int("+7"), Some(7));
        assert_eq!(parse_go_int("0"), Some(0));
        assert_eq!(parse_go_int("-1"), None);
        assert_eq!(parse_go_int("-0"), None);
        assert_eq!(parse_go_int("1_000"), None);
        assert_eq!(parse_go_int(""), None);
    }
}
