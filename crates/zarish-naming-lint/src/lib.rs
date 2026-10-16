//! Checks a repository checkout against the naming rules of BLUEPRINT.md section 4.
//!
//! ```no_run
//! use zarish_naming_lint::{Config, Linter, Options};
//! let linter = Linter::new(Config::builtin().unwrap()).unwrap();
//! let report = linter.lint_repository(std::path::Path::new("../core"), "core", &Options::default()).unwrap();
//! assert_eq!(report.error_count(), 0);
//! ```

#![cfg_attr(test, allow(clippy::expect_used, clippy::unwrap_used))]

pub mod config;
pub mod report;
pub mod rules;

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use serde_json::Value;
use thiserror::Error;
use walkdir::WalkDir;

pub use config::{Compiled, Config, ConfigError};
pub use report::{RULES, Report, Severity, Violation, to_sarif};

#[derive(Debug, Error)]
pub enum LintError {
    #[error(transparent)]
    Config(#[from] ConfigError),
    #[error("cannot read directory {path}: {source}")]
    Walk { path: String, source: walkdir::Error },
    #[error("{0} is not a directory")]
    NotADirectory(String),
}

/// Run-time options.
#[derive(Debug, Default, Clone)]
pub struct Options {
    /// Also check branch and tag names found in the checkout's git refs.
    pub git_refs: bool,
}

/// Compiled rule set.
#[derive(Debug)]
pub struct Linter {
    config: Config,
    compiled: Compiled,
}

impl Linter {
    pub fn new(config: Config) -> Result<Self, ConfigError> {
        let compiled = Compiled::new(&config)?;
        Ok(Self { config, compiled })
    }

    pub fn config(&self) -> &Config {
        &self.config
    }

    /// Check an OpenAPI document that is already parsed (used by `zarish-conformance`).
    pub fn lint_openapi_document(&self, doc: &Value, label: &str) -> Vec<Violation> {
        rules::url_segment::check_openapi(doc, label, &self.config, &self.compiled)
    }

    /// Check one repository checkout at `root`, named `name` on GitHub.
    pub fn lint_repository(&self, root: &Path, name: &str, options: &Options) -> Result<Report, LintError> {
        if !root.is_dir() {
            return Err(LintError::NotADirectory(root.display().to_string()));
        }
        let cfg = &self.config;
        let c = &self.compiled;
        let mut report = Report::new(name);
        report.violations.extend(rules::repository::check(name, cfg, c));

        let walker = WalkDir::new(root)
            .min_depth(1)
            .sort_by_file_name()
            .into_iter()
            .filter_entry(|e| {
                !(e.file_type().is_dir() && e.file_name().to_str().is_some_and(|n| c.ignore_dirs.contains(n)))
            });

        let mut by_dir: HashMap<String, Vec<String>> = HashMap::new();
        let mut root_files: Vec<String> = Vec::new();
        let mut manifests: Vec<(String, PathBuf)> = Vec::new();
        let mut openapi_files: Vec<(String, PathBuf)> = Vec::new();

        for entry in walker {
            let entry = entry.map_err(|source| LintError::Walk {
                path: root.display().to_string(),
                source,
            })?;
            let rel = match entry.path().strip_prefix(root) {
                Ok(p) => p.to_string_lossy().replace('\\', "/"),
                Err(_) => continue,
            };
            let name_str = entry.file_name().to_string_lossy().to_string();
            if entry.file_type().is_dir() {
                report.checked_directories += 1;
                report
                    .violations
                    .extend(rules::directory::check(&rel, &name_str, cfg, c));
                continue;
            }
            report.checked_files += 1;
            let (dir_rel, file_name) = match rel.rsplit_once('/') {
                Some((d, f)) => (d.to_string(), f.to_string()),
                None => (String::new(), rel.clone()),
            };
            if dir_rel.is_empty() {
                root_files.push(file_name.clone());
            }
            if !c.skip.is_match(&rel) {
                by_dir.entry(dir_rel).or_default().push(file_name.clone());
                if file_name == "Cargo.toml" {
                    manifests.push((rel.clone(), entry.path().to_path_buf()));
                }
                if c.openapi.is_match(&rel)
                    && matches!(
                        Path::new(&file_name).extension().and_then(|e| e.to_str()),
                        Some("yaml" | "yml" | "json")
                    )
                {
                    openapi_files.push((rel.clone(), entry.path().to_path_buf()));
                }
            }
            report.violations.extend(rules::file::check(&rel, cfg, c));
        }

        for (dir, names) in &by_dir {
            report.violations.extend(rules::file::check_case_collisions(dir, names));
        }
        report.violations.extend(rules::file::check_license_files(&root_files));

        for (rel, path) in &manifests {
            match fs::read_to_string(path) {
                Ok(text) => report
                    .violations
                    .extend(rules::rust_package::check_manifest(rel, &text, cfg, c)),
                Err(e) => {
                    report
                        .violations
                        .push(Violation::warning("NL-CFG-001", rel, format!("cannot read file: {e}")))
                }
            }
        }
        let has_root_cargo = root_files.iter().any(|f| f == "Cargo.toml");
        let has_toolchain = root_files.iter().any(|f| f == "rust-toolchain.toml");
        report.violations.extend(rules::rust_package::check_toolchain_file(
            has_root_cargo,
            has_toolchain,
            cfg,
        ));

        for (rel, path) in &openapi_files {
            let text = match fs::read_to_string(path) {
                Ok(t) => t,
                Err(e) => {
                    report
                        .violations
                        .push(Violation::warning("NL-CFG-001", rel, format!("cannot read file: {e}")));
                    continue;
                }
            };
            let parsed: Result<Value, String> = if rel.ends_with(".json") {
                serde_json::from_str(&text).map_err(|e| e.to_string())
            } else {
                serde_yaml_ng::from_str(&text).map_err(|e| e.to_string())
            };
            match parsed {
                Ok(doc) if doc.get("openapi").is_some() => {
                    report.violations.extend(self.lint_openapi_document(&doc, rel));
                }
                Ok(_) => {}
                Err(e) => report.violations.push(Violation::warning(
                    "NL-CFG-001",
                    rel,
                    format!("cannot parse as OpenAPI: {e}"),
                )),
            }
        }

        if options.git_refs {
            let refs = rules::branch_and_tag::read_git_refs(root);
            report
                .violations
                .extend(rules::branch_and_tag::check_refs(&refs, cfg, c));
        }

        report.sort();
        Ok(report)
    }
}
