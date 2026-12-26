// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]
//! SigmaOS-apt-listbugs — report bugs at or above a severity.

use std::collections::BTreeSet;
use std::io::Read;
use std::process::ExitCode;

use apt_listbugs::{parse_apt_hook_input, render_json, BugList, DisplayPolicy, Severity};

fn fail(msg: impl std::fmt::Display) -> ExitCode {
    eprintln!("apt-listbugs: {msg}");
    ExitCode::FAILURE
}

const USAGE: &str =
    "usage: apt-listbugs [--min|-s LEVEL] [--tag|-T TAG] [--file PATH|-] [--stats|-S] [--pin-priority|-P N] [-y|--yes] [-n|--force-no] [-q|--quiet] [-D|--show-downgrade] [--json] [--dry-run] [--version] [apt|list]\n\
         \n\
         Reads a bug list (or APT Pre-Install-Pkgs hook in `apt` mode) and prints each bug whose\n\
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
    let mut apt_mode = false;
    let mut assume_yes = false;
    let mut force_no = false;
    let mut quiet = false;
    let mut show_downgrade = false;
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
            "-y" | "--yes" => assume_yes = true,
            "-n" | "--force-no" => force_no = true,
            "-q" | "--quiet" => quiet = true,
            "-D" | "--show-downgrade" => show_downgrade = true,
            "apt" => apt_mode = true,
            "list" => {}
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

    if apt_mode && text.starts_with("VERSION ") {
        let hook_pkgs = parse_apt_hook_input(&text);
        let downgrades: Vec<_> = hook_pkgs.iter().filter(|p| p.is_downgrade()).collect();
        if json {
            let names: Vec<String> = hook_pkgs
                .iter()
                .map(|p| format!("\"{}\"", p.name))
                .collect();
            println!(
                "{{\"mode\":\"apt-hook\",\"packages\":[{}],\"downgrades\":{},\"assume_yes\":{},\"force_no\":{}}}",
                names.join(","),
                downgrades.len(),
                assume_yes,
                force_no
            );
        } else if !quiet {
            println!("apt-listbugs hook: {} package(s)", hook_pkgs.len());
            if show_downgrade {
                for d in &downgrades {
                    println!(
                        "downgrade: {} {} -> {}",
                        d.name, d.old_version, d.new_version
                    );
                }
            }
        }
        if force_no && !downgrades.is_empty() && !assume_yes {
            return ExitCode::from(10);
        }
        return ExitCode::SUCCESS;
    }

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
        } else if !quiet {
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

    if show_stats && !quiet {
        for (sev, count) in list.histogram() {
            if count > 0 {
                println!("{}: {}", severity_name(sev), count);
            }
        }
    }

    let mut matched = 0usize;
    let mut pkgs_seen = BTreeSet::new();
    for b in list.at_least(min) {
        if let Some(ref tag) = tag_filter {
            if !b.tags.iter().any(|t| t == tag) {
                continue;
            }
        }
        matched += 1;
        pkgs_seen.insert(b.package.as_str());
        if !quiet {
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
    }
    if force_no && matched > 0 && !assume_yes {
        return ExitCode::from(10);
    }
    ExitCode::SUCCESS
}
