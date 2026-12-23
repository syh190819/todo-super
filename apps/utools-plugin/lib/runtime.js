'use strict';
// uTools plugin runtime (pure Node, no uTools import): owns the headless
// todosuper-server.exe child process, the AI tools, reminder polling and the
// floating sticky window descriptor. preload.js wires it to the uTools API.

const { spawn } = require('child_process');
const path = require('path');
const fs = require('fs');
const http = require('http');
const https = require('https');
const { createClient, handlers, TOOL_NAMES, plugin } = require('./tools');

/** Tiny fetch-compatible client built on Node's http module (works on old Electron/Node too). */
function httpFetch(url, opts = {}) {
  return new Promise((resolve, reject) => {
    let target;
    try { target = new URL(url); } catch (e) { reject(e); return; }
    const lib = target.protocol === 'https:' ? https : http;
    const req = lib.request(target, { method: opts.method || 'GET', headers: opts.headers || {} }, (res) => {
      const chunks = [];
      res.on('data', (c) => chunks.push(c));
      res.on('end', () => {
        const body = Buffer.concat(chunks).toString('utf8');
        resolve({ ok: res.statusCode >= 200 && res.statusCode < 300, status: res.statusCode, text: async () => body });
      });
    });
    req.on('error', reject);
    if (opts.body) req.write(opts.body);
    req.end();
  });
}

function reminderText(task) {
  const when = [task.due, task.due_time].filter(Boolean).join(' ');
  return `TodoSuper 提醒：${task.title}${when ? `（${when}）` : ''}`;
}

function buildStickyUrl(info, view) {
  const base = String(info.api || info.url.replace(/\/?\?.*$/, '')).replace(/\/$/, '');
  return `${base}/sticky.html?token=${encodeURIComponent(info.token)}&embed=utools${view ? `&view=${encodeURIComponent(view)}` : ''}`;
}

/**
 * @param {object} options
 * @param {string} [options.pluginDir]    directory containing bin/, ui files
 * @param {string} [options.serverPath]   explicit path to todosuper-server.exe
 * @param {string} [options.dataDir]      overrides TODO_SUPER_DATA_DIR; omit to share the desktop app's database
 * @param {(task:object)=>(boolean|void|Promise<boolean|void>)} [options.notify]
 * @param {(ok:boolean, info?:object)=>void} [options.onStateChange]
 * @param {(ids:string[])=>void} [options.onReminders]
 * @param {number} [options.reminderIntervalMs] default 30000
 * @param {number} [options.timeoutMs] default 15000
 * @param {boolean} [options.reminders] set false to disable the poll timer
 * @param {boolean} [options.autoRestart] default true
 */
function createRuntime(options = {}) {
  const pluginDir = options.pluginDir || path.resolve(__dirname, '..');
  const serverPath = options.serverPath || path.join(pluginDir, 'bin', 'todosuper-server.exe');
  const fetchImpl = options.fetchImpl || httpFetch;
  const notify = options.notify || (() => {});
  const onStateChange = options.onStateChange || (() => {});
  const timeoutMs = options.timeoutMs || 15000;
  const reminderIntervalMs = options.reminderIntervalMs || 30000;
  const autoRestart = options.autoRestart !== false;

  const state = {
    child: null, ready: null, client: null, starting: null, stopped: false,
    reminderTimer: null, remindersBusy: false, restartTimer: null, restarts: 0,
  };

  function startReminders() {
    if (options.reminders === false || state.reminderTimer) return;
    const tick = () => { checkReminders().catch(() => {}); };
    state.reminderTimer = setInterval(tick, reminderIntervalMs);
    if (state.reminderTimer.unref) state.reminderTimer.unref();
    tick();
  }

  function stopReminders() {
    if (state.reminderTimer) clearInterval(state.reminderTimer);
    state.reminderTimer = null;
  }

  async function checkReminders() {
    if (!state.client || state.remindersBusy) return [];
    state.remindersBusy = true;
    const notified = [];
    try {
      const data = await state.client.get('/api/reminders/due?within=0');
      for (const task of (data && data.tasks) || []) {
        if (!state.client) break;
        let ok = true;
        try {
          const r = notify(task);
          ok = await (r && typeof r.then === 'function' ? r : Promise.resolve(r));
        } catch { ok = false; }
        if (ok === false) continue;
        try {
          await state.client.post(`/api/tasks/${encodeURIComponent(task.id)}/reminder/ack`, {});
          notified.push(task.id);
        } catch { /* ACK failed: will be retried on the next poll. */ }
      }
      if (notified.length && typeof options.onReminders === 'function') options.onReminders(notified);
    } finally {
      state.remindersBusy = false;
    }
    return notified;
  }

  function start() {
    if (state.ready && state.client) return Promise.resolve(state.ready);
    if (state.starting) return state.starting;
    state.stopped = false;
    state.starting = new Promise((resolve, reject) => {
      if (!fs.existsSync(serverPath)) {
        reject(new Error(`找不到后台程序：${serverPath}。请先运行构建脚本把 todosuper-server.exe 放到 bin 目录。`));
        return;
      }
      const env = { ...process.env };
      if (options.dataDir) env.TODO_SUPER_DATA_DIR = String(options.dataDir);
      let child;
      try {
        child = spawn(serverPath, [], { cwd: path.dirname(serverPath), env, stdio: ['pipe', 'pipe', 'pipe'], windowsHide: true });
      } catch (e) { reject(e); return; }
      state.child = child;
      let buffer = '';
      let errBuffer = '';
      let settled = false;
      const finish = (fn, value) => {
        if (settled) return;
        settled = true;
        clearTimeout(timer);
        state.starting = null;
        fn(value);
      };
      const timer = setTimeout(() => {
        try { child.kill(); } catch { /* ignore */ }
        finish(reject, new Error('后台程序启动超时（未收到 ready 信息）'));
      }, timeoutMs);
      child.stdout.setEncoding('utf8');
      child.stdout.on('data', (chunk) => {
        buffer += chunk;
        let idx;
        while ((idx = buffer.indexOf('\n')) >= 0) {
          const line = buffer.slice(0, idx).trim();
          buffer = buffer.slice(idx + 1);
          if (!line || settled) continue;
          try {
            const info = JSON.parse(line);
            if (!info || typeof info.api !== 'string') continue;
            state.ready = info;
            state.client = createClient({ api: info.api, token: info.token, fetchImpl });
            state.restarts = 0;
            finish(resolve, info);
            onStateChange(true, info);
            startReminders();
          } catch { /* not the ready line — ignore */ }
        }
      });
      child.stderr.setEncoding('utf8');
      child.stderr.on('data', (c) => { errBuffer = (errBuffer + c).slice(-2000); });
      child.on('error', (e) => finish(reject, new Error(`无法启动后台程序：${e.message}`)));
      child.on('exit', (code) => {
        if (!settled) finish(reject, new Error(`后台程序提前退出（code ${code}）：${errBuffer.trim()}`));
        if (state.child !== child) return;
        state.child = null;
        state.ready = null;
        state.client = null;
        stopReminders();
        onStateChange(false);
        if (autoRestart && !state.stopped && state.restarts < 5) {
          state.restarts += 1;
          state.restartTimer = setTimeout(() => {
            state.restartTimer = null;
            if (!state.stopped) start().catch(() => {});
          }, 500 * state.restarts);
          if (state.restartTimer.unref) state.restartTimer.unref();
        }
      });
      // Keep stdin referenced/held open: the server exits when this pipe closes.
      child.stdin.on('error', () => {});
    });
    return state.starting;
  }

  function stop() {
    state.stopped = true;
    if (state.restartTimer) clearTimeout(state.restartTimer);
    state.restartTimer = null;
    stopReminders();
    const child = state.child;
    state.child = null;
    state.ready = null;
    state.client = null;
    state.starting = null;
    if (child) {
      try { child.stdin.end(); } catch { /* ignore */ }
      try { child.kill(); } catch { /* ignore */ }
    }
  }

  async function callTool(name, params) {
    if (!Object.prototype.hasOwnProperty.call(handlers, name)) throw new Error(`未知工具：${name}`);
    await start();
    if (!state.client) throw new Error('TodoSuper 后台尚未就绪，请稍后重试');
    return handlers[name](params || {}, state.client);
  }

  return {
    start, stop, callTool, checkReminders,
    getInfo: () => state.ready,
    isRunning: () => !!(state.child && state.ready),
    serverPath,
  };
}

/**
 * Register every tool declared in plugin.json with the uTools AI Agent.
 * `description`/`inputSchema` come from plugin.json; registerTool only takes (name, handler).
 * Errors are returned as `{ok:false,error}` so the AI can read and react to them.
 */
function registerTools(utools, runtime) {
  if (!utools || typeof utools.registerTool !== 'function') return 0;
  let count = 0;
  for (const name of TOOL_NAMES) {
    utools.registerTool(name, async (params) => {
      try {
        return await runtime.callTool(name, params || {});
      } catch (e) {
        return { ok: false, error: e && e.message ? e.message : String(e) };
      }
    });
    count += 1;
  }
  return count;
}

module.exports = { createRuntime, registerTools, httpFetch, buildStickyUrl, reminderText };
