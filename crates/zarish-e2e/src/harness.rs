//! Shared test context: an HTTP client, an optional bearer token and fixture loading.

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use serde_json::Value;
use thiserror::Error;
use zarish_conformance::{Http, HttpError, LiveHttp, Request, Response};

#[derive(Debug, Error)]
pub enum HarnessError {
    #[error("fixture {path}: {message}")]
    Fixture { path: String, message: String },
}

pub struct Context {
    http: Box<dyn Http>,
    token: Option<String>,
}

impl std::fmt::Debug for Context {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Context")
            .field("token", &self.token.is_some())
            .finish_non_exhaustive()
    }
}

impl Context {
    pub fn new(http: Box<dyn Http>, token: Option<String>) -> Self {
        Self { http, token }
    }

    /// Build from `ZARISH_API_ORIGIN` and optional `ZARISH_E2E_TOKEN`. `None` when no origin is set.
    pub fn from_env() -> Option<Self> {
        let origin = std::env::var("ZARISH_API_ORIGIN").ok().filter(|v| !v.is_empty())?;
        let token = std::env::var("ZARISH_E2E_TOKEN").ok().filter(|v| !v.is_empty());
        Some(Self::new(
            Box::new(LiveHttp::new(&origin, Duration::from_secs(15))),
            token,
        ))
    }

    /// Send a request with the context's bearer token.
    pub fn send(&self, request: Request) -> Result<Response, HttpError> {
        self.http.send(&request.bearer(self.token.as_deref()))
    }

    /// Send a request with no credentials at all.
    pub fn send_anonymous(&self, request: Request) -> Result<Response, HttpError> {
        self.http.send(&request)
    }
}

/// Load a JSON fixture from the workspace `fixtures/` directory.
pub fn fixture(relative: &str) -> Result<Value, HarnessError> {
    let path: PathBuf = [env!("CARGO_MANIFEST_DIR"), "..", "..", "fixtures", relative]
        .iter()
        .collect();
    let text = fs::read_to_string(&path).map_err(|e| HarnessError::Fixture {
        path: relative.to_string(),
        message: e.to_string(),
    })?;
    serde_json::from_str(&text).map_err(|e| HarnessError::Fixture {
        path: relative.to_string(),
        message: e.to_string(),
    })
}
