'use strict';
// uTools preload: starts the headless TodoSuper backend, registers AI tools and
// bridges the plugin shell (index.html / sticky-win.html) to the uTools API.

const path = require('path');
const { createRuntime, registerTools } = require('./lib/runtime');

const utools = (typeof window !== 'undefined' && window.utools) || (typeof globalThis !== 'undefined' && globalThis.utools) || null;

let runtime = null;
let stickyWin = null;
let stickyVisible = false;
let ipcRenderer = null;
let backend = { ok: false, info: null, error: null };
const listeners = new Set();

function mainFrameUrl(info) {
  if (!info || !info.url) return null;
  if (/[?&]embed=utools(?:&|$)/.test(info.url)) return info.url;
  return `${info.url}${info.url.includes('?') ? '&' : '?'}embed=utools`;
}

function getState() {
  // The main plugin page is always embedded in the uTools shell. Mark it so the
  // shared UI enables its sticky button and posts host messages to the shell.
  return { ok: backend.ok, url: mainFrameUrl(backend.info), error: backend.error };
}

function setState(patch) {
  backend = { ...backend, ...patch };
  const snapshot = getState();
  for (const cb of listeners) { try { cb(snapshot); } catch { /* ignore listener errors */ } }
}

function getWorkArea() {
  try {
    let d = null;
    if (utools && typeof utools.getPrimaryDisplay === 'function') d = utools.getPrimaryDisplay();
    else if (utools && typeof utools.getAllDisplays === 'function') { const all = utools.getAllDisplays(); d = all && all[0]; }
    const wa = d && (d.workArea || d.bounds);
    if (wa && wa.width > 0 && wa.height > 0) return wa;
  } catch { /* fall through */ }
  return { x: 0, y: 0, width: 1280, height: 800 };
}

function sendToSticky(channel, payload) {
  try {
    if (stickyWin && !(typeof stickyWin.isDestroyed === 'function' && stickyWin.isDestroyed()) && stickyWin.webContents) {
      stickyWin.webContents.send(channel, payload);
    }
  } catch { /* ignore */ }
}

function findStickyUrl() {
  const info = runtime && runtime.getInfo();
  if (!info) return null;
  const base = String(info.api || '').replace(/\/$/, '');
  return `${base}/sticky.html?token=${encodeURIComponent(info.token)}&embed=utools`;
}

function ensureSticky() {
  if (stickyWin) {
    try { if (typeof stickyWin.isDestroyed === 'function' && stickyWin.isDestroyed()) stickyWin = null; } catch { stickyWin = null; }
  }
  if (stickyWin) return Promise.resolve(stickyWin);
  return runtime.start().then((info) => new Promise((resolve) => {
    const url = findStickyUrl();
    if (!url) { resolve(null); return; }
    const wa = getWorkArea();
    const width = 340;
    const height = 430;
    const x = Math.round(wa.x + wa.width - width - 24);
    const y = Math.round(wa.y + wa.height - height - 24);
    const opts = {
      width, height, x, y,
      frame: false, transparent: true, backgroundColor: '#00000000', alwaysOnTop: true, skipTaskbar: true,
      resizable: false, minimizable: false, maximizable: false, fullscreenable: false, hasShadow: false,
      show: false, focusable: true,
      // uTools resolves the page and preload relative to the plugin root.
      webPreferences: { preload: 'sticky-preload.js', contextIsolation: false, nodeIntegration: false },
    };
    let done = false;
    const finish = (win) => { if (done) return; done = true; resolve(win); };
    try {
      // The custom window loads the local shell; the shell embeds the backend page in an iframe.
      const returned = utools.createBrowserWindow('sticky-win.html', opts, (win) => {
        try {
          if (!stickyWin && win && typeof win.show === 'function') stickyWin = win;
          if (stickyWin) {
            stickyWin.show();
            if (typeof stickyWin.setAlwaysOnTop === 'function') stickyWin.setAlwaysOnTop(true, 'screen-saver');
            sendToSticky('ts-sticky-init', { url });
          }
        } catch { /* ignore */ }
        finish(stickyWin);
      });
      // uTools returns the window object from createBrowserWindow.
      if (returned && typeof returned === 'object') stickyWin = returned;
      // Safety net: if the callback never fires, don't leave the promise pending forever.
      setTimeout(() => finish(stickyWin), 1500);
    } catch (e) {
      finish(null);
    }
  }));
}

function showSticky(win) {
  if (!win) return false;
  try {
    if (typeof win.isDestroyed === 'function' && win.isDestroyed()) return false;
    win.show();
    if (typeof win.setAlwaysOnTop === 'function') win.setAlwaysOnTop(true, 'screen-saver');
    stickyVisible = true;
    return true;
  } catch { return false; }
}

function hideSticky() {
  stickyVisible = false;
  try { if (stickyWin) stickyWin.hide(); } catch { /* ignore */ }
}

function toggleSticky() {
  if (stickyVisible) {
    let alive = true;
    try { alive = !(stickyWin && typeof stickyWin.isDestroyed === 'function' && stickyWin.isDestroyed()); } catch { alive = false; }
    if (alive) { hideSticky(); return Promise.resolve(false); }
    stickyVisible = false;
    try { stickyWin = null; } catch { /* ignore */ }
  }
  return ensureSticky().then((win) => {
    const shown = showSticky(win);
    if (shown) sendToSticky('ts-sticky-init', { url: findStickyUrl() });
    return shown;
  });
}

function init() {
  if (!utools) return null;
  try { ipcRenderer = require('electron').ipcRenderer; } catch { ipcRenderer = null; }

  runtime = createRuntime({
    pluginDir: __dirname,
    notify: (task) => {
      try { utools.showNotification(`TodoSuper 提醒：${task.title}${task.due_time ? `（${task.due_time}）` : ''}`, 'todo'); return true; }
      catch { return false; }
    },
    onStateChange: (ok, info) => {
      if (ok) {
        setState({ ok: true, info, error: null });
        // Backend restarted on a new port: point an existing sticky window at the fresh URL.
        if (stickyWin) sendToSticky('ts-sticky-init', { url: findStickyUrl() });
      }
      else setState({ ok: false, info: null });
    },
  });

  // AI Agent tools: declarations (description + inputSchema) come from plugin.json.
  registerTools(utools, runtime);

  function ensureStarted() {
    return runtime.start().then((info) => {
      setState({ ok: true, info, error: null });
      return getState();
    }).catch((e) => {
      setState({ ok: false, info: null, error: e && e.message ? e.message : String(e) });
      return getState();
    });
  }

  // Bridge for index.html (main plugin page).
  window.todoUtools = {
    getState,
    ensureStarted,
    onStateChange(cb) {
      listeners.add(cb);
      const snapshot = getState();
      if (snapshot.ok || snapshot.error) { try { cb(snapshot); } catch { /* ignore */ } }
      return () => listeners.delete(cb);
    },
    toggleSticky,
    hideSticky,
    showMain: () => { try { utools.showMainWindow(); } catch { /* ignore */ } },
    hideMain: () => { try { utools.hideMainWindow(); } catch { /* ignore */ } },
  };

  if (ipcRenderer) {
    ipcRenderer.on('ts-sticky-hide', () => hideSticky());
    ipcRenderer.on('ts-sticky-open-main', () => { try { utools.showMainWindow(); } catch { /* ignore */ } });
    ipcRenderer.on('ts-sticky-ready', () => sendToSticky('ts-sticky-refresh'));
  }

  if (typeof utools.onPluginEnter === 'function') {
    utools.onPluginEnter(() => { ensureStarted(); });
  }
  if (typeof utools.onPluginOut === 'function') {
    utools.onPluginOut((isKill) => {
      // Keep the backend + sticky window alive while the plugin is only hidden
      // (reminders keep firing); stop everything once uTools really unloads us.
      if (isKill) { try { runtime.stop(); } catch { /* ignore */ } }
    });
  }

  // Start immediately so the main page and reminders are ready the moment the plugin loads.
  ensureStarted();
  return { runtime, ensureStarted };
}

if (utools) {
  try { init(); } catch (e) { /* never break plugin loading because of a startup error */ }
}

module.exports = { init, toggleSticky, hideSticky, ensureSticky, getState, mainFrameUrl };
