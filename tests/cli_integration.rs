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
