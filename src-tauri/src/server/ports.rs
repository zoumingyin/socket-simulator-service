//! 自定义端口监听管理。
//!
//! 每条设置了 `port` 的已启用服务，都需要一个独立的 axum 监听（绑定 127.0.0.1:<port>），
//! 与「主管理端口」相互隔离。`PortRegistry` 以 `端口 -> 取消令牌` 的形式记录正在运行的监听，
//! 通过 `reconcile` 按需启停，保证监听集合与 services.json 中「已启用且有自定义端口」的服务一致。
//!
//! 设计要点：
//! - `reconcile` 是幂等的：对比「需要的端口集合」与「正在运行的端口集合」，仅启停差异项。
//! - `try_start` 在 spawn 监听任务前**先同步绑定**端口，绑定失败可立即返回错误（便于接口层提示），
//!   避免「已保存但端口实际未监听」的静默失败。
//! - 仅监听已启用服务；停用 / 删除服务后，其端口若无其他服务占用则自动回收。

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::Arc;

use tokio::sync::Mutex;
use tokio_util::sync::CancellationToken;

use crate::server::routes;

/// 端口监听注册表（线程安全、可在请求间共享）。
pub struct PortRegistry {
    /// 端口 -> 该监听任务的取消令牌（取消即触发优雅关闭）。
    listeners: Mutex<HashMap<u16, CancellationToken>>,
}

impl PortRegistry {
    /// 创建空的注册表，返回 `Arc` 便于在 `AppState` 与监听任务间共享。
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            listeners: Mutex::new(HashMap::new()),
        })
    }

    /// 依据当前服务列表，按需启停自定义端口监听。
    /// 返回绑定失败的端口错误描述（供接口层向用户提示），无错误时为空。
    pub async fn reconcile(&self, data_dir: &Path) -> Vec<String> {
        let services = crate::server::store::load_services(data_dir);

        // 需要的端口集合：已启用且设置了自定义端口的服务
        let needed: HashSet<u16> = services
            .iter()
            .filter(|s| s.enabled)
            .filter_map(|s| s.port)
            .collect();

        let mut guard = self.listeners.lock().await;

        // 1) 停止不再需要的端口
        let to_stop: Vec<u16> = guard
            .keys()
            .cloned()
            .filter(|p| !needed.contains(p))
            .collect();
        for p in to_stop {
            if let Some(token) = guard.remove(&p) {
                token.cancel();
            }
        }

        // 2) 启动需要但尚未运行的端口
        let running: HashSet<u16> = guard.keys().cloned().collect();
        let to_start: Vec<u16> = needed
            .into_iter()
            .filter(|p| !running.contains(p))
            .collect();
        drop(guard);

        let mut errors = Vec::new();
        for p in to_start {
            if let Err(e) = self.try_start(data_dir, p).await {
                errors.push(e);
            }
        }
        errors
    }

    /// 同步绑定端口并启动监听任务；绑定失败立即返回错误。
    async fn try_start(&self, data_dir: &Path, port: u16) -> Result<(), String> {
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", port))
            .await
            .map_err(|e| format!("端口 {} 绑定失败（可能已被占用）：{}", port, e))?;

        // 再次确认未重复启动（防止并发 reconcile 的竞态）
        let mut guard = self.listeners.lock().await;
        if guard.contains_key(&port) {
            return Ok(());
        }

        let token = CancellationToken::new();
        let tk = token.clone();
        let dd = data_dir.to_path_buf();
        tauri::async_runtime::spawn(async move {
            let router = routes::build_port_router(dd, port);
            let _ = axum::serve(listener, router)
                .with_graceful_shutdown(async move { tk.cancelled().await })
                .await;
        });
        guard.insert(port, token);
        Ok(())
    }
}
