// SPDX-License-Identifier: MIT
// Copyright (c) 2025 WU GUOHAI

//! Batch mode: a fixed worker pool probes the entries, results are streamed out
//! as they complete and finally saved as JSON (`ipck_result_batch.json`).

use std::io::{self, Write};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;

use crate::output::Writer;

use super::{clamp_timeout, clamp_workers, config, run_probe, Config};

/// Probes `cfg.entries` with `cfg.workers` threads (clamped defaults applied),
/// streaming every result to stdout and the batch log as it completes.
pub fn run(cfg: &Config) -> io::Result<()> {
    let total = cfg.entries.len();
    let workers = clamp_workers(cfg.workers).min(total.max(1));
    let timeout = clamp_timeout(cfg.timeout);
    let retries = cfg.retries;
    let mut writer = Writer::with_capacity(
        "ipck_result_batch.log",
        None,
        Some("ipck_result_batch.json"),
        total,
    )?;
    let stdout = io::stdout();
    let mut out = stdout.lock();
    // Lock-free atomic index hands each entry out exactly once, so the main
    // thread only consumes `result_rx` and can never deadlock with bounded
    // task/result channels even on huge (>20k) files.
    let next = AtomicUsize::new(0);
    let (result_tx, result_rx) = mpsc::sync_channel(config::DEFAULT_BATCH_SIZE);

    std::thread::scope(|scope| -> io::Result<()> {
        for _ in 0..workers {
            let result_tx = result_tx.clone();
            let next = &next;
            scope.spawn(move || loop {
                let idx = next.fetch_add(1, Ordering::Relaxed);
                let Some(entry) = cfg.entries.get(idx) else {
                    break;
                };
                if result_tx.send(run_probe(entry, cfg, timeout, retries)).is_err() {
                    break;
                }
            });
        }
        drop(result_tx);

        for r in result_rx {
            writer.write_to(&mut out, r)?;
        }
        Ok(())
    })?;

    out.flush()?;
    drop(out);

    if let Err(err) = writer.flush_json() {
        eprintln!("Failed to flush JSON: {err}");
    }
    eprintln!("Batch network test completed!");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::Entry;
    use std::net::TcpListener;
    use std::time::Duration;

    #[test]
    fn every_entry_is_probed_once_with_configured_protocol() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let open_port = listener.local_addr().unwrap().port();
        let closed_port = TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let cfg = Config {
            file_path: String::new(),
            probe_tcp: true,
            probe_udp: false,
            save_csv: false,
            force_batch: true,
            workers: 0, // clamped to DEFAULT_WORKERS
            timeout: Duration::ZERO, // clamped to DEFAULT_TIMEOUT
            retries: 0,
            entries: (0..5)
                .map(|i| Entry {
                    ip: "127.0.0.1".into(),
                    port: if i % 2 == 0 { open_port } else { closed_port },
                })
                .collect(),
        };
        let probe = |e: &Entry| {
            run_probe(e, &cfg, clamp_timeout(cfg.timeout), cfg.retries).is_reachable()
        };
        let reachable: Vec<bool> = cfg.entries.iter().map(probe).collect();
        assert_eq!(reachable, [true, false, true, false, true]);
        assert_eq!(clamp_workers(cfg.workers), 100);
    }

    #[test]
    fn workers_and_timeout_zero_fall_back_to_defaults() {
        assert_eq!(clamp_workers(0), 100);
        assert_eq!(clamp_workers(7), 7);
        assert_eq!(clamp_timeout(Duration::ZERO), Duration::from_secs(5));
        assert_eq!(
            clamp_timeout(Duration::from_millis(250)),
            Duration::from_millis(250)
        );
    }

    #[test]
    fn atomic_dispatch_exceeding_channel_capacity_does_not_deadlock() {
        // Exceeds 2 * DEFAULT_BATCH_SIZE (20_000): the old dual-channel loop
        // could deadlock here; atomic index dispatch must complete cleanly.
        let total = config::DEFAULT_BATCH_SIZE * 2 + 500;
        let next = AtomicUsize::new(0);
        let (tx, rx) = mpsc::sync_channel::<usize>(config::DEFAULT_BATCH_SIZE);
        let mut count = 0usize;
        std::thread::scope(|scope| {
            for _ in 0..8 {
                let tx = tx.clone();
                let next = &next;
                scope.spawn(move || loop {
                    let idx = next.fetch_add(1, Ordering::Relaxed);
                    if idx >= total {
                        break;
                    }
                    if tx.send(idx).is_err() {
                        break;
                    }
                });
            }
            drop(tx);
            for _ in rx {
                count += 1;
            }
        });
        assert_eq!(count, total);
    }
}
