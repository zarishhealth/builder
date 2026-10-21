//! BLUEPRINT.md 4.4: file names, plus 15 (one LICENSE file).

use std::collections::HashMap;

use crate::config::{Compiled, Config};
use crate::report::Violation;

/// Check one file. `rel` is the repository-relative path with `/` separators.
pub fn check(rel: &str, cfg: &Config, c: &Compiled) -> Vec<Violation> {
    if c.skip.is_match(rel) {
        return Vec::new();
    }
    let (parent_path, name) = match rel.rsplit_once('/') {
        Some((p, n)) => (p, n),
        None => ("", rel),
    };
    if c.conventional.contains(name) || c.tool_files.contains(name) {
        return Vec::new();
    }
    let parent = parent_path.rsplit('/').next().unwrap_or("");
    let in_dir = |dirs: &[String]| parent_path.split('/').any(|d| dirs.iter().any(|x| x == d));
    let ext = name.rsplit_once('.').map(|(_, e)| e).unwrap_or("");
    let f = &cfg.naming.file;

    // <name>.<bcp47>.md, e.g. CODE_OF_CONDUCT.bn.md
    if let Some(caps) = c.file_translation.captures(name) {
        let base = caps.name("base").map_or("", |m| m.as_str());
        if c.conventional_stems.contains(base) || c.file_translation_base.is_match(base) {
            return Vec::new();
        }
    }

    // MCP tool schemas are named after the tool, so they are snake_case (4.4, 10.1).
    let in_path = |dirs: &[String]| {
        dirs.iter()
            .any(|d| parent_path == d.as_str() || parent_path.ends_with(&format!("/{d}")))
    };
    if name.ends_with(".schema.json") && in_path(&f.mcp_schema_dirs) {
        if !c.file_mcp_schema.is_match(name) {
            return vec![
                Violation::error(
                    "NL-FILE-008",
                    rel,
                    "MCP tool schemas are <tool_name>.schema.json, snake_case after the tool name",
                )
                .with_hint("example: fhir_search_resources.schema.json"),
            ];
        }
        return Vec::new();
    }

    match ext {
        "rs" => {
            if !c.file_rust.is_match(name) {
                return vec![
                    Violation::error("NL-FILE-002", rel, "Rust source files are snake_case.rs")
                        .with_hint(format!("rename to {}", snake(name))),
                ];
            }
            return Vec::new();
        }
        "proto" => {
            if !c.file_proto.is_match(name) {
                return vec![Violation::error(
                    "NL-FILE-005",
                    rel,
                    "Protobuf files are snake_case.proto",
                )];
            }
            return Vec::new();
        }
        "sql" if in_dir(&f.migration_dirs) => {
            if !c.file_sql.is_match(name) {
                return vec![
                    Violation::error(
                        "NL-FILE-003",
                        rel,
                        "SQL migrations are <UTC-timestamp>_<snake_description>.sql",
                    )
                    .with_hint("example: 20261014093000_create_sync_log.sql"),
                ];
            }
            return Vec::new();
        }
        "md" if f.adr_dirs.iter().any(|d| d == parent) => {
            if !c.file_adr.is_match(name) {
                return vec![
                    Violation::error("NL-FILE-004", rel, "ADR and RFC documents are NNNN-<kebab-title>.md")
                        .with_hint("example: 0007-use-uuidv7.md"),
                ];
            }
            return Vec::new();
        }
        _ => {}
    }

    if name.starts_with('.') {
        if c.file_dotfile.is_match(name) {
            return Vec::new();
        }
        return vec![Violation::error(
            "NL-FILE-001",
            rel,
            format!("dotfile `{name}` must be lowercase kebab-case"),
        )];
    }
    if c.file_kebab.is_match(name) {
        return Vec::new();
    }
    if name.contains("..") || name.ends_with('.') || !name.contains('.') {
        return vec![Violation::error(
            "NL-FILE-001",
            rel,
            format!("`{name}` must be a kebab-case name with a lowercase extension"),
        )];
    }
    // Translation-looking file whose base is not acceptable.
    if c.file_translation.is_match(name) {
        return vec![Violation::error(
            "NL-FILE-006",
            rel,
            "translation files are <name>.<bcp47>.md with a kebab-case or conventional <name>",
        )];
    }
    vec![
        Violation::error(
            "NL-FILE-001",
            rel,
            format!("`{name}` must be lowercase kebab-case with a lowercase extension"),
        )
        .with_hint(format!("rename to {}", kebab(name))),
    ]
}

/// Files in one directory whose names differ only by case collide on case-insensitive disks.
pub fn check_case_collisions(dir_rel: &str, names: &[String]) -> Vec<Violation> {
    let mut seen: HashMap<String, &String> = HashMap::new();
    let mut out = Vec::new();
    for n in names {
        let key = n.to_lowercase();
        if let Some(first) = seen.get(&key) {
            let path = if dir_rel.is_empty() {
                n.clone()
            } else {
                format!("{dir_rel}/{n}")
            };
            out.push(Violation::error(
                "NL-FILE-007",
                path,
                format!("`{n}` and `{first}` differ only by letter case"),
            ));
        } else {
            seen.insert(key, n);
        }
    }
    out
}

/// Section 15: one LICENSE file at the root. `root_files` are the file names at the root.
pub fn check_license_files(root_files: &[String]) -> Vec<Violation> {
    let candidates: Vec<&String> = root_files
        .iter()
        .filter(|n| n.to_ascii_uppercase().starts_with("LICENSE"))
        .collect();
    if candidates.len() > 1 {
        let names = candidates.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ");
        return vec![
            Violation::error(
                "NL-LIC-001",
                "",
                format!("more than one licence file at the repository root: {names}"),
            )
            .with_hint("keep one LICENSE; put other licence texts under LICENSES/ (REUSE)"),
        ];
    }
    Vec::new()
}

fn kebab(name: &str) -> String {
    let (stem, ext) = match name.split_once('.') {
        Some((s, e)) => (s, format!(".{}", e.to_lowercase())),
        None => (name, String::new()),
    };
    let mut out = String::new();
    for (i, ch) in stem.chars().enumerate() {
        if ch.is_ascii_uppercase() && i > 0 && !out.ends_with('-') {
            out.push('-');
        }
        if ch == '_' || ch == ' ' {
            if !out.ends_with('-') {
                out.push('-');
            }
        } else {
            out.push(ch.to_ascii_lowercase());
        }
    }
    format!("{out}{ext}")
}

fn snake(name: &str) -> String {
    kebab(name).replace('-', "_")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(rel: &str) -> Vec<String> {
        let cfg = Config::builtin().expect("cfg");
        let c = Compiled::new(&cfg).expect("compiled");
        check(rel, &cfg, &c).into_iter().map(|v| v.rule).collect()
    }

    #[test]
    fn accepted_names() {
        for p in [
            "README.md",
            "docs/patient-registration-standards.md",
            "Cargo.toml",
            "crates/zarish-sync/src/conflict_queue.rs",
            "crates/zarish-sync/src/lib.rs",
            "migrations/sqlite/20261014093000_create_sync_log.sql",
            "proto/zarishhealth/sync/v1/sync.proto",
            "docs/adr/0007-use-uuidv7.md",
            "rfcs/text/0001-first-rfc.md",
            "CODE_OF_CONDUCT.bn.md",
            "docs/release-notes.pt-br.md",
            ".gitignore",
            ".nojekyll",
            ".github/workflows/ci.yml",
            ".github/workflows/reusable-rust-ci.yml",
            "api/json-schema/clinical-form.schema.json",
            "api/mcp/tools/fhir_search_resources.schema.json",
            "api/mcp/tools/terminology_lookup_code.schema.json",
            "releases/v1-4-0/SHA256SUMS",
            "releases/v1-4-0/sbom.cdx.json",
            "releases/v1-4-0/provenance.intoto.jsonl",
            "deploy/containers/server/Dockerfile",
            "LICENSES/Apache-2.0.txt",
            "input/resources/StructureDefinition-zarish-patient.json",
            "assets/brand/zarishhealth-logo-readme-512x512.png",
        ] {
            assert!(run(p).is_empty(), "{p} -> {:?}", run(p));
        }
    }

    #[test]
    fn rejected_names() {
        assert_eq!(run("docs/Patient_Registration.md"), ["NL-FILE-001"]);
        assert_eq!(run("docs/my file.md"), ["NL-FILE-001"]);
        assert_eq!(run("docs/notes"), ["NL-FILE-001"]);
        assert_eq!(run("scripts/Run.sh"), ["NL-FILE-001"]);
        assert_eq!(run("src/ConflictQueue.rs"), ["NL-FILE-002"]);
        assert_eq!(run("src/conflict-queue.rs"), ["NL-FILE-002"]);
        assert_eq!(run("proto/Sync.proto"), ["NL-FILE-005"]);
        assert_eq!(run("api/mcp/tools/fhir-search-resources.schema.json"), ["NL-FILE-008"]);
        assert_eq!(run("api/mcp/tools/fhir_search_resources.json"), ["NL-FILE-001"]);
        assert_eq!(run("migrations/001_init.sql"), ["NL-FILE-003"]);
        assert_eq!(run("docs/adr/7-use-uuidv7.md"), ["NL-FILE-004"]);
        assert_eq!(run("CODE_OF_CONDUCT_bn.md"), ["NL-FILE-001"]);
        assert_eq!(run("LICENSE_CODE"), ["NL-FILE-001"]);
        assert_eq!(run("LICENSE.md"), ["NL-FILE-001"]);
    }

    #[test]
    fn sql_outside_migrations_is_a_normal_file() {
        assert!(run("db/seed-data.sql").is_empty());
        assert_eq!(run("db/Seed_Data.sql"), ["NL-FILE-001"]);
    }

    #[test]
    fn case_collisions() {
        let v = check_case_collisions("docs", &["Notes.md".into(), "notes.md".into()]);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].rule, "NL-FILE-007");
        assert!(check_case_collisions("", &["a.md".into(), "b.md".into()]).is_empty());
    }

    #[test]
    fn multiple_license_files() {
        let v = check_license_files(&["LICENSE".into(), "LICENSE_CODE".into(), "README.md".into()]);
        assert_eq!(v.len(), 1);
        assert!(check_license_files(&["LICENSE".into()]).is_empty());
        assert!(check_license_files(&["README.md".into()]).is_empty());
    }

    #[test]
    fn rename_hints() {
        assert_eq!(kebab("Patient_Registration.md"), "patient-registration.md");
        assert_eq!(snake("ConflictQueue.rs"), "conflict_queue.rs");
    }
}
