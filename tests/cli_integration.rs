// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]

use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

#[test]
fn cli_json_dry_run_and_version_aaa() {
    // Arrange
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let sample = std::env::temp_dir().join(format!("sigmaos-listbugs-{nanos}.txt"));
    fs::write(
        &sample,
        "Bug: #101\nSeverity: critical\nPackage: openssl\nTags: security\nCritical flaw\n\nBug: #102\nSeverity: minor\nPackage: doc\nMinor typo\n",
    )
    .unwrap();
    let bin = env!("CARGO_BIN_EXE_apt-listbugs");

    // Act
    let ver = Command::new(bin).arg("--version").output().unwrap();
    let json = Command::new(bin)
        .args([
            "--min",
            "important",
            "--json",
            "--file",
            sample.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    let dry = Command::new(bin)
        .args([
            "--min",
            "important",
            "--dry-run",
            "--pin-priority",
            "1000",
            "--json",
            "--file",
            sample.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    fs::remove_file(&sample).unwrap();

    // Assert
    assert!(ver.status.success());
    assert!(String::from_utf8_lossy(&ver.stdout).contains("sigmaos-apt-listbugs"));
    assert!(json.status.success());
    let j = String::from_utf8_lossy(&json.stdout);
    assert!(j.contains("\"count\":1"));
    assert!(j.contains("\"package\":\"openssl\""));
    assert!(dry.status.success());
    assert!(String::from_utf8_lossy(&dry.stdout).contains("\"dry_run\":true"));
}

#[test]
fn apt_hook_mode_parses_v3_and_respects_force_no_aaa() {
    // Arrange
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let hook_in = std::env::temp_dir().join(format!("sigmaos-listbugs-hook-{nanos}.txt"));
    fs::write(
        &hook_in,
        "VERSION 3\nAPT::Architecture=amd64\n\nopenssl 3.0.12 = 3.0.11 /var/cache/apt/openssl.deb\n",
    )
    .unwrap();
    let bin = env!("CARGO_BIN_EXE_apt-listbugs");

    // Act
    let ok = Command::new(bin)
        .args([
            "apt",
            "--show-downgrade",
            "--json",
            "--file",
            hook_in.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    let abort = Command::new(bin)
        .args(["apt", "--force-no", "--file", hook_in.to_str().unwrap()])
        .output()
        .unwrap();
    fs::remove_file(&hook_in).unwrap();

    // Assert
    assert!(ok.status.success());
    let out = String::from_utf8_lossy(&ok.stdout);
    assert!(out.contains("\"mode\":\"apt-hook\""));
    assert!(out.contains("\"downgrades\":1"));
    assert_eq!(abort.status.code(), Some(10));
}
