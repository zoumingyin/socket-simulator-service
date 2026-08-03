'use strict';

/* ============ HTTP 服务后台管理系统 - 前端逻辑 ============ */

const state = {
  services: [],
  currentId: null
};

const $ = (sel) => document.querySelector(sel);
const $$ = (sel) => document.querySelectorAll(sel);

// ---------- API 封装 ----------
async function api(method, path, body) {
  const opts = { method, headers: {} };
  if (body !== undefined) {
    opts.headers['Content-Type'] = 'application/json';
    opts.body = JSON.stringify(body);
  }
  const res = await fetch(path, opts);
  let data = null;
  try { data = await res.json(); } catch (e) { /* 可能无 body */ }
  if (!res.ok) {
    const msg = (data && data.error) || ('请求失败 (' + res.status + ')');
    throw new Error(msg);
  }
  return data;
}

function toast(msg) {
  const t = $('#toast');
  t.textContent = msg;
  t.classList.remove('hidden');
  clearTimeout(t._timer);
  t._timer = setTimeout(() => t.classList.add('hidden'), 2200);
}

// ---------- 服务列表 ----------
async function loadServices() {
  try {
    const data = await api('GET', '/admin/api/services');
    state.services = data.services || [];
    renderList();
    if (state.currentId && !state.services.find((s) => s.id === state.currentId)) {
      state.currentId = null;
      clearDetail();
    } else if (state.currentId) {
      renderDetail(state.services.find((s) => s.id === state.currentId));
    }
  } catch (e) {
    $('#serviceList').innerHTML = '<div class="empty">加载失败：' + e.message + '</div>';
  }
}

function renderList() {
  const box = $('#serviceList');
  if (!state.services.length) {
    box.innerHTML = '<div class="empty">暂无服务，点击右上角「新增服务」</div>';
    return;
  }
  box.innerHTML = state.services.map((s) => `
    <div class="svc-item ${s.id === state.currentId ? 'active' : ''}" data-id="${s.id}">
      <div class="svc-top">
        <span class="svc-name">${esc(s.name)}</span>
        <span class="tag ${s.enabled ? 'tag-on' : 'tag-off'}">${s.enabled ? '启用' : '停用'}</span>
      </div>
      <div class="svc-base">${esc(s.basePath)}</div>
      <div class="svc-meta">
        <span class="muted" style="font-size:12px">${s.rules ? s.rules.length : 0} 条规则</span>
      </div>
      <div class="svc-actions">
        <button class="btn btn-ghost btn-sm" data-act="test" data-id="${s.id}">测试</button>
        <button class="btn btn-ghost btn-sm" data-act="del" data-id="${s.id}">删除</button>
      </div>
    </div>
  `).join('');

  // 绑定点击
  $$('.svc-item').forEach((el) => {
    el.addEventListener('click', (e) => {
      if (e.target.dataset.act) return; // 按钮单独处理
      selectService(el.dataset.id);
    });
  });
  $$('[data-act="test"]').forEach((b) =>
    b.addEventListener('click', (e) => { e.stopPropagation(); selectService(b.dataset.id); switchTab('test'); })
  );
  $$('[data-act="del"]').forEach((b) =>
    b.addEventListener('click', (e) => { e.stopPropagation(); confirmDelete(b.dataset.id); })
  );
}

function esc(s) {
  return String(s == null ? '' : s).replace(/[&<>"']/g, (c) =>
    ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c])
  );
}

// ---------- 详情 ----------
function selectService(id) {
  state.currentId = id;
  const svc = state.services.find((s) => s.id === id);
  renderDetail(svc);
  renderList();
}

function clearDetail() {
  $('#detailEmpty').classList.remove('hidden');
  $('#detailBody').classList.add('hidden');
}

function renderDetail(svc) {
  if (!svc) return;
  $('#detailEmpty').classList.add('hidden');
  $('#detailBody').classList.remove('hidden');

  $('#dName').textContent = svc.name;
  $('#dBase').textContent = svc.basePath;
  $('#dEnabled').checked = svc.enabled;
  $('#dEnabledLabel').textContent = svc.enabled ? '已启用' : '已停用';

  // 配置表单
  $('#fName').value = svc.name;
  $('#fBase').value = svc.basePath;
  $('#fDesc').value = svc.description || '';
  $('#fDefStatus').value = svc.defaultStatusCode || 200;
  $('#fDefResp').value = svc.defaultResponse || '';

  // 测试前缀
  $('#tPrefix').textContent = svc.basePath;
  $('#tPath').value = '/';
  $('#tBody').value = '';
  $('#testResult').classList.add('hidden');

  renderRules(svc);
}

// ---------- 标签切换 ----------
function switchTab(name) {
  $$('.tab').forEach((t) => t.classList.toggle('active', t.dataset.tab === name));
  $$('.tab-panel').forEach((p) => p.classList.toggle('active', p.id === 'panel-' + name));
}
$$('.tab').forEach((t) => t.addEventListener('click', () => switchTab(t.dataset.tab)));

// ---------- 配置保存 ----------
$('#configForm').addEventListener('submit', async (e) => {
  e.preventDefault();
  const id = state.currentId;
  if (!id) return;
  const payload = {
    name: $('#fName').value.trim(),
    basePath: $('#fBase').value.trim(),
    description: $('#fDesc').value.trim(),
    defaultStatusCode: Number($('#fDefStatus').value) || 200,
    defaultResponse: $('#fDefResp').value
  };
  const msg = $('#configMsg');
  try {
    await api('PUT', '/admin/api/services/' + id, payload);
    msg.textContent = '已保存 ✓'; msg.className = 'msg msg-ok';
    await loadServices();
    selectService(id);
    toast('配置已保存，接口已同步');
  } catch (err) {
    msg.textContent = err.message; msg.className = 'msg msg-err';
  }
});

// ---------- 启用/停用 ----------
$('#dEnabled').addEventListener('change', async (e) => {
  const id = state.currentId;
  if (!id) return;
  try {
    await api('PUT', '/admin/api/services/' + id, { enabled: e.target.checked });
    $('#dEnabledLabel').textContent = e.target.checked ? '已启用' : '已停用';
    await loadServices();
    selectService(id);
    toast(e.target.checked ? '服务已启用，接口可访问' : '服务已停用');
  } catch (err) {
    e.target.checked = !e.target.checked;
    toast('操作失败：' + err.message);
  }
});

// ---------- 复制接口地址 ----------
$('#btnCopy').addEventListener('click', async () => {
  const svc = state.services.find((s) => s.id === state.currentId);
  if (!svc) return;
  const url = location.origin + svc.basePath;
  try {
    await navigator.clipboard.writeText(url);
    toast('已复制：' + url);
  } catch (e) {
    toast('复制失败，地址：' + url);
  }
});

// ---------- 删除 ----------
async function confirmDelete(id) {
  const svc = state.services.find((s) => s.id === id);
  if (!svc) return;
  if (!confirm('确认删除服务「' + svc.name + '」？删除后其 HTTP 接口将不可访问。')) return;
  try {
    await api('DELETE', '/admin/api/services/' + id);
    if (state.currentId === id) { state.currentId = null; clearDetail(); }
    await loadServices();
    toast('已删除服务');
  } catch (err) {
    toast('删除失败：' + err.message);
  }
}
$('#btnDelete').addEventListener('click', () => { if (state.currentId) confirmDelete(state.currentId); });

// ---------- 新增服务弹窗 ----------
function openModal() { $('#modal').classList.remove('hidden'); $('#aName').focus(); }
function closeModal() { $('#modal').classList.add('hidden'); $('#addMsg').textContent = ''; $('#addForm').reset(); }
$('#btnAdd').addEventListener('click', openModal);
$('#modalClose').addEventListener('click', closeModal);
$('#modal').addEventListener('click', (e) => { if (e.target === $('#modal')) closeModal(); });

$('#addForm').addEventListener('submit', async (e) => {
  e.preventDefault();
  const payload = {
    name: $('#aName').value.trim(),
    basePath: $('#aBase').value.trim(),
    description: $('#aDesc').value.trim(),
    enabled: true
  };
  const msg = $('#addMsg');
  try {
    const data = await api('POST', '/admin/api/services', payload);
    closeModal();
    await loadServices();
    selectService(data.service.id);
    toast('服务已创建，接口可访问：' + data.service.basePath);
  } catch (err) {
    msg.textContent = err.message; msg.className = 'msg msg-err';
  }
});

// ---------- 规则管理 ----------
function renderRules(svc) {
  const list = $('#ruleList');
  const rules = svc.rules || [];
  if (!rules.length) {
    list.innerHTML = '<div class="empty">暂无规则，点击下方「新增规则」</div>';
    return;
  }
  list.innerHTML = rules.map((r) => `
    <div class="rule-card" data-rid="${r.id}">
      <div class="rc-top">
        <span class="rc-method">${esc(r.method)}</span>
        <span class="rc-path">${esc(svc.basePath)}${r.path === '/' ? '' : esc(r.path)}</span>
        <span class="rc-desc">${esc(r.description || '')}</span>
      </div>
      <div class="rc-preview">${esc(previewResp(r.response))}</div>
      <div class="rc-actions">
        <button class="btn btn-ghost btn-sm" data-ract="edit" data-rid="${r.id}">编辑</button>
        <button class="btn btn-danger btn-sm" data-ract="del" data-rid="${r.id}">删除</button>
      </div>
    </div>
  `).join('');

  $$('[data-ract="edit"]').forEach((b) =>
    b.addEventListener('click', () => openRuleEditor(b.dataset.rid)));
  $$('[data-ract="del"]').forEach((b) =>
    b.addEventListener('click', () => deleteRule(b.dataset.rid)));
}

function previewResp(s) {
  if (!s) return '(空)';
  const max = 200;
  return s.length > max ? s.slice(0, max) + ' …' : s;
}

$('#btnAddRule').addEventListener('click', () => openRuleEditor(null));

function openRuleEditor(rid) {
  const svc = state.services.find((s) => s.id === state.currentId);
  if (!svc) return;
  const editor = $('#ruleEditor');
  editor.classList.remove('hidden');
  if (rid) {
    const r = (svc.rules || []).find((x) => x.id === rid);
    $('#ruleEditorTitle').textContent = '编辑规则';
    $('#rId').value = r.id;
    $('#rMethod').value = r.method;
    $('#rPath').value = r.path;
    $('#rStatus').value = r.statusCode;
    $('#rDelay').value = r.delay || 0;
    $('#rContentType').value = r.contentType;
    $('#rResp').value = r.response;
    $('#rDesc').value = r.description || '';
  } else {
    $('#ruleEditorTitle').textContent = '新增规则';
    $('#ruleForm').reset();
    $('#rId').value = '';
    $('#rMethod').value = 'GET';
    $('#rPath').value = '/';
    $('#rStatus').value = 200;
    $('#rDelay').value = 0;
    $('#rContentType').value = 'application/json';
  }
  $('#ruleMsg').textContent = '';
  $('#rResp').focus();
}

$('#btnCancelRule').addEventListener('click', () => $('#ruleEditor').classList.add('hidden'));

$('#ruleForm').addEventListener('submit', async (e) => {
  e.preventDefault();
  const id = state.currentId;
  if (!id) return;
  const svc = state.services.find((s) => s.id === id);
  const rules = (svc.rules || []).map((r) => ({ ...r }));
  const rid = $('#rId').value;
  const rule = {
    id: rid || undefined,
    method: $('#rMethod').value,
    path: $('#rPath').value.trim() || '/',
    statusCode: Number($('#rStatus').value) || 200,
    delay: Number($('#rDelay').value) || 0,
    contentType: $('#rContentType').value.trim() || 'application/json',
    response: $('#rResp').value,
    description: $('#rDesc').value.trim()
  };
  if (rid) {
    const idx = rules.findIndex((r) => r.id === rid);
    if (idx >= 0) rules[idx] = rule; else rules.push(rule);
  } else {
    rules.push(rule);
  }
  const msg = $('#ruleMsg');
  try {
    await api('PUT', '/admin/api/services/' + id + '/rules', { rules });
    $('#ruleEditor').classList.add('hidden');
    await loadServices();
    selectService(id);
    toast('规则已保存');
  } catch (err) {
    msg.textContent = err.message; msg.className = 'msg msg-err';
  }
});

async function deleteRule(rid) {
  const id = state.currentId;
  if (!id) return;
  if (!confirm('确认删除该规则？')) return;
  const svc = state.services.find((s) => s.id === id);
  const rules = (svc.rules || []).filter((r) => r.id !== rid);
  try {
    await api('PUT', '/admin/api/services/' + id + '/rules', { rules });
    await loadServices();
    selectService(id);
    toast('规则已删除');
  } catch (err) {
    toast('删除失败：' + err.message);
  }
}

// ---------- 接口测试 ----------
$('#testForm').addEventListener('submit', async (e) => {
  e.preventDefault();
  const svc = state.services.find((s) => s.id === state.currentId);
  if (!svc) return;
  const method = $('#tMethod').value;
  let rel = $('#tPath').value.trim();
  if (!rel.startsWith('/')) rel = '/' + rel;
  const url = svc.basePath + (rel === '/' ? '' : rel);
  const bodyRaw = $('#tBody').value.trim();

  const result = $('#testResult');
  const output = $('#tOutput');
  const statusPill = $('#tStatus');
  result.classList.remove('hidden');
  statusPill.textContent = '请求中…';
  statusPill.className = 'status-pill';
  output.textContent = '正在调用 ' + method + ' ' + url + ' …';

  const t0 = performance.now();
  try {
    const opts = { method, headers: { 'Content-Type': 'application/json' } };
    if (bodyRaw && ['POST', 'PUT', 'PATCH', 'DELETE'].includes(method)) {
      opts.body = bodyRaw;
    }
    const res = await fetch(url, opts);
    const text = await res.text();
    const dt = (performance.now() - t0).toFixed(0);
    statusPill.textContent = res.status + ' ' + (res.statusText || '');
    statusPill.className = 'status-pill ' + (res.status < 300 ? 'status-2xx' : res.status < 500 ? 'status-4xx' : 'status-5xx');
    $('#tTime').textContent = dt + ' ms';
    let pretty = text;
    try { pretty = JSON.stringify(JSON.parse(text), null, 2); } catch (e) { /* 非 JSON 原样 */ }
    output.textContent = pretty;
  } catch (err) {
    const dt = (performance.now() - t0).toFixed(0);
    statusPill.textContent = 'ERROR';
    statusPill.className = 'status-pill status-5xx';
    $('#tTime').textContent = dt + ' ms';
    output.textContent = '调用失败：' + err.message + '\n\n（请确认服务已启用且地址正确）';
  }
});

// ---------- 健康检测 ----------
async function checkHealth() {
  const badge = $('#healthBadge');
  try {
    await api('GET', '/admin/api/health');
    badge.textContent = '系统正常';
    badge.className = 'badge badge-ok';
  } catch (e) {
    badge.textContent = '系统异常';
    badge.className = 'badge badge-err';
  }
}

// ---------- 初始化 ----------
async function init() {
  $('#portHint').textContent = '服务地址：' + location.origin;
  await checkHealth();
  await loadServices();
  // 自动选中第一个服务
  if (state.services.length && !state.currentId) selectService(state.services[0].id);
}
init();
setInterval(checkHealth, 15000);
