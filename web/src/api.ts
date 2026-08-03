import type { Service, MockRule } from './types';

/**
 * API 基地址解析（支持自定义端口）：
 * - Tauri 桌面端：通过 `get_server_port` 命令获取后端实际监听端口，拼接 http://127.0.0.1:<port>
 * - 浏览器 / Vite 开发 / standalone 二进制：直接使用同源地址
 *   （Vite 开发态已配置 /admin/api、/api 代理，standalone 时前端与 API 同端口同源）
 */
function isTauri(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

let basePromise: Promise<string> | null = null;

function resolveBase(): Promise<string> {
  if (basePromise) return basePromise;
  basePromise = (async () => {
    if (isTauri()) {
      try {
        const { invoke } = await import('@tauri-apps/api/core');
        const port = await invoke<number>('get_server_port');
        return `http://127.0.0.1:${port}`;
      } catch {
        return 'http://127.0.0.1:3000';
      }
    }
    return window.location.origin;
  })();
  return basePromise;
}

async function request<T>(method: string, path: string, body?: unknown): Promise<T> {
  const base = await resolveBase();
  const res = await fetch(`${base}${path}`, {
    method,
    headers: body !== undefined ? { 'Content-Type': 'application/json' } : undefined,
    body: body !== undefined ? JSON.stringify(body) : undefined
  });
  const text = await res.text();
  let data: any = null;
  try {
    data = text ? JSON.parse(text) : null;
  } catch {
    data = text;
  }
  if (!res.ok) {
    throw new Error((data && data.error) || `请求失败 (${res.status})`);
  }
  return data as T;
}

export const api = {
  health: () => request<{ status: string }>('GET', '/admin/api/health'),
  list: () => request<{ total: number; services: Service[] }>('GET', '/admin/api/services'),
  get: (id: string) => request<{ service: Service }>('GET', `/admin/api/services/${id}`),
  create: (s: Partial<Service>) =>
    request<{ service: Service; warnings?: string[] }>('POST', '/admin/api/services', s),
  update: (id: string, s: Partial<Service>) =>
    request<{ service: Service; warnings?: string[] }>('PUT', `/admin/api/services/${id}`, s),
  remove: (id: string) => request<{ deleted: Service; warnings?: string[] }>('DELETE', `/admin/api/services/${id}`),
  updateRules: (id: string, rules: MockRule[]) =>
    request<{ service: Service }>('PUT', `/admin/api/services/${id}/rules`, { rules })
};

/** 暴露给组件：解析当前 API 基地址（与请求内部逻辑一致，端口可配置）。 */
export function resolveApiBase(): Promise<string> {
  return resolveBase();
}

/**
 * 解析某条服务真实接口的基地址：
 * - 若该服务设置了自定义端口 → `http://127.0.0.1:<port>`（独立监听，已开启 CORS）
 * - 否则 → 与管理 API 同源（Tauri: 127.0.0.1:<主端口>；浏览器/开发态: 同源）
 */
export function serviceBase(service: Service): Promise<string> {
  if (service.port) {
    return Promise.resolve(`http://127.0.0.1:${service.port}`);
  }
  return resolveBase();
}
