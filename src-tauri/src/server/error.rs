//! 错误类型与 HTTP 响应映射。

use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::json;

/// 应用错误：映射到 400 / 404 / 409 / 500。
/// CORS 头由 `cors_mw` 中间件统一补充，无需在此处理。
#[derive(Debug)]
pub enum AppError {
    BadRequest(String), // 400
    NotFound(String),   // 404
    Conflict(String),   // 409
    Internal(String),   // 500
}

impl IntoResponse for AppError {
    fn into_response(self) -> Response {
        let (status, msg) = match self {
            AppError::BadRequest(m) => (StatusCode::BAD_REQUEST, m),
            AppError::NotFound(m) => (StatusCode::NOT_FOUND, m),
            AppError::Conflict(m) => (StatusCode::CONFLICT, m),
            AppError::Internal(m) => (StatusCode::INTERNAL_SERVER_ERROR, m),
        };
        (
            status,
            Json(json!({ "error": msg })),
        )
            .into_response()
    }
}
