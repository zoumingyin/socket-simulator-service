//! standalone 场景静态托管（保留模块）。
//!
//! 行为对齐 Node `serveStatic`：
//! - `WEB_DIR` 环境变量优先，否则尝试 `<当前工作目录>/web/dist`。
//! - 目录不存在 → 一律 404（不做 SPA 回退，避免截胡未匹配的 Mock 请求）。
//! - 防目录穿越：规范化后必须仍在根目录内，否则 404。

use std::path::PathBuf;

use axum::body::Body;
use axum::http::{HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};

use crate::server::template::percent_decode;

/// 扩展名 → MIME 映射（仅支持有限类型）。
const MIME: &[(&str, &str)] = &[
    (".html", "text/html; charset=utf-8"),
    (".js", "application/javascript; charset=utf-8"),
    (".css", "text/css; charset=utf-8"),
    (".json", "application/json; charset=utf-8"),
    (".svg", "image/svg+xml"),
    (".ico", "image/x-icon"),
];

/// 解析静态根目录：环境变量优先，否则 `<cwd>/web/dist`。
fn web_dir() -> Option<PathBuf> {
    if let Ok(d) = std::env::var("WEB_DIR") {
        let p = PathBuf::from(d);
        if p.exists() {
            return Some(p);
        }
    }
    let candidate = std::env::current_dir().ok()?.join("web").join("dist");
    if candidate.exists() {
        return Some(candidate);
    }
    None
}

/// 尝试静态托管给定路径。目录不存在或无匹配文件返回 None（交由上层 404）。
pub fn try_serve(pathname: &str) -> Option<Response> {
    let root = web_dir()?;

    let mut decoded = percent_decode(pathname);
    if decoded == "/" {
        decoded = "/index.html".to_string();
    }
    let rel = decoded.trim_start_matches('/');
    if rel.is_empty() {
        return None;
    }
    let file_path = root.join(rel);

    // 防目录穿越：规范化后必须仍在根目录内。
    let canonical = std::fs::canonicalize(&file_path).ok()?;
    if !canonical.starts_with(&root) {
        return None;
    }

    let content = std::fs::read(&canonical).ok()?;
    let ext = canonical
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    let mime = MIME
        .iter()
        .find(|(e, _)| *e == format!(".{ext}"))
        .map(|(_, m)| *m)
            .unwrap_or("application/octet-stream");

    Some(
        Response::builder()
            .status(StatusCode::OK)
            .header("Content-Type", HeaderValue::from_static(mime))
            .body(Body::from(content))
            .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response()),
    )
}
