//! HTTP 服务后台管理系统 —— Tauri 入口。
//!
//! 后端已由 Rust(axum) 重写并嵌入 Tauri 进程：在 `setup` 中准备数据目录、
//! 写入演示服务、构建 axum 路由并 `spawn` 到 Tauri 的 tokio 运行时，监听
//! 可配置的本地端口（默认 127.0.0.1:3000），等待端口就绪后再展示窗口。
//!
//! 此外，每条「设置了自定义端口」的已启用服务会由 `PortRegistry` 额外拉起一个
//! 独立的 axum 监听（127.0.0.1:<port>），与主控端口相互隔离。

use std::path::PathBuf;
use std::thread::sleep;
use std::time::Duration;

use tauri::Manager;

mod server;
use server::{ports, routes, store, AppState};

/// 等待本地端口就绪，最多 tries 次（每次 300ms）。
fn wait_for_port(port: u16, tries: u32) -> bool {
    use std::net::TcpStream;
    for _ in 0..tries {
        if TcpStream::connect(("127.0.0.1", port)).is_ok() {
            return true;
        }
        sleep(Duration::from_millis(300));
    }
    false
}

/// 供前端获取当前后端监听端口（Tauri 场景下前端据此拼接 API 地址）。
#[tauri::command]
fn get_server_port() -> u16 {
    server::resolve_port()
}

fn main() {
    let port = server::resolve_port();
    tauri::Builder::default()
        .setup(move |app| {
            // 数据目录：DATA_DIR 环境变量优先，否则使用应用数据目录
            let data_dir: PathBuf = if let Ok(d) = std::env::var("DATA_DIR") {
                PathBuf::from(d)
            } else {
                app.path()
                    .app_data_dir()
                    .expect("无法获取应用数据目录")
            };

            // 确保目录存在
            std::fs::create_dir_all(&data_dir).ok();

            // 首次启动若为空，写入演示服务
            store::seed_demo(&data_dir);

            // 自定义端口注册表（与 AppState 共享）
            let registry = ports::PortRegistry::new();

            // 构建 axum 路由（内含 AppState）
            let router = routes::build_router(AppState {
                data_dir: data_dir.clone(),
                port_registry: registry.clone(),
            });

            // 在 Tauri 的 tokio 运行时内启动主 HTTP 服务（勿用 std::thread）
            tauri::async_runtime::spawn(async move {
                let listener = tokio::net::TcpListener::bind(("127.0.0.1", port))
                    .await
                    .expect("绑定端口失败");
                axum::serve(listener, router)
                    .await
                    .expect("axum 服务运行失败");
            });

            // 启动已持久化服务所需的自定义端口监听（fire-and-forget，毫秒级就绪）
            {
                let reg = registry.clone();
                let dd = data_dir.clone();
                tauri::async_runtime::spawn(async move {
                    reg.reconcile(&dd).await;
                });
            }

            // 显式设置窗口标题，确保 OS 标题栏干净（覆盖任何来源的附加字符）
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.set_title("HTTP 服务后台管理系统");
            }

            // 等待后端就绪后再展示窗口，避免首屏接口 404
            wait_for_port(port, 80);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![get_server_port])
        .run(tauri::generate_context!())
        .expect("运行 Tauri 应用出错");
}
