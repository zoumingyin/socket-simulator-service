# HTTP 服务后台管理系统

一个用于**管理 HTTP 服务**的后台系统：对 HTTP 服务记录进行**增删改查**，并在新增服务时**自动创建对应可访问的 HTTP 接口（Mock 服务）**。前端基于 **React + TypeScript + Ant Design**，桌面端使用 **Tauri** 打包为 Windows exe。**后端已用 Rust（axum）重写，嵌入 Tauri 进程，不再需要 Node 运行时。**

---

## ✨ 功能特性

- **服务列表**：可视化展示所有 HTTP 服务，支持启用/停用、删除、一键测试。
- **服务配置编辑**：名称、基础路径 `basePath`、描述、默认状态码与默认响应体。
- **模拟数据规则设置**：按 `method` + 路径（支持 `:param` 与 `*` 通配）定义响应，支持自定义状态码、延迟、响应头、`Content-Type`、`application/json` 默认。
- **接口调用与响应返回**：内置接口测试面板，按方法/路径/请求体发起调用并展示状态码、耗时与响应体。
- **创建即生效**：新增/修改/启用/停用/删除服务后，**底层 HTTP 接口状态实时同步**（Mock 引擎每次请求都读取最新配置）。
- **模板变量**：响应体支持 `{{path.id}}`、`{{query.x}}`、`{{body.name}}`、`{{now}}`、`{{random}}`。

---

## 🧱 技术架构

```
浏览器 / Tauri 窗口
        │  HTTP (API_BASE 默认 http://localhost:3000，端口可配置)
        ▼
┌─────────────────────────────────────────────┐
│  Rust(axum) 后端（嵌入 Tauri 进程）           │
│   ├─ 管理 API      /admin/api/services  (CRUD) │
│   ├─ 动态 Mock 引擎 (每次请求读取最新服务配置)  │
│   └─ 静态托管 web/dist (standalone 模式，可选)  │
└─────────────────────────────────────────────┘
        ▲
┌─────────────────────────────────────────────┐
│  src-tauri/  (Rust + Tauri v2)                │
│   - setup 中启动 axum，监听 127.0.0.1:<端口>（默认 3000）│
│   - 等待端口就绪后展示窗口                      │
│   - 后端随 Tauri 编译，产物为单个原生 exe       │
└─────────────────────────────────────────────┘
```

> 管理接口统一前缀 `/admin/api/`，**所有其它路径（含 `/api/...`）都留给 Mock 服务**，避免路由冲突。

---

## 📁 目录结构

```
http-service-manager/
├─ web/                    # React + TS + Ant Design 前端（Vite）
│  ├─ src/
│  │  ├─ App.tsx           # 主布局与编排
│  │  ├─ api.ts            # 接口封装（端口可配置：同源/Tauri 命令自动获取）
│  │  ├─ types.ts
│  │  └─ components/       # ServiceList / ConfigPanel / RulePanel / TestPanel / AddServiceModal
│  └─ ...
├─ src-tauri/              # Tauri v2 工程（含 Rust 后端）
│  ├─ src/
│  │  ├─ main.rs          # 启动 axum 后端并等待端口
│  │  └─ server/          # Rust(axum) 后端模块
│  │     ├─ mod.rs         # 模块声明 + AppState
│  │     ├─ models.rs      # Service / MockRule / DTO
│  │     ├─ store.rs       # JSON 文件持久化（实时读、原子写）
│  │     ├─ template.rs    # 模板渲染 / 上下文 / ID 生成
│  │     ├─ mock.rs        # Mock 匹配引擎
│  │     ├─ cors.rs        # CORS 中间件
│  │     ├─ routes.rs      # HTTP 路由与全部 handler
│  │     ├─ static_files.rs# standalone 静态托管
│  │     └─ error.rs       # AppError → IntoResponse
│  ├─ tauri.conf.json
│  ├─ Cargo.toml / build.rs
│  ├─ capabilities/default.json
│  └─ icons/               # 自动生成的图标
├─ scripts/
│  └─ gen-icons.cjs        # 生成图标（自包含，无 node 依赖之外的运行需求）
├─ data/                   # 运行时生成的服务数据（已 gitignore）
└─ package.json            # 根脚本（dev / build / tauri）
```

---

## 🚀 快速开始（开发模式）

需要 Node.js ≥ 16（仅用于前端 Vite 与 Tauri CLI）以及 Rust 工具链（用于编译后端）。

```bash
# 1. 安装前端依赖
npm --prefix web install

# 2. 启动桌面应用（含前端 + 内嵌 Rust 后端，后端默认 3000 端口）
npm run dev
# 等价于 npm run tauri:dev

# 3. 打开管理后台（Tauri 窗口加载 web/）
```

> 后端已用 Rust 重写，不再需要 Node 运行时或 `node server` 进程；Rust 后端随 Tauri 一起编译运行，默认监听 `http://localhost:3000`。
> 构建前端：`npm run build:web`（输出到 `web/dist`）。

---

## 🔧 自定义端口

后端监听端口可通过环境变量覆盖，前后端会自动保持一致：

| 环境变量 | 说明 | 默认值 |
|----------|------|--------|
| `HSM_PORT` | 后端监听端口（**首选**） | `3000` |
| `PORT` | 兼容别名，当 `HSM_PORT` 未设置时生效 | `3000` |

```bash
# 示例：让后端监听 8080
HSM_PORT=8080 npm run dev          # 开发（Tauri 窗口）
HSM_PORT=8080 npm run tauri:build  # 打包 exe（运行时需以相同变量启动 exe）

# Windows（PowerShell）
$env:HSM_PORT = "8080"; npm run tauri:dev
```

**前端如何感知端口：**
- **Tauri 桌面端**：前端通过 `get_server_port` Tauri 命令获取实际端口，自动拼接 `http://127.0.0.1:<port>`。
- **浏览器 / Vite 开发 / standalone 二进制**：使用同源地址（`window.location.origin`）。开发态 `vite.config.ts` 已把 `/admin/api` 与 `/api` 代理到后端，因此自定义端口下开发调试同样无需改动前端。

> 提示：若希望用户在界面里直接修改端口，可在「设置」面板新增字段并写入启动配置（如 Tauri 的 `tauri.conf.json` 或外部启动脚本），后端当前仅从环境变量读取。

### 服务级自定义端口（每条服务独立监听）

除了后端整体监听端口（上表），**每条 HTTP 服务还可设置自己的自定义端口**：在「新增服务」或「配置」面板填写「自定义端口」后，该服务的 Mock 接口会在独立端口 `127.0.0.1:<端口>` 提供服务，与主管理端口相互隔离。

- 未填自定义端口 → 服务挂在主端口，按 `basePath` 区分（默认行为）。
- 填写自定义端口 → 后端自动为该端口拉起独立 axum 监听；停用 / 删除服务后端口自动回收。
- 限制：自定义端口需在 `1-65535`，且**不可与后端管理端口相同**（否则会抢占管理 API）。多个服务可共享同一自定义端口（按 `basePath` 区分）。
- 访问方式：前端「访问 / 测试」会自动命中服务的真实端口；也可直接 `curl http://127.0.0.1:<端口><basePath>`。

> 实现机制：后端 `PortRegistry::reconcile` 在每次增删改服务后，对比「已启用且有自定义端口的服务集合」与「正在运行的监听集合」，按需启停；`mock` 引擎按 `port` 过滤候选服务，保证主端口只服务无自定义端口的服务、自定义端口只服务绑定到该端口的服务。

---

## 📦 打包为桌面 exe（Tauri）

### 前置条件（本机需安装，沙箱外执行）
1. **Rust 工具链**：https://rustup.rs （默认 `x86_64-pc-windows-msvc`，含 MSVC 链接器）
2. **MSVC 生成工具**：Visual Studio Build Tools 中的 “C++ 桌面开发” / MSVC v143（链接器 `link.exe` 必需）
3. **WebView2 运行时**：Windows 10/11 通常已自带；否则从微软官网安装
4. 本项目根依赖：`npm install`（含 `@tauri-apps/cli`）

### 打包步骤

```bash
npm install

# 生成图标（首次执行；已生成可跳过）
node scripts/gen-icons.cjs

# 开发预览（带桌面窗口）
npm run tauri:dev

# 打包为 exe（输出 src-tauri/target/release/bundle/）
npm run tauri:build
```

打包产物中，Rust 后端已编译进单一原生 exe，无需随附 Node 运行时；首次启动由 Tauri 拉起内嵌 HTTP 服务，数据写入应用数据目录（`%APPDATA%/com.hsm.app`）。

---

## 🔌 接口说明

### 管理 API（`/admin/api/...`，返回 JSON）

| 方法 | 路径 | 说明 |
|------|------|------|
| GET  | `/admin/api/health` | 健康检查 |
| GET  | `/admin/api/services` | 服务列表 |
| POST | `/admin/api/services` | 新增服务（自动启用并创建接口） |
| GET  | `/admin/api/services/:id` | 获取单个服务 |
| PUT  | `/admin/api/services/:id` | 修改服务（配置变更实时同步） |
| DELETE | `/admin/api/services/:id` | 删除服务（接口随之不可访问） |
| GET/PUT | `/admin/api/services/:id/rules` | 获取/设置模拟规则 |
| POST | `/admin/api/services/:id/test` | 测试接口（内部直接调用 Mock 引擎，无自请求） |

### Mock 接口（任意非 `/admin/api` 路径）

- 按 `basePath` 前缀匹配已启用服务；再按 `method` + 路径匹配规则。
- 命中规则 → 返回规则定义的 `statusCode` / `headers` / 响应体（经模板渲染），并附加 `X-Mock-*` 响应头。
- 未命中任何规则 → 返回服务 `defaultStatusCode` 与 `defaultResponse`（附加 `X-Mock-Default: true`）。
- 服务被停用或删除 → 该路径返回 404。

**路径匹配**：`/` 精确、`/:id` 参数、`/list/*` 通配。
**模板变量**：`{{path.id}}`、`{{query.x}}`、`{{body.name}}`、`{{method}}`、`{{now}}`、`{{random}}`。

---

## 🧩 关键设计：配置与接口状态同步

Mock 引擎**不缓存**服务配置，每次请求都从 `store` 读取最新数据（`<data_dir>/services.json`）。因此：
- 新增服务 → 立即可访问（无需重启）；
- 修改 `basePath` / 规则 / 停用 → 下一次请求即生效；
- 删除服务 → 对应 HTTP 接口立即返回 404。

---

## ❓ 常见问题

- **访问 Mock 接口 404？** 确认服务已“启用”，且 `basePath` 未被其它服务占用；非 `/admin/api` 开头的路径才会进入 Mock 引擎。
- **`tauri:build` 报找不到链接器？** 需安装 Visual Studio 的 MSVC 生成工具（见前置条件）。
- **后端是 Rust 还是 Node？** 后端已用 Rust（axum）重写并嵌入 Tauri 进程，不再需要 Node 运行时；`npm run dev` 直接启动 `tauri:dev` 即可，无需先启动 Node 服务。
