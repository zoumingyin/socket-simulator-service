import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';

// 后端监听端口（与 HSM_PORT 环境变量保持一致，默认 3000）。
// 开发期将 /admin/api 与 /api 代理到后端，使前端以同源方式访问 API，
// 从而支持自定义端口而无需在前端硬编码地址。
const backendPort = process.env.HSM_PORT || process.env.PORT || '3000';

export default defineConfig({
  plugins: [react()],
  server: {
    port: 5173,
    host: true,
    proxy: {
      // 注意顺序：先匹配更长的前缀 /admin/api，再匹配 /api
      '/admin/api': {
        target: `http://127.0.0.1:${backendPort}`,
        changeOrigin: true
      },
      '/api': {
        target: `http://127.0.0.1:${backendPort}`,
        changeOrigin: true
      }
    }
  },
  build: {
    outDir: 'dist',
    sourcemap: false
  }
});
