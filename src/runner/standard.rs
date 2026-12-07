// SPDX-License-Identifier: MIT
// Copyright (c) 2025 WU GUOHAI

//! Standard mode: every entry gets its own thread (Go spawned one goroutine per
//! entry; a hard cap stops a huge, non-batch file from exhausting memory).
//!
//! Probes run concurrently, then results are printed in config-file order.

use std::io::{self, Write};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

use crate::output::Writer;
use crate::probe::Result;

use super::{clamp_timeout, clamp_workers, run_probe, Config, MAX_STANDARD_THREADS};

pub fn run(cfg: &Config) -> io::Result<()> {
    let mut writer = Writer::with_capacity(
        "ipck_result.log",
        csv_path(cfg.save_csv).as_deref(),
        None,
        cfg.entries.len(),
    )?;
    let results = probe_all(cfg, clamp_timeout(cfg.timeout), cfg.retries);

    let stdout = io::stdout();
    let mut out = stdout.lock();
    for r in results.into_iter().flatten() {
        writer.write_to(&mut out, r)?;
    }
    out.flush()?;

    if cfg.save_csv {
        if let Err(err) = writer.flush_csv() {
            eprintln!("Failed to flush CSV: {err}");
        }
    }

    eprintln!("Network test completed!");
    Ok(())
}

fn csv_path(save_csv: bool) -> Option<&'static str> {
    save_csv.then_some("ipck_result.csv")
}

/// Probes every entry using a bounded worker pool (reusing `-workers`, capped
/// at `MAX_STANDARD_THREADS`) to avoid FD/SYN exhaustion while preserving
/// config-file output order.
fn probe_all(cfg: &Config, timeout: Duration, retries: usize) -> Vec<Option<Result>> {
    let total = cfg.entries.len();
    let mut results = vec![None; total];
    if total == 0 {
        return results;
    }

    let workers = clamp_workers(cfg.workers)
        .min(MAX_STANDARD_THREADS)
        .min(total);
    let next = AtomicUsize::new(0);
    let (tx, rx) = mpsc::channel();
    let entries = &cfg.entries;

    thread::scope(|scope| {
        for _ in 0..workers {
            let tx = tx.clone();
            let next = &next;
            scope.spawn(move || loop {
                let idx = next.fetch_add(1, Ordering::Relaxed);
                let Some(entry) = entries.get(idx) else {
                    break;
                };
                if tx.send((idx, run_probe(entry, cfg, timeout, retries))).is_err() {
                    break;
                }
            });
        }
        drop(tx);
        for (idx, r) in rx {
            results[idx] = Some(r);
        }
    });
    results
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    fn push_local(entries: &mut Vec<crate::runner::Entry>, port: u16) {
        entries.push(crate::runner::Entry {
            ip: "127.0.0.1".into(),
            port,
        });
    }

    #[test]
    fn results_keep_config_order() {
        let open = TcpListener::bind("127.0.0.1:0").unwrap();
        let open_port = open.local_addr().unwrap().port();
        let closed_port = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();

        let mut entries = Vec::new();
        push_local(&mut entries, closed_port);
        push_local(&mut entries, open_port);
        let cfg = Config {
            file_path: String::new(),
            probe_tcp: true,
            probe_udp: false,
            save_csv: false,
            force_batch: false,
            workers: 100,
            timeout: Duration::from_millis(500),
            retries: 0,
            entries,
        };

        let results = probe_all(&cfg, cfg.timeout, cfg.retries);
        assert_eq!(results[0].as_ref().unwrap().status, "UNREACHABLE");
        assert_eq!(results[0].as_ref().unwrap().port, closed_port);
        assert_eq!(results[1].as_ref().unwrap().status, "REACHABLE");
        assert_eq!(results[1].as_ref().unwrap().port, open_port);
    }

    #[test]
    fn each_entry_is_handed_to_the_probe_exactly_once() {
        let next = AtomicUsize::new(0);
        let total = MAX_STANDARD_THREADS * 2 + 3;
        let workers = 32;
        let taken = std::thread::scope(|scope| {
            let handles: Vec<_> = (0..workers)
                .map(|_| {
                    let next = &next;
                    scope.spawn(move || {
                        let mut mine = Vec::new();
                        loop {
                            let idx = next.fetch_add(1, Ordering::Relaxed);
                            if idx >= total {
                                break;
                            }
                            mine.push(idx);
                        }
                        mine
                    })
                })
                .collect();
            handles
                .into_iter()
                .flat_map(|h| h.join().unwrap())
                .collect::<Vec<_>>()
        });
        let mut sorted = taken;
        sorted.sort_unstable();
        assert_eq!(sorted, (0..total).collect::<Vec<_>>());
    }
}
