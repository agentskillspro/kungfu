//! Embedded Web UI assets
//!
//! This module embeds the Vue.js frontend build output directly into the binary.
//! The assets are compressed at compile time and served at runtime.

use axum::{
    body::Body,
    http::{header, HeaderValue, StatusCode, Uri},
    response::Response,
};
use rust_embed::Embed;

/// Embedded web UI assets from the web-ui/dist directory
///
/// `allow_missing` lets a fresh clone build before the frontend has been
/// built; the server then serves a placeholder at /ui.
#[derive(Embed)]
#[folder = "web-ui/dist"]
#[allow_missing = true]
#[prefix = ""]
pub struct WebUiAssets;

/// Handler for serving embedded UI assets
pub async fn serve_embedded_ui(uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');

    // Strip the "ui/" prefix since assets are embedded without it
    let path = path.strip_prefix("ui/").unwrap_or(path);

    // If path is empty, serve index.html
    let path = if path.is_empty() { "index.html" } else { path };

    serve_asset(path)
}

/// Serve a specific asset, with SPA fallback to index.html
fn serve_asset(path: &str) -> Response {
    // Try to get the requested file
    if let Some(content) = WebUiAssets::get(path) {
        let mime = mime_guess::from_path(path).first_or_octet_stream();

        let mut response = Response::builder().status(StatusCode::OK).header(
            header::CONTENT_TYPE,
            HeaderValue::from_str(mime.as_ref()).unwrap(),
        );

        // Add cache headers for static assets
        if path.contains("/assets/") {
            response = response.header(
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=31536000, immutable"),
            );
        } else {
            response = response.header(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"));
        }

        return response
            .body(Body::from(content.data.into_owned()))
            .unwrap();
    }

    // For SPA routing: if file not found and not an API call or asset, serve index.html
    if !path.starts_with("v1/") && !path.starts_with("api/") && !path.contains('.') {
        if let Some(content) = WebUiAssets::get("index.html") {
            return Response::builder()
                .status(StatusCode::OK)
                .header(header::CONTENT_TYPE, HeaderValue::from_static("text/html"))
                .header(header::CACHE_CONTROL, HeaderValue::from_static("no-cache"))
                .body(Body::from(content.data.into_owned()))
                .unwrap();
        }
    }

    // 404 for everything else
    Response::builder()
        .status(StatusCode::NOT_FOUND)
        .body(Body::from("Not Found"))
        .unwrap()
}

/// Check if embedded UI assets are available
pub fn has_embedded_ui() -> bool {
    WebUiAssets::get("index.html").is_some()
}
