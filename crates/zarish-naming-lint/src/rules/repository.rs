//! BLUEPRINT.md 4.1: repository names.

use crate::config::{Compiled, Config};
use crate::report::Violation;

pub fn check(name: &str, cfg: &Config, c: &Compiled) -> Vec<Violation> {
    let rules = &cfg.naming.repository;
    if cfg.exceptions.repositories.iter().any(|r| r == name) {
        return Vec::new();
    }
    let mut out = Vec::new();
    let path = name.to_string();

    if !c.repo.is_match(name) {
        out.push(
            Violation::error(
                "NL-REPO-001",
                &path,
                "repository name must be lowercase a-z, 0-9 and hyphens (no uppercase, underscores, dots or spaces)",
            )
            .with_hint("repositories are URL segments on GitHub Pages and cannot be renamed later"),
        );
    }
    if name.chars().count() > rules.max_length {
        out.push(Violation::error(
            "NL-REPO-002",
            &path,
            format!("repository name is longer than {} characters", rules.max_length),
        ));
    }
    let lowered = name.to_ascii_lowercase();
    if let Some(word) = lowered
        .split('-')
        .find(|w| rules.forbidden_words.iter().any(|f| f == w))
    {
        out.push(Violation::error(
            "NL-REPO-003",
            &path,
            format!("repository name must not contain the word `{word}`"),
        ));
    }
    if lowered.starts_with(&rules.forbidden_prefix) {
        out.push(
            Violation::error(
                "NL-REPO-004",
                &path,
                "repository name must not repeat the organization name",
            )
            .with_hint(format!("use `{}`", lowered.trim_start_matches(&rules.forbidden_prefix))),
        );
    }
    if name.starts_with(&rules.distro_prefix) && name != rules.distro_template_name && !c.repo_distro.is_match(name) {
        out.push(
            Violation::error(
                "NL-REPO-005",
                &path,
                "site distribution repositories are named distro-<country>-<place>[-<nn>]",
            )
            .with_hint("example: distro-bd-coxs-bazar-01"),
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(name: &str) -> Vec<String> {
        let cfg = Config::builtin().expect("cfg");
        let c = Compiled::new(&cfg).expect("compiled");
        check(name, &cfg, &c).into_iter().map(|v| v.rule).collect()
    }

    #[test]
    fn accepts_blueprint_names() {
        for n in [
            "core",
            "app",
            "docs",
            "builder",
            "distro-template",
            "distro-bd-coxs-bazar-01",
            ".github",
            "zarishhealth.github.io",
        ] {
            assert!(run(n).is_empty(), "{n} should pass");
        }
    }

    #[test]
    fn rejects_uppercase_org_prefix_and_language_words() {
        assert_eq!(run("ZarishHealth-builder"), ["NL-REPO-001", "NL-REPO-004"]);
        assert!(run("core-rust").contains(&"NL-REPO-003".to_string()));
        assert!(run("my_repo").contains(&"NL-REPO-001".to_string()));
        assert!(run("repo-core").contains(&"NL-REPO-003".to_string()));
    }

    #[test]
    fn rejects_long_names_and_bad_distro() {
        assert!(run("a-very-long-repository-name-over-limit").contains(&"NL-REPO-002".to_string()));
        assert_eq!(run("distro-coxs-bazar"), ["NL-REPO-005"]);
    }
}
