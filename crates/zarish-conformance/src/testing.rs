//! In-memory HTTP for tests: routes keyed by method and path.

use std::collections::HashMap;

use crate::http::{Http, HttpError, Request, Response};

#[derive(Debug, Default)]
pub struct MockHttp {
    routes: HashMap<(String, String), Response>,
}

impl MockHttp {
    pub fn new() -> Self {
        Self::default()
    }

    /// Add a route in place.
    pub fn route(&mut self, method: &str, path: &str, response: Response) {
        self.routes
            .insert((method.to_ascii_uppercase(), path.to_string()), response);
    }

    /// Builder form of [`MockHttp::route`].
    #[must_use]
    pub fn with_route(mut self, method: &str, path: &str, response: Response) -> Self {
        self.route(method, path, response);
        self
    }
}

impl Http for MockHttp {
    fn send(&self, request: &Request) -> Result<Response, HttpError> {
        self.routes
            .get(&(request.method.clone(), request.path.clone()))
            .cloned()
            .ok_or_else(|| HttpError::NoRoute {
                method: request.method.clone(),
                path: request.path.clone(),
            })
    }
}
