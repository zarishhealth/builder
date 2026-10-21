//! BLUEPRINT.md 4.3: directory names and depth.

use crate::config::{Compiled, Config};
use crate::report::Violation;

/// `rel` is the repository-relative path with `/` separators; `name` its last component.
pub fn check(rel: &str, name: &str, cfg: &Config, c: &Compiled) -> Vec<Violation> {
    let mut out = Vec::new();
    let skipped = c.skip.is_match(rel);
    // Rust module directories under `src/` follow Rust's snake_case module naming.
    let parents: Vec<&str> = rel.split('/').collect();
    let in_rust_src = parents[..parents.len() - 1].contains(&"src") && is_snake_case(name);
    if !skipped && !in_rust_src && !c.exempt_dirs.contains(name) && !c.dir.is_match(name) {
        out.push(
            Violation::error(
                "NL-DIR-001",
                rel,
                format!("directory `{name}` must be lowercase kebab-case"),
            )
            .with_hint("directories can become URL segments; use a-z, 0-9 and hyphens"),
        );
    }
    let depth = rel.split('/').count();
    if !skipped && depth > cfg.naming.directory.max_depth {
        out.push(Violation::warning(
            "NL-DIR-002",
            rel,
            format!(
                "directory is {depth} levels deep; the limit is {}",
                cfg.naming.directory.max_depth
            ),
        ));
    }
    out
}

fn is_snake_case(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(rel: &str) -> Vec<String> {
        let cfg = Config::builtin().expect("cfg");
        let c = Compiled::new(&cfg).expect("compiled");
        let name = rel.rsplit('/').next().unwrap_or(rel);
        check(rel, name, &cfg, &c).into_iter().map(|v| v.rule).collect()
    }

    #[test]
    fn kebab_and_exceptions_pass() {
        for p in [
            "clinical-forms",
            "crates/zarish-sync",
            "src",
            "tests",
            "src-tauri",
            ".github",
            ".well-known",
            "LICENSES",
            "input",
            "migrations",
            "releases/v1-4-0",
            ".github/ISSUE_TEMPLATE",
            "crates/zarish-conformance/src/well_known",
            "crates/zarish-server/src/routes/api_v1",
        ] {
            assert!(run(p).is_empty(), "{p}");
        }
    }

    #[test]
    fn violations() {
        assert_eq!(run("ClinicalForms"), ["NL-DIR-001"]);
        assert_eq!(run("docs/api_contracts"), ["NL-DIR-001"]);
        assert_eq!(run("releases/v1.4.0"), ["NL-DIR-001"]);
        assert_eq!(run("my dir"), ["NL-DIR-001"]);
        // snake_case is only allowed inside a Rust `src/` tree
        assert_eq!(run("docs/well_known"), ["NL-DIR-001"]);
        assert_eq!(run("crates/x/src/Well_Known"), ["NL-DIR-001"]);
        assert_eq!(run("a/b/c/d/e/f"), ["NL-DIR-002"]);
    }

    #[test]
    fn skipped_subtrees_are_not_checked() {
        // TEMPORARY: the copy of the brand kit inside `.github` is deleted by the
        // brand-kit migration. `brand-kit` itself is linted with no skip.
        assert!(run("profile/assets/Some_Dir").is_empty());
        assert!(run("LICENSES/Sub").is_empty());
    }

    #[test]
    fn brand_assets_are_linted() {
        // `assets/brand/**` used to be skipped; the kit now lives in `brand-kit`
        // and its frozen names are kebab-case, so no exception is needed.
        assert_eq!(run("assets/brand/Some_Dir"), ["NL-DIR-001"]);
    }
}
