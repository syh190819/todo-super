'use strict';
// Preload for the uTools custom sticky window (sticky-win.html).
// Receives the backend iframe URL from the plugin's main preload and forwards
// the shell's actions back to it with utools.sendToParent().

const { ipcRenderer } = require('electron');
const utools = (typeof window !== 'undefined' && window.utools) || (typeof globalThis !== 'undefined' && globalThis.utools) || null;

function send(channel, payload) {
  try { if (utools && typeof utools.sendToParent === 'function') utools.sendToParent(channel, payload); } catch { /* ignore */ }
}

window.todoStickyHost = {
  /** cb({url}) is called whenever the main preload pushes the iframe URL. */
  onInit(cb) { ipcRenderer.on('ts-sticky-init', (_e, data) => { try { cb(data || {}); } catch { /* ignore */ } }); },
  /** Header refresh button: ask the embedded page to reload its data. */
  refresh() { send('ts-sticky-refresh-request'); },
  /** Hide the sticky window (the main preload owns the BrowserWindow). */
  hide() { send('ts-sticky-hide'); },
  /** Bring the uTools main window to front. */
  openMain() { send('ts-sticky-open-main'); },
  ready() { send('ts-sticky-ready'); },
};
