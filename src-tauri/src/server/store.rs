//! 数据持久化层：JSON 文件读写、校验、CRUD、演示种子、原子落盘。
//!
//! 约定（1:1 对齐 Node `store.js`）：
//! - 数据文件 `<data_dir>/services.json`，格式 `{ "services": [...] }`，向后兼容。
//! - 每次写操作都重新读取 + 修改 + 写回（无内存缓存），保证实时同步。
//! - 原子落盘：先写 `<file>.tmp` 再 `rename`，避免崩溃导致文件损坏。

use std::collections::HashMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::server::models::{CreateServiceInput, MockRule, Service, UpdateServiceInput};
use crate::server::template::{gen_id, now_iso};
use crate::server::AppError;

/// services.json 磁盘格式。
#[derive(Debug, Default, Serialize, Deserialize)]
struct DataFile {
    #[serde(default)]
    services: Vec<Service>,
}

/// 路径规范化（对齐 Node `normalizePath`）。
/// 空 → `/`；确保以 `/` 开头；去掉结尾斜杠（根路径保留 `/`）。
pub fn normalize_path(p: &str) -> String {
    if p.is_empty() {
        return "/".to_string();
    }
    let mut s = p.trim().to_string();
    if !s.starts_with('/') {
        s = format!("/{s}");
    }
    if s.len() > 1 && s.ends_with('/') {
        s.pop();
    }
    s
}

/// 校验 basePath（创建/更新共用）：不能为空、不能为根路径、不能以 `/admin/api` 开头。
fn validate_base_path(base_path: &str) -> Vec<String> {
    let mut errors = Vec::new();
    if base_path.is_empty() {
        errors.push("基础路径 basePath 不能为空".to_string());
        return errors;
    }
    let bp = normalize_path(base_path);
    if bp == "/" {
        errors.push("basePath 不能为根路径 /".to_string());
    }
    if bp == "/admin" || bp.starts_with("/admin/api") {
        errors.push("basePath 不能以 /admin/api 开头（系统管理接口保留前缀）".to_string());
    }
    errors
}

/// 校验自定义端口范围：仅当显式设置时校验，需在 1-65535 之间（0 非法；u16 上限即 65535）。
fn validate_port(port: Option<u16>) -> Vec<String> {
    let mut errors = Vec::new();
    if let Some(p) = port {
        if p == 0 {
            errors.push("自定义端口需为 1-65535 之间的非零值".to_string());
        }
    }
    errors
}

/// 校验创建服务输入：name 必填；basePath 必填且合法；port 范围合法。
pub fn validate_service(input: &CreateServiceInput) -> Vec<String> {
    let mut errors = Vec::new();
    let name = input.name.as_deref().unwrap_or("").trim();
    if name.is_empty() {
        errors.push("服务名称 name 不能为空".to_string());
    }
    match &input.base_path {
        Some(bp) => {
            let bp_trim = bp.trim();
            if bp_trim.is_empty() {
                errors.push("基础路径 basePath 不能为空".to_string());
            } else {
                errors.extend(validate_base_path(bp_trim));
            }
        }
        None => {
            errors.push("基础路径 basePath 不能为空".to_string());
        }
    }
    errors.extend(validate_port(input.port));
    errors
}

/// 读取服务列表（文件/解析失败返回空 vec，对齐 Node 的容错语义）。
pub fn load_services(dir: &Path) -> Vec<Service> {
    let path = dir.join("services.json");
    let content = match std::fs::read_to_string(&path) {
        Ok(c) => c,
        Err(_) => return Vec::new(),
    };
    match serde_json::from_str::<DataFile>(&content) {
        Ok(data) => data.services,
        Err(_) => Vec::new(),
    }
}

/// 获取单个服务（不存在返回 None）。
pub fn get_service(dir: &Path, id: &str) -> Option<Service> {
    load_services(dir).into_iter().find(|s| s.id == id)
}

/// 原子写入整个服务列表：先写 tmp 再 rename。
fn write_services(dir: &Path, services: &[Service]) -> Result<(), AppError> {
    std::fs::create_dir_all(dir)
        .map_err(|e| AppError::Internal(format!("创建数据目录失败: {e}")))?;
    let path = dir.join("services.json");
    let tmp = dir.join("services.json.tmp");
    let data = DataFile {
        services: services.to_vec(),
    };
    let json = serde_json::to_string_pretty(&data)
        .map_err(|e| AppError::Internal(format!("序列化失败: {e}")))?;
    std::fs::write(&tmp, json)
        .map_err(|e| AppError::Internal(format!("写入临时文件失败: {e}")))?;
    std::fs::rename(&tmp, &path)
        .map_err(|e| AppError::Internal(format!("重命名失败: {e}")))?;
    Ok(())
}

/// 通用「读-改-写」事务：在闭包内修改服务列表，成功则原子落盘。
fn with_services<F, T>(dir: &Path, op: F) -> Result<T, AppError>
where
    F: FnOnce(&mut Vec<Service>) -> Result<T, AppError>,
{
    let mut services = load_services(dir);
    let result = op(&mut services)?;
    write_services(dir, &services)?;
    Ok(result)
}

/// 创建服务（校验失败 400；basePath 冲突 409）。
pub fn create_service(dir: &Path, input: &CreateServiceInput) -> Result<Service, AppError> {
    let errors = validate_service(input);
    if !errors.is_empty() {
        return Err(AppError::BadRequest(errors.join("；")));
    }
    let name = input.name.as_deref().unwrap().trim().to_string();
    let base_path = normalize_path(input.base_path.as_deref().unwrap().trim());
    let now = now_iso();

    // 默认响应：缺省为 JSON `{message:"service is online", service:<name>}`
    let default_response = input.default_response.clone().unwrap_or_else(|| {
        serde_json::to_string_pretty(
            &serde_json::json!({ "message": "service is online", "service": name }),
        )
        .unwrap_or_default()
    });

    let service = Service {
        id: gen_id("svc"),
        name: name.clone(),
        base_path,
        port: input.port,
        description: input.description.as_deref().unwrap_or("").trim().to_string(),
        enabled: input.enabled.unwrap_or(true),
        default_status_code: input.default_status_code.unwrap_or(200),
        default_response,
        rules: input.rules.clone().unwrap_or_default(),
        created_at: now.clone(),
        updated_at: now,
    };

    with_services(dir, |services| {
        if services.iter().any(|s| s.base_path == service.base_path) {
            return Err(AppError::Conflict(format!(
                "basePath 已被其他服务占用：{}",
                service.base_path
            )));
        }
        services.push(service.clone());
        Ok(())
    })?;

    Ok(service)
}

/// 更新服务（合并更新；不存在 404；basePath 冲突 409；非法 basePath 400）。
pub fn update_service(
    dir: &Path,
    id: &str,
    input: &UpdateServiceInput,
) -> Result<Service, AppError> {
    let service = with_services(dir, |services| {
        let idx = services
            .iter()
            .position(|s| s.id == id)
            .ok_or_else(|| AppError::NotFound(format!("服务不存在：{id}")))?;

        if let Some(name) = &input.name {
            services[idx].name = name.trim().to_string();
        }
        if let Some(desc) = &input.description {
            services[idx].description = desc.trim().to_string();
        }
        if let Some(enabled) = input.enabled {
            services[idx].enabled = enabled;
        }
        if let Some(sc) = input.default_status_code {
            services[idx].default_status_code = sc;
        }
        if let Some(dr) = &input.default_response {
            services[idx].default_response = dr.clone();
        }
        if let Some(bp) = &input.base_path {
            let bp_trim = bp.trim();
            let errors = validate_base_path(bp_trim);
            if !errors.is_empty() {
                return Err(AppError::BadRequest(errors.join("；")));
            }
            let norm = normalize_path(bp_trim);
            // 冲突检查在修改前完成，避免与下面的可变借用冲突
            if services.iter().any(|s| s.id != id && s.base_path == norm) {
                return Err(AppError::Conflict(format!(
                    "basePath 已被其他服务占用：{norm}"
                )));
            }
            services[idx].base_path = norm;
        }
        // 自定义端口：显式设为数值时校验范围；设为 null 清空；缺失则不修改
        if let Some(port_opt) = &input.port {
            if let Some(p) = port_opt {
                let errors = validate_port(Some(*p));
                if !errors.is_empty() {
                    return Err(AppError::BadRequest(errors.join("；")));
                }
            }
            services[idx].port = *port_opt;
        }
        if let Some(rules) = &input.rules {
            services[idx].rules = rules.clone();
        }
        services[idx].updated_at = now_iso();
        Ok(services[idx].clone())
    })?;

    Ok(service)
}

/// 删除服务（不存在 404）。
pub fn delete_service(dir: &Path, id: &str) -> Result<Service, AppError> {
    with_services(dir, |services| {
        let idx = services
            .iter()
            .position(|s| s.id == id)
            .ok_or_else(|| AppError::NotFound(format!("服务不存在：{id}")))?;
        Ok(services.remove(idx))
    })
}

/// 首次启动若为空，写入演示服务 `用户服务(示例)`，便于立即体验。
/// 对齐 Node `seedDemo` 的演示数据与响应模板。
pub fn seed_demo(dir: &Path) {
    if !load_services(dir).is_empty() {
        return;
    }

    let get_by_id_response = serde_json::to_string_pretty(
        &serde_json::json!({
            "id": "{{path.id}}",
            "name": "用户{{path.id}}",
            "email": "user{{path.id}}@example.com"
        }),
    )
    .unwrap_or_default();

    let list_response = serde_json::to_string_pretty(
        &serde_json::json!({
            "list": [
                { "id": 1, "name": "张三" },
                { "id": 2, "name": "李四" }
            ],
            "total": 2
        }),
    )
    .unwrap_or_default();

    let create_response = serde_json::to_string_pretty(
        &serde_json::json!({ "id": 999, "created": true, "name": "{{body.name}}" }),
    )
    .unwrap_or_default();

    let now = now_iso();
    let demo = Service {
        id: gen_id("svc"),
        name: "用户服务(示例)".to_string(),
        base_path: "/api/users".to_string(),
        port: None,
        description: "演示用用户服务，提供用户查询与创建 Mock 接口".to_string(),
        enabled: true,
        default_status_code: 200,
        default_response: String::new(),
        rules: vec![
            MockRule {
                id: gen_id("rule"),
                method: "GET".to_string(),
                path: "/:id".to_string(),
                status_code: 200,
                content_type: "application/json".to_string(),
                headers: HashMap::new(),
                delay: 0,
                response: get_by_id_response,
                description: "按 ID 获取用户".to_string(),
            },
            MockRule {
                id: gen_id("rule"),
                method: "GET".to_string(),
                path: "/".to_string(),
                status_code: 200,
                content_type: "application/json".to_string(),
                headers: HashMap::new(),
                delay: 0,
                response: list_response,
                description: "用户列表".to_string(),
            },
            MockRule {
                id: gen_id("rule"),
                method: "POST".to_string(),
                path: "/".to_string(),
                status_code: 201,
                content_type: "application/json".to_string(),
                headers: HashMap::new(),
                delay: 0,
                response: create_response,
                description: "创建用户".to_string(),
            },
        ],
        created_at: now.clone(),
        updated_at: now,
    };

    let _ = write_services(dir, &[demo]);
}
