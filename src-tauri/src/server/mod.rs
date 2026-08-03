//! HTTP 服务后台管理系统 —— Rust(axum) 后端模块。
//!
//! 模块划分：
//! - `models`：数据模型与请求 DTO
//! - `store`：JSON 文件持久化（实时读、原子写）
//! - `template`：模板渲染与上下文构造、ID/随机串生成
//! - `mock`：Mock 匹配引擎
//! - `cors`：CORS 中间件
//! - `routes`：HTTP 路由与全部 handler
//! - `static_files`：standalone 静态托管（目录不存在则全 404）
//! - `error`：`AppError` → `IntoResponse`
//!
//! 入口改造见 `src-tauri/src/main.rs`（`setup` 中 spawn axum）。

pub mod models;
pub mod store;
pub mod template;
pub mod mock;
pub mod cors;
pub mod routes;
pub mod static_files;
pub mod error;
pub mod ports;

// 纯逻辑单元测试（仅 `cargo check --tests` / `cargo test` 时编译）。
#[cfg(test)]
mod tests;

use std::path::PathBuf;
use std::sync::Arc;

/// 应用共享状态：持有数据目录（services.json 所在目录）与自定义端口注册表。
/// 每次 Mock 请求都会从 `<data_dir>/services.json` 读取最新配置（无内存缓存）。
#[derive(Clone)]
pub struct AppState {
    pub data_dir: PathBuf,
    /// 自定义端口监听注册表，供管理接口在增删改服务后按需启停监听。
    pub port_registry: Arc<ports::PortRegistry>,
}

// AppError 重导出，便于 handler 直接引用。
pub use crate::server::error::AppError;

/// 解析监听端口：环境变量 `HSM_PORT` 优先，其次 `PORT`，默认 3000。
/// 同时供 Tauri 命令 `get_server_port` 与「自定义端口冲突校验」复用，确保前后端端口一致。
pub fn resolve_port() -> u16 {
    for key in ["HSM_PORT", "PORT"] {
        if let Ok(v) = std::env::var(key) {
            if let Ok(p) = v.trim().parse::<u16>() {
                if p != 0 {
                    return p;
                }
            }
        }
    }
    3000
}
