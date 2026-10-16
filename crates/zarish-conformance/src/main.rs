//! `zarish-conformance` command line.
//!
//! Exit codes: 0 = no failures, 1 = at least one failure, 2 = tool error.

use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use clap::{Parser, ValueEnum};
use time::OffsetDateTime;
use zarish_conformance::{LiveHttp, Target, run_all};

#[derive(Copy, Clone, ValueEnum)]
enum Format {
    Text,
    Json,
}

#[derive(Parser)]
#[command(name = "zarish-conformance", version, about)]
struct Cli {
    /// Origin of the server under test, for example http://localhost:8080
    #[arg(long, env = "ZARISH_API_ORIGIN")]
    base_url: String,
    #[arg(long, default_value = "/fhir")]
    fhir_base: String,
    #[arg(long, default_value = "/mcp")]
    mcp_path: String,
    /// MCP server card path (not standardised yet; a 404 is reported as skip).
    #[arg(long)]
    mcp_card_path: Option<String>,
    #[arg(long, default_value_t = 10)]
    timeout_seconds: u64,
    #[arg(long, value_enum, default_value = "text")]
    format: Format,
    /// Write the report to a file instead of standard output.
    #[arg(long)]
    output: Option<PathBuf>,
    /// Exit with 1 on warnings too.
    #[arg(long)]
    deny_warnings: bool,
}

fn run() -> Result<ExitCode, String> {
    let cli = Cli::parse();
    let mut target = Target::new(&cli.base_url);
    target.fhir_base = cli.fhir_base;
    target.mcp_path = cli.mcp_path.clone();
    target.protected_resource_path = cli.mcp_path;
    if let Some(p) = cli.mcp_card_path {
        target.mcp_card_path = p;
    }
    let http = LiveHttp::new(&target.base_url, Duration::from_secs(cli.timeout_seconds));
    let report = run_all(&http, &target, OffsetDateTime::now_utc());

    let rendered = match cli.format {
        Format::Text => report.to_text(),
        Format::Json => serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?,
    };
    match &cli.output {
        Some(path) => fs::write(path, rendered).map_err(|e| format!("{}: {e}", path.display()))?,
        None => println!("{rendered}"),
    }
    let warned = report.count(zarish_conformance::Status::Warn) > 0;
    Ok(if report.failed() || (cli.deny_warnings && warned) {
        ExitCode::from(1)
    } else {
        ExitCode::SUCCESS
    })
}

fn main() -> ExitCode {
    match run() {
        Ok(code) => code,
        Err(message) => {
            eprintln!("zarish-conformance: {message}");
            ExitCode::from(2)
        }
    }
}
