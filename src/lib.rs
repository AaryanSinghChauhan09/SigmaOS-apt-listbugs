//! SigmaOS-apt-listbugs — Debian bug-list parser & filter.
//!
//! SigmaOS-native component's `apt-listbugs`: parses the `debian-bugs` style bug
//! reports apt shows before installing — entries tagged with severity
//! (`critical`, `important`, `normal`, `minor`, `wishlist`) and optional
//! tags — into structured records for display and severity filtering.

#![forbid(unsafe_code)]
#![warn(missing_docs)]

/// Errors raised by this component.
#[derive(Debug, thiserror::Error)]
pub enum ComponentError {
    /// The input had bug text but no parseable entries.
    #[error("no bug entries found")]
    NoEntries,
}

/// Result alias for component operations.
pub type ComponentResult<T> = Result<T, ComponentError>;

/// Bug severity, ordered most→least severe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Severity {
    /// Unspecified — sorts lowest.
    Unknown,
    /// Nice-to-have.
    Wishlist,
    /// Minor issue.
    Minor,
    /// Ordinary bug.
    Normal,
    /// Serious problem.
    Important,
    /// Blocks the release / data loss.
    Critical,
}

impl Severity {
    /// Parse a severity token.
    pub fn parse(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "critical" | "blocker" => Severity::Critical,
            "important" | "major" => Severity::Important,
            "normal" | "major?" => Severity::Normal,
            "minor" => Severity::Minor,
            "wishlist" | "whishlist" => Severity::Wishlist,
            _ => Severity::Unknown,
        }
    }
}

/// One bug report entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bug {
    /// Bug number (if present).
    pub number: Option<u64>,
    /// Severity.
    pub severity: Severity,
    /// Package the bug affects.
    pub package: String,
    /// Summary/title line.
    pub summary: String,
    /// Extra tags (e.g. `patch`, `security`).
    pub tags: Vec<String>,
}

/// Parsed bug list.
#[derive(Debug, Default)]
pub struct BugList {
    bugs: Vec<Bug>,
}

impl BugList {
    /// Empty list.
    pub fn new() -> Self {
        Self::default()
    }

    /// Parse `debian-bugs`/`apt-listbugs` style text. Entries are blocks
    /// separated by blank lines; fields like `Bug:`, `Severity:`, `Package:`,
    /// `Tags:` and a title line.
    pub fn parse(input: &str) -> ComponentResult<Self> {
        let mut list = BugList::new();
        let mut cur: Option<Bug> = None;
        let mut saw_any = false;

        for raw in input.lines() {
            let line = raw.trim_end();
            if line.trim().is_empty() {
                if let Some(b) = cur.take() {
                    list.bugs.push(b);
                }
                continue;
            }
            if let Some((k, v)) = line.split_once(':') {
                let k = k.trim().to_ascii_lowercase();
                let v = v.trim();
                match k.as_str() {
                    "bug" => {
                        if let Some(b) = cur.take() {
                            list.bugs.push(b);
                        }
                        let num = v
                            .trim_start_matches('#')
                            .split_whitespace()
                            .next()
                            .and_then(|s| s.parse().ok());
                        cur = Some(Bug {
                            number: num,
                            severity: Severity::Unknown,
                            package: String::new(),
                            summary: String::new(),
                            tags: Vec::new(),
                        });
                        saw_any = true;
                    }
                    "severity" => {
                        if let Some(b) = cur.as_mut() {
                            b.severity = Severity::parse(v);
                        }
                    }
                    "package" => {
                        if let Some(b) = cur.as_mut() {
                            b.package = v.to_string();
                        }
                    }
                    "tags" => {
                        if let Some(b) = cur.as_mut() {
                            b.tags = v
                                .split(',')
                                .map(|t| t.trim().to_string())
                                .filter(|t| !t.is_empty())
                                .collect();
                        }
                    }
                    _ => {}
                }
            } else if let Some(b) = cur.as_mut() {
                // A non-field line inside a block = summary/title.
                if b.summary.is_empty() {
                    b.summary = line.trim().to_string();
                }
            }
        }
        if let Some(b) = cur.take() {
            list.bugs.push(b);
        }
        if list.bugs.is_empty() && saw_any {
            return Err(ComponentError::NoEntries);
        }
        Ok(list)
    }

    /// All bugs.
    pub fn bugs(&self) -> &[Bug] {
        &self.bugs
    }

    /// Bugs at/above a severity.
    pub fn at_least(&self, min: Severity) -> Vec<&Bug> {
        self.bugs.iter().filter(|b| b.severity >= min).collect()
    }

    /// Whether any bug is critical/important.
    pub fn has_serious(&self) -> bool {
        self.bugs.iter().any(|b| b.severity >= Severity::Important)
    }

    /// Number of bugs.
    pub fn len(&self) -> usize {
        self.bugs.len()
    }

    /// Whether empty.
    pub fn is_empty(&self) -> bool {
        self.bugs.is_empty()
    }

    /// Bugs affecting `package`.
    pub fn by_package(&self, package: &str) -> Vec<&Bug> {
        self.bugs.iter().filter(|b| b.package == package).collect()
    }

    /// Bugs carrying `tag`.
    pub fn by_tag(&self, tag: &str) -> Vec<&Bug> {
        self.bugs
            .iter()
            .filter(|b| b.tags.iter().any(|t| t == tag))
            .collect()
    }

    /// Per-severity counts, ordered worst→best for display.
    pub fn histogram(&self) -> [(Severity, usize); 6] {
        let mut h = [
            (Severity::Critical, 0),
            (Severity::Important, 0),
            (Severity::Normal, 0),
            (Severity::Minor, 0),
            (Severity::Wishlist, 0),
            (Severity::Unknown, 0),
        ];
        for b in &self.bugs {
            let idx = match b.severity {
                Severity::Critical => 0,
                Severity::Important => 1,
                Severity::Normal => 2,
                Severity::Minor => 3,
                Severity::Wishlist => 4,
                Severity::Unknown => 5,
            };
            h[idx].1 += 1;
        }
        h
    }
}

/// Display policy — real apt-listbugs is configured via
/// `APT::List-Bugs::Display` with a severity floor.
#[derive(Debug, Clone, Copy)]
pub struct DisplayPolicy {
    /// Minimum severity shown.
    pub min_severity: Severity,
    /// When true, also show bugs below the floor that carry a configured
    /// tag (real apt-listbugs `Display-Pending`/`Include-Tags` behaviour).
    pub include_tagged_below_floor: bool,
}

impl Default for DisplayPolicy {
    /// apt-listbugs default shows everything at/above `normal`.
    fn default() -> Self {
        Self {
            min_severity: Severity::Normal,
            include_tagged_below_floor: false,
        }
    }
}

impl DisplayPolicy {
    /// Bugs this policy would display.
    pub fn filter<'a>(&self, list: &'a BugList) -> Vec<&'a Bug> {
        list.bugs()
            .iter()
            .filter(|b| {
                b.severity >= self.min_severity
                    || (self.include_tagged_below_floor && !b.tags.is_empty())
            })
            .collect()
    }
}

/// Render bugs in the `debian-bugs` display style:
/// `NNNNNN [SEVERITY] summary` followed by indented detail lines.
pub fn render_display(list: &BugList, policy: &DisplayPolicy) -> String {
    let mut out = String::new();
    for b in policy.filter(list) {
        let num = b
            .number
            .map(|n| n.to_string())
            .unwrap_or_else(|| "-".into());
        out.push_str(&format!("{} [{:?}] {}\n", num, b.severity, b.summary));
        if !b.package.is_empty() {
            out.push_str(&format!("    Package: {}\n", b.package));
        }
        if !b.tags.is_empty() {
            out.push_str(&format!("    Tags: {}\n", b.tags.join(", ")));
        }
    }
    out
}

/// Parsed package action from APT `Pre-Install-Pkgs` (`VERSION 2` or `VERSION 3`) stdin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AptHookPkg {
    /// Package name.
    pub name: String,
    /// Currently installed version (`-` if not installed).
    pub old_version: String,
    /// Target version (`-` if removing).
    pub new_version: String,
    /// Path to `.deb` file or `**REMOVE**`/`**CONFIGURE**`.
    pub action_or_deb: String,
}

impl AptHookPkg {
    /// Returns `true` when this entry is a downgrade (`old != "-"` and `new != "-"` and `old > new`).
    pub fn is_downgrade(&self) -> bool {
        self.old_version != "-" && self.new_version != "-" && self.old_version > self.new_version
    }
}

/// Parse APT `Pre-Install-Pkgs` (`VERSION 2`/`VERSION 3`) stdin lines after the blank separator.
pub fn parse_apt_hook_input(input: &str) -> Vec<AptHookPkg> {
    let mut pkgs = Vec::new();
    let mut past_header = false;
    for raw in input.lines() {
        let line = raw.trim();
        if !past_header {
            if line.is_empty() {
                past_header = true;
            }
            continue;
        }
        if line.is_empty() {
            continue;
        }
        let parts: Vec<&str> = line.split_whitespace().collect();
        if parts.len() >= 4 {
            pkgs.push(AptHookPkg {
                name: parts[0].to_string(),
                old_version: parts[1].to_string(),
                new_version: parts[3].to_string(),
                action_or_deb: parts.last().copied().unwrap_or("").to_string(),
            });
        } else if parts.len() == 3 {
            pkgs.push(AptHookPkg {
                name: parts[0].to_string(),
                old_version: parts[1].to_string(),
                new_version: parts[2].to_string(),
                action_or_deb: parts[2].to_string(),
            });
        }
    }
    pkgs
}

/// Render filtered bugs as compact JSON.
pub fn render_json(list: &BugList, policy: &DisplayPolicy) -> String {
    let esc = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    let items: Vec<String> = policy
        .filter(list)
        .into_iter()
        .map(|b| {
            let num = b
                .number
                .map(|n| n.to_string())
                .unwrap_or_else(|| "null".into());
            let tags = b
                .tags
                .iter()
                .map(|t| format!("\"{}\"", esc(t)))
                .collect::<Vec<_>>()
                .join(",");
            format!(
                "{{\"number\":{},\"severity\":\"{}\",\"package\":\"{}\",\"summary\":\"{}\",\"tags\":[{}]}}",
                num,
                severity_label(b.severity),
                esc(&b.package),
                esc(&b.summary),
                tags
            )
        })
        .collect();
    format!(
        "{{\"count\":{},\"has_serious\":{},\"bugs\":[{}]}}",
        items.len(),
        list.has_serious(),
        items.join(",")
    )
}

fn severity_label(s: Severity) -> &'static str {
    match s {
        Severity::Critical => "critical",
        Severity::Important => "important",
        Severity::Normal => "normal",
        Severity::Minor => "minor",
        Severity::Wishlist => "wishlist",
        Severity::Unknown => "unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BUGS: &str = "Bug: #12345\nSeverity: important\nPackage: bash\nTags: patch, security\nBash shell has buffer overflow\n\nBug: #999\nSeverity: minor\nPackage: zlib\nMinor cosmetic issue\n\nBug: #7\nSeverity: critical\nPackage: openssl\nRemote code execution\n";

    #[test]
    fn parses_bug_entries() {
        let l = BugList::parse(BUGS).unwrap();
        assert_eq!(l.len(), 3);
        assert_eq!(l.bugs()[0].number, Some(12345));
        assert_eq!(l.bugs()[0].severity, Severity::Important);
        assert_eq!(l.bugs()[0].package, "bash");
        assert_eq!(l.bugs()[0].tags, vec!["patch", "security"]);
        assert_eq!(l.bugs()[0].summary, "Bash shell has buffer overflow");
    }

    #[test]
    fn severity_filter() {
        let l = BugList::parse(BUGS).unwrap();
        let serious = l.at_least(Severity::Important);
        assert_eq!(serious.len(), 2); // important + critical
        assert!(l.has_serious());
    }

    #[test]
    fn severity_parse() {
        assert_eq!(Severity::parse("critical"), Severity::Critical);
        assert_eq!(Severity::parse("IMPORTANT"), Severity::Important);
        assert_eq!(Severity::parse("bogus"), Severity::Unknown);
    }

    #[test]
    fn empty_ok() {
        assert!(BugList::parse("").unwrap().is_empty());
        assert!(BugList::parse("   \n\n").unwrap().is_empty());
    }

    #[test]
    fn lookups_and_histogram() {
        let l = BugList::parse(BUGS).unwrap();
        assert_eq!(l.by_package("bash").len(), 1);
        assert_eq!(l.by_package("none").len(), 0);
        assert_eq!(l.by_tag("security").len(), 1);
        let h = l.histogram();
        assert_eq!(h[0], (Severity::Critical, 1));
        assert_eq!(h[1], (Severity::Important, 1));
        assert_eq!(h[3], (Severity::Minor, 1));
    }

    #[test]
    fn display_policy_filters() {
        let l = BugList::parse(BUGS).unwrap();
        // default floor = normal → minor/wishlist excluded
        let d = render_display(&l, &DisplayPolicy::default());
        assert!(d.contains("12345"));
        assert!(!d.contains("999")); // minor < normal
        assert!(d.contains("7"));

        let strict = DisplayPolicy {
            min_severity: Severity::Important,
            include_tagged_below_floor: true,
        };
        let d2 = render_display(&l, &strict);
        assert!(d2.contains("12345"));
        assert!(d2.contains("7"));
        // #999 minor has no tags → hidden even with include_tagged
        assert!(!d2.contains("999"));
    }
}
