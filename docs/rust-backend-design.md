# HTTP 服务后台管理系统 —— Rust 后端重写设计文档

> 作者：架构师（高见远）　|　目标：用 Rust（axum）重写现有 Node.js 后端，并嵌入 Tauri 进程，最终产物为单个纯原生 exe（不再附带 Node 运行时）。
> 约束：仅做设计与拆分，**不修改任何源文件**；现有 `web/` 前端不变（`API_BASE=http://localhost:3000`、`/admin/api/` 管理前缀）；`services.json` 文件格式向后兼容。

---

## 1. 实现方案与框架选型

### 1.1 核心难点

| 难点 | 说明 | 对策 |
|------|------|------|
| 嵌入 Tauri 运行时 | 后端不能再以 Node sidecar 独立进程存在，必须跑在 Tauri 已有的 tokio 运行时内 | 在 `setup` 中用 `tauri::async_runtime::spawn` 启动 axum，复用 Tauri 的 tokio runtime |
| 管理 API + 动态 Mock 共存 | `/admin/api/*` 走固定路由；其余路径走「每次请求实时读配置」的兜底 Mock | axum 嵌套路由（`nest("/admin/api", …)`）+ 顶层 `fallback` |
| 配置变更实时同步 | Node 方案中每次请求都从 JSON 文件读最新配置 | 沿用同一思路：每个请求都从 `services.json` 读取（无内存缓存），写入用「临时文件 + rename」原子落盘 |
| 模板渲染 | `{{path.id}}` 等变量替换，需支持点号嵌套、未命中保留原样 | 手写字符串扫描实现（**不引入 `regex`**，见 §7） |
| 测试接口 | Node 用 `http` 自请求回环；Rust 为避免引入 `reqwest`，改为**内部直接调用 Mock 处理函数** | 抽出一个纯函数 `execute_mock(...)`，HTTP 接口与 `/test` 共用 |

### 1.2 框架选型

- **HTTP 框架：`axum` 0.7**（与 Tauri v2 同为 tokio 生态，均基于 `http` 1.0 / `hyper` 1.0，无运行时冲突；`Router` 嵌套 + `fallback` 天然契合「管理路由 + 兜底 Mock」）。
- **运行时：`tokio` 1**（由 Tauri 间接提供，我们再显式声明所需 feature：`rt-multi-thread`、`net`、`time`、`fs`、`sync`、`macros`）。
- **序列化：`serde` + `serde_json`**（保留，Node `JSON.parse/stringify` 的直接对应）。
- **不引入**：`reqwest`（不发起自请求）、`regex`（手写模板）、`rand`/`fastrand`（用 `SystemTime + AtomicU64` 生成 id/随机串）、`tower-http`（CORS 中间件自实现）。
- **仅新增一个小依赖 `base64`（0.22）**：用于 `X-Mock-Service-Name` 头（与 Node `Buffer.from(name).toString('base64')` 1:1 对齐）；`chrono`（0.4）用于 `now` 模板变量生成 ISO 时间戳。

### 1.3 启动方式

```
setup(app):
  1. data_dir = env("DATA_DIR") 解析绝对路径
                 .unwrap_or_else(|| app.path().app_data_dir())
  2. tokio::fs::create_dir_all(data_dir)
  3. store::seed_demo(&data_dir)          // 为空则写入演示服务
  4. router = routes::build_router(AppState { data_dir })
  5. tauri::async_runtime::spawn(async move {
         let listener = TcpListener::bind("127.0.0.1:3000").await?;
         axum::serve(listener, router).await
     });
  6. wait_for_port(3000, 80)              // 复用现有同步轮询，避免首屏接口 404
```

> 说明：必须在 **tokio runtime 内** spawn（`tauri::async_runtime::spawn` 或 `tokio::spawn`），不能用 `std::thread`，否则 `axum::serve` 无法获取 async 上下文。

---

## 2. 文件 / 模块列表

> 所有新建 Rust 代码位于 `src-tauri/src/server/` 下；`build.rs` 与 `tauri-build` 不变。

### 2.1 新建文件

| 路径 | 职责 |
|------|------|
| `src-tauri/src/server/mod.rs` | 模块声明（`pub mod models/store/template/mock/cors/routes/static_files/error`）、`AppState`、`AppError` 及 `IntoResponse` 实现、JSON 响应封装辅助 |
| `src-tauri/src/server/models.rs` | `Service` / `MockRule` 数据模型（serde `camelCase`）+ 请求 DTO（`CreateServiceInput`/`UpdateServiceInput`/`TestInput`） |
| `src-tauri/src/server/store.rs` | 文件读写、`normalize_path`、`validate_service`、`create/update/delete_service`、`seed_demo`、原子落盘 |
| `src-tauri/src/server/template.rs` | `render_template`（手写扫描）、上下文构造、`gen_id`、`random_token`、`now_iso` |
| `src-tauri/src/server/mock.rs` | `method_matches`、`match_path`（`:param` 与结尾 `*`）、`execute_mock(&[Service], …) -> Option<MockOutcome>` |
| `src-tauri/src/server/cors.rs` | CORS 中间件：全局注入 CORS 头；`OPTIONS` 预检直接返回 204 |
| `src-tauri/src/server/routes.rs` | 构建 `axum::Router` 与全部 handler（health / services CRUD / rules / test / admin fallback 404 / mock fallback / 静态） |
| `src-tauri/src/server/static_files.rs` | standalone 场景静态托管（`WEB_DIR` 或 `<根>/web/dist`，目录不存在则全部 404，不 SPA 回退，防目录穿越） |
| `src-tauri/src/server/error.rs` | `AppError` → `IntoResponse`（400/404/409/500 映射到 `{ "error": … }`，CORS 头由中间件补充） |

### 2.2 修改文件

| 路径 | 修改内容 |
|------|----------|
| `src-tauri/Cargo.toml` | 移除 `tauri-plugin-shell`；新增 `axum`、`tokio`（带 feature）、`base64`、`chrono`；保留 `tauri`(2)、`serde`、`serde_json` |
| `src-tauri/src/main.rs` | 移除 sidecar 启动逻辑（`tauri_plugin_shell`、`resolve_server_js`、`sidecar().spawn()`）；改为 §1.3 的 axum 启动；移除 `server_base` 命令（前端不依赖，固定写死 3000） |
| `src-tauri/tauri.conf.json` | 移除 `bundle.externalBin: ["binaries/node"]`；移除 `bundle.resources: { "../server": "server" }` |
| `src-tauri/capabilities/default.json` | 移除 `shell:allow-execute`；仅保留 `core:default` |
| `package.json` | 移除 `prepare:sidecar` 脚本与 `dev:server`（Node 服务已删除）；可新增说明 Rust 后端随 Tauri 编译 |
| `README.md` | 同步架构说明（可选，建议） |

### 2.3 删除文件 / 目录

| 路径 | 说明 |
|------|------|
| `server/`（整个 Node 目录：`index.js`/`mockEngine.js`/`store.js`） | 已被 Rust 重写替代 |
| `src-tauri/binaries/node-x86_64-pc-windows-msvc.exe` | 不再需要 Node sidecar 二进制 |

---

## 3. 数据结构与接口

### 3.1 Rust 数据模型（`models.rs`）

```rust
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Service {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub base_path: String,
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

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MockRule {
    #[serde(default)]
    pub id: String,
    #[serde(default = "default_method")]   // 默认 "ALL"
    pub method: String,
    #[serde(default = "default_slash")]    // 默认 "/"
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

// ---- 请求 DTO（全部字段可选，便于「合并更新」）----
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateServiceInput {
    pub name: Option<String>,
    pub base_path: Option<String>,
    pub description: Option<String>,
    pub enabled: Option<bool>,
    pub default_status_code: Option<u16>,
    pub default_response: Option<String>,
    pub rules: Option<Vec<MockRule>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateServiceInput {
    pub name: Option<String>,
    pub base_path: Option<String>,
    pub description: Option<String>,
    pub enabled: Option<bool>,
    pub default_status_code: Option<u16>,
    pub default_response: Option<String>,
    pub rules: Option<Vec<MockRule>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TestInput {
    pub path: Option<String>,
    pub method: Option<String>,
    pub headers: Option<HashMap<String, String>>,
    pub payload: Option<serde_json::Value>,
}
```

### 3.2 `AppState` 与 `AppError`（`mod.rs` / `error.rs`）

```rust
// server/mod.rs
#[derive(Clone)]
pub struct AppState {
    pub data_dir: std::path::PathBuf,
}
```

```rust
// server/error.rs
pub enum AppError {
    BadRequest(String), // 400
    NotFound(String),   // 404
    Conflict(String),   // 409
    Internal(String),   // 500
}
impl axum::response::IntoResponse for AppError {
    fn into_response(self) -> axum::response::Response {
        let (status, msg) = match self {
            AppError::BadRequest(m) => (400, m),
            AppError::NotFound(m)    => (404, m),
            AppError::Conflict(m)    => (409, m),
            AppError::Internal(m)    => (500, m),
        };
        (axum::http::StatusCode::from_u16(status).unwrap(),
         axum::Json(serde_json::json!({ "error": msg }))).into_response()
    }
}
```

### 3.3 axum 路由表（`routes.rs`）

```rust
pub fn build_router(state: AppState) -> Router {
    let admin = Router::new()
        .route("/health", get(health))
        .route("/services", get(list_services).post(create_service))
        .route("/services/:id",
               get(get_service).put(update_service).delete(delete_service))
        .route("/services/:id/rules", get(get_rules).put(update_rules))
        .route("/services/:id/test", post(test_service))
        .fallback(admin_not_found);          // 其余 /admin/api/* → 404

    Router::new()
        .nest("/admin/api", admin)
        .fallback(mock_fallback)             // 其余路径：Mock → 静态 → 404
        .layer(middleware::from_fn(cors_mw))
        .with_state(state)
}
```

| 方法 | 路径 | Handler | 说明 / 响应 |
|------|------|---------|------------|
| GET | `/admin/api/health` | `health` | `{ "status": "ok", "time": <ISO> }` |
| GET | `/admin/api/services` | `list_services` | `{ "total": n, "services": [...] }` |
| POST | `/admin/api/services` | `create_service` | 201 `{ "service": ... }`（默认 enabled=true, defaultStatusCode=200, defaultResponse 缺省为 JSON `{message:"service is online", service:<name>}`） |
| GET | `/admin/api/services/:id` | `get_service` | 200 `{ "service": ... }` 或 404 |
| PUT | `/admin/api/services/:id` | `update_service` | 合并更新 → 200 `{ "service": ... }` / 404 / 409 / 400 |
| DELETE | `/admin/api/services/:id` | `delete_service` | 200 `{ "deleted": <service> }` 或 404 |
| GET | `/admin/api/services/:id/rules` | `get_rules` | 200 `{ "rules": [...] }` |
| PUT | `/admin/api/services/:id/rules` | `update_rules` | body.rules 须为数组（否则 400）→ 200 `{ "service": ... }` |
| POST | `/admin/api/services/:id/test` | `test_service` | `{ "request": {method, url}, "statusCode", "headers", "body" }`；服务不存在 404 |
| * | `/admin/api/*` | `admin_not_found` | 404 `{ "error": ... }` |
| * | 其它所有路径 | `mock_fallback` | 调用 `mock::execute_mock`；命中则返回 Mock 响应；未命中尝试静态文件；再无则 404 |

### 3.4 `MockOutcome`（mock 引擎输出，供 HTTP 与 /test 复用）

```rust
pub struct MockOutcome {
    pub status_code: u16,
    pub headers: Vec<(String, String)>,
    pub body: String,
    pub delay_ms: u64,   // 封顶 30000
}
```

### 3.5 类图（Mermaid）

```mermaid
classDiagram
    class AppState {
        +PathBuf data_dir
    }
    class Service {
        +String id
        +String name
        +String base_path
        +String description
        +bool enabled
        +u16 default_status_code
        +String default_response
        +Vec~MockRule~ rules
        +String created_at
        +String updated_at
    }
    class MockRule {
        +String id
        +String method
        +String path
        +u16 status_code
        +String content_type
        +HashMap~String,String~ headers
        +u64 delay
        +String response
        +String description
    }
    class Store {
        +load_services(dir) Vec~Service~
        +create_service(dir, input) Service
        +update_service(dir, id, input) Service
        +delete_service(dir, id) Service
        +normalize_path(p) String
        +validate_service(input) Vec~String~
        +seed_demo(dir) void
    }
    class MockEngine {
        +execute_mock(services, method, pathname, query, body) Option~MockOutcome~
        +match_path(pattern, target) Option~Map~
        +method_matches(ruleMethod, reqMethod) bool
    }
    class Template {
        +render_template(tpl, ctx) String
        +build_ctx(path, query, body, method) Value
    }
    class Routes {
        +build_router(state) Router
        +mock_fallback(...) Response
        +test_service(...) Response
    }
    class AppError {
        +BadRequest(String)
        +NotFound(String)
        +Conflict(String)
        +Internal(String)
    }

    Service "1" *-- "0..*" MockRule : rules
    AppState ..> Store : 持有 data_dir
    Routes ..> Store : 读写配置
    Routes ..> MockEngine : 动态匹配
    MockEngine ..> Template : 渲染响应
    Routes ..> AppError : 错误映射
    AppError ..|> axum::response::IntoResponse
```

---

## 4. 程序调用流程

### 4.1 请求总入口（文字）

1. 所有响应先经 `cors_mw` 中间件：若为 `OPTIONS` 直接返回 204 + CORS 头；否则正常路由，响应返回前注入 CORS 头。
2. 路径以 `/admin/api/` 开头 → 进入 `admin` 嵌套路由，按具体 handler 处理（CRUD / rules / test / health）。
3. 其余路径 → 顶层 `mock_fallback`：读取最新 `services.json` → `execute_mock` → 命中则按需 `delay` 后返回 Mock 响应；未命中则尝试静态文件；再无则 404。

### 4.2 管理请求时序（以 POST /admin/api/services 为例）

```mermaid
sequenceDiagram
    participant C as 前端 (web/)
    participant M as cors_mw
    participant R as admin 路由
    participant H as create_service
    participant S as Store
    participant F as services.json

    C->>M: POST /admin/api/services (JSON body)
    M->>R: 透传 (注入 CORS 头)
    R->>H: Json(CreateServiceInput)
    H->>S: create_service(data_dir, input)
    S->>S: validate_service (name/basePath/非空/非根/非 /admin/api)
    S->>S: normalize_path + 查重 (409)
    S->>F: 读取并追加后原子写回
    F-->>S: ok
    S-->>H: Service
    H-->>R: (201, { "service": ... })
    R-->>M: Response
    M-->>C: 201 + CORS 头
```

### 4.3 Mock 请求时序（动态接口）

```mermaid
sequenceDiagram
    participant C as 客户端
    participant M as cors_mw
    participant F as mock_fallback
    participant S as Store
    participant E as MockEngine
    participant T as Template

    C->>M: GET /api/users/5
    M->>F: 透传
    F->>S: load_services(data_dir)
    S-->>F: Vec<Service>
    F->>E: execute_mock(services, "GET", "/api/users/5", query, body)
    E->>E: 按 basePath 最长匹配 + enabled 过滤
    E->>E: 遍历 rules: method_matches + match_path(首个命中)
    alt 命中规则
        E->>T: render_template(rule.response, ctx{path:params})
        T-->>E: payload
        E-->>F: MockOutcome(status, headers+X-Mock-*, delay)
    else 未命中规则
        E->>T: render_template(default_response, ctx)
        E-->>F: MockOutcome(defaultStatusCode, X-Mock-Default:true)
    end
    F->>F: if delay>0 { sleep(min(delay,30000)) }
    F-->>M: Response(status, headers, body)
    M-->>C: Mock 响应 + CORS 头
```

### 4.4 测试接口时序（POST /admin/api/services/:id/test）

```mermaid
sequenceDiagram
    participant C as 前端
    participant T as test_service
    participant S as Store
    participant E as MockEngine
    participant F as services.json

    C->>T: POST /admin/api/services/:id/test {path,method,headers,payload}
    T->>S: get_service(data_dir, id)
    S->>F: 读取
    F-->>S: Service?
    alt 服务不存在
        S-->>T: AppError::NotFound(404)
    else 存在
        T->>T: full_path = basePath + relPath
        T->>E: execute_mock(services, testMethod, full_path, {}, payload)
        E-->>T: MockOutcome
        T-->>C: 200 { "request":{method,url:full_path}, "statusCode", "headers", "body" }
    end
```

> 关键点：`/test` **不发起真实 HTTP 自请求**，而是直接调用 `execute_mock`，与 Node 的 `proxyTest` 行为等价但零 `reqwest` 依赖。返回的 `body` 为渲染后的原始字符串，`headers` 为 Mock 响应头映射。

---

## 5. 任务列表（有序，含依赖）

> 遵循「首个任务 = 基础设施」「单一任务 ≥ 3 个相关文件」「任务数 ≤ 5」的拆分原则；按实现先后排列。

### T01　基础设施与配置清理
- **源文件**：`src-tauri/Cargo.toml`、`src-tauri/tauri.conf.json`、`src-tauri/capabilities/default.json`
- **同时执行**：删除 `server/` 目录、删除 `src-tauri/binaries/node-*`
- **依赖**：无（P0）
- **说明**：移除 `tauri-plugin-shell` 与 sidecar 相关声明；在 `Cargo.toml` 声明 axum/tokio/base64/chrono；`tauri.conf.json` 去掉 `externalBin` 与 `resources`；`capabilities` 仅留 `core:default`。

### T02　模块骨架 + 数据模型 + 存储层
- **源文件**：`src-tauri/src/server/mod.rs`（新建：模块声明 + `AppState` + 重导出）、`src-tauri/src/server/models.rs`（新建）、`src-tauri/src/server/store.rs`（新建）
- **依赖**：T01（依赖已声明的 crate 与目录结构）
- **优先级**：P0
- **说明**：落地 `Service`/`MockRule`/DTO 的 serde 模型；实现 `normalize_path`、`validate_service`、`create/update/delete`、`seed_demo`、原子落盘。向后兼容现有 `services.json`（缺字段用 `#[serde(default)]`）。

### T03　模板引擎 + Mock 匹配引擎 + CORS 中间件
- **源文件**：`src-tauri/src/server/template.rs`（新建）、`src-tauri/src/server/mock.rs`（新建）、`src-tauri/src/server/cors.rs`（新建）
- **依赖**：T02（消费 `models` 与 `store` 的数据结构）
- **优先级**：P1
- **说明**：`render_template` 手写扫描（支持 `{{a.b}}`、未命中保留原样、null→空串、对象→JSON.stringify）；`method_matches`/`match_path`（`:param` 与结尾 `*`、段数一致）；`execute_mock -> Option<MockOutcome>`；`cors_mw` 全局注入 CORS 头 + OPTIONS 预检 204。

### T04　HTTP 路由层 + 静态托管 + 错误映射
- **源文件**：`src-tauri/src/server/routes.rs`（新建）、`src-tauri/src/server/static_files.rs`（新建）、`src-tauri/src/server/error.rs`（新建）
- **依赖**：T03（使用 mock/template/cors）
- **优先级**：P1
- **说明**：构建 `Router` 与全部 handler（health/services CRUD/rules/test/admin fallback 404/mock fallback）；静态托管仅在 `WEB_DIR` 或 `web/dist` 存在时生效，否则一律 404（不做 SPA 回退）；`AppError -> IntoResponse` 映射 400/404/409/500。

### T05　Tauri 集成与启动联调
- **源文件**：`src-tauri/src/main.rs`（修改：去 sidecar、spawn axum、seed、wait_for_port）、`package.json`（修改：移除 `prepare:sidecar`/`dev:server`）、`README.md`（修改：同步架构说明，建议）
- **依赖**：T04（依赖可运行的 `build_router`）
- **优先级**：P2
- **说明**：在 `setup` 中 `tauri::async_runtime::spawn` 启动 axum 监听 `127.0.0.1:3000`；`data_dir` 取 `DATA_DIR` 环境变量或 `app.path().app_data_dir()`；启动后 `wait_for_port` 确保就绪；`cargo tauri dev` 联调验证前端无碍。

### 任务依赖图（Mermaid）

```mermaid
graph TD
    T01[T01 基础设施与配置清理] --> T02[T02 数据模型+存储层]
    T02 --> T03[T03 模板+Mock+CORS]
    T03 --> T04[T04 路由+静态+错误]
    T04 --> T05[T05 Tauri集成联调]
```

---

## 6. 依赖包清单

> 仅列出相对现状**新增/变更**项；`tauri`(2)、`serde`、`serde_json` 保留。

| crate | 版本 | 用途 | 备注 |
|-------|------|------|------|
| `axum` | `0.7` | HTTP 路由 / handler | 与 Tauri v2 同基于 http 1.0 / hyper 1.0，兼容性好；若 Cargo 解析冲突可评估 `0.8`（同样 hyper 1） |
| `tokio` | `1` | async runtime | features = `["rt-multi-thread","net","time","fs","sync","macros"]`（或 `["full"]` 求稳） |
| `base64` | `0.22` | `X-Mock-Service-Name` 头 base64 | 与 Node `Buffer.from(name).toString('base64')` 对齐 |
| `chrono` | `0.4` | `now` 模板变量生成 ISO 时间戳 | `Utc::now().format("%Y-%m-%dT%H:%M:%S%.3fZ")` |
| `serde` | `1` (derive) | 序列化 | 保留 |
| `serde_json` | `1` | JSON 解析/构造 | 保留 |
| `tauri` | `2` | 桌面框架 + runtime | 保留；提供 `async_runtime::spawn` 与 `path().app_data_dir()` |
| — 移除 — | — | `tauri-plugin-shell` | 不再需要；同步移除 capabilities 的 `shell:allow-execute` |

**明确不引入**：`reqwest`（不发起自请求）、`regex`（模板手写解析）、`rand`/`fastrand`（id/随机串用 `SystemTime + AtomicU64`）、`tower-http`（CORS 自实现）。

---

## 7. 共享知识 / 跨文件约定

1. **JSON 响应封装**：所有管理接口返回 JSON 对象；错误形状统一为 `{ "error": "<msg>" }`；成功信封见 §3.3 表格。错误由 `AppError` 统一映射，`cors_mw` 保证每个响应都带 CORS 头。
2. **CORS 头常量**（全局注入）：
   - `Access-Control-Allow-Origin: *`
   - `Access-Control-Allow-Methods: GET,POST,PUT,DELETE,OPTIONS`
   - `Access-Control-Allow-Headers: Content-Type`
   - `OPTIONS` 预检 → `204`（清空 body）。
3. **路径 normalize**（`store::normalize_path`，1:1 对齐 Node）：
   ```rust
   fn normalize_path(p: &str) -> String {
       if p.is_empty() { return "/".into(); }
       let mut s = p.trim().to_string();
       if !s.starts_with('/') { s = format!("/{s}"); }
       if s.len() > 1 && s.ends_with('/') { s.pop(); }
       s
   }
   ```
4. **数据目录解析**：`DATA_DIR` 环境变量（绝对路径）优先；否则 `app.path().app_data_dir()`（嵌入 Tauri）。独立运行 Rust 二进制时需自行设置 `DATA_DIR`。文件路径 `<data_dir>/services.json`，文件格式 `{ "services": [...] }`，向后兼容现有数据。
5. **原子落盘**：写入先写 `<file>.tmp` 再 `rename`，避免并发/崩溃导致文件损坏（对齐 Node 的「每次读最新」实时语义）。
6. **实时同步约定**：Mock 引擎每次请求都 `load_services` 读文件（无内存缓存），保证「配置变更 ↔ 接口状态」实时一致；代价是每次 Mock 请求有一次文件读取——对 Mock 工具可接受。
7. **延迟封顶**：`delay = min(rule.delay, 30000)`（ms）。
8. **请求体上限**：5 MB（`axum::body::to_bytes(body, 5*1024*1024)`），超限返回 413。
9. **ID 生成**：`svc_<12 hex>` / `rule_<12 hex>`（对齐 Node `crypto.randomBytes(6).toString('hex')`，6 字节=12 hex），用 `SystemTime` 纳秒 + `AtomicU64` 计数器生成，进程内唯一。
10. **模板上下文**：`{ path:{}, query, body, method, now(ISO), random }`；`query` 来自 `uri.query()` 解析为 `HashMap<String,String>`；`body` 为解析后的 `serde_json::Value`；`random` 用 `SystemTime + 计数器` 生成的可读随机串。
11. **Mock 响应头约定**：规则命中 → `Content-Type` + `X-Mock-Service`(id) + `X-Mock-Service-Name`(name 的 base64) + `X-Mock-Rule`(rule id)；未命中默认 → 额外加 `X-Mock-Default: true`。
12. **空 body 约定**：渲染后 payload 为空且 content-type 为 json → 返回 `{}`。

---

## 8. 待明确事项

1. **axum 0.7 vs 0.8**：本设计按 `0.7` 编写（与 Tauri v2 的 hyper 1 / http 1 一致，示例最多）。若团队要求 0.8，仅 `axum::serve` 与少量 extractor API 微调，逻辑不变。
2. **`rules` 非数组语义**：Node 在 create/update 时若 `rules` 为非数组会静默置空 `[]`；Rust 强类型下非数组 JSON 会触发 400。建议保持强类型（更安全），如需 1:1 静默置空需自定义反序列化，待确认。
3. **`enabled` / `defaultStatusCode` 的「0 值」边界**：Node 用 `|| 200` / `!!`，Rust 用 `Option::unwrap_or`。例如 `enabled: false` 在 Node 为 `false`（正确），`defaultStatusCode: 0` 在 Node 退化为 200、Rust 保留 0。属于极小边界差异，建议 Rust 侧维持显式值（更符合直觉），待确认。
4. **静态托管在嵌入模式下的取舍**：嵌入 Tauri 时 UI 由 Tauri 自行加载，`static_files` 实际仅在 standalone 场景生效。当前方案保留该模块（目录不存在即全 404），如确认永不 standalone 可整体删除。
5. **`now` 精度**：Node `toISOString()` 为毫秒级（`.652Z`）；本设计用 `chrono` 格式化到毫秒，已对齐；但尾随毫秒位数在极端情况可能与 Node 的 3 位表现略有差异（仅影响模板变量展示）。
6. **seed 演示服务国际化**：演示 `用户服务(示例)` 文案与现有 Node 完全一致，直接复用；如后续多语言可后置。

---

## 9. 设计结论速览（汇报用）

- **模块划分**：`server/{mod,models,store,template,mock,cors,routes,static_files,error}.rs` —— 数据层（models+store）、引擎层（template+mock）、传输层（cors+routes+static+error）、入口（main.rs 改造）。
- **关键风险点**：① axum 与 Tauri 同 runtime 启动方式（`async_runtime::spawn`，勿用线程）；② 每次请求读文件保证实时性，需原子写避免损坏；③ `/test` 改为内部调用 `execute_mock`（无 reqwest）；④ `axum` 0.7 与 Tauri 2 的 http/hyper 版本对齐；⑤ 移除 sidecar 后 `tauri.conf.json` 与 capabilities 必须同步清理，否则打包报错。
- **依赖清单摘要**：新增 `axum 0.7`、`tokio 1`（full/必要 feature）、`base64 0.22`、`chrono 0.4`；移除 `tauri-plugin-shell`；**不引入** `reqwest`/`regex`/`rand`/`tower-http`。
