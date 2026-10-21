//! Violations and report rendering (text, JSON, SARIF 2.1.0).

use serde::Serialize;
use serde_json::{Value, json};

/// Severity of a violation. Errors fail the run; warnings fail it only with `--deny-warnings`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Warning,
    Error,
}

impl Severity {
    pub fn label(self) -> &'static str {
        match self {
            Severity::Warning => "warning",
            Severity::Error => "error",
        }
    }
}

/// One broken rule at one path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Violation {
    pub rule: String,
    pub severity: Severity,
    pub path: String,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
}

impl Violation {
    pub fn new(rule: &str, severity: Severity, path: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            rule: rule.to_string(),
            severity,
            path: path.into(),
            message: message.into(),
            hint: None,
        }
    }

    pub fn error(rule: &str, path: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(rule, Severity::Error, path, message)
    }

    pub fn warning(rule: &str, path: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(rule, Severity::Warning, path, message)
    }

    #[must_use]
    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }
}

/// Result of checking one repository.
#[derive(Debug, Default, Clone, Serialize)]
pub struct Report {
    pub repository: String,
    pub checked_files: usize,
    pub checked_directories: usize,
    pub violations: Vec<Violation>,
}

impl Report {
    pub fn new(repository: impl Into<String>) -> Self {
        Self {
            repository: repository.into(),
            ..Self::default()
        }
    }

    pub fn error_count(&self) -> usize {
        self.count(Severity::Error)
    }

    pub fn warning_count(&self) -> usize {
        self.count(Severity::Warning)
    }

    fn count(&self, severity: Severity) -> usize {
        self.violations.iter().filter(|v| v.severity == severity).count()
    }

    /// Stable order: path, then rule.
    pub fn sort(&mut self) {
        self.violations
            .sort_by(|a, b| (&a.path, &a.rule).cmp(&(&b.path, &b.rule)));
    }

    pub fn to_text(&self) -> String {
        let mut out = format!(
            "zarish-naming-lint: {} ({} files, {} directories)\n",
            self.repository, self.checked_files, self.checked_directories
        );
        for v in &self.violations {
            out.push_str(&format!(
                "  {:<7} {:<12} {}\n          {}\n",
                v.severity.label(),
                v.rule,
                v.path,
                v.message
            ));
            if let Some(hint) = &v.hint {
                out.push_str(&format!("          hint: {hint}\n"));
            }
        }
        out.push_str(&format!(
            "Result: {} error(s), {} warning(s)\n",
            self.error_count(),
            self.warning_count()
        ));
        out
    }
}

/// Rule catalogue: id and one-line description.
pub const RULES: &[(&str, &str)] = &[
    ("NL-REPO-001", "Repository name is lowercase kebab-case (4.1)"),
    ("NL-REPO-002", "Repository name is at most 30 characters (4.1)"),
    (
        "NL-REPO-003",
        "Repository name has no `repo`, `rust` or `rs` word (4.1)",
    ),
    (
        "NL-REPO-004",
        "Repository name does not repeat the organization name (4.1)",
    ),
    (
        "NL-REPO-005",
        "Site distribution repository is distro-<country>-<place> (4.1)",
    ),
    ("NL-REF-001", "Branch name follows 4.2"),
    ("NL-REF-002", "Tag name is v<semver> or <crate>-v<semver> (4.2)"),
    ("NL-DIR-001", "Directory name is lowercase kebab-case (4.3)"),
    (
        "NL-DIR-002",
        "Directory is at most 5 levels below the repository root (4.3)",
    ),
    ("NL-FILE-001", "File name is kebab-case with lowercase extensions (4.4)"),
    ("NL-FILE-002", "Rust source file is snake_case.rs (4.4)"),
    (
        "NL-FILE-003",
        "SQL migration is <UTC-timestamp>_<snake_description>.sql (4.4)",
    ),
    ("NL-FILE-004", "ADR/RFC document is NNNN-<kebab-title>.md (4.4)"),
    ("NL-FILE-005", "Protobuf file is snake_case.proto (4.4)"),
    ("NL-FILE-006", "Translation file is <name>.<bcp47>.md (4.4)"),
    ("NL-FILE-007", "No two files in a directory differ only by letter case"),
    ("NL-FILE-008", "MCP tool schema is <tool_name>.schema.json (4.4)"),
    ("NL-LIC-001", "Exactly one LICENSE file at the repository root (15)"),
    (
        "NL-URL-001",
        "URL path segment is kebab-case; path parameter is camelCase (4.5)",
    ),
    ("NL-URL-002", "API path has no trailing slash (4.5)"),
    ("NL-URL-003", "API path has no file extension (4.5)"),
    ("NL-URL-004", "API path segment is a noun, not a verb (4.5, heuristic)"),
    ("NL-URL-005", "Query parameter is snake_case (4.5)"),
    ("NL-URL-006", "At most two levels of path containment (4.5)"),
    ("NL-URL-007", "No personal data in paths or query parameters (4.5, 14)"),
    ("NL-RUST-001", "Cargo package is named zarish-<domain>[-<role>] (4.6)"),
    ("NL-RUST-002", "Cargo package name has no -rs or -rust suffix (4.6)"),
    ("NL-RUST-003", "crates/<dir> matches the package name (4.6)"),
    ("NL-RUST-004", "Cargo workspace has rust-toolchain.toml (4.6)"),
    ("NL-RUST-005", "Cargo package uses the required edition (4.6)"),
    ("NL-RUST-006", "Cargo package declares rust-version (4.6)"),
    ("NL-CFG-001", "A file the linter expected to parse could not be parsed"),
];

/// Render reports as SARIF 2.1.0 (one run per repository).
pub fn to_sarif(reports: &[Report]) -> Value {
    let rules: Vec<Value> = RULES
        .iter()
        .map(|(id, text)| json!({ "id": id, "shortDescription": { "text": text } }))
        .collect();
    let runs: Vec<Value> = reports
        .iter()
        .map(|r| {
            let results: Vec<Value> = r
                .violations
                .iter()
                .map(|v| {
                    json!({
                        "ruleId": v.rule,
                        "level": v.severity.label(),
                        "message": { "text": match &v.hint {
                            Some(h) => format!("{} Hint: {}", v.message, h),
                            None => v.message.clone(),
                        } },
                        "locations": [{
                            "physicalLocation": { "artifactLocation": { "uri": v.path } }
                        }]
                    })
                })
                .collect();
            json!({
                "tool": { "driver": {
                    "name": "zarish-naming-lint",
                    "version": env!("CARGO_PKG_VERSION"),
                    "informationUri": "https://github.com/zarishhealth/builder",
                    "rules": rules,
                }},
                "automationDetails": { "id": format!("naming-lint/{}", r.repository) },
                "results": results,
            })
        })
        .collect();
    json!({
        "$schema": "https://json.schemastore.org/sarif-2.1.0.json",
        "version": "2.1.0",
        "runs": runs,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_and_text() {
        let mut r = Report::new("core");
        r.violations
            .push(Violation::error("NL-DIR-001", "Src", "bad").with_hint("rename"));
        r.violations.push(Violation::warning("NL-DIR-002", "a/b", "deep"));
        assert_eq!(r.error_count(), 1);
        assert_eq!(r.warning_count(), 1);
        let t = r.to_text();
        assert!(t.contains("hint: rename"));
        assert!(t.contains("1 error(s), 1 warning(s)"));
    }

    #[test]
    fn sarif_has_one_run_per_repo() {
        let mut a = Report::new("a");
        a.violations.push(Violation::error("NL-DIR-001", "X", "m"));
        let s = to_sarif(&[a, Report::new("b")]);
        assert_eq!(s["version"], "2.1.0");
        assert_eq!(s["runs"].as_array().map(Vec::len), Some(2));
        assert_eq!(s["runs"][0]["results"][0]["ruleId"], "NL-DIR-001");
    }

    #[test]
    fn every_rule_id_is_unique() {
        let mut ids: Vec<&str> = RULES.iter().map(|(id, _)| *id).collect();
        ids.sort_unstable();
        let n = ids.len();
        ids.dedup();
        assert_eq!(ids.len(), n);
    }
}
