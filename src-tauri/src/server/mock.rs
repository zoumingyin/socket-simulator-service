//! 动态 Mock 匹配引擎（对齐 Node `mockEngine.js`）。
//!
//! 核心：`execute_mock` 接收已启用服务的快照与请求信息，返回 `MockOutcome`；
//! HTTP 路由与 `/test` 接口共用此纯函数，避免引入 `reqwest` 自请求。

use std::collections::HashMap;

use base64::Engine;
use serde_json::Value;

use crate::server::models::{MockRule, Service};
use crate::server::template::{build_ctx, percent_decode, render_template};

/// Mock 引擎输出（供 HTTP 响应与 /test 接口复用）。
pub struct MockOutcome {
    pub status_code: u16,
    pub headers: Vec<(String, String)>,
    pub body: String,
    pub delay_ms: u64, // 封顶 30000
}

/// 方法匹配：`ALL` 或空 → 匹配任意；否则大小写不敏感精确比较。
pub fn method_matches(rule_method: &str, req_method: &str) -> bool {
    let rm = rule_method.trim().to_uppercase();
    if rm.is_empty() || rm == "ALL" {
        return true;
    }
    rm == req_method.to_uppercase()
}

/// 路径匹配：支持 `:param` 捕获与结尾 `*` 通配（匹配零个或多个剩余片段）。
/// 段数需一致，除非使用了结尾 `*`；首条命中即返回。
pub fn match_path(pattern: &str, target: &str) -> Option<HashMap<String, String>> {
    let p_seg: Vec<&str> = pattern.split('/').filter(|s| !s.is_empty()).collect();
    let t_seg: Vec<&str> = target.split('/').filter(|s| !s.is_empty()).collect();
    let mut params: HashMap<String, String> = HashMap::new();

    for (i, p) in p_seg.iter().enumerate() {
        if *p == "*" {
            // 匹配剩余所有片段
            params.insert("*".to_string(), t_seg[i..].join("/"));
            return Some(params);
        }
        let t = match t_seg.get(i) {
            Some(v) => *v,
            None => return None,
        };
        if let Some(param_name) = p.strip_prefix(':') {
            params.insert(param_name.to_string(), percent_decode(t));
        } else if p != &t {
            return None;
        }
    }
    if t_seg.len() != p_seg.len() {
        return None;
    }
    Some(params)
}

/// 判断 Content-Type 是否为 JSON（对齐 Node `isJson`）。
fn is_json(content_type: &str) -> bool {
    content_type.to_lowercase().contains("json")
}

/// 将服务名按 UTF-8 base64 编码（对齐 Node `Buffer.from(name).toString('base64')`）。
fn base64_name(name: &str) -> String {
    base64::engine::general_purpose::STANDARD.encode(name.as_bytes())
}

/// 在已筛选的候选服务中执行 Mock 匹配：按 basePath 最长前缀匹配；再按 method + path 匹配规则。
/// 命中规则 → 渲染 response 并加 `X-Mock-*` 头；未命中 → 使用 default_response + `X-Mock-Default:true`。
/// 候选列表由调用方负责过滤（已启用 / 指定端口）。
fn match_services(
    candidates: &[&Service],
    method: &str,
    pathname: &str,
    query: HashMap<String, String>,
    body: Value,
) -> Option<MockOutcome> {
    let pathname = percent_decode(pathname);

    // 找到前缀匹配的服务（取最长匹配）
    let mut matched: Option<&Service> = None;
    for svc in candidates {
        let base = &svc.base_path;
        if pathname == *base || pathname.starts_with(&format!("{base}/")) {
            let take = matched.map_or(true, |m: &Service| svc.base_path.len() > m.base_path.len());
            if take {
                matched = Some(svc);
            }
        }
    }
    let matched = matched?;

    let rel_path = if pathname == matched.base_path {
        "/".to_string()
    } else {
        pathname[matched.base_path.len()..].to_string()
    };

    // 匹配规则（首条命中）
    let mut matched_rule: Option<&MockRule> = None;
    let mut rule_params: HashMap<String, String> = HashMap::new();
    for rule in &matched.rules {
        if !method_matches(&rule.method, method) {
            continue;
        }
        if let Some(params) = match_path(&rule.path, &rel_path) {
            matched_rule = Some(rule);
            rule_params = params;
            break;
        }
    }

    if let Some(rule) = matched_rule {
        let ctx = build_ctx(rule_params, query, body, method);
        let mut payload = render_template(&rule.response, &ctx);
        let content_type = if rule.content_type.is_empty() {
            "application/json".to_string()
        } else {
            rule.content_type.clone()
        };

        let mut headers: Vec<(String, String)> = Vec::new();
        for (k, v) in &rule.headers {
            headers.push((k.clone(), v.clone()));
        }
        headers.push(("Content-Type".to_string(), content_type.clone()));
        headers.push(("X-Mock-Service".to_string(), matched.id.clone()));
        headers.push(("X-Mock-Service-Name".to_string(), base64_name(&matched.name)));
        headers.push(("X-Mock-Rule".to_string(), rule.id.clone()));

        // 空 body 且 json → `{}`
        if payload.is_empty() && is_json(&content_type) {
            payload = "{}".to_string();
        }

        let delay_ms = rule.delay.min(30_000);
        return Some(MockOutcome {
            status_code: rule.status_code,
            headers,
            body: payload,
            delay_ms,
        });
    }

    // 未命中规则：使用服务默认响应
    let ctx = build_ctx(HashMap::new(), query, body, method);
    let mut payload = render_template(&matched.default_response, &ctx);
    if payload.is_empty() {
        payload = "{}".to_string();
    }
    let headers = vec![
        ("Content-Type".to_string(), "application/json".to_string()),
        ("X-Mock-Service".to_string(), matched.id.clone()),
        ("X-Mock-Service-Name".to_string(), base64_name(&matched.name)),
        ("X-Mock-Default".to_string(), "true".to_string()),
    ];
    Some(MockOutcome {
        status_code: matched.default_status_code,
        headers,
        body: payload,
        delay_ms: 0,
    })
}

/// 执行 Mock 匹配（全量）：匹配所有「已启用」服务的 basePath 最长前缀。
/// 供 `/test` 接口使用（不区分端口，测试服务配置的逻辑行为）。
pub fn execute_mock(
    services: &[Service],
    method: &str,
    pathname: &str,
    query: HashMap<String, String>,
    body: Value,
) -> Option<MockOutcome> {
    let candidates: Vec<&Service> = services.iter().filter(|s| s.enabled).collect();
    match_services(&candidates, method, pathname, query, body)
}

/// 执行 Mock 匹配（按端口隔离）：仅匹配 `svc.port == port` 且已启用的服务。
/// - `port = None`：主管理端口，只服务未设置自定义端口的服务；
/// - `port = Some(p)`：自定义端口 p 的监听，只服务绑定到该端口的服务。
/// 二者互斥，从而实现「自定义端口服务不出现在主端口、主端口服务不出现在自定义端口」。
pub fn execute_mock_on_port(
    services: &[Service],
    port: Option<u16>,
    method: &str,
    pathname: &str,
    query: HashMap<String, String>,
    body: Value,
) -> Option<MockOutcome> {
    let candidates: Vec<&Service> = services
        .iter()
        .filter(|s| s.enabled && s.port == port)
        .collect();
    match_services(&candidates, method, pathname, query, body)
}
