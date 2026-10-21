//! Configuration: `policies/naming.toml` plus `policies/allowed-exceptions.toml`.

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use globset::{Glob, GlobSet, GlobSetBuilder};
use regex::Regex;
use serde::Deserialize;
use thiserror::Error;

const BUILTIN_NAMING: &str = include_str!("../../../policies/naming.toml");
const BUILTIN_EXCEPTIONS: &str = include_str!("../../../policies/allowed-exceptions.toml");

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("cannot read {path}: {source}")]
    Read { path: String, source: std::io::Error },
    #[error("invalid TOML in {path}: {source}")]
    Parse { path: String, source: toml::de::Error },
    #[error("invalid regular expression for `{key}`: {source}")]
    Regex { key: String, source: regex::Error },
    #[error("invalid glob `{glob}`: {source}")]
    Glob { glob: String, source: globset::Error },
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RepositoryRules {
    pub pattern: String,
    pub max_length: usize,
    pub forbidden_words: Vec<String>,
    pub forbidden_prefix: String,
    pub distro_prefix: String,
    pub distro_template_name: String,
    pub distro_pattern: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BranchRules {
    pub patterns: Vec<String>,
    pub allowed_prefixes: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TagRules {
    pub patterns: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DirectoryRules {
    pub pattern: String,
    pub max_depth: usize,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileRules {
    pub kebab: String,
    pub dotfile: String,
    pub rust_source: String,
    pub proto: String,
    pub sql_migration: String,
    pub migration_dirs: Vec<String>,
    pub adr: String,
    pub adr_dirs: Vec<String>,
    pub mcp_tool_schema: String,
    pub mcp_schema_dirs: Vec<String>,
    pub translation: String,
    pub translation_base_kebab: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RustRules {
    pub package: String,
    pub forbidden_suffixes: Vec<String>,
    pub edition: String,
    pub require_toolchain_file: bool,
    pub require_rust_version: bool,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UrlRules {
    pub segment: String,
    pub path_param: String,
    pub query_param: String,
    pub max_depth: usize,
    pub version_prefix: String,
    pub version_prefix_root: String,
    pub exempt_prefixes: Vec<String>,
    pub verb_words: Vec<String>,
    pub personal_data_words: Vec<String>,
    pub openapi_globs: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NamingFile {
    pub version: u32,
    pub exceptions_file: Option<String>,
    pub repository: RepositoryRules,
    pub branch: BranchRules,
    pub tag: TagRules,
    pub directory: DirectoryRules,
    pub file: FileRules,
    pub rust: RustRules,
    pub url: UrlRules,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Exceptions {
    pub repositories: Vec<String>,
    pub directories: Vec<String>,
    pub conventional_files: Vec<String>,
    pub tool_files: Vec<String>,
    pub skip_globs: Vec<String>,
    pub ignore_dirs: Vec<String>,
    pub packages: Vec<String>,
}

/// Parsed policy files.
#[derive(Debug, Clone)]
pub struct Config {
    pub naming: NamingFile,
    pub exceptions: Exceptions,
}

fn parse<T: for<'de> Deserialize<'de>>(text: &str, origin: &str) -> Result<T, ConfigError> {
    toml::from_str(text).map_err(|source| ConfigError::Parse {
        path: origin.to_string(),
        source,
    })
}

impl Config {
    /// The policies compiled into the binary (the files in `policies/` at build time).
    pub fn builtin() -> Result<Self, ConfigError> {
        Ok(Self {
            naming: parse(BUILTIN_NAMING, "built-in naming.toml")?,
            exceptions: parse(BUILTIN_EXCEPTIONS, "built-in allowed-exceptions.toml")?,
        })
    }

    /// Load `naming.toml`; its `exceptions_file` is resolved next to it.
    pub fn load(naming_path: &Path) -> Result<Self, ConfigError> {
        let read = |p: &Path| {
            fs::read_to_string(p).map_err(|source| ConfigError::Read {
                path: p.display().to_string(),
                source,
            })
        };
        let naming_text = read(naming_path)?;
        let naming: NamingFile = parse(&naming_text, &naming_path.display().to_string())?;
        let exceptions = match &naming.exceptions_file {
            Some(rel) => {
                let path = naming_path.parent().unwrap_or(Path::new(".")).join(rel);
                parse(&read(&path)?, &path.display().to_string())?
            }
            None => parse(BUILTIN_EXCEPTIONS, "built-in allowed-exceptions.toml")?,
        };
        Ok(Self { naming, exceptions })
    }
}

/// Regular expressions and glob sets compiled once per run.
#[derive(Debug)]
pub struct Compiled {
    pub repo: Regex,
    pub repo_distro: Regex,
    pub branches: Vec<Regex>,
    pub tags: Vec<Regex>,
    pub dir: Regex,
    pub file_kebab: Regex,
    pub file_dotfile: Regex,
    pub file_rust: Regex,
    pub file_proto: Regex,
    pub file_sql: Regex,
    pub file_adr: Regex,
    pub file_mcp_schema: Regex,
    pub file_translation: Regex,
    pub file_translation_base: Regex,
    pub rust_package: Regex,
    pub url_segment: Regex,
    pub url_path_param: Regex,
    pub url_query_param: Regex,
    pub url_version: Regex,
    pub skip: GlobSet,
    pub openapi: GlobSet,
    pub ignore_dirs: HashSet<String>,
    pub exempt_dirs: HashSet<String>,
    pub conventional: HashSet<String>,
    pub conventional_stems: HashSet<String>,
    pub tool_files: HashSet<String>,
}

fn rx(key: &str, pattern: &str) -> Result<Regex, ConfigError> {
    Regex::new(pattern).map_err(|source| ConfigError::Regex {
        key: key.to_string(),
        source,
    })
}

fn rx_list(key: &str, patterns: &[String]) -> Result<Vec<Regex>, ConfigError> {
    patterns.iter().map(|p| rx(key, p)).collect()
}

fn globs(items: &[String]) -> Result<GlobSet, ConfigError> {
    let mut builder = GlobSetBuilder::new();
    for g in items {
        let glob = Glob::new(g).map_err(|source| ConfigError::Glob {
            glob: g.clone(),
            source,
        })?;
        builder.add(glob);
    }
    builder.build().map_err(|source| ConfigError::Glob {
        glob: items.join(", "),
        source,
    })
}

impl Compiled {
    pub fn new(cfg: &Config) -> Result<Self, ConfigError> {
        let n = &cfg.naming;
        let e = &cfg.exceptions;
        let stems = e
            .conventional_files
            .iter()
            .map(|f| f.split('.').next().unwrap_or(f).to_string())
            .collect();
        Ok(Self {
            repo: rx("repository.pattern", &n.repository.pattern)?,
            repo_distro: rx("repository.distro_pattern", &n.repository.distro_pattern)?,
            branches: rx_list("branch.patterns", &n.branch.patterns)?,
            tags: rx_list("tag.patterns", &n.tag.patterns)?,
            dir: rx("directory.pattern", &n.directory.pattern)?,
            file_kebab: rx("file.kebab", &n.file.kebab)?,
            file_dotfile: rx("file.dotfile", &n.file.dotfile)?,
            file_rust: rx("file.rust_source", &n.file.rust_source)?,
            file_proto: rx("file.proto", &n.file.proto)?,
            file_sql: rx("file.sql_migration", &n.file.sql_migration)?,
            file_adr: rx("file.adr", &n.file.adr)?,
            file_mcp_schema: rx("file.mcp_tool_schema", &n.file.mcp_tool_schema)?,
            file_translation: rx("file.translation", &n.file.translation)?,
            file_translation_base: rx("file.translation_base_kebab", &n.file.translation_base_kebab)?,
            rust_package: rx("rust.package", &n.rust.package)?,
            url_segment: rx("url.segment", &n.url.segment)?,
            url_path_param: rx("url.path_param", &n.url.path_param)?,
            url_query_param: rx("url.query_param", &n.url.query_param)?,
            url_version: rx("url.version_prefix", &n.url.version_prefix)?,
            skip: globs(&e.skip_globs)?,
            openapi: globs(&n.url.openapi_globs)?,
            ignore_dirs: e.ignore_dirs.iter().cloned().collect(),
            exempt_dirs: e.directories.iter().cloned().collect(),
            conventional: e.conventional_files.iter().cloned().collect(),
            conventional_stems: stems,
            tool_files: e.tool_files.iter().cloned().collect(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_policies_parse_and_compile() {
        let cfg = Config::builtin().expect("builtin config");
        assert_eq!(cfg.naming.version, 1);
        Compiled::new(&cfg).expect("compiled");
    }

    #[test]
    fn unknown_keys_are_rejected() {
        let bad = BUILTIN_EXCEPTIONS.to_string() + "\nsurprise = 1\n";
        let r: Result<Exceptions, _> = parse(&bad, "test");
        assert!(r.is_err());
    }
}
