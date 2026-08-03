//! HTTP 路由层与全部 handler（对齐设计 §3.3）。
//!
//! - `nest("/admin/api", admin)`：固定管理路由（CRUD / rules / test / health）。
//! - 顶层 `fallback(mock_fallback)`：其余路径走 Mock 引擎 → 静态托管 → 404。
//! - 全局 `cors_mw` 中间件；`.with_state(AppState)` 注入数据目录。

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use axum::body::{to_bytes, Body};
use axum::extract::{Path, Request, State};
use axum::http::{HeaderName, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde_json::{json, Value};
use tokio::time::sleep;

use crate::server::cors::cors_mw;
use crate::server::models::{CreateServiceInput, MockRule, TestInput, UpdateServiceInput};
use crate::server::mock;
use crate::server::static_files;
use crate::server::store;
use crate::server::template;
use crate::server::{resolve_port, AppError, AppState};

/// 解析查询字符串为 `HashMap<String,String>`（对齐 Node `Object.fromEntries(searchParams)`）。
fn parse_query(q: &str) -> HashMap<String, String> {
    let mut map = HashMap::new();
    if q.is_empty() {
        return map;
    }
    for pair in q.split('&') {
        if pair.is_empty() {
            continue;
        }
        let mut it = pair.splitn(2, '=');
        let k = it.next().unwrap_or("").to_string();
        let v = it.next().unwrap_or("").to_string();
        map.insert(template::percent_decode(&k), template::percent_decode(&v));
    }
    map
}

// ---------------- 管理 API handlers ----------------

/// GET /admin/api/health
async fn health() -> Json<Value> {
    Json(json!({ "status": "ok", "time": template::now_iso() }))
}

/// GET /admin/api/services
async fn list_services(State(state): State<AppState>) -> Json<Value> {
    let services = store::load_services(&state.data_dir);
    let total = services.len();
    Json(json!({ "total": total, "services": services }))
}

/// POST /admin/api/services
async fn create_service(
    State(state): State<AppState>,
    Json(input): Json<CreateServiceInput>,
) -> Result<(StatusCode, Json<Value>), AppError> {
    // 自定义端口不得与后端管理端口冲突（否则会抢占管理 API）
    if let Some(p) = input.port {
        if p == resolve_port() {
            return Err(AppError::BadRequest(format!(
                "自定义端口 {p} 与后端管理端口冲突，请换一个端口"
            )));
        }
    }
    let svc = store::create_service(&state.data_dir, &input)?;
    let warnings = state.port_registry.reconcile(&state.data_dir).await;
    Ok((
        StatusCode::CREATED,
        Json(json!({ "service": svc, "warnings": warnings })),
    ))
}

/// GET /admin/api/services/:id
async fn get_service(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, AppError> {
    let svc = store::get_service(&state.data_dir, &id)
        .ok_or_else(|| AppError::NotFound(format!("服务不存在：{id}")))?;
    Ok(Json(json!({ "service": svc })))
}

/// PUT /admin/api/services/:id
async fn update_service(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(input): Json<UpdateServiceInput>,
) -> Result<Json<Value>, AppError> {
    // 自定义端口不得与后端管理端口冲突
    if let Some(Some(p)) = input.port {
        if p == resolve_port() {
            return Err(AppError::BadRequest(format!(
                "自定义端口 {p} 与后端管理端口冲突，请换一个端口"
            )));
        }
    }
    let svc = store::update_service(&state.data_dir, &id, &input)?;
    let warnings = state.port_registry.reconcile(&state.data_dir).await;
    Ok(Json(json!({ "service": svc, "warnings": warnings })))
}

/// DELETE /admin/api/services/:id
async fn delete_service(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, AppError> {
    let svc = store::delete_service(&state.data_dir, &id)?;
    let warnings = state.port_registry.reconcile(&state.data_dir).await;
    Ok(Json(json!({ "deleted": svc, "warnings": warnings })))
}

/// GET /admin/api/services/:id/rules
async fn get_rules(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<Value>, AppError> {
    let svc = store::get_service(&state.data_dir, &id)
        .ok_or_else(|| AppError::NotFound("服务不存在".to_string()))?;
    Ok(Json(json!({ "rules": svc.rules })))
}

/// PUT /admin/api/services/:id/rules
/// body.rules 须为数组（否则 400）；规则对象缺字段由 serde 默认值补全。
async fn update_rules(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(input): Json<Value>,
) -> Result<Json<Value>, AppError> {
    let rules_value = input
        .get("rules")
        .and_then(|v| v.as_array())
        .ok_or_else(|| AppError::BadRequest("rules 必须是数组".to_string()))?;
    let mut rules: Vec<MockRule> =
        serde_json::from_value(Value::Array(rules_value.clone()))
            .map_err(|e| AppError::BadRequest(format!("rules 格式不正确: {e}")))?;
    // 缺 id 的规则补生成（对齐 Node `normalizeRule` 的 uid('rule')）
    for r in rules.iter_mut() {
        if r.id.is_empty() {
            r.id = template::gen_id("rule");
        }
    }
    let svc = store::update_service(
        &state.data_dir,
        &id,
        &UpdateServiceInput {
            name: None,
            base_path: None,
            port: None,
            description: None,
            enabled: None,
            default_status_code: None,
            default_response: None,
            rules: Some(rules),
        },
    )?;
    Ok(Json(json!({ "service": svc })))
}

/// POST /admin/api/services/:id/test
/// 内部直接调用 `mock::execute_mock`（不发起真实 HTTP 自请求）。
async fn test_service(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(input): Json<TestInput>,
) -> Result<Json<Value>, AppError> {
    let svc = store::get_service(&state.data_dir, &id)
        .ok_or_else(|| AppError::NotFound(format!("服务不存在：{id}")))?;

    let rel_path = input.path.clone().unwrap_or_else(|| "/".to_string());
    let rel_path = if rel_path.starts_with('/') {
        rel_path
    } else {
        format!("/{rel_path}")
    };
    let method = input
        .method
        .clone()
        .unwrap_or_else(|| "GET".to_string())
        .to_uppercase();
    let full_path = format!(
        "{}{}",
        svc.base_path,
        if rel_path == "/" {
            String::new()
        } else {
            rel_path
        }
    );

    let query: HashMap<String, String> = HashMap::new();
    let body = input.payload.clone().unwrap_or(Value::Null);

    let services = store::load_services(&state.data_dir);
    let outcome = mock::execute_mock(&services, &method, &full_path, query, body)
        .ok_or_else(|| AppError::NotFound("未匹配到 Mock 响应".to_string()))?;

    let headers_map: serde_json::Map<String, Value> = outcome
        .headers
        .iter()
        .map(|(k, v)| (k.clone(), Value::String(v.clone())))
        .collect();

    let resp = json!({
        "request": { "method": method, "url": full_path },
        "statusCode": outcome.status_code,
        "headers": headers_map,
        "body": outcome.body
    });
    Ok(Json(resp))
}

/// admin 嵌套路由兜底：其余 `/admin/api/*` → 404。
async fn admin_not_found() -> Response {
    AppError::NotFound("未找到接口".to_string()).into_response()
}

// ---------------- Mock 兜底 ----------------

/// 将 `MockOutcome` 渲染为 HTTP 响应（含延迟模拟与响应头）。
/// 主端口与自定义端口的兜底 handler 共用，避免重复逻辑。
async fn build_mock_response(outcome: mock::MockOutcome) -> Response {
    // 模拟延迟（封顶 30000ms）
    if outcome.delay_ms > 0 {
        sleep(Duration::from_millis(outcome.delay_ms)).await;
    }
    let status = StatusCode::from_u16(outcome.status_code).unwrap_or(StatusCode::OK);
    let mut builder = Response::builder().status(status);
    for (k, v) in outcome.headers {
        if let (Ok(hk), Ok(hv)) = (HeaderName::from_bytes(k.as_bytes()), HeaderValue::from_str(&v))
        {
            builder = builder.header(hk, hv);
        }
    }
    builder
        .body(Body::from(outcome.body))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

/// 顶层兜底（主管理端口）：仅匹配「未设置自定义端口」的服务。
/// Mock 引擎 → 静态托管 → 404。手动读取原始请求体（上限 5MB，超限 413）。
async fn mock_fallback(State(state): State<AppState>, request: Request) -> Response {
    let (parts, body) = request.into_parts();
    let method = parts.method.clone();
    let uri = parts.uri.clone();
    let pathname = uri.path().to_string();
    let query_str = uri.query().unwrap_or("").to_string();

    // 读取原始请求体（上限 5MB）
    let body_bytes = match to_bytes(body, 5 * 1024 * 1024).await {
        Ok(b) => b,
        Err(_) => return StatusCode::PAYLOAD_TOO_LARGE.into_response(),
    };
    let body_value: Value = if body_bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&body_bytes).unwrap_or(Value::Null)
    };

    let query = parse_query(&query_str);
    let services = store::load_services(&state.data_dir);
    let outcome = mock::execute_mock_on_port(&services, None, method.as_str(), &pathname, query, body_value);

    if let Some(outcome) = outcome {
        return build_mock_response(outcome).await;
    }

    // 未命中 Mock → 尝试静态文件；再无则 404
    if let Some(resp) = static_files::try_serve(&pathname) {
        return resp;
    }
    StatusCode::NOT_FOUND.into_response()
}

/// 自定义端口兜底：仅匹配绑定到 `port` 的服务；未命中直接 404（不做静态托管）。
/// 注意：仅由 `build_port_router` 的兜底闭包调用，故直接接收 `AppState`（闭包已解包 `State`）。
async fn mock_fallback_port(state: AppState, port: u16, request: Request) -> Response {
    let (parts, body) = request.into_parts();
    let method = parts.method.clone();
    let uri = parts.uri.clone();
    let pathname = uri.path().to_string();
    let query_str = uri.query().unwrap_or("").to_string();

    let body_bytes = match to_bytes(body, 5 * 1024 * 1024).await {
        Ok(b) => b,
        Err(_) => return StatusCode::PAYLOAD_TOO_LARGE.into_response(),
    };
    let body_value: Value = if body_bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&body_bytes).unwrap_or(Value::Null)
    };

    let query = parse_query(&query_str);
    let services = store::load_services(&state.data_dir);
    let outcome = mock::execute_mock_on_port(&services, Some(port), method.as_str(), &pathname, query, body_value);

    match outcome {
        Some(outcome) => build_mock_response(outcome).await,
        None => StatusCode::NOT_FOUND.into_response(),
    }
}

// ---------------- 路由构建 ----------------

/// 构建完整 `Router`（带状态）。
/// 采用 axum 0.7 标准写法：先以 `Router<()>` 组装全部路由（含嵌套），
/// 最后统一 `.with_state(state)` 绑定状态。
pub fn build_router(state: AppState) -> Router {
    let admin = Router::new()
        .route("/health", get(health))
        .route("/services", get(list_services).post(create_service))
        .route(
            "/services/:id",
            get(get_service).put(update_service).delete(delete_service),
        )
        .route("/services/:id/rules", get(get_rules).put(update_rules))
        .route("/services/:id/test", post(test_service))
        .fallback(admin_not_found);

    Router::new()
        .nest("/admin/api", admin)
        .fallback(mock_fallback)
        .layer(axum::middleware::from_fn(cors_mw))
        .with_state(state)
}

/// 构建「自定义端口」专用路由：仅服务绑定到 `port` 的服务（Mock 引擎 + CORS），
/// 不含管理 API 与静态托管。监听任务在 `PortRegistry` 中按端口拉起。
pub fn build_port_router(data_dir: PathBuf, port: u16) -> Router {
    let state = AppState {
        data_dir,
        port_registry: crate::server::ports::PortRegistry::new(),
    };
    Router::new()
        .fallback(move |State(st): State<AppState>, req: Request| async move {
            mock_fallback_port(st, port, req).await
        })
        .layer(axum::middleware::from_fn(cors_mw))
        .with_state(state)
}
