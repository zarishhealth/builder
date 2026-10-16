//! `zarish-naming-lint` command line.
//!
//! Exit codes: 0 = no violations that fail the run, 1 = violations, 2 = tool error.

use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand, ValueEnum};
use serde::Deserialize;
use zarish_naming_lint::{Config, Linter, Options, RULES, Report, to_sarif};

#[derive(Parser)]
#[command(name = "zarish-naming-lint", version, about)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Copy, Clone, ValueEnum)]
enum Format {
    Text,
    Json,
    Sarif,
}

#[derive(Subcommand)]
enum Command {
    /// Check one or more repository checkouts.
    Check {
        /// Path to a repository checkout (repeatable). The directory name is the repository name
        /// unless --name is given.
        #[arg(long = "repo", required = true)]
        repos: Vec<PathBuf>,
        /// Repository name on GitHub (only with a single --repo).
        #[arg(long)]
        name: Option<String>,
        /// Path to policies/naming.toml. Default: the policies compiled into this binary.
        #[arg(long)]
        config: Option<PathBuf>,
        #[arg(long, value_enum, default_value = "text")]
        format: Format,
        /// Write the report to a file instead of standard output.
        #[arg(long)]
        output: Option<PathBuf>,
        /// Also check branch and tag names from the checkout's git refs.
        #[arg(long)]
        git_refs: bool,
        /// Exit with 1 on warnings too.
        #[arg(long)]
        deny_warnings: bool,
    },
    /// Print the rule catalogue.
    Rules,
    /// Print repository names from policies/repositories.toml as a JSON array (for CI matrices).
    ListRepositories {
        #[arg(long, default_value = "policies/repositories.toml")]
        file: PathBuf,
    },
}

#[derive(Deserialize)]
struct RepositoryList {
    repositories: Vec<String>,
}

fn run() -> Result<ExitCode, String> {
    match Cli::parse().command {
        Command::Rules => {
            for (id, text) in RULES {
                println!("{id}  {text}");
            }
            Ok(ExitCode::SUCCESS)
        }
        Command::ListRepositories { file } => {
            let text = fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            let list: RepositoryList = toml::from_str(&text).map_err(|e| format!("{}: {e}", file.display()))?;
            println!(
                "{}",
                serde_json::to_string(&list.repositories).map_err(|e| e.to_string())?
            );
            Ok(ExitCode::SUCCESS)
        }
        Command::Check {
            repos,
            name,
            config,
            format,
            output,
            git_refs,
            deny_warnings,
        } => {
            if name.is_some() && repos.len() != 1 {
                return Err("--name needs exactly one --repo".to_string());
            }
            let config = match config {
                Some(p) => Config::load(&p).map_err(|e| e.to_string())?,
                None => Config::builtin().map_err(|e| e.to_string())?,
            };
            let linter = Linter::new(config).map_err(|e| e.to_string())?;
            let options = Options { git_refs };

            let mut reports: Vec<Report> = Vec::new();
            for repo in &repos {
                let canonical = fs::canonicalize(repo).map_err(|e| format!("{}: {e}", repo.display()))?;
                let repo_name = name.clone().unwrap_or_else(|| {
                    canonical
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_default()
                });
                reports.push(
                    linter
                        .lint_repository(&canonical, &repo_name, &options)
                        .map_err(|e| e.to_string())?,
                );
            }

            let rendered = match format {
                Format::Text => reports.iter().map(Report::to_text).collect::<Vec<_>>().join("\n"),
                Format::Json => serde_json::to_string_pretty(&reports).map_err(|e| e.to_string())?,
                Format::Sarif => serde_json::to_string_pretty(&to_sarif(&reports)).map_err(|e| e.to_string())?,
            };
            match output {
                Some(path) => fs::write(&path, rendered + "\n").map_err(|e| format!("{}: {e}", path.display()))?,
                None => println!("{rendered}"),
            }

            let errors: usize = reports.iter().map(Report::error_count).sum();
            let warnings: usize = reports.iter().map(Report::warning_count).sum();
            let failed = errors > 0 || (deny_warnings && warnings > 0);
            Ok(if failed { ExitCode::from(1) } else { ExitCode::SUCCESS })
        }
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(message) => {
            eprintln!("zarish-naming-lint: {message}");
            ExitCode::from(2)
        }
    }
}
