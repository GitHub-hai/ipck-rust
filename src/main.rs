// SPDX-License-Identifier: MIT
// Copyright (c) 2025 WU GUOHAI

mod cli;
mod output;
mod probe;
mod runner;
mod server;
mod version;
mod watch;

use std::path::Path;
use std::process::exit;

fn main() {
    let mut argv = std::env::args_os().map(|a| a.to_string_lossy().into_owned());
    let exec_path = argv.next().unwrap_or_else(|| "ipck".to_string());
    let exec_name = Path::new(&exec_path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "ipck".to_string());
    let rest: Vec<String> = argv.collect();

    let args = match cli::parse(&exec_name, &rest) {
        Ok(args) => args,
        Err(err) => {
            eprintln!("{err}");
            exit(2);
        }
    };

    if args.version {
        version::show_version();
        return;
    }

    if !args.listen_tcp.is_empty() {
        server::start_tcp(&args.listen_tcp);
        return;
    }
    if !args.listen_udp.is_empty() {
        server::start_udp(&args.listen_udp);
        return;
    }

    // Single-target mode: exactly `IP PORT`.
    if args.positional.len() == 2 {
        let (ip, port_arg) = (&args.positional[0], &args.positional[1]);
        let port: u16 = match port_arg.parse() {
            Ok(port) => port,
            Err(err) => {
                eprintln!("Invalid port number: {err}");
                exit(1);
            }
        };

        // `-loop IP PORT`: continuous watch, one line per attempt.
        if args.loop_mode {
            let (protocol, timeout) = if args.probe_udp {
                ("UDP", args.timeout)
            } else {
                ("TCP", args.timeout)
            };
            if let Err(err) = watch::run(
                ip,
                port,
                protocol,
                timeout,
                args.retries,
                args.interval,
                args.count,
            ) {
                eprintln!("Loop failed: {err}");
                exit(1);
            }
            return;
        }

        if args.probe_udp {
            let r = probe::probe_with_retry(ip, port, "UDP", args.timeout, args.retries);
            if r.is_reachable() {
                println!("{ip}:{port} (UDP) is OK");
            } else {
                println!("{ip}:{port} (UDP) is unreachable");
            }
        } else {
            let r = probe::probe_with_retry(ip, port, "TCP", args.timeout, args.retries);
            if r.is_reachable() {
                println!("{ip}:{port} (TCP) is OK");
            } else {
                println!(
                    "{ip}:{port} (TCP) is unreachable: {}",
                    r.message.as_deref().unwrap_or("")
                );
            }
        }
        return;
    }

    if !args.positional.is_empty() {
        version::show_usage(&exec_name);
        return;
    }

    runner::run(args.runner_config());
}
