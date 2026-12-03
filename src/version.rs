// SPDX-License-Identifier: MIT
// Copyright (c) 2025 WU GUOHAI

//! Version / author metadata, build info and the help text.

pub const AUTHOR: &str = "WU GUOHAI";
/// Public contact channel. The original Go version printed an email here;
/// the Rust rewrite points at the project page instead so no personal
/// mailbox is baked into the repository or the binary.
pub const GITHUB: &str = "https://github.com/GitHub-hai/ipck-rust";
pub const VERSION: &str = env!("IPCK_VERSION");
pub const UPDATE_TIME: &str = env!("IPCK_UPDATE_TIME");

pub fn show_version() {
    println!(
        "\nIP Checker {VERSION}\nAuthor: {AUTHOR}\nGitHub: {GITHUB}\nUpdate: {UPDATE_TIME}"
    );
}

/// Prints the usage text. `exec_name` is the program's file name (e.g. `ipck`).
pub fn show_usage(exec_name: &str) {
    let e = exec_name;
    println!(
        "
Usage:
\tSINGLE_MODE:
\tSingle TCP test:  {e} <IP> <PORT>
\tSingle UDP test:  {e} -probe-udp <IP> <PORT>
  
\tCONFIG_MODE:
\tMode TCP test:   {e} [-probe-tcp|default(\" \")] -c <CONFIG_FILE>
\tMode UDP test:   {e} -probe-udp -c <CONFIG_FILE>
\t
\tBatch TCP test:  {e} [-probe-tcp|default(\" \")] -c <CONFIG_FILE> <-batch|default(\" \")>
\tBatch UDP test:  {e} -probe-udp -c <CONFIG_FILE> <-batch|default(\" \")>
  
  Show version:     {e} -v

Options:
\tServer:
\t\t-listen-tcp      Start TCP listener (e.g. \":8080\")
\t\t-listen-udp      Start UDP listener (e.g. \":9090\")
\tClient:
\t\t-c string        Path to configuration file (default \"./ip.conf\")
\t\t-probe-tcp       Enable TCP probing (default true)
\t\t-probe-udp       Enable UDP probing
\t\t-save-csv        Save results in CSV format (default false)
\t\t-batch           Force batch mode (auto-enabled for large files)
\t\t-workers int     Number of workers for batch mode (default 100)
\t\t-timeout duration Custom timeout duration (default \"5s\")
\t\t-retries int     Extra attempts after a timeout, 0 = no retry (default 0)
\t\t-loop            Probe IP PORT repeatedly, one line per attempt (Ctrl-C to stop)
\t\t-interval duration  Wait between -loop attempts (default \"5s\")
\t\t-count int       Stop -loop after N attempts, 0 = forever (default 0)
\t\t-v, -version     Show version information

Config file format:
  IP PORT
  192.168.1.1 22
  10.0.0.1 80

Examples:
  # Single mode (default tcp)
  {e} 0.0.0.0 22
  {e} -probe-tcp 0.0.0.0 55554
  {e} -probe-udp 0.0.0.0 55554

  # Standard mode (auto-selected for small files)
  {e} -c targets.txt
  
  # Force batch mode with 200 workers
  {e} -c targets.txt -probe-tcp -batch -workers 200
  {e} -c targets.txt -probe-udp -batch -workers 200
  
  # TCP test in batch mode
  {e} -c targets.txt -probe-tcp -batch
  # UDP test in batch mode
  {e} -c targets.txt -probe-udp -batch

  # Continuous watch, every 5s until Ctrl-C (replaces a while/sleep shell loop)
  {e} -loop 192.0.2.10 22
  {e} -loop -interval 10s -timeout 3s 192.0.2.10 22
  {e} -loop -probe-udp -count 5 192.0.2.10 55554
"
    );
}

pub fn show_help(exec_name: &str) {
    show_version();
    show_usage(exec_name);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn metadata_is_populated() {
        assert_eq!(AUTHOR, "WU GUOHAI");
        assert_eq!(GITHUB, "https://github.com/GitHub-hai/ipck-rust");
        assert!(!VERSION.is_empty());
        assert!(!UPDATE_TIME.is_empty());
    }
}
