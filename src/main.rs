// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]
//! SigmaOS-apt-listbugs — report bugs at or above a severity.

use std::io::Read;
use std::process::ExitCode;

use apt_listbugs::{render_json, BugList, DisplayPolicy, Severity};

fn fail(msg: impl std::fmt::Display) -> ExitCode {
    eprintln!("apt-listbugs: {msg}");
    ExitCode::FAILURE
}

const USAGE: &str =
    "usage: apt-listbugs [--min|-s LEVEL] [--tag|-T TAG] [--file PATH|-] [--stats|-S] [--pin-priority|-P N] [--json] [--dry-run] [--version]\n\
         \n\
         Reads a bug list (stdin by default) and prints each bug whose\n\
         severity meets the threshold (wishlist|minor|normal|important|critical; default: normal).";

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
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("sigmaos-apt-listbugs {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }

    let mut min = Severity::Normal;
    let mut file: Option<String> = None;
    let mut tag_filter: Option<String> = None;
    let mut show_stats = false;
    let mut json = false;
    let mut dry_run = false;
    let mut pin_priority: Option<i32> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--min" | "-s" | "--severity" => {
                i += 1;
                match args.get(i) {
                    Some(v) => min = Severity::parse(v),
                    None => usage(),
                }
            }
            "--tag" | "-T" => {
                i += 1;
                match args.get(i) {
                    Some(v) => tag_filter = Some(v.clone()),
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
            "--pin-priority" | "-P" => {
                i += 1;
                match args.get(i).and_then(|v| v.parse::<i32>().ok()) {
                    Some(p) => pin_priority = Some(p),
                    None => usage(),
                }
            }
            "--stats" | "-S" => show_stats = true,
            "--json" => json = true,
            "--dry-run" => dry_run = true,
            "list" | "apt" => {}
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

    if dry_run {
        let count = list.at_least(min).len();
        if json {
            println!(
                "{{\"dry_run\":true,\"min_severity\":\"{}\",\"matched\":{},\"pin_priority\":{}}}",
                severity_name(min),
                count,
                pin_priority
                    .map(|p| p.to_string())
                    .unwrap_or_else(|| "null".into())
            );
        } else {
            println!(
                "dry-run: {} bug(s) >= {} (no pinning applied)",
                count,
                severity_name(min)
            );
        }
        return ExitCode::SUCCESS;
    }

    if json {
        let policy = DisplayPolicy {
            min_severity: min,
            include_tagged_below_floor: false,
        };
        println!("{}", render_json(&list, &policy));
        return ExitCode::SUCCESS;
    }

    if show_stats {
        for (sev, count) in list.histogram() {
            if count > 0 {
                println!("{}: {}", severity_name(sev), count);
            }
        }
    }

    for b in list.at_least(min) {
        if let Some(ref tag) = tag_filter {
            if !b.tags.iter().any(|t| t == tag) {
                continue;
            }
        }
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
