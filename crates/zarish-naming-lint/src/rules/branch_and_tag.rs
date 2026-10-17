//! BLUEPRINT.md 4.2: branch and tag names.

use std::path::Path;
use std::process::Command;

use crate::config::{Compiled, Config};
use crate::report::Violation;

pub fn check_branch(name: &str, cfg: &Config, c: &Compiled) -> Option<Violation> {
    if c.branches.iter().any(|r| r.is_match(name))
        || cfg
            .naming
            .branch
            .allowed_prefixes
            .iter()
            .any(|p| name.starts_with(p.as_str()))
    {
        return None;
    }
    Some(
        Violation::error(
            "NL-REF-001",
            format!("refs/heads/{name}"),
            format!("branch `{name}` does not follow the branch naming rules"),
        )
        .with_hint("main, release/<major>.<minor>, or <feat|fix|docs|chore|refactor|test>/<slug> (an issue number may prefix the slug)"),
    )
}

pub fn check_tag(name: &str, c: &Compiled) -> Option<Violation> {
    if c.tags.iter().any(|r| r.is_match(name)) {
        return None;
    }
    Some(
        Violation::error(
            "NL-REF-002",
            format!("refs/tags/{name}"),
            format!("tag `{name}` is not v<semver> or zarish-<crate>-v<semver>"),
        )
        .with_hint("examples: v1.4.0, v1.0.0-rc.1, zarish-sync-v0.3.1"),
    )
}

/// Check ref names given as full ref paths (`refs/heads/x`, `refs/tags/x`, `refs/remotes/origin/x`).
pub fn check_refs(refs: &[String], cfg: &Config, c: &Compiled) -> Vec<Violation> {
    let mut out = Vec::new();
    for r in refs {
        if let Some(name) = r.strip_prefix("refs/heads/") {
            out.extend(check_branch(name, cfg, c));
        } else if let Some(name) = r.strip_prefix("refs/remotes/origin/") {
            if name != "HEAD" {
                out.extend(check_branch(name, cfg, c));
            }
        } else if let Some(name) = r.strip_prefix("refs/tags/") {
            out.extend(check_tag(name, c));
        }
    }
    out
}

/// Read ref names from a git checkout. Returns an empty list when `root` is not a repository.
pub fn read_git_refs(root: &Path) -> Vec<String> {
    let output = Command::new("git")
        .arg("-C")
        .arg(root)
        .args([
            "for-each-ref",
            "--format=%(refname)",
            "refs/heads",
            "refs/tags",
            "refs/remotes/origin",
        ])
        .output();
    match output {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).lines().map(str::to_string).collect(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (Config, Compiled) {
        let cfg = Config::builtin().expect("cfg");
        let c = Compiled::new(&cfg).expect("compiled");
        (cfg, c)
    }

    #[test]
    fn branches() {
        let (cfg, c) = setup();
        for ok in [
            "main",
            "feat/142-sync-conflict-queue",
            "fix/7-typo",
            "feat/sync",
            "chore/m-01-rename-builder",
            "release/1.2",
            "dependabot/cargo/serde-1.0.200",
        ] {
            assert!(check_branch(ok, &cfg, &c).is_none(), "{ok}");
        }
        for bad in [
            "master",
            "Feature/x",
            "feat/",
            "feat/Sync",
            "feat/12_sync",
            "release/v1",
            "feat/12-Sync",
        ] {
            assert!(check_branch(bad, &cfg, &c).is_some(), "{bad}");
        }
    }

    #[test]
    fn tags() {
        let (_, c) = setup();
        for ok in ["v1.4.0", "v1.0.0-rc.1", "zarish-sync-v0.3.1", "v2.0.0+build.5"] {
            assert!(check_tag(ok, &c).is_none(), "{ok}");
        }
        for bad in ["1.4.0", "v1.4", "v01.2.3", "sync-v1.0.0", "release-1"] {
            assert!(check_tag(bad, &c).is_some(), "{bad}");
        }
    }

    #[test]
    fn full_ref_paths() {
        let (cfg, c) = setup();
        let refs = vec![
            "refs/heads/main".to_string(),
            "refs/heads/Bad".to_string(),
            "refs/remotes/origin/HEAD".to_string(),
            "refs/tags/v1.0.0".to_string(),
            "refs/tags/latest".to_string(),
        ];
        let v = check_refs(&refs, &cfg, &c);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].rule, "NL-REF-001");
        assert_eq!(v[1].rule, "NL-REF-002");
    }
}
