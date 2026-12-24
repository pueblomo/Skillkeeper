//! Minimal HTTP entry point for Skillkeeper. Learning and identity modules are added separately.

use axum::{
    Json, Router,
    http::{HeaderName, HeaderValue, header},
    response::IntoResponse,
    routing::get,
};
use serde::Serialize;
use std::{
    io,
    net::{AddrParseError, SocketAddr},
    path::{Path, PathBuf},
};
use tower_http::{
    services::{ServeDir, ServeFile},
    set_header::SetResponseHeaderLayer,
};

pub const DEFAULT_BIND: &str = "127.0.0.1:8080";
pub const DEFAULT_STATIC_DIR: &str = "../frontend/dist";

/// The bind address is loopback-only unless explicitly configured otherwise.
#[derive(Debug, PartialEq, Eq)]
pub struct Config {
    pub bind: SocketAddr,
    pub static_dir: PathBuf,
}

impl Config {
    pub fn new(bind: Option<&str>, static_dir: Option<PathBuf>) -> Result<Self, AddrParseError> {
        Ok(Self {
            bind: bind.unwrap_or(DEFAULT_BIND).parse()?,
            static_dir: static_dir.unwrap_or_else(|| PathBuf::from(DEFAULT_STATIC_DIR)),
        })
    }
}

#[derive(Serialize)]
struct Health {
    status: &'static str,
}

async fn health() -> impl IntoResponse {
    (
        [(header::CACHE_CONTROL, "no-store")],
        Json(Health { status: "ok" }),
    )
}

/// Build the HTTP service. Only the compiled index and assets are served, not the data volume.
/// Missing frontend builds are a startup error instead of a misleading healthy deployment.
pub fn app(static_dir: &Path) -> io::Result<Router> {
    let index = static_dir.join("index.html");
    let metadata = index.metadata()?;
    if !metadata.is_file() || metadata.len() == 0 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "frontend index must be a non-empty file",
        ));
    }

    Ok(Router::new()
        .route("/health", get(health))
        .route_service("/", ServeFile::new(index))
        .nest_service("/assets", ServeDir::new(static_dir.join("assets")))
        .layer(SetResponseHeaderLayer::if_not_present(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::if_not_present(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(
                "default-src 'self'; base-uri 'none'; frame-ancestors 'none'; object-src 'none'; form-action 'self'",
            ),
        ))
        .layer(SetResponseHeaderLayer::if_not_present(
            HeaderName::from_static("referrer-policy"),
            HeaderValue::from_static("no-referrer"),
        )))
}
