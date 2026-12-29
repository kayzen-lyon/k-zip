use crate::App;
use crate::routes::ApiError;
use axum::extract::{Request, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

/// Comparaison en temps constant : la durée ne révèle rien du jeton.
fn same(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Un site malveillant peut faire pointer son nom vers 127.0.0.1 : on exige donc que
/// l'en-tête `Host` désigne bien la machine.
fn is_local_host(headers: &HeaderMap) -> bool {
    let host = headers.get(header::HOST).and_then(|h| h.to_str().ok()).unwrap_or("");
    let name = host.rsplit_once(':').map_or(host, |(name, _)| name);
    matches!(name, "127.0.0.1" | "localhost")
}

pub async fn check(State(app): State<App>, request: Request, next: Next) -> Response {
    let headers = request.headers();
    if !is_local_host(headers) || headers.contains_key(header::ORIGIN) {
        return ApiError::new(StatusCode::FORBIDDEN, "forbidden", "appel refusé : ce service ne répond pas aux pages web")
            .into_response();
    }
    let given = headers
        .get(header::AUTHORIZATION)
        .and_then(|h| h.to_str().ok())
        .and_then(|h| h.strip_prefix("Bearer "))
        .unwrap_or("");
    if !same(given.as_bytes(), app.config.token.as_bytes()) {
        return ApiError::new(StatusCode::UNAUTHORIZED, "unauthorized", "jeton absent ou incorrect").into_response();
    }
    next.run(request).await
}
