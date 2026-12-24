//! Hexagonal port abstracting native Windows WinHTTP (`ijad-win32::WinHttpClient`)
//! behind a pure-Rust interface so `ijad-net` remains `#![forbid(unsafe_code)]`.

use serde::{Deserialize, Serialize};

use crate::domain::error::CoreResult;

/// Default hard timeout for Host-Mediated HTTPS GET requests (10 seconds).
pub const DEFAULT_HTTP_TIMEOUT_MS: u64 = 10_000;

/// Default hard response body cap for Host-Mediated HTTPS GET requests (2 MiB).
pub const DEFAULT_MAX_HTTP_RESPONSE_BYTES: usize = 2 * 1024 * 1024;

/// Strictly read-only `HTTPS GET` request passed to [`HttpTransport`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HttpRequest {
    /// Target `https://` URL (validated by `ijad-net` before transport dispatch).
    pub url: String,
    /// Optional safe request headers (e.g., `If-None-Match`, `If-Modified-Since`, `Accept`).
    pub headers: Vec<(String, String)>,
    /// Request timeout in milliseconds.
    pub timeout_ms: u64,
    /// Hard upper bound on response body bytes.
    pub max_response_bytes: usize,
}

impl HttpRequest {
    /// Constructs a GET request with standard timeout (10 s) and 2 MiB body cap.
    #[must_use]
    pub fn get(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            headers: Vec::new(),
            timeout_ms: DEFAULT_HTTP_TIMEOUT_MS,
            max_response_bytes: DEFAULT_MAX_HTTP_RESPONSE_BYTES,
        }
    }

    /// Appends a request header and returns `self`.
    #[must_use]
    pub fn with_header(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }
}

/// Response returned by [`HttpTransport::get`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HttpResponse {
    /// HTTP status code (e.g., `200`, `304`, `404`).
    pub status_code: u16,
    /// Final URL after any redirects (re-validated against `allowed_domains` by `ijad-net`).
    pub final_url: String,
    /// Response headers as `(name, value)` pairs.
    pub headers: Vec<(String, String)>,
    /// Raw response body bytes.
    pub body: Vec<u8>,
}

impl HttpResponse {
    /// Looks up the first response header matching `name` (ASCII case-insensitive).
    #[must_use]
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

/// Hexagonal port abstracting native Windows WinHTTP (`ijad-win32::WinHttpClient`)
/// behind a pure-Rust interface so `ijad-net` remains `#![forbid(unsafe_code)]`.
pub trait HttpTransport: Send + Sync {
    /// Executes a read-only `HTTPS GET` request.
    fn get(&self, request: &HttpRequest) -> CoreResult<HttpResponse>;
}
