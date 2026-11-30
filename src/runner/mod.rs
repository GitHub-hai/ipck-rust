// SPDX-License-Identifier: MIT
// Copyright (c) 2025 WU GUOHAI

//! Config-file driven probing: standard mode (one goroutine per entry) and
//! batch mode (worker pool + JSON output).

pub mod batch;
pub mod config;
pub mod standard;

pub use config::{parse_config_file, Config, Entry, DEFAULT_TIMEOUT, DEFAULT_WORKERS};

/// Upper bound on native threads used by standard mode. Go could spawn one
/// goroutine per entry; OS threads are far more expensive, so a file with more
/// entries than this (rare — such files auto-switch to batch mode at
/// `AUTO_BATCH_THRESHOLD`) is processed with a pool of this size instead.
pub const MAX_STANDARD_THREADS: usize = 3000;

use std::process::exit;
use std::time::Duration;

use crate::probe::{self, Result};

/// Runs the config-file flow. Mirrors Go's `runner.Run`, including `log.Fatal`
/// (exit status 1) on unreadable files and unsupported flag combinations.
pub fn run(mut cfg: Config) {
    let entries = match parse_config_file(&cfg.file_path) {
        Ok(entries) => entries,
        Err(err) => fatal(&format!(
            "Failed to read config file {}: {err}",
            cfg.file_path
        )),
    };

    if entries.is_empty() {
        eprintln!("No entries found in config file");
        return;
    }

    let use_batch = cfg.force_batch || entries.len() > config::AUTO_BATCH_THRESHOLD;
    cfg.entries = entries;

    if use_batch {
        if cfg.save_csv {
            fatal(
                "Batch mode only supports JSON output. Remove -save-csv flag or use standard mode",
            );
        }
        eprintln!(
            "Using batch mode (workers={}, timeout={}s, retries={})",
            cfg.workers,
            cfg.timeout.as_secs_f64(),
            cfg.retries
        );
        if let Err(err) = batch::run(&cfg) {
            fatal(&err.to_string());
        }
    } else {
        eprintln!(
            "Using standard mode (timeout={}s, retries={})",
            cfg.timeout.as_secs_f64(),
            cfg.retries
        );
        if let Err(err) = standard::run(&cfg) {
            fatal(&err.to_string());
        }
    }
}

/// Probes a single entry with the protocol selected by the config.
/// `timeout`/`retries` are passed separately so callers can apply the default
/// clamping. With `retries == 0` this is exactly the old single attempt.
pub fn run_probe(e: &Entry, cfg: &Config, timeout: Duration, retries: usize) -> Result {
    if cfg.probe_udp {
        probe::probe_with_retry(&e.ip, e.port, "UDP", timeout, retries)
    } else if cfg.probe_tcp {
        probe::probe_with_retry(&e.ip, e.port, "TCP", timeout, retries)
    } else {
        Result {
            ip: e.ip.clone(),
            port: e.port,
            protocol: "N/A".into(),
            status: "ERROR".into(),
            message: Some("no probe protocol specified".into()),
        }
    }
}

pub(crate) fn clamp_workers(workers: usize) -> usize {
    if workers == 0 {
        DEFAULT_WORKERS
    } else {
        workers
    }
}

pub(crate) fn clamp_timeout(timeout: Duration) -> Duration {
    if timeout.is_zero() {
        DEFAULT_TIMEOUT
    } else {
        timeout
    }
}

/// Prints `msg` to stderr and exits with status 1 (Go's `log.Fatal`).
pub(crate) fn fatal(msg: &str) -> ! {
    eprintln!("{msg}");
    exit(1)
}
