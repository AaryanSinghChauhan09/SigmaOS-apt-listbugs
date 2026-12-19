// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]
//! SigmaOS-apt-listbugs — report bugs at or above a severity.
//!
//! `apt-listbugs [--min LEVEL] [--file PATH|-]` parses a bug-list
//! document and prints entries with severity >= LEVEL
//! (wishlist|minor|normal|important|critical; default: normal).
//! Input defaults to stdin.

use std::io::Read;
use std::process::ExitCode;

use apt_listbugs::{BugList, Severity};

fn fail(msg: impl std::fmt::Display) -> ExitCode {
    eprintln!("apt-listbugs: {msg}");
    ExitCode::FAILURE
}

const USAGE: &str =
    "usage: apt-listbugs [--min wishlist|minor|normal|important|critical] [--file PATH|-]\n\
         \n\
         Reads a bug list (stdin by default) and prints each bug whose\n\
         severity meets the threshold.";

fn usage() -> ! {
    eprintln!("{USAGE}");
    std::process::exit(2);
}

fn help() -> ! {
    println!("{USAGE}");
    std::process::exit(0);
}

fn severity_name(s: Severity) -> &'static str {
    match s {
        Severity::Critical => "critical",
        Severity::Important => "important",
        Severity::Normal => "normal",
        Severity::Minor => "minor",
        Severity::Wishlist => "wishlist",
        Severity::Unknown => "unknown",
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        help();
    }
    let mut min = Severity::Normal;
    let mut file: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--min" => {
                i += 1;
                match args.get(i) {
                    Some(v) => min = Severity::parse(v),
                    None => usage(),
                }
            }
            "--file" => {
                i += 1;
                match args.get(i) {
                    Some(p) => file = Some(p.clone()),
                    None => usage(),
                }
            }
            a if a.starts_with('-') => {
                eprintln!("apt-listbugs: unknown option: {a}");
                usage();
            }
            _ => usage(),
        }
        i += 1;
    }

    let text = match file.as_deref() {
        Some(path) if path != "-" => match std::fs::read_to_string(path) {
            Ok(t) => t,
            Err(e) => return fail(format!("cannot read {path}: {e}")),
        },
        _ => {
            let mut buf = String::new();
            if let Err(e) = std::io::stdin().read_to_string(&mut buf) {
                return fail(format!("cannot read stdin: {e}"));
            }
            buf
        }
    };
    let list = match BugList::parse(&text) {
        Ok(l) => l,
        Err(e) => return fail(e),
    };
    for b in list.at_least(min) {
        let num = b
            .number
            .map(|n| n.to_string())
            .unwrap_or_else(|| "?".into());
        println!(
            "#{} [{}] {}: {}",
            num,
            severity_name(b.severity),
            b.package,
            b.summary
        );
        if !b.tags.is_empty() {
            println!("  tags: {}", b.tags.join(" "));
        }
    }
    ExitCode::SUCCESS
}
