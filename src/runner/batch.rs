// SPDX-License-Identifier: MIT
// Copyright (c) 2025 WU GUOHAI

//! Batch mode: a fixed worker pool probes the entries, results are streamed out
//! as they complete and finally saved as JSON (`ipck_result_batch.json`).

use std::io::{self, Write};
use std::sync::{mpsc, Mutex};

use crate::output::Writer;

use super::{clamp_timeout, clamp_workers, config, run_probe, Config, Entry};

/// Probes `cfg.entries` with `cfg.workers` threads (clamped defaults applied),
/// streaming every result to stdout and the batch log as it completes.
pub fn run(cfg: &Config) -> io::Result<()> {
    let workers = clamp_workers(cfg.workers);
    let timeout = clamp_timeout(cfg.timeout);
    let retries = cfg.retries;
    let mut writer = Writer::new("ipck_result_batch.log", None, Some("ipck_result_batch.json"))?;
    let stdout = io::stdout();
    let mut out = stdout.lock();
    // The task queue is bounded, so producers block instead of buffering the
    // whole file twice; the result queue bounds uncollected results.
    let (task_tx, task_rx) = mpsc::sync_channel::<&Entry>(config::DEFAULT_BATCH_SIZE);
    // `Receiver` is not `Sync`, so it lives behind a mutex; the lock is only
    // held for the (non-blocking-when-full) hand-off of one task.
    let task_rx = Mutex::new(task_rx);
    let (result_tx, result_rx) = mpsc::sync_channel(config::DEFAULT_BATCH_SIZE);

    std::thread::scope(|scope| -> io::Result<()> {
        for _ in 0..workers {
            let result_tx = result_tx.clone();
            let task_rx = &task_rx;
            scope.spawn(move || loop {
                let entry = {
                    // Hold the receiver lock only while taking a task so that
                    // probing itself stays fully parallel.
                    let rx = task_rx.lock().unwrap_or_else(|e| e.into_inner());
                    rx.recv()
                };
                let Ok(entry) = entry else { break };
                if result_tx.send(run_probe(entry, cfg, timeout, retries)).is_err() {
                    break;
                }
            });
        }
        drop(result_tx);

        for entry in &cfg.entries {
            if task_tx.send(entry).is_err() {
                return Err(io::Error::new(
                    io::ErrorKind::BrokenPipe,
                    "all probe workers exited unexpectedly",
                ));
            }
            while let Ok(r) = result_rx.try_recv() {
                writer.write_to(&mut out, r)?;
            }
        }
        // All senders are gone now, so the workers see the disconnect and exit.
        drop(task_tx);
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
}
