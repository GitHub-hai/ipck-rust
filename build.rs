// SPDX-License-Identifier: MIT
// Copyright (c) 2025 WU GUOHAI

//! Injects the same build metadata the Go version got via `-ldflags -X`:
//! `IPCK_VERSION` and `IPCK_UPDATE_TIME`.

use std::process::Command;

fn main() {
    println!("cargo:rerun-if-env-changed=IPCK_VERSION");
    println!("cargo:rerun-if-env-changed=IPCK_UPDATE_TIME");
    println!("cargo:rerun-if-changed=src");

    let version = std::env::var("IPCK_VERSION")
        .ok()
        .or_else(|| git_describe())
        .unwrap_or_else(|| "dev".to_string());
    let update_time = std::env::var("IPCK_UPDATE_TIME").unwrap_or_else(|_| build_date());

    println!("cargo:rustc-env=IPCK_VERSION={version}");
    println!("cargo:rustc-env=IPCK_UPDATE_TIME={update_time}");
}

fn git_describe() -> Option<String> {
    let output = Command::new("git")
        .args(["describe", "--tags", "--always"])
        .output()
        .ok()?;
    let tag = String::from_utf8(output.stdout).ok()?.trim().to_string();
    (!tag.is_empty() && output.status.success()).then_some(tag)
}

fn build_date() -> String {
    let output = Command::new("date").arg("+%Y-%m-%d").output();
    match output {
        Ok(out) => String::from_utf8_lossy(&out.stdout).trim().to_string(),
        Err(_) => "unknown".to_string(),
    }
}
