#![allow(clippy::expect_used, clippy::unwrap_used)]
//! End-to-end checks of the linter on throw-away repository trees.

use std::fs;
use std::path::Path;

use tempfile::tempdir;
use zarish_naming_lint::{Config, Linter, Options};

fn write(root: &Path, rel: &str, content: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().expect("parent")).expect("mkdir");
    fs::write(path, content).expect("write");
}

fn linter() -> Linter {
    Linter::new(Config::builtin().expect("config")).expect("linter")
}

fn rules_of(report: &zarish_naming_lint::Report) -> Vec<&str> {
    report.violations.iter().map(|v| v.rule.as_str()).collect()
}

#[test]
fn a_well_named_repository_passes() {
    let dir = tempdir().expect("tempdir");
    let r = dir.path();
    write(r, "README.md", "x");
    write(r, "LICENSE", "x");
    write(r, "Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n");
    write(r, "rust-toolchain.toml", "[toolchain]\nchannel = \"1.97.0\"\n");
    write(
        r,
        "crates/zarish-sync/Cargo.toml",
        "[package]\nname = \"zarish-sync\"\nedition = \"2024\"\nrust-version = \"1.97\"\n",
    );
    write(r, "crates/zarish-sync/src/conflict_queue.rs", "");
    write(r, "migrations/sqlite/20261014093000_create_sync_log.sql", "");
    write(r, "docs/adr/0007-use-uuidv7.md", "");
    write(r, ".github/workflows/ci.yml", "");
    write(r, "CODE_OF_CONDUCT.bn.md", "");
    write(r, "mcp/tools/fhir_search_resources.schema.json", "{}");
    let report = linter().lint_repository(r, "core", &Options::default()).expect("lint");
    assert!(report.violations.is_empty(), "{}", report.to_text());
    assert!(report.checked_files >= 9);
}

#[test]
fn mcp_tool_schemas_are_named_after_the_tool() {
    let dir = tempdir().expect("tempdir");
    let r = dir.path();
    write(r, "README.md", "x");
    write(r, "mcp/tools/fhir_search_resources.schema.json", "{}");
    let report = linter().lint_repository(r, "api", &Options::default()).expect("lint");
    assert!(report.violations.is_empty(), "{}", report.to_text());

    // The same file in kebab-case is rejected: under `mcp/tools` the name must match the tool.
    write(r, "mcp/tools/fhir-search-resources.schema.json", "{}");
    let report = linter().lint_repository(r, "api", &Options::default()).expect("lint");
    assert_eq!(rules_of(&report), ["NL-FILE-008"], "{}", report.to_text());
}

#[test]
fn the_drafts_problems_are_caught() {
    let dir = tempdir().expect("tempdir");
    let r = dir.path();
    // The real problems found in the current repositories (BLUEPRINT.md section 17).
    write(r, "LICENSE", "x");
    write(r, "LICENSE_CODE", "x");
    write(r, "CODE_OF_CONDUCT_bn.md", "x");
    write(r, "DRAFT_BLUEPRINT_ZARISHHEALTH.md", "x");
    write(r, "docs/Patient_Registration.md", "x");
    write(r, "ClinicalForms/form.json", "{}");
    write(r, "src/ConflictQueue.rs", "");
    let report = linter()
        .lint_repository(r, "ZarishHealth-builder", &Options::default())
        .expect("lint");
    let rules = rules_of(&report);
    for expected in [
        "NL-REPO-001",
        "NL-REPO-004",
        "NL-LIC-001",
        "NL-FILE-001",
        "NL-FILE-002",
        "NL-DIR-001",
    ] {
        assert!(rules.contains(&expected), "missing {expected}: {rules:?}");
    }
    assert!(report.error_count() >= 8);
}

#[test]
fn case_collisions_and_skipped_trees() {
    let dir = tempdir().expect("tempdir");
    let r = dir.path();
    write(r, "docs/notes.md", "x");
    write(r, "docs/Notes.md", "x");
    write(r, "input/Some_File.PNG", "x");
    write(r, "target/debug/Whatever.rs", "x");
    write(r, "node_modules/Pkg/Index.js", "x");
    let report = linter().lint_repository(r, "docs", &Options::default()).expect("lint");
    let rules = rules_of(&report);
    assert!(rules.contains(&"NL-FILE-007"), "{rules:?}");
    assert!(
        !report
            .violations
            .iter()
            .any(|v| v.path.contains("input/") || v.path.contains("target") || v.path.contains("node_modules")),
        "{}",
        report.to_text()
    );
}

#[test]
fn openapi_documents_are_checked_for_url_rules() {
    let dir = tempdir().expect("tempdir");
    let r = dir.path();
    write(
        r,
        "openapi/v1/zarish-api.yaml",
        "openapi: 3.1.0\ninfo: {title: t, version: '1'}\npaths:\n  /api/v1/SyncSessions:\n    get:\n      parameters:\n        - {name: pageSize, in: query}\n  /api/v1/sites:\n    get: {}\n",
    );
    let report = linter().lint_repository(r, "api", &Options::default()).expect("lint");
    let rules = rules_of(&report);
    assert!(rules.contains(&"NL-URL-001"), "{rules:?}");
    assert!(rules.contains(&"NL-URL-005"), "{rules:?}");
}

#[test]
fn rust_repository_without_toolchain_file_gets_a_warning() {
    let dir = tempdir().expect("tempdir");
    let r = dir.path();
    write(r, "Cargo.toml", "[workspace]\nmembers = []\n");
    let report = linter().lint_repository(r, "core", &Options::default()).expect("lint");
    assert_eq!(rules_of(&report), ["NL-RUST-004"]);
    assert_eq!(report.error_count(), 0);
}

#[test]
fn missing_directory_is_an_error() {
    let err = linter().lint_repository(Path::new("/definitely/not/here"), "x", &Options::default());
    assert!(err.is_err());
}

#[test]
fn git_refs_are_read_from_a_real_checkout() {
    let dir = tempdir().expect("tempdir");
    let r = dir.path();
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
            .args(args)
            .current_dir(r)
            .output()
            .expect("git")
    };
    if !git(&["init", "-b", "main"]).status.success() {
        return; // git unavailable: nothing to test
    }
    write(r, "README.md", "x");
    git(&["add", "."]);
    git(&["commit", "-m", "init"]);
    git(&["branch", "Feature/Bad"]);
    git(&["tag", "latest"]);
    git(&["tag", "v1.0.0"]);
    let opts = Options { git_refs: true };
    let report = linter().lint_repository(r, "core", &opts).expect("lint");
    let rules = rules_of(&report);
    assert!(rules.contains(&"NL-REF-001"), "{rules:?}");
    assert!(rules.contains(&"NL-REF-002"), "{rules:?}");
    assert_eq!(rules.iter().filter(|x| x.starts_with("NL-REF")).count(), 2);
}
