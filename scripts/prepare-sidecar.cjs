'use strict';

/**
 * 准备 Tauri sidecar：把 node 可执行文件复制到 src-tauri/binaries/，
 * 并按当前平台命名（Tauri 要求 externalBin 带目标三元组后缀）。
 * 运行 `npm run tauri:build` 前必须执行一次。
 */

const fs = require('fs');
const path = require('path');
const os = require('os');

const binDir = path.join(__dirname, '..', 'src-tauri', 'binaries');
fs.mkdirSync(binDir, { recursive: true });

// 各平台目标三元组 -> 文件名后缀
const tripleByPlatform = {
  win32: 'x86_64-pc-windows-msvc.exe',
  darwin: process.arch === 'arm64' ? 'aarch64-apple-darwin' : 'x86_64-apple-darwin',
  linux: process.arch === 'arm64' ? 'aarch64-unknown-linux-gnu' : 'x86_64-unknown-linux-gnu'
};
const triple = tripleByPlatform[os.platform()];
if (!triple) {
  console.error('不支持的平台：', os.platform());
  process.exit(1);
}

// 候选 node 可执行文件
const candidates = [
  process.execPath,
  'C:/Users/zmy/.workbuddy/binaries/node/versions/22.22.2/node.exe',
  'C:/nvm4w/nodejs/node.exe',
  'C:/Program Files/nodejs/node.exe',
  '/usr/local/bin/node',
  '/usr/bin/node'
];
const src = candidates.find((c) => c && fs.existsSync(c));
if (!src) {
  console.error('未找到 node 可执行文件，请确认已安装 Node.js');
  process.exit(1);
}

const target = path.join(binDir, 'node-' + triple);
fs.copyFileSync(src, target);
console.log('已复制 sidecar node ->', target, '(', (fs.statSync(target).size / 1024 / 1024).toFixed(1), 'MB )');
