//! 数据模型与请求 DTO（`serde` camelCase 对齐前端与现有 services.json）。

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// 默认函数：向后兼容缺少字段的 services.json。
fn default_true() -> bool {
    true
}
fn default_200() -> u16 {
    200
}
fn default_method() -> String {
    "ALL".to_string()
}
fn default_slash() -> String {
    "/".to_string()
}
fn default_json() -> String {
    "application/json".to_string()
}

/// 一个 HTTP 服务（含若干 Mock 规则）。
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Service {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub base_path: String,
    /// 自定义监听端口（可选）。设置后该服务的 Mock 接口仅在本端口提供服务，
    /// 与主端口（管理 API 端口）隔离；为 None 时走主端口 basePath 匹配。
    #[serde(default)]
    pub port: Option<u16>,
    #[serde(default)]
    pub description: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_200")]
    pub default_status_code: u16,
    #[serde(default)]
    pub default_response: String,
    #[serde(default)]
    pub rules: Vec<MockRule>,
    #[serde(default)]
    pub created_at: String,
    #[serde(default)]
    pub updated_at: String,
}

/// 单条 Mock 规则（相对 basePath 的路径匹配）。
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct MockRule {
    #[serde(default)]
    pub id: String,
    #[serde(default = "default_method")]
    pub method: String,
    #[serde(default = "default_slash")]
    pub path: String,
    #[serde(default = "default_200")]
    pub status_code: u16,
    #[serde(default = "default_json")]
    pub content_type: String,
    #[serde(default)]
    pub headers: HashMap<String, String>,
    #[serde(default)]
    pub delay: u64,
    #[serde(default)]
    pub response: String,
    #[serde(default)]
    pub description: String,
}

/// 创建服务请求体（全字段可选，便于「合并更新」复用）。
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct CreateServiceInput {
    pub name: Option<String>,
    pub base_path: Option<String>,
    pub port: Option<u16>,
    pub description: Option<String>,
    pub enabled: Option<bool>,
    pub default_status_code: Option<u16>,
    pub default_response: Option<String>,
    pub rules: Option<Vec<MockRule>>,
}

/// 更新服务请求体（全字段可选，仅修改提供的字段）。
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct UpdateServiceInput {
    pub name: Option<String>,
    pub base_path: Option<String>,
    /// 更新时用 `Option<Option<u16>>` 区分三种语义：
    /// - 字段缺失（`None`）→ 不修改端口
    /// - 显式 `null`（`Some(None)`）→ 清空自定义端口
    /// - 数值（`Some(Some(p))`）→ 设置为 p
    pub port: Option<Option<u16>>,
    pub description: Option<String>,
    pub enabled: Option<bool>,
    pub default_status_code: Option<u16>,
    pub default_response: Option<String>,
    pub rules: Option<Vec<MockRule>>,
}

/// 测试接口请求体。
#[derive(Debug, Clone, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct TestInput {
    pub path: Option<String>,
    pub method: Option<String>,
    pub headers: Option<HashMap<String, String>>,
    pub payload: Option<serde_json::Value>,
}
