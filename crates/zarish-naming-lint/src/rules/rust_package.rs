//! BLUEPRINT.md 4.6: Cargo package names, edition, toolchain.

use toml::Table;

use crate::config::{Compiled, Config};
use crate::report::Violation;

/// Check one `Cargo.toml`. `rel` is its repository-relative path.
pub fn check_manifest(rel: &str, text: &str, cfg: &Config, c: &Compiled) -> Vec<Violation> {
    let table: Table = match text.parse() {
        Ok(t) => t,
        Err(e) => {
            return vec![Violation::warning(
                "NL-CFG-001",
                rel,
                format!("cannot parse Cargo.toml: {e}"),
            )];
        }
    };
    let rules = &cfg.naming.rust;
    let Some(package) = table.get("package").and_then(|p| p.as_table()) else {
        return Vec::new(); // virtual workspace manifest
    };
    let mut out = Vec::new();
    if let Some(name) = package.get("name").and_then(|n| n.as_str()) {
        if !cfg.exceptions.packages.iter().any(|p| p == name) {
            if !c.rust_package.is_match(name) {
                out.push(
                    Violation::error(
                        "NL-RUST-001",
                        rel,
                        format!("package `{name}` must be named zarish-<domain>[-<role>] in kebab-case"),
                    )
                    .with_hint("example: zarish-fhir-model"),
                );
            }
            if let Some(suffix) = rules.forbidden_suffixes.iter().find(|s| name.ends_with(s.as_str())) {
                out.push(Violation::error(
                    "NL-RUST-002",
                    rel,
                    format!("package `{name}` must not end with `{suffix}`"),
                ));
            }
        }
        // crates/<dir>/Cargo.toml: directory equals package name.
        let parts: Vec<&str> = rel.split('/').collect();
        if parts.len() == 3 && parts[0] == "crates" && parts[1] != name {
            out.push(Violation::warning(
                "NL-RUST-003",
                rel,
                format!("directory `{}` does not match package `{name}`", parts[1]),
            ));
        }
    }
    if let Some(edition) = package.get("edition") {
        if let Some(e) = edition.as_str()
            && e != rules.edition
        {
            out.push(Violation::warning(
                "NL-RUST-005",
                rel,
                format!("edition is {e}; the required edition is {}", rules.edition),
            ));
        }
    } else {
        out.push(Violation::warning(
            "NL-RUST-005",
            rel,
            "package does not declare an edition",
        ));
    }
    if rules.require_rust_version && !package.contains_key("rust-version") {
        out.push(Violation::warning(
            "NL-RUST-006",
            rel,
            "package does not declare rust-version (MSRV)",
        ));
    }
    out
}

/// A root `Cargo.toml` needs a `rust-toolchain.toml` next to it.
pub fn check_toolchain_file(has_root_cargo: bool, has_toolchain: bool, cfg: &Config) -> Option<Violation> {
    (cfg.naming.rust.require_toolchain_file && has_root_cargo && !has_toolchain).then(|| {
        Violation::warning(
            "NL-RUST-004",
            "rust-toolchain.toml",
            "a Rust repository pins its toolchain in rust-toolchain.toml",
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(rel: &str, text: &str) -> Vec<String> {
        let cfg = Config::builtin().expect("cfg");
        let c = Compiled::new(&cfg).expect("compiled");
        check_manifest(rel, text, &cfg, &c)
            .into_iter()
            .map(|v| v.rule)
            .collect()
    }

    const GOOD: &str = "[package]\nname = \"zarish-sync\"\nedition = \"2024\"\nrust-version = \"1.97\"\n";

    #[test]
    fn good_manifest() {
        assert!(run("crates/zarish-sync/Cargo.toml", GOOD).is_empty());
    }

    #[test]
    fn inherited_edition_is_accepted() {
        let t = "[package]\nname = \"zarish-sync\"\nedition.workspace = true\nrust-version.workspace = true\n";
        assert!(run("crates/zarish-sync/Cargo.toml", t).is_empty());
    }

    #[test]
    fn bad_names() {
        let t = |n: &str| format!("[package]\nname = \"{n}\"\nedition = \"2024\"\nrust-version = \"1.97\"\n");
        assert_eq!(run("Cargo.toml", &t("sync")), ["NL-RUST-001"]);
        assert_eq!(run("Cargo.toml", &t("zarish_sync")), ["NL-RUST-001"]);
        let r = run("Cargo.toml", &t("zarish-sync-rust"));
        assert!(r.contains(&"NL-RUST-002".to_string()));
        assert!(run("Cargo.toml", &t("xtask")).is_empty());
    }

    #[test]
    fn directory_mismatch_edition_and_msrv() {
        assert_eq!(run("crates/other/Cargo.toml", GOOD), ["NL-RUST-003"]);
        let t = "[package]\nname = \"zarish-sync\"\nedition = \"2021\"\n";
        let r = run("crates/zarish-sync/Cargo.toml", t);
        assert_eq!(r, ["NL-RUST-005", "NL-RUST-006"]);
    }

    #[test]
    fn virtual_workspace_is_ignored() {
        assert!(run("Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n").is_empty());
    }

    #[test]
    fn toolchain_file() {
        let cfg = Config::builtin().expect("cfg");
        assert!(check_toolchain_file(true, false, &cfg).is_some());
        assert!(check_toolchain_file(true, true, &cfg).is_none());
        assert!(check_toolchain_file(false, false, &cfg).is_none());
    }
}
