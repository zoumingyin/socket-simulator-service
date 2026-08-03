//! 纯逻辑单元测试（不依赖网络 / 文件系统），与 Node 原实现 1:1 对照。
//!
//! 覆盖 `normalize_path` / `validate_service` / `match_path` / `method_matches` /
//! `render_template` / `execute_mock` 等关键纯函数。
//! 用 Rust 内置 `#[test]` 运行；本沙箱无 MSVC 链接器，仅以 `cargo check --tests`
//! 验证可编译（不实际 `cargo test` 链接运行）。

use std::collections::HashMap;

use serde_json::json;
use serde_json::Value;

use crate::server::mock::{execute_mock, match_path, method_matches};
use crate::server::models::{CreateServiceInput, MockRule, Service};
use crate::server::store::{normalize_path, validate_service};
use crate::server::template::render_template;

// ---------------- 辅助 ----------------

/// 构造 `CreateServiceInput`（仅 name / base_path，其余默认）。
fn ci(name: Option<&str>, base_path: Option<&str>) -> CreateServiceInput {
    CreateServiceInput {
        name: name.map(|s| s.to_string()),
        base_path: base_path.map(|s| s.to_string()),
        ..Default::default()
    }
}

// ---------------- normalize_path ----------------

#[test]
fn normalize_empty() {
    assert_eq!(normalize_path(""), "/");
}

#[test]
fn normalize_no_leading_slash() {
    assert_eq!(normalize_path("api/users"), "/api/users");
}

#[test]
fn normalize_trailing_slash() {
    assert_eq!(normalize_path("/api/users/"), "/api/users");
}

#[test]
fn normalize_root() {
    assert_eq!(normalize_path("/"), "/");
}

#[test]
fn normalize_whitespace() {
    assert_eq!(normalize_path("  /x "), "/x");
}

#[test]
fn normalize_admin_api() {
    assert_eq!(normalize_path("/admin/api"), "/admin/api");
}

// ---------------- validate_service ----------------

#[test]
fn validate_missing_name() {
    // None 或纯空白都应报错
    assert!(!validate_service(&ci(None, Some("/api/x"))).is_empty());
    assert!(!validate_service(&ci(Some("   "), Some("/api/x"))).is_empty());
}

#[test]
fn validate_missing_basepath() {
    assert!(!validate_service(&ci(Some("svc"), None)).is_empty());
    assert!(!validate_service(&ci(Some("svc"), Some(""))).is_empty());
    assert!(!validate_service(&ci(Some("svc"), Some("   "))).is_empty());
}

#[test]
fn validate_root_rejected() {
    assert!(!validate_service(&ci(Some("svc"), Some("/"))).is_empty());
}

#[test]
fn validate_admin_rejected() {
    // 精确 /admin 与 /admin/api* 必须被拒
    assert!(!validate_service(&ci(Some("svc"), Some("/admin"))).is_empty());
    assert!(!validate_service(&ci(Some("svc"), Some("/admin/api"))).is_empty());
    assert!(!validate_service(&ci(Some("svc"), Some("/admin/api/x"))).is_empty());
}

#[test]
fn validate_admin_foo_allowed() {
    // /admin/foo 不以 /admin/api 开头，应放行
    assert!(validate_service(&ci(Some("svc"), Some("/admin/foo"))).is_empty());
}

#[test]
fn validate_normal_ok() {
    assert!(validate_service(&ci(Some("svc"), Some("/api/users"))).is_empty());
    // /adminx 不是 /admin/api*，放行
    assert!(validate_service(&ci(Some("svc"), Some("/adminx"))).is_empty());
}

// ---------------- method_matches ----------------

#[test]
fn method_all_matches_any() {
    assert!(method_matches("ALL", "GET"));
    assert!(method_matches("all", "POST"));
    assert!(method_matches("", "GET")); // 空 → 匹配任意
}

#[test]
fn method_exact_and_case_insensitive() {
    assert!(method_matches("GET", "GET"));
    assert!(method_matches("get", "GET")); // 大小写不敏感
    assert!(!method_matches("POST", "GET"));
    assert!(!method_matches("GET", "DELETE"));
}

// ---------------- match_path ----------------

#[test]
fn match_param_capture() {
    let m = match_path("/:id", "/5").unwrap();
    assert_eq!(m.get("id").map(|s| s.as_str()), Some("5"));
}

#[test]
fn match_param_url_decode() {
    // %2F -> '/'（对齐 Node decodeURIComponent）
    let m = match_path("/:id", "/a%2Fb").unwrap();
    assert_eq!(m.get("id").map(|s| s.as_str()), Some("a/b"));
}

#[test]
fn match_param_segment_mismatch() {
    // 段数不一致 → 不匹配
    assert!(match_path("/:id", "/5/extra").is_none());
    assert!(match_path("/a/:id", "/a").is_none());
}

#[test]
fn match_wildcard_remaining_segments() {
    let m = match_path("/api/*", "/api/a/b/c").unwrap();
    assert_eq!(m.get("*").map(|s| s.as_str()), Some("a/b/c"));
}

#[test]
fn match_wildcard_zero_segment() {
    // 结尾 * 匹配零个剩余片段
    let m = match_path("/api/*", "/api").unwrap();
    assert_eq!(m.get("*").map(|s| s.as_str()), Some(""));
}

#[test]
fn match_root() {
    assert!(match_path("/", "/").is_some());
    assert!(match_path("/", "/x").is_none());
}

#[test]
fn match_exact_literal() {
    assert!(match_path("/a/b", "/a/b").is_some());
    assert!(match_path("/a/b", "/a/c").is_none());
}

// ---------------- render_template ----------------

#[test]
fn render_nested_dot_path() {
    let ctx = json!({ "body": { "user": { "name": "Bob" } } });
    assert_eq!(render_template("hi {{body.user.name}}", &ctx), "hi Bob");
}

#[test]
fn render_missing_kept_as_is() {
    let ctx = json!({});
    assert_eq!(render_template("{{path.id}}", &ctx), "{{path.id}}");
}

#[test]
fn render_nested_missing_kept_as_is() {
    let ctx = json!({ "path": {} });
    assert_eq!(
        render_template("{{path.user.name}}", &ctx),
        "{{path.user.name}}"
    );
}

#[test]
fn render_object_json_stringify() {
    let ctx = json!({ "body": { "name": "x" } });
    assert_eq!(render_template("{{body}}", &ctx), "{\"name\":\"x\"}");
}

#[test]
fn render_null_to_empty_string() {
    let ctx = json!({ "foo": null });
    assert_eq!(render_template("x={{foo}}y", &ctx), "xy");
}

#[test]
fn render_scalar_value() {
    let ctx = json!({ "n": 42 });
    assert_eq!(render_template("n={{n}}", &ctx), "n=42");
}

// ---------------- execute_mock ----------------

/// 构造演示服务：basePath `/api/users`，含一条 GET /:id 规则。
fn demo_service() -> Service {
    Service {
        id: "svc_test".into(),
        name: "TestSvc".into(),
        base_path: "/api/users".into(),
        enabled: true,
        default_status_code: 200,
        default_response: String::new(),
        rules: vec![MockRule {
            id: "rule_1".into(),
            method: "GET".into(),
            path: "/:id".into(),
            status_code: 200,
            content_type: "application/json".into(),
            headers: HashMap::new(),
            delay: 0,
            response: "{\"id\":\"{{path.id}}\"}".into(),
            description: String::new(),
        }],
        ..Default::default()
    }
}

#[test]
fn mock_rule_hit() {
    let svc = demo_service();
    let out = execute_mock(&[svc], "GET", "/api/users/42", HashMap::new(), Value::Null)
        .expect("应命中规则");
    assert_eq!(out.status_code, 200);
    assert!(out.body.contains("42"));
    assert!(out.headers.iter().any(|(k, _)| k == "X-Mock-Service"));
    assert!(out.headers.iter().any(|(k, _)| k == "X-Mock-Rule"));
    assert!(!out.headers.iter().any(|(k, _)| k == "X-Mock-Default"));
}

#[test]
fn mock_default_when_no_rule() {
    let svc = demo_service();
    // POST 不匹配 GET /:id，且无 POST 规则 → 走默认响应
    let out = execute_mock(&[svc], "POST", "/api/users", HashMap::new(), Value::Null)
        .expect("应命中默认");
    assert!(out
        .headers
        .iter()
        .any(|(k, v)| k == "X-Mock-Default" && v == "true"));
    assert_eq!(out.body, "{}");
}

#[test]
fn mock_no_service_match() {
    let svc = demo_service();
    assert!(execute_mock(&[svc], "GET", "/other/1", HashMap::new(), Value::Null).is_none());
}

#[test]
fn mock_disabled_skipped() {
    let mut svc = demo_service();
    svc.enabled = false;
    assert!(execute_mock(&[svc], "GET", "/api/users/42", HashMap::new(), Value::Null).is_none());
}

#[test]
fn mock_longest_prefix_wins() {
    let short = Service {
        id: "s1".into(),
        name: "short".into(),
        base_path: "/api".into(),
        enabled: true,
        ..Default::default()
    };
    let long = Service {
        id: "s2".into(),
        name: "long".into(),
        base_path: "/api/users".into(),
        enabled: true,
        rules: vec![MockRule {
            id: "r".into(),
            method: "GET".into(),
            path: "/:id".into(),
            status_code: 201,
            content_type: "application/json".into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let out = execute_mock(&[short, long], "GET", "/api/users/7", HashMap::new(), Value::Null)
        .expect("应命中");
    // 命中更长前缀 /api/users（statusCode=201）
    assert_eq!(out.status_code, 201);
}
