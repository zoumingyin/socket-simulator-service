'use strict';

/**
 * 生成 Tauri 所需图标（自包含，纯 Node 实现，无需外部依赖 / tauri CLI）。
 * 输出到 src-tauri/icons：32x32.png / 128x128.png / 128x128@2x.png / icon.ico / icon.icns
 */

const fs = require('fs');
const path = require('path');
const zlib = require('zlib');

// ---------- PNG 编码 ----------
const CRC_TABLE = (() => {
  const t = [];
  for (let n = 0; n < 256; n++) {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    t[n] = c >>> 0;
  }
  return t;
})();
function crc32(buf) {
  let c = 0xffffffff;
  for (let i = 0; i < buf.length; i++) c = CRC_TABLE[(c ^ buf[i]) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}
function pngChunk(type, data) {
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length, 0);
  const t = Buffer.from(type, 'ascii');
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(Buffer.concat([t, data])), 0);
  return Buffer.concat([len, t, data, crc]);
}
function encodePNG(size, rgba) {
  const sig = Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]);
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(size, 0);
  ihdr.writeUInt32BE(size, 4);
  ihdr[8] = 8; // bit depth
  ihdr[9] = 6; // RGBA
  const raw = Buffer.alloc((size * 4 + 1) * size);
  for (let y = 0; y < size; y++) {
    raw[y * (size * 4 + 1)] = 0; // filter: none
    rgba.copy(raw, y * (size * 4 + 1) + 1, y * size * 4, (y + 1) * size * 4);
  }
  const idat = zlib.deflateSync(raw);
  return Buffer.concat([sig, pngChunk('IHDR', ihdr), pngChunk('IDAT', idat), pngChunk('IEND', Buffer.alloc(0))]);
}

// ---------- 绘制图标：蓝色圆环 + 白色圆心 ----------
function drawIcon(size) {
  const rgba = Buffer.alloc(size * size * 4); // 全透明
  const cx = size / 2;
  const cy = size / 2;
  const outer = size * 0.44;
  const inner = size * 0.20;
  for (let y = 0; y < size; y++) {
    for (let x = 0; x < size; x++) {
      const dx = x + 0.5 - cx;
      const dy = y + 0.5 - cy;
      const d = Math.sqrt(dx * dx + dy * dy);
      const i = (y * size + x) * 4;
      if (d <= outer) {
        rgba[i] = 37; rgba[i + 1] = 99; rgba[i + 2] = 235; rgba[i + 3] = 255; // #2563eb
        if (d <= inner) {
          rgba[i] = 255; rgba[i + 1] = 255; rgba[i + 2] = 255; rgba[i + 3] = 255; // 白心
        }
      }
    }
  }
  return rgba;
}

// ---------- ICO（可内嵌 PNG） ----------
function buildICO(pngs) {
  const header = Buffer.alloc(6);
  header.writeUInt16LE(0, 0);
  header.writeUInt16LE(1, 2); // type image
  header.writeUInt16LE(pngs.length, 4);
  let offset = 6 + pngs.length * 16;
  const entries = [];
  const datas = [];
  for (const { size, data } of pngs) {
    const e = Buffer.alloc(16);
    e[0] = size >= 256 ? 0 : size;
    e[1] = size >= 256 ? 0 : size;
    e[2] = 0; // colors
    e[3] = 0; // reserved
    e.writeUInt16LE(1, 4); // planes
    e.writeUInt16LE(32, 6); // bit count
    e.writeUInt32LE(data.length, 8);
    e.writeUInt32LE(offset, 12);
    entries.push(e);
    datas.push(data);
    offset += data.length;
  }
  return Buffer.concat([header, ...entries, ...datas]);
}

// ---------- ICNS（PNG 类型 ic07/ic08/ic09/ic10） ----------
function buildICNS(entries) {
  const parts = [];
  let total = 8;
  for (const { type, data } of entries) {
    const h = Buffer.alloc(8);
    h.write(type, 0, 'ascii');
    h.writeUInt32BE(data.length + 8, 4);
    parts.push(h, data);
    total += data.length + 8;
  }
  const head = Buffer.alloc(8);
  head.write('icns', 0, 'ascii');
  head.writeUInt32BE(total, 4);
  return Buffer.concat([head, ...parts]);
}

// ---------- 主流程 ----------
const outDir = path.join(__dirname, '..', 'src-tauri', 'icons');
fs.mkdirSync(outDir, { recursive: true });

const sizes = [32, 128, 256, 512, 1024];
const pngCache = {};
for (const s of sizes) {
  const buf = encodePNG(s, drawIcon(s));
  pngCache[s] = buf;
  const name = s === 256 ? '128x128@2x.png' : `${s}x${s}.png`;
  fs.writeFileSync(path.join(outDir, name), buf);
  console.log('生成', name);
}

fs.writeFileSync(path.join(outDir, 'icon.ico'), buildICO([32, 128, 256].map((s) => ({ size: s, data: pngCache[s] }))));
console.log('生成 icon.ico');

fs.writeFileSync(
  path.join(outDir, 'icon.icns'),
  buildICNS([
    { type: 'ic07', data: pngCache[128] },
    { type: 'ic08', data: pngCache[256] },
    { type: 'ic09', data: pngCache[512] },
    { type: 'ic10', data: pngCache[1024] }
  ])
);
console.log('生成 icon.icns');
console.log('图标生成完成 ->', outDir);
