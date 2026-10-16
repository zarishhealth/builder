//! Minimal HTTP abstraction so every check can run against a live server or a mock.

use std::time::Duration;

use serde_json::Value;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum HttpError {
    #[error("request to {url} failed: {message}")]
    Transport { url: String, message: String },
    #[error("no mock route for {method} {path}")]
    NoRoute { method: String, path: String },
    #[error("unsupported method {0}")]
    Method(String),
}

/// A request relative to the server origin (`path` starts with `/` and may carry a query).
#[derive(Debug, Clone)]
pub struct Request {
    pub method: String,
    pub path: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
}

impl Request {
    pub fn new(method: &str, path: &str) -> Self {
        Self {
            method: method.to_ascii_uppercase(),
            path: path.to_string(),
            headers: Vec::new(),
            body: None,
        }
    }

    pub fn get(path: &str) -> Self {
        Self::new("GET", path)
    }

    #[must_use]
    pub fn header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.to_string(), value.to_string()));
        self
    }

    #[must_use]
    pub fn json(mut self, body: &Value) -> Self {
        self.body = Some(body.to_string().into_bytes());
        self.header("Content-Type", "application/json")
    }

    /// JSON body with an explicit media type, for example `application/fhir+json`.
    #[must_use]
    pub fn json_as(mut self, body: &Value, media_type: &str) -> Self {
        self.body = Some(body.to_string().into_bytes());
        self.header("Content-Type", media_type)
    }

    #[must_use]
    pub fn bearer(self, token: Option<&str>) -> Self {
        match token {
            Some(t) => self.header("Authorization", &format!("Bearer {t}")),
            None => self,
        }
    }
}

/// A response with lower-cased header names.
#[derive(Debug, Clone, Default)]
pub struct Response {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Response {
    pub fn new(status: u16) -> Self {
        Self {
            status,
            ..Self::default()
        }
    }

    #[must_use]
    pub fn with_header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.to_ascii_lowercase(), value.to_string()));
        self
    }

    #[must_use]
    pub fn with_body(mut self, body: impl Into<Vec<u8>>) -> Self {
        self.body = body.into();
        self
    }

    #[must_use]
    pub fn with_json(self, media_type: &str, body: &Value) -> Self {
        self.with_header("content-type", media_type).with_body(body.to_string())
    }

    /// First header value with this name (case-insensitive).
    pub fn header(&self, name: &str) -> Option<&str> {
        let name = name.to_ascii_lowercase();
        self.headers.iter().find(|(k, _)| *k == name).map(|(_, v)| v.as_str())
    }

    /// All header values with this name.
    pub fn header_all(&self, name: &str) -> Vec<&str> {
        let name = name.to_ascii_lowercase();
        self.headers
            .iter()
            .filter(|(k, _)| *k == name)
            .map(|(_, v)| v.as_str())
            .collect()
    }

    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).to_string()
    }

    pub fn json(&self) -> Result<Value, serde_json::Error> {
        serde_json::from_slice(&self.body)
    }

    /// Media type without parameters, lower-case.
    pub fn media_type(&self) -> Option<String> {
        self.header("content-type")
            .map(|v| v.split(';').next().unwrap_or("").trim().to_ascii_lowercase())
    }

    /// A parameter of the `Content-Type` header, e.g. `charset` or `profile`.
    pub fn content_type_param(&self, param: &str) -> Option<String> {
        let ct = self.header("content-type")?;
        ct.split(';').skip(1).find_map(|p| {
            let (k, v) = p.split_once('=')?;
            (k.trim().eq_ignore_ascii_case(param)).then(|| v.trim().trim_matches('"').to_string())
        })
    }
}

/// Anything that can answer a request.
pub trait Http {
    fn send(&self, request: &Request) -> Result<Response, HttpError>;

    fn get(&self, path: &str) -> Result<Response, HttpError> {
        self.send(&Request::get(path))
    }
}

/// Live client built on `ureq`. Does not follow redirects and does not treat 4xx/5xx as errors.
#[derive(Debug)]
pub struct LiveHttp {
    base: String,
    agent: ureq::Agent,
}

impl LiveHttp {
    /// `base` is the origin, for example `http://localhost:8080` (no trailing slash needed).
    pub fn new(base: &str, timeout: Duration) -> Self {
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .http_status_as_error(false)
            .max_redirects(0)
            .max_redirects_will_error(false)
            .timeout_global(Some(timeout))
            .build()
            .into();
        Self {
            base: base.trim_end_matches('/').to_string(),
            agent,
        }
    }

    pub fn base(&self) -> &str {
        &self.base
    }
}

impl Http for LiveHttp {
    fn send(&self, request: &Request) -> Result<Response, HttpError> {
        let url = format!("{}{}", self.base, request.path);
        let transport = |e: ureq::Error| HttpError::Transport {
            url: url.clone(),
            message: e.to_string(),
        };
        let body = request.body.clone().unwrap_or_default();
        let mut response = match request.method.as_str() {
            "GET" | "HEAD" | "DELETE" | "OPTIONS" => {
                macro_rules! without_body {
                    ($builder:expr) => {{
                        let mut b = $builder;
                        for (k, v) in &request.headers {
                            b = b.header(k, v);
                        }
                        b.call().map_err(transport)?
                    }};
                }
                match request.method.as_str() {
                    "GET" => without_body!(self.agent.get(&url)),
                    "HEAD" => without_body!(self.agent.head(&url)),
                    "DELETE" => without_body!(self.agent.delete(&url)),
                    _ => without_body!(self.agent.options(&url)),
                }
            }
            "POST" | "PUT" | "PATCH" => {
                macro_rules! with_body {
                    ($builder:expr) => {{
                        let mut b = $builder;
                        for (k, v) in &request.headers {
                            b = b.header(k, v);
                        }
                        b.send(&body[..]).map_err(transport)?
                    }};
                }
                match request.method.as_str() {
                    "POST" => with_body!(self.agent.post(&url)),
                    "PUT" => with_body!(self.agent.put(&url)),
                    _ => with_body!(self.agent.patch(&url)),
                }
            }
            other => return Err(HttpError::Method(other.to_string())),
        };
        let status = response.status().as_u16();
        let headers = response
            .headers()
            .iter()
            .map(|(k, v)| {
                (
                    k.as_str().to_ascii_lowercase(),
                    String::from_utf8_lossy(v.as_bytes()).to_string(),
                )
            })
            .collect();
        let body = response.body_mut().read_to_vec().map_err(transport)?;
        Ok(Response { status, headers, body })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread;

    #[test]
    fn response_helpers() {
        let r = Response::new(200)
            .with_header(
                "Content-Type",
                "Application/Linkset+JSON; profile=\"https://example.test/p\"; charset=utf-8",
            )
            .with_header("Link", "<a>; rel=\"x\"")
            .with_header("link", "<b>; rel=\"y\"");
        assert_eq!(r.media_type().as_deref(), Some("application/linkset+json"));
        assert_eq!(
            r.content_type_param("profile").as_deref(),
            Some("https://example.test/p")
        );
        assert_eq!(r.content_type_param("charset").as_deref(), Some("utf-8"));
        assert_eq!(r.header_all("LINK").len(), 2);
        assert!(r.header("missing").is_none());
    }

    #[test]
    fn request_builders() {
        let r = Request::new("post", "/x").json(&json!({"a": 1})).bearer(Some("t"));
        assert_eq!(r.method, "POST");
        assert!(r.headers.iter().any(|(k, v)| k == "Authorization" && v == "Bearer t"));
        assert_eq!(r.body.as_deref(), Some(&b"{\"a\":1}"[..]));
    }

    /// One-shot HTTP server on localhost to prove the live client end to end.
    fn serve_once(reply: &'static str) -> (u16, thread::JoinHandle<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = listener.local_addr().expect("addr").port();
        let handle = thread::spawn(move || {
            let (mut stream, _) = listener.accept().expect("accept");
            // Read until the headers and the whole body (Content-Length) have arrived; a client may
            // send them in separate TCP segments.
            let mut data: Vec<u8> = Vec::new();
            let mut buf = [0u8; 4096];
            loop {
                let n = stream.read(&mut buf).expect("read");
                data.extend_from_slice(&buf[..n]);
                let text = String::from_utf8_lossy(&data).to_string();
                if let Some(end) = text.find("\r\n\r\n") {
                    let wanted = text[..end]
                        .lines()
                        .find_map(|l| {
                            let (k, v) = l.split_once(':')?;
                            k.trim()
                                .eq_ignore_ascii_case("content-length")
                                .then(|| v.trim().parse::<usize>().ok())?
                        })
                        .unwrap_or(0);
                    if data.len() >= end + 4 + wanted {
                        break;
                    }
                }
                if n == 0 {
                    break;
                }
            }
            let received = String::from_utf8_lossy(&data).to_string();
            stream.write_all(reply.as_bytes()).expect("write");
            received
        });
        (port, handle)
    }

    #[test]
    fn live_client_get_returns_non_2xx_without_error() {
        let (port, handle) = serve_once(
            "HTTP/1.1 404 Not Found\r\nContent-Type: application/problem+json\r\nContent-Length: 15\r\nConnection: close\r\n\r\n{\"status\":404}\n",
        );
        let http = LiveHttp::new(&format!("http://127.0.0.1:{port}"), Duration::from_secs(5));
        let resp = http
            .send(&Request::get("/nope?x=1").header("Accept", "application/json"))
            .expect("response");
        assert_eq!(resp.status, 404);
        assert_eq!(resp.media_type().as_deref(), Some("application/problem+json"));
        assert_eq!(resp.json().expect("json")["status"], 404);
        let received = handle.join().expect("join");
        assert!(received.starts_with("GET /nope?x=1 HTTP/1.1"), "{received}");
        assert!(received.to_ascii_lowercase().contains("accept: application/json"));
    }

    #[test]
    fn live_client_post_sends_body_and_headers() {
        let (port, handle) =
            serve_once("HTTP/1.1 201 Created\r\nLocation: /api/v1/x\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        let http = LiveHttp::new(&format!("http://127.0.0.1:{port}/"), Duration::from_secs(5));
        let resp = http
            .send(
                &Request::new("POST", "/api/v1/x")
                    .json(&json!({"k": "v"}))
                    .header("Idempotency-Key", "abc"),
            )
            .expect("response");
        assert_eq!(resp.status, 201);
        assert_eq!(resp.header("location"), Some("/api/v1/x"));
        let received = handle.join().expect("join").to_ascii_lowercase();
        assert!(received.starts_with("post /api/v1/x http/1.1"), "{received}");
        assert!(received.contains("idempotency-key: abc"));
        assert!(received.contains("{\"k\":\"v\"}"));
    }

    #[test]
    fn live_client_reports_connection_errors() {
        let http = LiveHttp::new("http://127.0.0.1:1", Duration::from_secs(2));
        assert!(matches!(http.get("/"), Err(HttpError::Transport { .. })));
    }
}
