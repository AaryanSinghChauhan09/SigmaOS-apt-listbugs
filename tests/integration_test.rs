// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]

use apt_listbugs::Severity;
use std::io::Write;
use std::process::{Command, Stdio};

#[test]
fn severity_parse_handles_known_and_unknown_tokens() {
    // Arrange & Act & Assert
    assert_eq!(Severity::parse("critical"), Severity::Critical);
    assert_eq!(Severity::parse("IMPORTANT"), Severity::Important);
    assert_eq!(Severity::parse("normal"), Severity::Normal);
    assert_eq!(Severity::parse("minor"), Severity::Minor);
    assert_eq!(Severity::parse("wishlist"), Severity::Wishlist);
    assert_eq!(Severity::parse("mystery"), Severity::Unknown);
}

#[test]
fn cli_help_and_unknown_option_exit_codes() {
    // Arrange
    let bin = env!("CARGO_BIN_EXE_apt-listbugs");

    // Act
    let help = Command::new(bin).arg("--help").output().expect("help");
    let bad = Command::new(bin).arg("--bogus").output().expect("bad");

    // Assert
    assert!(help.status.success());
    assert!(String::from_utf8_lossy(&help.stdout).contains("apt-listbugs"));
    assert_eq!(bad.status.code(), Some(2));
}

#[test]
fn cli_filters_bugs_from_stdin_by_minimum_severity() {
    // Arrange
    let bin = env!("CARGO_BIN_EXE_apt-listbugs");
    let sample = "#101 critical pkg-a: crash on boot\n#102 wishlist pkg-b: nicer icon\n";
    let mut child = Command::new(bin)
        .args(["--min", "important"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn apt-listbugs");
    child
        .stdin
        .take()
        .unwrap()
        .write_all(sample.as_bytes())
        .unwrap();

    // Act
    let out = child.wait_with_output().expect("wait");

    // Assert
    assert!(
        out.status.success(),
        "stderr={}",
        String::from_utf8_lossy(&out.stderr)
    );
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        !stdout.contains("wishlist"),
        "wishlist should be filtered: {stdout}"
    );
}
