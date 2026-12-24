/* TodoSuper shared Web UI — vanilla JS, HTTP API client for todo-core.
 * Views: today / inbox / planned / all / done / project / tag / quadrant / board /
 *        calendar / focus (pomodoro) / stats
 * Features: quick-add with live Chinese NL preview, task editor modal, subtasks-less
 *        flat model, drag-free reorder buttons, undo toast, auto refresh.
 */
(() => {
  'use strict';

  // ------------------------------------------------------------ utilities
  const $ = (sel, root = document) => root.querySelector(sel);
  const esc = (s) => String(s ?? '').replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  const pad = (n) => String(n).padStart(2, '0');
  const todayStr = () => { const d = new Date(); return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`; };
  const addDays = (ds, n) => { const [y, m, d] = ds.split('-').map(Number); const t = new Date(y, m - 1, d + n); return `${t.getFullYear()}-${pad(t.getMonth() + 1)}-${pad(t.getDate())}`; };
  const dayOfWeek = (ds) => { const [y, m, d] = ds.split('-').map(Number); return new Date(y, m - 1, d).getDay(); };

  // Percent-encode path segment (ids are UUIDs — safe).
  const enc = encodeURIComponent;
  // ---- Monochrome SVG icon system (single-color, currentColor) ----
  const ICON_PATHS = {
    calendarToday: '<path d="M19 3h-1V1h-2v2H8V1H6v2H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2V5a2 2 0 0 0-2-2zm0 16H5V9h14v10zM7 11h4v4H7z"/>',
    inbox: '<path d="M19 3H5a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2V5a2 2 0 0 0-2-2zm0 12h-4a3 3 0 0 1-6 0H5V5h14v10z"/>',
    event: '<path d="M19 3h-1V1h-2v2H8V1H6v2H5a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2V5a2 2 0 0 0-2-2zm0 18H5V9h14v12z"/>',
    list: '<path d="M3 5h2v2H3zm4 0h14v2H7zM3 11h2v2H3zm4 0h14v2H7zM3 17h2v2H3zm4 0h14v2H7z"/>',
    checkCircle: '<path d="M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20zm-1.2 14.6-4.3-4.3 1.4-1.4 2.9 2.9 5.9-5.9 1.4 1.4z"/>',
    grid: '<path d="M4 4h7v7H4zm9 0h7v7h-7zM4 13h7v7H4zm9 0h7v7h-7z"/>',
    columns: '<path d="M3 4h4v16H3zm7 0h4v16h-4zm7 0h4v16h-4z"/>',
    calendar: '<path d="M19 3h-1V1h-2v2H8V1H6v2H5a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h14a2 2 0 0 0 2-2V5a2 2 0 0 0-2-2zm0 18H5V9h14v12z"/>',
    dot: '<circle cx="12" cy="12" r="7"/>',
    timer: '<path d="M9 1h6v2H9zm3 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16zm1 9h-2V8h2z"/>',
    barChart: '<path d="M3 13h4v8H3zm7-6h4v14h-4zm7-4h4v18h-4z"/>',
    folder: '<path d="M10 4H4a2 2 0 0 0-2 2v12a2 2 0 0 0 2 2h16a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-8z"/>',
    label: '<path d="M21.4 11.6 12.4 2.6A2 2 0 0 0 11 2H4a2 2 0 0 0-2 2v7a2 2 0 0 0 .6 1.4l9 9a2 2 0 0 0 2.8 0l7-7a2 2 0 0 0 0-2.8zM6.5 8A1.5 1.5 0 1 1 8 6.5 1.5 1.5 0 0 1 6.5 8z"/>',
    plus: '<path d="M19 11h-6V5h-2v6H5v2h6v6h2v-6h6z"/>',
    check: '<path d="M9 16.2 4.8 12l-1.4 1.4L9 19 21 7l-1.4-1.4z"/>',
    clock: '<path d="M12 2a10 10 0 1 0 0 20 10 10 0 0 0 0-20zm1 10.6V6h-2v7.4l4.7 2.8 1-1.7z"/>',
    bell: '<path d="M12 22a2 2 0 0 0 2-2h-4a2 2 0 0 0 2 2zm6-6v-5a6 6 0 0 0-5-5.9V4a1 1 0 0 0-2 0v1.1A6 6 0 0 0 6 11v5l-2 2v1h16v-1z"/>',
    repeat: '<path d="M7 7h10v3l4-4-4-4v3H5v6h2zm10 10H7v-3l-4 4 4 4v-3h12v-6h-2z"/>',
    hourglass: '<path d="M6 2v6l4 4-4 4v6h12v-6l-4-4 4-4V2zm2 2h8v3.2l-4 4-4-4zM8 14.8l4 4 4-4V20H8z"/>',
    edit: '<path d="M3 17.2V21h3.8l11-11-3.8-3.8zM20.7 7.3a1 1 0 0 0 0-1.4l-2.6-2.6a1 1 0 0 0-1.4 0l-2.2 2.2 3.8 3.8z"/>',
    trash: '<path d="M6 19a2 2 0 0 0 2 2h8a2 2 0 0 0 2-2V7H6zM19 4h-3.5l-1-1h-5l-1 1H5v2h14z"/>',
    pause: '<path d="M6 5h4v14H6zm8 0h4v14h-4z"/>',
    play: '<path d="M8 5v14l11-7z"/>',
    replay: '<path d="M12 5V1L7 6l5 5V7a6 6 0 1 1-6 6H4a8 8 0 1 0 8-8z"/>',
    skipNext: '<path d="M6 5v14l8-7zM16 5h2v14h-2z"/>',
    flag: '<path d="M6 3h2v18H6zM9 4h11l-3 4.5L20 13H9z"/>',
    star: '<path d="m12 2 3.1 6.3 6.9 1-5 4.9 1.2 6.8L12 17.8 5.8 21l1.2-6.8-5-4.9 6.9-1z"/>',
    bolt: '<path d="M13 2 4 14h6l-1 8 9-12h-6z"/>',
    archive: '<path d="M3 4h18v4H3zM5 9h14v11H5zm5 2v2h4v-2z"/>',
    chevronLeft: '<path d="M15.4 7.4 14 6l-6 6 6 6 1.4-1.4L10.8 12z"/>',
    chevronRight: '<path d="M8.6 16.6 10 18l6-6-6-6-1.4 1.4L13.2 12z"/>',
    close: '<path d="M19 6.4 17.6 5 12 10.6 6.4 5 5 6.4 10.6 12 5 17.6 6.4 19 12 13.4 17.6 19 19 17.6 13.4 12z"/>'
  };
  const svgIcon = (name, cls = '') => `<svg class="ico-svg${cls ? ' ' + cls : ''}" viewBox="0 0 24 24" fill="currentColor" focusable="false" aria-hidden="true">${ICON_PATHS[name] || ''}</svg>`;

  // ------------------------------------------------------------ API client
  // Desktop: same origin. uTools plugin: ?api=http://127.0.0.1:PORT&token=...
  const params = new URLSearchParams(location.search);
  const API_BASE = (params.get('api') || '').replace(/\/$/, '');
  const API_TOKEN = params.get('token') || '';
  // uTools plugin embeds this page in an iframe; sticky/host chrome lives in the plugin shell.
  const EMBED = params.get('embed') === 'utools';
  // v2: 「全部」成为默认视图；旧版保存的 ts.view（可能是 today）不再沿用。
  const VIEW_KEY = 'ts.view.v2';
  const TL = window.TodoLayout;

  async function api(method, path, body) {
    const headers = { 'Content-Type': 'application/json' };
    if (API_TOKEN) headers['x-todo-token'] = API_TOKEN;
    const res = await fetch(API_BASE + path, { method, headers, body: body === undefined ? undefined : JSON.stringify(body) });
    const text = await res.text();
    let data;
    try { data = text ? JSON.parse(text) : null; } catch { data = text; }
    if (!res.ok) throw new Error((data && data.error) || `HTTP ${res.status}`);
    return data;
  }

  // ------------------------------------------------------------ app state
  const state = {
    view: 'all',
    layout: TL.DEFAULT_LAYOUT,
    defaultLayout: TL.DEFAULT_LAYOUT,
    rememberLayout: true,
    drag: null,
    projectId: null,
    tag: null,
    search: '',
    quickDraft: '',
    bootstrap: { projects: [], tasks: [], stats: null },
    tasks: [],
    projects: [],
    stats: null,
    loading: false,
    error: '',
    focus: loadJSON('ts.focus', null), // {taskId, minutes, startedAt, running, mode:'focus'|'break', customMinutes}
    expanded: new Set(),
    selected: null,
  };

  function loadJSON(k, dflt) { try { const v = localStorage.getItem(k); return v ? JSON.parse(v) : dflt; } catch { return dflt; } }
  function saveJSON(k, v) { try { localStorage.setItem(k, JSON.stringify(v)); } catch {} }

  // ------------------------------------------------------------ toast
  function toast(msg, opts = {}) {
    const host = $('#toasts');
    const el = document.createElement('div');
    el.className = 'toast';
    el.innerHTML = `<span>${esc(msg)}</span>`;
    if (opts.action) {
      const b = document.createElement('button');
      b.textContent = opts.action;
      b.onclick = () => { el.remove(); opts.onAction?.(); };
      el.appendChild(b);
    }
    host.appendChild(el);
    setTimeout(() => el.remove(), opts.duration || 4200);
  }

  // ------------------------------------------------------------ bootstrap
  async function refresh(keepView = true) {
    clearSearch(); // a manual refresh always returns to the unfiltered current view
    state.loading = true;
    state.error = '';
    render();
    try {
      const b = await api('GET', '/api/bootstrap');
      state.bootstrap = b;
      state.tasks = b.tasks;
      state.projects = b.projects;
      state.stats = b.stats;
      await applyViewFilter();
    } catch (e) {
      state.error = e.message || String(e);
    } finally {
      state.loading = false;
      render();
    }
  }

  async function reloadTasksOnly() {
    try {
      const b = await api('GET', '/api/bootstrap');
      state.bootstrap = b;
      state.tasks = b.tasks;
      state.projects = b.projects;
      state.stats = b.stats;
      await applyViewFilter();
      render();
    } catch (e) { toast(`刷新失败：${e.message}`); }
  }

  // The server returns open tasks sorted by due/priority; views filter client-side
  // from the full open list, and fetch done/non-open via API when needed.
  // Search is a view-scoped, case-insensitive filter over title / notes / tags /
  // project name. It is applied identically to every view after that view's own filter.
  function filterBySearch(list) {
    const q = state.search.trim().toLowerCase();
    if (!q) return list;
    return list.filter((t) => {
      const p = state.projects.find((x) => x.id === t.project_id);
      return [t.title, t.notes, (t.tags || []).join(' '), p?.name || ''].some((v) => String(v || '').toLowerCase().includes(q));
    });
  }

  // Category owns the data scope. Layouts never add/remove tasks here: whatever
  // this function produces is exactly the set every layout must display.
  async function applyViewFilter() {
    const v = state.view;
    const today = todayStr();
    try {
      if (v === 'done') {
        state.tasks = filterBySearch(await api('GET', '/api/tasks?status=done&limit=200'));
        return;
      }
      if (v === 'all') {
        state.tasks = filterBySearch(await api('GET', '/api/tasks?status=all'));
        return;
      }
      let list = state.bootstrap.tasks.slice();
      if (v === 'today') {
        list = list.filter((t) => t.status === 'open' && ((t.due && (t.due < today || t.due === today)) || isImportant(t) || isUrgent(t)));
      } else if (v === 'inbox') {
        list = list.filter((t) => t.status === 'open' && !t.project_id);
      } else if (v === 'planned') {
        list = list.filter((t) => t.status === 'open' && t.due);
      } else if (v === 'project') {
        list = list.filter((t) => t.status === 'open' && (state.projectId === 'inbox' ? !t.project_id : t.project_id === state.projectId));
      } else if (v === 'tag') {
        list = list.filter((t) => t.status === 'open' && (t.tags || []).includes(state.tag));
      }
      // focus/stats and any other category-less utility page use all open tasks.
      state.tasks = filterBySearch(list);
    } catch (e) {
      state.error = e.message || String(e);
    }
  }

  // ------------------------------------------------------------ view meta
  const VIEW_TITLES = {
    today: ['今日', '今天到期 + 逾期 + 重要或紧急（程度 ≥ 3）'],
    inbox: ['收件箱', '尚未归入清单的任务'],
    planned: ['计划', '有截止日期的任务'],
    all: ['全部', '包括已完成和已取消'],
    done: ['已完成', '最近完成的任务'],
    project: ['清单', ''],
    tag: ['标签', ''],
    focus: ['番茄钟', '专注计时，关联任务'],
    stats: ['统计', '完成趋势、专注时长与连续天数'],
  };

  function viewMeta() {
    let [title, meta] = VIEW_TITLES[state.view] || ['待办', ''];
    if (state.view === 'project') {
      const p = state.projects.find((x) => x.id === state.projectId);
      title = p ? p.name : '清单';
      meta = '清单视图';
    } else if (state.view === 'tag') {
      title = `# ${state.tag}`;
      meta = '标签视图';
    }
    if (TL.isCategoryView(state.view)) meta = `${meta ? meta + ' · ' : ''}展示形式：${TL.layoutLabel(state.layout)}`;
    if (state.search.trim()) meta = `搜索「${state.search.trim()}」 · ${meta}`;
    return { title, meta };
  }

  // ------------------------------------------------------------ sidebar
  function counts() {
    const today = todayStr();
    const open = state.bootstrap.tasks;
    return {
      today: open.filter((t) => (t.due && t.due <= today) || isImportant(t) || isUrgent(t)).length,
      inbox: open.filter((t) => !t.project_id).length,
      planned: open.filter((t) => t.due).length,
      all: open.length,
      done: state.stats?.done_today ?? 0,
    };
  }

  function navItem(view, iconName, label, count, extra = '', onPick) {
    const active = state.view === view && (view !== 'project' || extra === state.projectId) && (view !== 'tag' || extra === state.tag);
    return `<button class="nav-item ${active ? 'active' : ''}" data-nav="${view}" data-extra="${esc(extra)}">
      <span class="ico">${svgIcon(iconName)}</span><span>${esc(label)}</span>
      ${count != null ? `<span class="count">${count}</span>` : ''}
      ${onPick || ''}
    </button>`;
  }

  function renderNav() {
    const c = counts();
    const tags = new Map();
    for (const t of state.bootstrap.tasks) for (const tg of t.tags || []) tags.set(tg, (tags.get(tg) || 0) + 1);
    const projects = state.projects.filter((p) => !p.archived);
    $('#nav').innerHTML = `
      <div class="nav-group">
        ${navItem('all', 'list', '全部', c.all)}
        ${navItem('today', 'calendarToday', '今日', c.today)}
        ${navItem('inbox', 'inbox', '收件箱', c.inbox)}
        ${navItem('planned', 'event', '计划', c.planned)}
        ${navItem('done', 'checkCircle', '已完成', c.done)}
      </div>
      <div class="nav-group">
        <div class="nav-label"><span>清单</span><button id="btn-new-project" title="新建清单">${svgIcon('plus')}</button></div>
        ${navItem('project', 'folder', '收件箱', null, 'inbox')}
        ${projects.map((p) => `<button class="nav-item ${state.view === 'project' && state.projectId === p.id ? 'active' : ''}" data-nav="project" data-extra="${esc(p.id)}">
          <span class="dot" style="background:${esc(p.color || '#2f6fed')}"></span><span>${esc(p.name)}</span>
          <span class="count">${state.bootstrap.tasks.filter((t) => t.project_id === p.id).length}</span>
        </button>`).join('')}
      </div>
      ${tags.size ? `<div class="nav-group">
        <div class="nav-label"><span>标签</span></div>
        ${[...tags.entries()].sort((a, b) => b[1] - a[1]).slice(0, 12).map(([name, n]) => `<button class="nav-item ${state.view === 'tag' && state.tag === name ? 'active' : ''}" data-nav="tag" data-extra="${esc(name)}">
          <span class="ico" style="color:var(--accent)">${svgIcon('label')}</span><span>${esc(name)}</span><span class="count">${n}</span></button>`).join('')}
      </div>` : ''}
    `;
  }

  // ------------------------------------------------------------ task item
  function dueInfo(t) {
    if (!t.due) return null;
    const today = todayStr();
    const label = t.due === today ? '今天' : t.due === addDays(today, 1) ? '明天' : t.due === addDays(today, -1) ? '昨天' : t.due.slice(5);
    const cls = t.status === 'open' && t.due < today ? 'overdue' : t.due === today ? 'today' : '';
    return { text: `${label}${t.due_time ? ' ' + t.due_time : ''}`, cls };
  }

  // Two independent 0–4 axes. `priority` survives on the API only as a legacy
  // single number equal to max(importance, urgency); the UI never edits it.
  const AXIS_LABELS = {
    importance: ['未评估', '低', '中', '高', '核心'],
    urgency: ['不紧急', '可缓', '稍急', '紧急', '立即'],
  };
  const AXIS_NAMES = { importance: '重要程度', urgency: '紧急程度' };
  function axisLevel(t, axis) {
    const n = Number(t?.[axis]);
    return Number.isFinite(n) ? Math.max(0, Math.min(4, n)) : Math.max(0, Math.min(4, Number(t?.priority) || 0));
  }
  const isImportant = (t) => axisLevel(t, 'importance') >= 3;
  const isUrgent = (t) => axisLevel(t, 'urgency') >= 3;
  // One column of the Eisenhower matrix. 0/1/2 are deliberately "not important /
  // not urgent"; only level 3–4 pulls a task into a quadrant.
  function quadOf(t) {
    const imp = isImportant(t), urg = isUrgent(t);
    return imp && urg ? 'q1' : imp ? 'q2' : urg ? 'q3' : 'q4';
  }
  function axisBadge(axis, taskId, t) {
    const n = axisLevel(t, axis);
    const labels = AXIS_LABELS[axis];
    const short = axis === 'importance' ? '重' : '急';
    const cls = axis === 'importance' ? 'imp' : 'urg';
    return `<select class="axis-flag ${cls} a${n}" data-axis-task="${axis}" data-task-id="${esc(taskId)}" data-prev="${n}" title="${AXIS_NAMES[axis]}：${labels[n]}（点击修改）" aria-label="${AXIS_NAMES[axis]}">${labels.map((label, i) => `<option value="${i}"${i === n ? ' selected' : ''}>${short}·${label}</option>`).join('')}</select>`;
  }

  function taskHTML(t, opts = {}) {
    const di = dueInfo(t);
    const p = state.projects.find((x) => x.id === t.project_id);
    const done = t.status === 'done';
    const cancelled = t.status === 'cancelled';
    return `<div class="task prio-${t.priority || 0} ${done ? 'done' : ''} ${cancelled ? 'done' : ''} ${state.selected === t.id ? 'selected' : ''}" data-task="${esc(t.id)}"${opts.draggable ? ' data-drag-kind="axis"' : ''} draggable="${opts.draggable ? 'true' : 'false'}">
      <button class="check" data-act="toggle" title="${done ? '恢复' : '完成'}">${svgIcon('check')}</button>
      <div class="body">
        <div class="title">${axisBadge('importance', t.id, t)}${axisBadge('urgency', t.id, t)} ${esc(t.title)}</div>
        ${t.notes ? `<div class="notes">${esc(t.notes)}</div>` : ''}
        <div class="meta">
          ${p ? `<span class="proj"><i style="background:${esc(p.color || '#2f6fed')}"></i>${esc(p.name)}</span>` : ''}
          ${di ? `<span class="due ${di.cls}">${svgIcon('clock')} ${esc(di.text)}${t.remind_before != null ? ' ' + svgIcon('bell') : ''}</span>` : ''}
          ${(t.tags || []).map((x) => `<span class="tag" data-tag="${esc(x)}">#${esc(x)}</span>`).join('')}
          ${t.repeat ? `<span class="rep">${svgIcon('repeat')} ${esc(repeatLabel(t.repeat))}</span>` : ''}
          ${t.estimate_min ? `<span class="est">${svgIcon('hourglass')} ${fmtMin(t.estimate_min)}</span>` : ''}
          ${t.status === 'cancelled' ? `<span>已取消</span>` : ''}
        </div>
      </div>
      <div class="ops">
        <button data-act="focus" title="开始番茄钟">${svgIcon('timer')}</button>
        <button data-act="edit" title="编辑">${svgIcon('edit')}</button>
        <button data-act="del" class="del" title="删除">${svgIcon('trash')}</button>
      </div>
    </div>`;
  }

  function fmtMin(m) { if (!m) return ''; return m >= 60 ? `${Math.floor(m / 60)}h${m % 60 ? (m % 60) + 'm' : ''}` : `${m}m`; }
  function repeatLabel(r) {
    if (!r) return '';
    const map = { daily: '每天', weekly: '每周', monthly: '每月', yearly: '每年', weekdays: '工作日' };
    if (map[r]) return map[r];
    const m = /^every:(\d+):(day|days|week|weeks|month|months|year|years)$/.exec(r);
    if (m) { const u = { day: '天', days: '天', week: '周', weeks: '周', month: '个月', months: '个月', year: '年', years: '年' }[m[2]]; return `每 ${m[1]} ${u}`; }
    return r;
  }

  // ------------------------------------------------------------ quick add
  function quickAddHTML() {
    return `<div class="quickadd">
      <div class="row">
        <input class="q" id="quick-input" placeholder="添加任务：明天下午3点交报告 #工作 ?高 !急 @30m 跟读自然语言…" autocomplete="off" />
        <button class="btn primary" id="quick-add">添加 <span class="kbd">Enter</span></button>
      </div>
      <div class="preview" id="quick-preview"></div>
      <div class="hint">
        <span>语法：<b>今天 / 明天 / 周X / 下周一 / 下午3点 / 30分钟后</b></span>
        <span><b>#标签</b></span><span><b>?低 ?中 ?高 ?核心 = 重要</b></span><span><b>!低 !中 !高 !急 = 紧急</b></span><span><b>@30m</b></span>
        <span><b>每天 / 每周三 / 每2天 / 工作日</b></span><span><b>+清单</b></span>
      </div>
    </div>`;
  }

  let parseTimer = null;
  let lastParsed = null;
  function bindQuickAdd() {
    const input = $('#quick-input');
    const preview = $('#quick-preview');
    if (!input) return;
    // Re-renders recreate the input element; the draft lives in state so text survives.
    input.value = state.quickDraft;
    const runParse = async () => {
      const text = input.value.trim();
      if (!text) { preview.innerHTML = ''; lastParsed = null; return; }
      try {
        const d = await api('GET', `/api/parse?text=${enc(text)}`);
        if (input.value.trim() !== text) return; // stale response from an older draft
        lastParsed = d;
        const chips = [];
        if (d.title && d.title !== text) chips.push(`<span class="chip">${svgIcon('edit')} ${esc(d.title)}</span>`);
        if (d.due) chips.push(`<span class="chip">${svgIcon('clock')} ${esc(d.due)}${d.due_time ? ' ' + esc(d.due_time) : ''}</span>`);
        if (d.importance) chips.push(`<span class="chip imp">重·${esc(AXIS_LABELS.importance[Math.max(0, Math.min(4, Number(d.importance) || 0))])}</span>`);
        if (d.urgency) chips.push(`<span class="chip urg">急·${esc(AXIS_LABELS.urgency[Math.max(0, Math.min(4, Number(d.urgency) || 0))])}</span>`);
        if (d.repeat) chips.push(`<span class="chip">${svgIcon('repeat')} ${esc(repeatLabel(d.repeat))}</span>`);
        if (d.tags?.length) chips.push(...d.tags.map((x) => `<span class="chip tag">${esc(x)}</span>`));
        if (d.estimate_min) chips.push(`<span class="chip">${svgIcon('hourglass')} ${fmtMin(d.estimate_min)}</span>`);
        if (d.project) chips.push(`<span class="chip">${svgIcon('folder')} ${esc(d.project)}</span>`);
        preview.innerHTML = chips.join('');
      } catch { /* ignore parse errors */ }
    };
    input.addEventListener('input', () => {
      state.quickDraft = input.value;
      clearTimeout(parseTimer); parseTimer = setTimeout(runParse, 140);
    });
    input.addEventListener('keydown', async (e) => {
      if (e.key === 'Enter' && !e.isComposing) { e.preventDefault(); await submitQuickAdd(); }
    });
    $('#quick-add')?.addEventListener('click', submitQuickAdd);
    if (input.value.trim()) runParse();
  }

  async function submitQuickAdd() {
    const input = $('#quick-input');
    const raw = input.value.trim();
    if (!raw) return;
    try {
      const d = await api('GET', `/api/parse?text=${enc(raw)}`);
      // resolve project by name
      let project_id = null;
      if (d.project) {
        const found = state.projects.find((p) => p.name === d.project);
        if (found) project_id = found.id;
        else {
          const np = await api('POST', '/api/projects', { name: d.project });
          project_id = np.id;
        }
      }
      const body = {
        title: (d.title || raw).trim(),
        due: d.due || null,
        due_time: d.due_time || null,
        importance: d.importance || 0,
        urgency: d.urgency || 0,
        tags: d.tags || [],
        repeat: d.repeat || null,
        estimate_min: d.estimate_min || null,
        project_id,
      };
      const created = await api('POST', '/api/tasks', body);
      // default reminder: if due has time, remind at due time (0 min before)
      if (body.due && body.due_time && created?.id) {
        try { await api('PATCH', `/api/tasks/${enc(created.id)}`, { remind_before: 0 }); } catch {}
      }
      input.value = '';
      state.quickDraft = '';
      lastParsed = null;
      $('#quick-preview').innerHTML = '';
      toast(`已添加「${body.title}」`, {
        action: '撤销',
        onAction: async () => {
          try { await api('DELETE', `/api/tasks/${enc(created.id)}`); toast('已撤销'); reloadTasksOnly(); } catch (e) { toast('撤销失败：' + e.message); }
        },
      });
      await reloadTasksOnly();
    } catch (e) {
      toast(`添加失败：${e.message}`, { duration: 5000 });
    }
  }

  // ------------------------------------------------------------ task actions
  async function toggleDone(id) {
    const t = state.tasks.find((x) => x.id === id) || state.bootstrap.tasks.find((x) => x.id === id);
    if (!t) return;
    try {
      if (t.status === 'done') {
        await api('POST', `/api/tasks/${enc(id)}/reopen`);
        toast('已恢复为未完成');
      } else {
        const out = await api('POST', `/api/tasks/${enc(id)}/complete`);
        if (out?.spawned) toast('已完成，并生成了下一次重复任务');
        else {
          toast(`已完成「${t.title}」`, {
            action: '撤销',
            onAction: async () => { try { await api('POST', `/api/tasks/${enc(id)}/reopen`); reloadTasksOnly(); } catch (e) { toast('撤销失败：' + e.message); } },
          });
        }
      }
      await reloadTasksOnly();
    } catch (e) { toast(`操作失败：${e.message}`); }
  }

  async function deleteTask(id) {
    const t = state.tasks.find((x) => x.id === id);
    try {
      await api('DELETE', `/api/tasks/${enc(id)}`);
      toast(`已删除「${t?.title || ''}」`, {
        action: '撤销',
        onAction: async () => {
          if (t) {
            try {
              const { id: _id, created_at, updated_at, completed_at, reminded, ...rest } = t;
              await api('POST', '/api/tasks', rest);
              toast('已恢复');
              await reloadTasksOnly();
            } catch (e) { toast('恢复失败：' + e.message); }
          }
        },
      });
      await reloadTasksOnly();
    } catch (e) { toast(`删除失败：${e.message}`); }
  }

  async function startFocusFor(id) {
    const t = state.tasks.find((x) => x.id === id);
    state.focus = { taskId: id, taskTitle: t?.title || '', minutes: state.focus?.minutes || 25, startedAt: Date.now(), running: true, mode: 'focus' };
    saveJSON('ts.focus', state.focus);
    state.view = 'focus';
    render();
    await ensureFocusSession(id);
  }

  async function ensureFocusSession(taskId) {
    if (!taskId) return;
    try { await api('POST', `/api/tasks/${enc(taskId)}/focus/start`, {}); } catch {}
  }

  // ------------------------------------------------------------ views
  function sectionHTML(title, tasks, opts = {}) {
    if (!tasks.length) return '';
    return `<div class="section-title">${esc(title)} <span class="line"></span><span>${tasks.length}</span></div>
      <div class="task-list">${tasks.map((t) => taskHTML(t, opts)).join('')}</div>`;
  }

  function viewToday() {
    const today = todayStr();
    const open = state.tasks.filter((t) => t.status === 'open');
    if (!open.length) return emptyHTML('今天没有待办', '在上方输入框添加一个任务吧');
    const overdue = open.filter((t) => t.due && t.due < today);
    const due = open.filter((t) => t.due === today);
    const urgent = open.filter((t) => !t.due && isUrgent(t));
    const important = open.filter((t) => !t.due && isImportant(t) && !isUrgent(t));
    const rest = open.filter((t) => !overdue.includes(t) && !due.includes(t) && !urgent.includes(t) && !important.includes(t));
    let html = '';
    html += sectionHTML('已逾期', overdue);
    html += sectionHTML('今天到期', due);
    html += sectionHTML('紧急 · 无日期', urgent);
    html += sectionHTML('重要 · 无日期', important);
    if (rest.length) html += sectionHTML('其他未完成', rest);
    return html;
  }

  function emptyHTML(title, sub) {
    return `<div class="empty"><div class="big">${svgIcon('checkCircle')}</div><p><b>${esc(title)}</b></p><p>${esc(sub || '')}</p></div>`;
  }

  function viewList() {
    if (!state.tasks.length) return emptyHTML('暂无任务', '添加第一个任务，或用搜索查找');
    return `<div class="task-list">${state.tasks.map((t) => taskHTML(t)).join('')}</div>`;
  }

  function viewQuadrant() {
    // Same category scope, only a different projection: every task in state.tasks
    // (including done/cancelled when the category contains them) lands in one cell.
    const g = TL.partition(state.tasks, 'quadrant');
    const quad = (key, title, sub, list) => `<div class="quad ${key}" data-quad-zone="${key}">
      <h3>${title} <small>${sub} · ${list.length}</small></h3>
      ${list.length ? `<div class="task-list">${list.map((t) => taskHTML(t, { draggable: true })).join('')}</div>` : `<div class="empty quad-empty"><p>暂无 · 可拖入任务</p></div>`}</div>`;
    return `<div class="quad-grid">
      ${quad('q1', svgIcon('flag') + ' 重要且紧急', '立即做', g.q1)}
      ${quad('q2', svgIcon('star') + ' 重要不紧急', '计划做', g.q2)}
      ${quad('q3', svgIcon('bolt') + ' 紧急不重要', '尽量简化', g.q3)}
      ${quad('q4', svgIcon('archive') + ' 不重要不紧急', '稍后做', g.q4)}
    </div>`;
  }

  function viewBoard() {
    const g = TL.partition(state.tasks, 'board');
    const colHTML = (status, title, list, badge) => `<div class="board-col status-${status}" data-status-col="${status}">
      <h3>${badge} ${title} <span class="count">${list.length}</span></h3>
      <div class="board-col-body">${list.map((t) => `<div class="board-card status-${esc(t.status)}" data-task="${esc(t.id)}" data-drag-kind="status" draggable="true" title="点击编辑 · 拖动到其它列改状态">
        <div class="t">${esc(t.title)}</div>
        <div class="m">重·${esc(AXIS_LABELS.importance[axisLevel(t, 'importance')])} · 急·${esc(AXIS_LABELS.urgency[axisLevel(t, 'urgency')])} · ${t.due ? svgIcon('clock') + ' ' + esc(t.due) : '无日期'} ${t.project_id ? '· ' + esc(state.projects.find((x) => x.id === t.project_id)?.name || '') : ''}</div>
      </div>`).join('') || `<div class="empty board-empty"><p>暂无 · 可拖入任务</p></div>`}</div></div>`;
    return `<div class="board" aria-label="任务状态看板，可拖动卡片更改状态">
      ${colHTML('open', '未完成', g.open, svgIcon('dot'))}
      ${colHTML('done', '已完成', g.done, svgIcon('checkCircle'))}
      ${colHTML('cancelled', '已取消', g.cancelled, svgIcon('archive'))}
    </div>`;
  }

  function viewCalendar() {
    const today = todayStr();
    const cur = state.calMonth || today.slice(0, 7);
    const [y, m] = cur.split('-').map(Number);
    const first = new Date(y, m - 1, 1);
    const startDow = first.getDay();
    const daysInMonth = new Date(y, m, 0).getDate();
    const prevDays = new Date(y, m - 1, 0).getDate();
    const groups = TL.partition(state.tasks, 'calendar');
    const byDay = new Map(Object.entries(groups.dated));
    const cells = [];
    for (let i = 0; i < startDow; i++) cells.push({ day: null, date: `${y}-${pad(m - 1 || 12)}-${pad(prevDays - startDow + i + 1)}`, other: true });
    for (let d = 1; d <= daysInMonth; d++) cells.push({ day: d, date: `${y}-${pad(m)}-${pad(d)}`, other: false });
    const tail = (7 - (cells.length % 7)) % 7;
    for (let i = 1; i <= tail; i++) cells.push({ day: null, date: `${y}-${pad(m + 1 > 12 ? 1 : m + 1)}-${pad(i)}`, other: true });
    const cellHTML = (c) => {
      const list = byDay.get(c.date) || [];
      const open = list.filter((t) => t.status === 'open');
      const done = list.filter((t) => t.status !== 'open');
      const shown = [...open, ...done].slice(0, 3);
      return `<div class="day ${c.other ? 'other' : ''} ${c.date === today ? 'today' : ''}" data-day="${c.date}">
        <div class="n">${c.day ?? c.date.slice(8)} <button class="add" data-add-day="${c.date}" title="在这天添加任务">${svgIcon('plus')}</button></div>
        ${shown.map((t) => `<div class="ev ${t.status !== 'open' ? 'done' : ''} ${t.status === 'open' && t.due < today ? 'overdue' : ''}" data-task="${esc(t.id)}">${esc(t.title)}</div>`).join('')}
        ${list.length > 3 ? `<div class="ev more">+${list.length - 3} 更多</div>` : ''}
      </div>`;
    };
    const undated = groups.undated;
    return `
      <div class="cal-head">
        <button class="btn icon" id="cal-prev">${svgIcon('chevronLeft')}</button>
        <b>${y} 年 ${m} 月</b>
        <button class="btn icon" id="cal-next">${svgIcon('chevronRight')}</button>
        <button class="btn" id="cal-today">回到今天</button>
        <span class="sp"></span><span class="meta" style="color:var(--muted);font-size:12px">点击日期格 ＋ 在该日添加</span>
      </div>
      <div class="cal">
        ${['日', '一', '二', '三', '四', '五', '六'].map((d) => `<div class="dow">${d}</div>`).join('')}
        ${cells.map(cellHTML).join('')}
      </div>
      ${undated.length ? `<div class="section-title">无日期 <span class="line"></span><span>${undated.length}</span></div>
        <div class="task-list calendar-undated">${undated.map((t) => taskHTML(t)).join('')}</div>` : ''}`;
  }

  function viewFocus() {
    const f = state.focus || { minutes: 25, running: false, mode: 'focus', taskId: null };
    const total = (f.mode === 'break' ? 5 : (f.minutes || 25)) * 60;
    const elapsed = f.running && f.startedAt ? Math.floor((Date.now() - f.startedAt) / 1000) : (f.pausedElapsed || 0);
    const remain = Math.max(0, total - elapsed);
    const mm = pad(Math.floor(remain / 60)); const ss = pad(remain % 60);
    const open = state.bootstrap.tasks;
    const pct = total ? elapsed / total : 0;
    const R = 96, C = 2 * Math.PI * R;
    const modeLabel = f.mode === 'break' ? '短休息' : '专注';
    const task = open.find((t) => t.id === f.taskId);
    return `<div class="focus-wrap">
      <div class="focus-card">
        <div class="focus-mode">${modeLabel}${f.running ? ' · 进行中' : ' · 已暂停'}</div>
        <div class="focus-ring">
          <svg width="220" height="220" viewBox="0 0 220 220">
            <circle class="bg" cx="110" cy="110" r="${R}" fill="none" stroke-width="8" />
            <circle class="fg" cx="110" cy="110" r="${R}" fill="none" stroke-width="8" stroke-linecap="round"
              stroke-dasharray="${C}" stroke-dashoffset="${C * (1 - Math.min(1, pct))}" />
          </svg>
          <div class="focus-time">${mm}:${ss}</div>
        </div>
        <div class="focus-task">${task ? svgIcon('flag') + ' ' + esc(task.title) : '未选择任务（自由专注）'}</div>
        <div class="focus-btns">
          ${f.running
            ? `<button class="btn primary" id="focus-pause">${svgIcon('pause')} 暂停</button>`
            : `<button class="btn primary" id="focus-resume">${svgIcon('play')} ${f.startedAt ? '继续' : '开始'}</button>`}
          <button class="btn" id="focus-reset">${svgIcon('replay')} 重置</button>
          ${f.mode === 'break' ? `<button class="btn" id="focus-back">回到专注</button>` : `<button class="btn" id="focus-break">跳过到休息</button>`}
        </div>
      </div>
      <div class="focus-side">
        <div class="box">
          <h3>选择任务</h3>
          <div class="pick" id="focus-pick">
            <button class="pick-item ${!f.taskId ? 'active' : ''}" data-pick="">自由专注（不关联）</button>
            ${open.slice(0, 40).map((t) => `<button class="pick-item ${f.taskId === t.id ? 'active' : ''}" data-pick="${esc(t.id)}">${esc(t.title)}</button>`).join('')}
          </div>
        </div>
        <div class="box">
          <h3>专注时长</h3>
          <div class="focus-durations">
            ${[15, 25, 30, 45, 60].map((n) => `<button class="${(f.minutes || 25) === n && f.mode !== 'break' ? 'active' : ''}" data-dur="${n}">${n} 分钟</button>`).join('')}
          </div>
        </div>
        <div class="box" style="font-size:12px;color:var(--muted)">
          今日已专注 <b style="color:var(--accent)">${state.stats?.focus_minutes_today ?? 0}</b> 分钟。
          完成后自动记录到统计。
        </div>
      </div>
    </div>`;
  }

  function viewStats() {
    const s = state.stats;
    if (!s) return `<div class="loading">加载中…</div>`;
    const max = Math.max(1, ...s.week.map((d) => d.done));
    return `
      <div class="stat-cards">
        <div class="stat-card"><div class="n accent">${s.open}</div><div class="l">未完成</div></div>
        <div class="stat-card"><div class="n ok">${s.done_today}</div><div class="l">今日完成</div></div>
        <div class="stat-card"><div class="n ${s.overdue ? 'danger' : ''}">${s.overdue}</div><div class="l">已逾期</div></div>
        <div class="stat-card"><div class="n ${s.streak_days ? 'ok' : ''}">${s.streak_days} 天</div><div class="l">连续完成</div></div>
      </div>
      <div class="panel">
        <h3>最近 7 天完成趋势</h3>
        <div class="bars">
          ${s.week.map((d) => `<div class="bar-col">
            <div class="v">${d.done || ''}</div>
            <div class="bar" style="height:${Math.max(2, (d.done / max) * 100)}%"></div>
            <div class="d">${d.day.slice(5)}</div>
          </div>`).join('')}
        </div>
      </div>
      <div class="stat-cards" style="margin-top:12px;grid-template-columns:repeat(3,1fr)">
        <div class="stat-card"><div class="n">${s.due_today}</div><div class="l">今日到期</div></div>
        <div class="stat-card"><div class="n accent">${s.focus_minutes_today} 分钟</div><div class="l">今日专注</div></div>
        <div class="stat-card"><div class="n">${state.bootstrap.tasks.length}</div><div class="l">当前未完成任务</div></div>
      </div>`;
  }

  // ------------------------------------------------------- display layout (UI only)
  function layoutBarHTML() {
    const layoutIcon = { list: 'list', quadrant: 'grid', board: 'columns', calendar: 'calendar' };
    return `<div class="layout-bar" role="toolbar" aria-label="展示形式">
      <span class="layout-label">展示形式</span>
      <div class="layout-switch">
        ${TL.LAYOUTS.map((l) => `<button type="button" class="layout-btn ${state.layout === l ? 'active' : ''}" data-layout="${l}" aria-pressed="${state.layout === l}" title="只改变当前分类的呈现方式">${svgIcon(layoutIcon[l])}<span>${TL.layoutLabel(l)}</span></button>`).join('')}
      </div>
      <span class="layout-hint">${state.rememberLayout ? '已记住上次选择' : '每次进入使用默认展示'}</span>
    </div>`;
  }

  function viewCategory() {
    let html = layoutBarHTML();
    if (state.error) return html + quickAddHTML() + emptyHTML('加载失败', state.error);
    html += quickAddHTML();
    if (state.layout === 'quadrant') return html + viewQuadrant();
    if (state.layout === 'board') return html + viewBoard();
    if (state.layout === 'calendar') return html + viewCalendar();
    if (state.view === 'today') return html + viewToday();
    return html + viewList();
  }

  async function readMeta(key) {
    try {
      const r = await api('GET', `/api/meta?key=${enc(key)}`);
      return r && typeof r.value === 'string' && r.value !== '' ? r.value : null;
    } catch { return null; }
  }

  async function writeMeta(key, value) {
    try {
      await api('POST', '/api/meta', { key, value });
      return true;
    } catch (e) {
      toast(`保存展示设置失败：${e.message || e}`);
      return false;
    }
  }

  async function loadLayoutSettings(legacyLayout) {
    const [d, r, l] = await Promise.all([readMeta('default_layout'), readMeta('remember_layout'), readMeta('last_layout')]);
    state.defaultLayout = TL.normalizeDefault(d);
    state.rememberLayout = r === null ? true : r !== '0';
    const last = TL.isLayout(l) ? l : null;
    const before = last || (TL.isLayout(legacyLayout) ? legacyLayout : null);
    state.layout = TL.resolveInitialLayout({ defaultLayout: state.defaultLayout, rememberLayout: state.rememberLayout, lastLayout: before, legacyLayout });
    if (state.rememberLayout && !last && TL.isLayout(before)) await writeMeta('last_layout', before);
  }

  async function setLayout(layout) {
    if (!TL.isLayout(layout) || state.layout === layout) return;
    state.layout = layout;
    if (state.rememberLayout) await writeMeta('last_layout', layout);
    render();
  }

  async function setDefaultLayout(layout) {
    if (!TL.isLayout(layout)) return false;
    if (!(await writeMeta('default_layout', layout))) return false;
    state.defaultLayout = layout;
    state.layout = layout;
    await writeMeta('last_layout', '');
    render();
    return true;
  }

  async function setRememberLayout(on) {
    if (!(await writeMeta('remember_layout', on ? '1' : '0'))) return false;
    state.rememberLayout = on;
    if (on) {
      await writeMeta('last_layout', state.layout);
    } else {
      state.layout = state.defaultLayout;
      await writeMeta('last_layout', '');
    }
    render();
    return true;
  }

  async function moveTaskStatus(id, to) {
    const t = state.tasks.find((x) => x.id === id) || state.bootstrap.tasks.find((x) => x.id === id) || (state.bootstrap.done_today || []).find((x) => x.id === id);
    const action = t ? TL.statusAction(t.status, to) : null;
    if (!action) return;
    try {
      if (action.method === 'POST') {
        const out = await api('POST', `/api/tasks/${enc(id)}${action.suffix}`, {});
        if (action.suffix === '/reopen') toast(`已恢复「${t.title}」`);
        else if (out?.spawned) toast('已完成，并生成了下一次重复任务');
        else toast(`已完成「${t.title}」`);
      } else {
        await api('PATCH', `/api/tasks/${enc(id)}`, action.body);
        toast(to === 'cancelled' ? `已取消「${t.title}」` : `已完成「${t.title}」`);
      }
      await reloadTasksOnly();
    } catch (e) {
      toast(`移动失败：${e.message || e}`);
    }
  }

  async function moveTaskQuadrant(id, target) {
    const t = state.tasks.find((x) => x.id === id) || state.bootstrap.tasks.find((x) => x.id === id);
    const patch = t ? TL.quadrantPatch(t, target) : null;
    if (!patch) return;
    try {
      await api('PATCH', `/api/tasks/${enc(id)}`, patch);
      toast('已更新重要程度与紧急程度');
      await reloadTasksOnly();
    } catch (e) {
      toast(`移动失败：${e.message || e}`);
    }
  }

  // ------------------------------------------------------------ render
  function render() {
    // Preserve what the user is typing in the quick-add box across re-renders
    // (auto refresh, nav switches, completing a task, etc.).
    const active = document.activeElement;
    const keepQuickFocus = !!active && active.id === 'quick-input';
    const selStart = keepQuickFocus ? active.selectionStart : null;
    const selEnd = keepQuickFocus ? active.selectionEnd : null;
    renderNav();
    const vm = viewMeta();
    $('#view-title').textContent = vm.title;
    $('#view-meta').textContent = vm.meta;
    const content = $('#content');
    for (const [id, view] of [['#btn-pomodoro', 'focus'], ['#btn-stats', 'stats']]) {
      const b = $(id);
      if (b) { b.classList.toggle('active', state.view === view); b.setAttribute('aria-pressed', String(state.view === view)); }
    }
    const html = TL.isCategoryView(state.view) ? viewCategory() : (state.view === 'focus' ? viewFocus() : viewStats());
    content.innerHTML = html;
    // Every category shows the quick-add box above whatever presentation is selected.
    if ($('#quick-input')) {
      bindQuickAdd();
      if (keepQuickFocus) {
        const qi = $('#quick-input');
        qi.focus();
        try { qi.setSelectionRange(selStart, selEnd); } catch {}
      }
    }
    bindContentEvents();
  }

  function bindContentEvents() {
    const content = $('#content');
    content.onclick = async (e) => {
      const target = e.target.closest('button, select, [data-task], [data-tag], [data-pick], [data-dur], [data-add-day]');
      if (!target) return;
      if (target.matches('select[data-prio-task], select[data-axis-task]')) return; // handled by the change listener
      if (target.id === 'cal-prev' || target.id === 'cal-next' || target.id === 'cal-today') {
        const today = todayStr();
        let cur = state.calMonth || today.slice(0, 7);
        let [y, m] = cur.split('-').map(Number);
        if (target.id === 'cal-prev') { m--; if (m < 1) { m = 12; y--; } }
        if (target.id === 'cal-next') { m++; if (m > 12) { m = 1; y++; } }
        if (target.id === 'cal-today') { y = Number(today.slice(0, 4)); m = Number(today.slice(5, 7)); }
        state.calMonth = `${y}-${pad(m)}`;
        render();
        return;
      }
      if (target.dataset.addDay) { openModal(null, { due: target.dataset.addDay }); return; }
      if (target.dataset.pick !== undefined) {
        state.focus = { ...(state.focus || { minutes: 25 }), taskId: target.dataset.pick || null };
        saveJSON('ts.focus', state.focus);
        if (state.focus.running && state.focus.taskId) await ensureFocusSession(state.focus.taskId);
        render();
        return;
      }
      if (target.dataset.dur) {
        state.focus = { ...(state.focus || {}), minutes: Number(target.dataset.dur), mode: 'focus', running: false, startedAt: null, pausedElapsed: 0 };
        saveJSON('ts.focus', state.focus);
        render();
        return;
      }
      if (target.dataset.tag) {
        clearSearch(); state.view = 'tag'; state.tag = target.dataset.tag;
        state.layout = TL.layoutOnCategoryEnter({ rememberLayout: state.rememberLayout, defaultLayout: state.defaultLayout, currentLayout: state.layout });
        await applyViewFilter(); render(); return;
      }
      const taskEl = target.closest('[data-task]');
      if (!taskEl) return;
      const id = taskEl.dataset.task;
      if (target.dataset.act === 'toggle') return toggleDone(id);
      if (target.dataset.act === 'del') return deleteTask(id);
      if (target.dataset.act === 'focus') return startFocusFor(id);
      if (target.dataset.act === 'edit') { const t = state.tasks.find((x) => x.id === id); openModal(t); return; }
      // Focus view actions
      if (target.id === 'focus-pause') {
        state.focus.pausedElapsed = Math.floor((Date.now() - state.focus.startedAt) / 1000);
        state.focus.running = false; state.focus.startedAt = null;
        saveJSON('ts.focus', state.focus); render(); return;
      }
      if (target.id === 'focus-resume') {
        state.focus.running = true; state.focus.startedAt = Date.now() - (state.focus.pausedElapsed || 0) * 1000;
        saveJSON('ts.focus', state.focus); render();
        if (state.focus.taskId) await ensureFocusSession(state.focus.taskId);
        return;
      }
      if (target.id === 'focus-reset') {
        if (state.focus?.taskId && state.focus.running) { try { await api('POST', `/api/tasks/${enc(state.focus.taskId)}/focus/stop`); } catch {} }
        state.focus = { ...(state.focus || { minutes: 25 }), running: false, startedAt: null, pausedElapsed: 0 };
        saveJSON('ts.focus', state.focus); render(); return;
      }
      if (target.id === 'focus-back') {
        state.focus = { ...(state.focus || { minutes: 25 }), mode: 'focus', running: false, startedAt: null, pausedElapsed: 0 };
        saveJSON('ts.focus', state.focus); render(); return;
      }
      if (target.id === 'focus-break') {
        // finish current focus session (record elapsed), switch to break
        if (state.focus?.running && state.focus.startedAt) {
          const mins = Math.max(1, Math.round((Date.now() - state.focus.startedAt) / 60000));
          if (state.focus.taskId) { try { await api('POST', `/api/tasks/${enc(state.focus.taskId)}/focus/stop`); } catch {} }
          toast(`专注结束，时长约 ${mins} 分钟`);
        }
        state.focus = { ...(state.focus || { minutes: 25 }), mode: 'break', running: true, startedAt: Date.now(), pausedElapsed: 0 };
        saveJSON('ts.focus', state.focus); render(); return;
      }
      // board card click -> edit
      if (state.layout === 'board' && TL.isCategoryView(state.view)) { const t = state.tasks.find((x) => x.id === id); if (t) openModal(t); return; }
      // calendar event click -> edit
      if (state.layout === 'calendar' && TL.isCategoryView(state.view)) { const t = state.tasks.find((x) => x.id === id); if (t) openModal(t); return; }
    };
    content.onchange = async (e) => {
      const sel = e.target.closest?.('select[data-axis-task]');
      if (!sel) return;
      const axis = sel.dataset.axisTask;
      if (!AXIS_NAMES[axis]) return;
      const id = sel.dataset.taskId;
      const level = Math.max(0, Math.min(4, Math.round(Number(sel.value)) || 0));
      try {
        await api('PATCH', `/api/tasks/${enc(id)}`, { [axis]: level });
        toast(`${AXIS_NAMES[axis]}已设为「${AXIS_LABELS[axis][level]}」`);
        await reloadTasksOnly();
      } catch (err) {
        sel.value = sel.dataset.prev || '0';
        toast(`修改失败：${err.message}`);
      }
    };
    // Drag & drop is a progressive enhancement: only the native projections
    // expose zones (quadrant cells / status columns). Releasing anywhere else
    // simply clears the highlight and changes nothing.
    const clearDrag = () => {
      content.querySelectorAll('.drag-over, .dragging').forEach((el) => el.classList.remove('drag-over', 'dragging'));
    };
    content.ondragstart = (e) => {
      const el = e.target.closest?.('[data-drag-kind][draggable="true"]');
      if (!el) return;
      state.drag = { kind: el.dataset.dragKind, id: el.dataset.task };
      el.classList.add('dragging');
      if (e.dataTransfer) {
        e.dataTransfer.effectAllowed = 'move';
        try { e.dataTransfer.setData('text/plain', el.dataset.task || ''); } catch {}
      }
    };
    content.ondragover = (e) => {
      const drag = state.drag;
      if (!drag) return;
      const zone = drag.kind === 'status' ? e.target.closest?.('[data-status-col]') : e.target.closest?.('[data-quad-zone]');
      if (!zone) return;
      e.preventDefault();
      if (e.dataTransfer) e.dataTransfer.dropEffect = 'move';
      content.querySelectorAll('.drag-over').forEach((el) => { if (el !== zone) el.classList.remove('drag-over'); });
      zone.classList.add('drag-over');
    };
    content.ondrop = async (e) => {
      const drag = state.drag;
      if (!drag) return;
      const zone = drag.kind === 'status' ? e.target.closest?.('[data-status-col]') : e.target.closest?.('[data-quad-zone]');
      if (!zone) return;
      e.preventDefault();
      const target = drag.kind === 'status' ? zone.dataset.statusCol : zone.dataset.quadZone;
      state.drag = null;
      clearDrag();
      if (drag.kind === 'status') await moveTaskStatus(drag.id, target);
      else await moveTaskQuadrant(drag.id, target);
    };
    content.ondragend = () => { state.drag = null; clearDrag(); };
  }

  // ------------------------------------------------------------ modal (edit/create)
  function openModal(task, defaults = {}) {
    state.modal = {
      task: task || null,
      title: task?.title || '',
      notes: task?.notes || '',
      due: task ? (task.due || '') : (defaults.due || ''),
      due_time: task ? (task.due_time || '') : (defaults.due_time || ''),
      importance: task ? axisLevel(task, 'importance') : (defaults.importance || 0),
      urgency: task ? axisLevel(task, 'urgency') : (defaults.urgency || 0),
      project_id: task ? (task.project_id || '') : (defaults.project_id || ''),
      tags: task ? (task.tags || []).join(', ') : '',
      repeat: task ? (task.repeat || '') : '',
      estimate_min: task ? (task.estimate_min || '') : '',
      remind_on: task ? task.remind_before != null : true,
      remind_before: task && task.remind_before != null ? String(task.remind_before) : (task ? '' : '0'),
      status: task ? task.status : 'open',
    };
    renderModal(true);
  }

  function renderModal(focusTitle = false) {
    const root = $('#modal-root');
    const m = state.modal;
    if (!m) { root.innerHTML = ''; return; }
    const p = state.projects;
    root.innerHTML = `<div class="modal-mask" id="modal-mask">
      <div class="modal" role="dialog">
        <h2>${m.task ? '编辑任务' : '新建任务'}<button class="x" id="modal-x">${svgIcon('close')}</button></h2>
        <div class="field"><label>标题</label><input type="text" id="m-title" value="${esc(m.title)}" maxlength="500" /></div>
        <div class="field"><label>备注</label><textarea id="m-notes">${esc(m.notes)}</textarea></div>
        <div class="row2">
          <div class="field"><label>截止日期</label><input type="date" id="m-due" value="${esc(m.due)}" /></div>
          <div class="field"><label>时间</label><input type="time" id="m-time" value="${esc(m.due_time)}" /></div>
        </div>
        <div class="field"><label>重要程度 <small>决定这件事值不值得做，与截止时间无关</small></label>
          <div class="prio-row axis-row">
            ${AXIS_LABELS.importance.map((label, n) => `<button type="button" data-axis-modal="importance" data-level="${n}" class="${m.importance === n ? 'on' : ''}">${label}</button>`).join('')}
          </div>
        </div>
        <div class="field"><label>紧急程度 <small>决定这件事现在做还是稍后做，与重要性无关</small></label>
          <div class="prio-row axis-row">
            ${AXIS_LABELS.urgency.map((label, n) => `<button type="button" data-axis-modal="urgency" data-level="${n}" class="${m.urgency === n ? 'on' : ''}">${label}</button>`).join('')}
          </div>
        </div>
        <div class="row2">
          <div class="field"><label>清单</label><select id="m-project"><option value="">（收件箱）</option>
            ${p.map((x) => `<option value="${esc(x.id)}" ${m.project_id === x.id ? 'selected' : ''}>${esc(x.name)}</option>`).join('')}
          </select></div>
          <div class="field"><label>重复</label><select id="m-repeat">
            <option value="">不重复</option>
            ${[['daily', '每天'], ['weekly', '每周'], ['monthly', '每月'], ['yearly', '每年'], ['weekdays', '工作日']].map(([v, l]) => `<option value="${v}" ${m.repeat === v ? 'selected' : ''}>${l}</option>`).join('')}
          </select></div>
        </div>
        <div class="row2">
          <div class="field"><label>标签（逗号分隔）</label><input type="text" id="m-tags" value="${esc(m.tags)}" placeholder="工作, 生活" /></div>
          <div class="field"><label>预计时长（分钟）</label><input type="number" id="m-est" value="${esc(m.estimate_min)}" min="0" /></div>
        </div>
        <div class="row2">
          <div class="field"><label>到期提醒</label>
            <div class="prio-row" style="align-items:center;gap:8px;flex-wrap:wrap">
              <label style="display:inline-flex;align-items:center;gap:6px;font-weight:400"><input type="checkbox" id="m-remind-on" ${m.remind_on ? 'checked' : ''} /> 开启</label>
              <span>提前</span><input type="number" id="m-remind" value="${esc(m.remind_before)}" min="0" max="10080" step="1" placeholder="0" style="width:84px" /><span>分钟</span>
            </div>
            <div class="mcp-note" style="font-size:12px;color:var(--muted)">填写截止日期和时间后生效；0 表示截止时提醒。未填时间则不提醒。</div>
          </div>
          <div class="field"><label>状态</label><select id="m-status">
            <option value="open" ${m.status === 'open' ? 'selected' : ''}>未完成</option>
            <option value="done" ${m.status === 'done' ? 'selected' : ''}>已完成</option>
            <option value="cancelled" ${m.status === 'cancelled' ? 'selected' : ''}>已取消</option>
          </select></div>
        </div>
        <div class="foot">
          ${m.task ? `<button class="btn danger" id="m-del">删除</button>` : ''}
          <span class="sp"></span>
          <button class="btn" id="m-cancel">取消</button>
          <button class="btn primary" id="m-save">保存</button>
        </div>
      </div>
    </div>`;
    // Keep the in-progress form in state on every keystroke, so re-rendering the
    // dialog (e.g. clicking an importance button) can never discard typed text.
    const syncForm = () => {
      m.title = $('#m-title').value;
      m.notes = $('#m-notes').value;
      m.due = $('#m-due').value;
      m.due_time = $('#m-time').value;
      m.project_id = $('#m-project').value;
      m.repeat = $('#m-repeat').value;
      m.tags = $('#m-tags').value;
      m.estimate_min = $('#m-est').value;
      m.remind_on = $('#m-remind-on').checked;
      m.remind_before = $('#m-remind').value;
      m.status = $('#m-status').value;
    };
    root.querySelectorAll('input, textarea, select').forEach((el) => {
      el.addEventListener('input', syncForm);
      el.addEventListener('change', syncForm);
    });
    if (focusTitle) setTimeout(() => $('#m-title')?.focus(), 20);
    $('#modal-x').onclick = () => { state.modal = null; renderModal(); };
    $('#modal-mask').addEventListener('mousedown', (e) => { if (e.target.id === 'modal-mask') { state.modal = null; renderModal(); } });
    $('#m-cancel').onclick = () => { state.modal = null; renderModal(); };
    root.querySelectorAll('[data-axis-modal]').forEach((b) => b.onclick = () => {
      const axis = b.dataset.axisModal;
      if (!AXIS_NAMES[axis]) return;
      syncForm();
      m[axis] = Number(b.dataset.level);
      renderModal();
    });
    $('#m-del')?.addEventListener('click', async () => {
      const id = state.modal.task.id; state.modal = null; renderModal(); await deleteTask(id);
    });
    $('#m-save').onclick = async () => {
      const mm = state.modal;
      mm.title = $('#m-title').value.trim();
      if (!mm.title) { toast('标题不能为空'); return; }
      mm.notes = $('#m-notes').value;
      mm.due = $('#m-due').value;
      mm.due_time = $('#m-time').value;
      mm.project_id = $('#m-project').value;
      mm.repeat = $('#m-repeat').value;
      mm.tags = $('#m-tags').value.split(/[,，]/).map((s) => s.trim()).filter(Boolean);
      mm.estimate_min = $('#m-est').value ? Number($('#m-est').value) : null;
      mm.remind_on = $('#m-remind-on').checked;
      mm.remind_before = $('#m-remind').value.trim();
      let remindBefore = null;
      if (mm.remind_on && mm.due && mm.due_time) {
        const minutes = mm.remind_before === '' ? 0 : Number(mm.remind_before);
        if (!Number.isInteger(minutes) || minutes < 0 || minutes > 10080) { toast('提前提醒分钟需为 0–10080 的整数'); return; }
        remindBefore = minutes;
      }
      mm.status = $('#m-status').value;
      const body = {
        title: mm.title, notes: mm.notes,
        due: mm.due || null, due_time: mm.due_time || null,
        importance: mm.importance, urgency: mm.urgency, project_id: mm.project_id || null,
        tags: mm.tags, repeat: mm.repeat || null,
        estimate_min: mm.estimate_min, remind_before: remindBefore,
        status: mm.status,
      };
      try {
        if (mm.task) await api('PATCH', `/api/tasks/${enc(mm.task.id)}`, body);
        else await api('POST', '/api/tasks', body);
        state.modal = null; renderModal();
        toast(mm.task ? '已保存' : '已创建');
        await reloadTasksOnly();
      } catch (e) { toast(`保存失败：${e.message}`); }
    };
  }

  // ------------------------------------------------------------ project create
  function openProjectModal() {
    const name = prompt('新清单名称');
    if (name && name.trim()) {
      api('POST', '/api/projects', { name: name.trim() }).then(async (p) => {
        toast(`已创建清单「${p.name}」`);
        await reloadTasksOnly();
        state.view = 'project'; state.projectId = p.id; await applyViewFilter(); render();
      }).catch((e) => toast(`创建失败：${e.message}`));
    }
  }

  // ------------------------------------------------------------ settings
  function openSettings() {
    const dark = document.documentElement.dataset.theme === 'dark';
    const root = $('#modal-root');
    root.innerHTML = `<div class="modal-mask" id="modal-mask"><div class="modal">
      <h2>设置与数据<button class="x" id="modal-x">${svgIcon('close')}</button></h2>
      <div class="field"><label>主题</label>
        <div class="prio-row">
          <button id="s-light" class="${!dark ? 'on' : ''}">浅色</button>
          <button id="s-dark" class="${dark ? 'on' : ''}">深色</button>
        </div>
      </div>
      <div class="field"><label>默认展示形式 <small>启动或进入分类时的基准呈现，只影响怎么展示，不改变任务范围</small></label>
        <div class="prio-row layout-setting-row">
          ${TL.LAYOUTS.map((l) => `<button type="button" data-default-layout="${l}" class="${state.defaultLayout === l ? 'on' : ''}">${TL.layoutLabel(l)}</button>`).join('')}
        </div>
      </div>
      <div class="field"><label>记住上次选择</label>
        <div class="prio-row">
          <button type="button" id="s-remember-on" class="${state.rememberLayout ? 'on' : ''}">开启</button>
          <button type="button" id="s-remember-off" class="${!state.rememberLayout ? 'on' : ''}">关闭</button>
        </div>
        <div class="mcp-note">开启：在分类内切换列表、四象限、看板或日历后记住这次选择，下次启动或进入分类继续沿用。关闭：每次启动或进入分类都使用上面的默认展示形式。修改默认展示形式会立即应用，并清除之前记住的选择。</div>
      </div>
      <div class="field"><label>导出</label>
        <div class="prio-row" style="flex-wrap:wrap;gap:6px">
          <button class="btn" data-exp="json">JSON（完整备份）</button>
          <button class="btn" data-exp="md">Markdown</button>
          <button class="btn" data-exp="csv">CSV（表格）</button>
          <button class="btn" data-exp="ics">ICS（日历）</button>
        </div>
      </div>
      <div class="field"><label>导入 JSON 备份（会覆盖当前数据）</label>
        <input type="file" id="s-import" accept=".json,application/json" />
      </div>
      <div class="field" style="font-size:12px;color:var(--muted)">
        数据完全保存在本机。uTools 插件端支持同一 JSON 格式导入/导出，可在电脑间手动迁移。
      </div>
      ${window.__DESKTOP__ ? `<div class="field"><label>内置 MCP Server（AI 助手接入）</label><div id="s-mcp-body" class="mcp-card">正在检查 todosuper-mcp…</div></div>` : ''}
      ${window.__DESKTOP__ ? `<div class="field"><label>自动更新</label><div id="s-update-body" class="mcp-card">正在检查新版本…</div></div>` : ''}
      ${window.__DESKTOP__ ? `<div class="field"><label>桌面提醒</label><div id="s-notify-body" class="mcp-card">
        <div class="mcp-note">到期提醒由 Windows 原生通知发送。新任务填写截止日期和时间后默认在截止时提醒，提前多久可在任务里修改。</div>
        <div class="prio-row" style="margin-top:8px"><button class="btn" id="s-notify-test">发送测试通知</button></div>
        <div class="mcp-note" id="s-notify-result">如果收不到提醒，请先点这里测试；失败时会显示原因码，同时写入 desktop.log。</div>
      </div></div>` : ''}
      <div class="foot"><span class="sp"></span><button class="btn" id="m-close">关闭</button></div>
    </div></div>`;
    $('#modal-x').onclick = $('#m-close').onclick = () => { root.innerHTML = ''; };
    $('#modal-mask').addEventListener('mousedown', (e) => { if (e.target.id === 'modal-mask') root.innerHTML = ''; });
    const setTheme = (t) => { applyTheme(t, true); openSettings(); };
    $('#s-light').onclick = () => setTheme('light');
    $('#s-dark').onclick = () => setTheme('dark');
    root.querySelectorAll('[data-default-layout]').forEach((b) => b.onclick = async () => {
      const l = b.dataset.defaultLayout;
      if (await setDefaultLayout(l)) { openSettings(); toast(`默认展示形式已设为「${TL.layoutLabel(l)}」`); }
    });
    $('#s-remember-on').onclick = async () => {
      if (state.rememberLayout) return;
      if (await setRememberLayout(true)) { openSettings(); toast('已开启：沿用上次选择'); }
    };
    $('#s-remember-off').onclick = async () => {
      if (!state.rememberLayout) return;
      if (await setRememberLayout(false)) { openSettings(); toast(`已关闭：使用默认展示「${TL.layoutLabel(state.defaultLayout)}」`); }
    };
    root.querySelectorAll('[data-exp]').forEach((b) => b.onclick = async () => {
      try {
        const fmt = b.dataset.exp;
        const url = `${API_BASE}/api/export?format=${fmt}${API_TOKEN ? '&token=' + enc(API_TOKEN) : ''}`;
        const res = await fetch(url);
        const text = await res.text();
        if (!res.ok) throw new Error(text);
        const ext = fmt === 'md' ? 'md' : fmt;
        const mime = { json: 'application/json', md: 'text/markdown', csv: 'text/csv', ics: 'text/calendar' }[fmt];
        const blob = new Blob([text], { type: mime + ';charset=utf-8' });
        const now = new Date(); const stamp = `${now.getFullYear()}${pad(now.getMonth() + 1)}${pad(now.getDate())}-${pad(now.getHours())}${pad(now.getMinutes())}`;
        const a = document.createElement('a');
        a.href = URL.createObjectURL(blob); a.download = `todosuper-${stamp}.${ext}`; a.click();
        setTimeout(() => URL.revokeObjectURL(a.href), 3000);
        toast(`已导出 ${fmt.toUpperCase()}`);
      } catch (e) { toast(`导出失败：${e.message}`); }
    });
    $('#s-import').onchange = async (e) => {
      const file = e.target.files?.[0]; if (!file) return;
      if (!confirm('导入会覆盖当前全部任务与清单，确定继续？')) { e.target.value = ''; return; }
      try {
        const text = await file.text();
        const data = JSON.parse(text);
        if (!data || !Array.isArray(data.tasks)) throw new Error('不是有效的 TodoSuper JSON 备份');
        await api('POST', '/api/import', { tasks: data.tasks, projects: data.projects || [] });
        toast(`已导入 ${data.tasks.length} 条任务`);
        root.innerHTML = '';
        await refresh();
      } catch (err) { toast(`导入失败：${err.message}`); }
    };
    if (window.__DESKTOP__) {
      const notifyBtn = $('#s-notify-test');
      if (notifyBtn) notifyBtn.onclick = async () => {
        const out = $('#s-notify-result');
        notifyBtn.disabled = true; notifyBtn.textContent = '正在发送…';
        if (out) { out.textContent = ''; out.style.color = ''; }
        try {
          const r = await api('POST', '/api/notify/test', {});
          if (!$('#s-notify-body')) return;
          if (r.ok) {
            if (out) out.textContent = `已提交给 Windows（${r.code}）。如果仍没看到，请检查系统通知设置或“请勿打扰”。`;
          } else if (out) {
            out.style.color = 'var(--danger)';
            out.textContent = `发送失败（${r.code}）：${r.message}`;
          }
        } catch (e) {
          if ($('#s-notify-body') && out) { out.style.color = 'var(--danger)'; out.textContent = `发送失败：${e.message}`; }
        } finally {
          const b = $('#s-notify-test');
          if (b) { b.disabled = false; b.textContent = '发送测试通知'; }
        }
      };
      const box = $('#s-mcp-body');
      (async () => {
        try {
          const info = await api('GET', '/api/mcp/info');
          if (!$('#s-mcp-body')) return;
          const command = info.stdio?.command || 'todosuper-mcp.exe';
          const config = JSON.stringify({ mcpServers: { todosuper: { command, args: [] } } }, null, 2);
          const tools = Array.isArray(info.tools) ? info.tools : [];
          box.innerHTML = `<div class="mcp-status ${info.available ? 'ok' : 'warn'}">${info.available ? '已随程序提供' : '未找到伴生程序'} · ${tools.length} 个工具 · v${esc(info.version || '')}</div>
            <pre id="s-mcp-cfg">${esc(config)}</pre>
            <div class="prio-row" style="flex-wrap:wrap;gap:6px">
              <button class="btn" id="s-mcp-copy">复制 MCP 配置</button>
              <button class="btn" id="s-mcp-http">复制 HTTP 地址</button>
            </div>
            <div class="mcp-note">stdio：把上面的 JSON 合并到支持 MCP 的 AI 客户端。子进程默认与桌面版共用本机数据库，并随客户端结束。<br>HTTP：在本目录运行 <code>todosuper-mcp --http</code>，终端会打印地址与 Bearer token；服务只监听本机回环地址。</div>
            ${info.available ? '' : `<div class="mcp-note" style="color:var(--danger)">${esc(info.hint || '')}</div>`}`;
          const copyText = async (text, okMsg) => {
            let done = false;
            try { await navigator.clipboard.writeText(text); done = true; } catch {}
            if (!done) {
              const ta = document.createElement('textarea');
              ta.value = text; ta.style.position = 'fixed'; ta.style.opacity = '0';
              document.body.appendChild(ta); ta.select();
              try { done = document.execCommand('copy'); } catch {}
              ta.remove();
            }
            toast(done ? okMsg : '复制失败，请手动选择配置文本复制');
          };
          $('#s-mcp-copy').onclick = () => copyText(config, '已复制 MCP 配置');
          $('#s-mcp-http').onclick = () => copyText(`${info.http?.default_url || 'http://127.0.0.1:37337/mcp'}\n${info.http?.auth || 'Authorization: Bearer <token>'}`, '已复制 HTTP 地址（token 在启动终端中）');
        } catch (e) {
          if ($('#s-mcp-body')) box.innerHTML = `<div class="mcp-note" style="color:var(--danger)">读取 MCP 信息失败：${esc(e.message)}</div>`;
        }
      })();
      const ubox = $('#s-update-body');
      (async () => {
        try {
          const info = await api('GET', '/api/update/check');
          if (!$('#s-update-body')) return;
          if (info.ok === false) throw new Error(info.error || '检查失败');
          if (info.available && info.can_apply) {
            ubox.innerHTML = `<div class="mcp-status ok">发现新版本 v${esc(info.latest)}（当前 v${esc(info.current)}）</div>
              <div class="mcp-note">${esc(String(info.notes || '').slice(0, 280))}<br>从 GitHub Releases 下载，强制校验 SHA-256 后替换并重启；待办数据不会改动。</div>
              <div class="prio-row"><button class="btn" id="s-update-apply">下载并安装更新</button></div>`;
            $('#s-update-apply').onclick = async () => {
              if (!confirm(`确认从 v${info.current} 更新到 v${info.latest}？应用会在安装阶段自动退出并重启。`)) return;
              const btn = $('#s-update-apply'); if (btn) { btn.disabled = true; btn.textContent = '正在启动更新程序…'; }
              try {
                const r = await api('POST', '/api/update/apply', {});
                if (!r.ok) throw new Error(r.error || '启动失败');
                if ($('#s-update-body')) ubox.innerHTML = `<div class="mcp-status ok">更新程序已启动</div><div class="mcp-note">${esc(r.message)}</div>`;
              } catch (err) {
                if ($('#s-update-body')) ubox.innerHTML = `<div class="mcp-note" style="color:var(--danger)">更新未启动：${esc(err.message)}</div>`;
              }
            };
          } else if (info.available) {
            ubox.innerHTML = `<div class="mcp-status warn">发现 v${esc(info.latest)}，但 GitHub 发布尚未上传完整安装包</div><div class="mcp-note">当前 v${esc(info.current)}。可稍后重试；已安装版本不受影响。</div>`;
          } else {
            ubox.innerHTML = `<div class="mcp-status ok">已是最新稳定版 v${esc(info.current)}</div><div class="mcp-note">检查来源：GitHub Releases（syh190819/todo-super）。仅在点击安装后下载，并强制校验 SHA-256。</div>`;
          }
        } catch (e) {
          if ($('#s-update-body')) ubox.innerHTML = `<div class="mcp-note" style="color:var(--danger)">更新检查失败：${esc(e.message)}<br>可手动前往 https://github.com/syh190819/todo-super/releases/latest</div>`;
        }
      })();
    }
  }

  // ------------------------------------------------------------ focus ticking
  let focusTimer = null;
  function tickFocus() {
    const f = state.focus;
    if (!f || !f.running || !f.startedAt) return;
    const totalMin = f.mode === 'break' ? 5 : (f.minutes || 25);
    const elapsed = (Date.now() - f.startedAt) / 1000;
    if (elapsed >= totalMin * 60) {
      // done
      const taskId = f.taskId;
      (async () => {
        if (f.mode === 'break') {
          state.focus = { ...f, mode: 'focus', running: false, startedAt: null, pausedElapsed: 0 };
        } else {
          if (taskId) { try { await api('POST', `/api/tasks/${enc(taskId)}/focus/stop`); } catch {} }
          state.focus = { ...f, mode: 'break', running: true, startedAt: Date.now(), pausedElapsed: 0 };
        }
        saveJSON('ts.focus', state.focus);
        toast(f.mode === 'break' ? '休息结束，继续加油！' : svgIcon('checkCircle') + ' 专注完成！休息 5 分钟吧', { duration: 8000 });
        reloadTasksOnly();
      })();
      return;
    }
    if (state.view === 'focus') {
      const el = $('.focus-time');
      if (el) {
        const remain = Math.max(0, Math.floor(totalMin * 60 - elapsed));
        el.textContent = `${pad(Math.floor(remain / 60))}:${pad(remain % 60)}`;
      }
      const fg = $('.focus-ring .fg');
      if (fg) { const R = 96, C = 2 * Math.PI * R; fg.setAttribute('stroke-dashoffset', String(C * (1 - Math.min(1, elapsed / (totalMin * 60))))); }
    }
  }

  // ------------------------------------------------------------ nav & global events
  document.addEventListener('click', async (e) => {
    const layoutBtn = e.target.closest?.('[data-layout]');
    if (layoutBtn) { await setLayout(layoutBtn.dataset.layout); return; }
    const utilityBtn = e.target.closest?.('#btn-pomodoro, #btn-stats');
    if (utilityBtn) {
      clearSearch();
      state.view = utilityBtn.id === 'btn-pomodoro' ? 'focus' : 'stats';
      saveJSON(VIEW_KEY, { view: state.view, projectId: state.projectId, tag: state.tag });
      await applyViewFilter();
      render();
      return;
    }
    const nav = e.target.closest('[data-nav]');
    if (nav) {
      clearSearch();
      state.view = nav.dataset.nav;
      if (state.view === 'project') state.projectId = nav.dataset.extra;
      if (state.view === 'tag') state.tag = nav.dataset.extra;
      if (TL.isCategoryView(state.view)) state.layout = TL.layoutOnCategoryEnter({ rememberLayout: state.rememberLayout, defaultLayout: state.defaultLayout, currentLayout: state.layout });
      saveJSON(VIEW_KEY, { view: state.view, projectId: state.projectId, tag: state.tag });
      await applyViewFilter();
      render();
      return;
    }
    // Buttons contain SVG icons, so clicks often target a child element — match the whole button.
    if (e.target.closest('#btn-new-project')) { openProjectModal(); return; }
    if (e.target.closest('#btn-settings')) { openSettings(); return; }
    if (e.target.closest('#btn-theme')) {
      const cur = document.documentElement.dataset.theme === 'dark' ? 'light' : 'dark';
      applyTheme(cur, true);
      return;
    }
    if (e.target.closest('#btn-refresh')) { refresh(); return; }
    if (e.target.closest('#btn-sticky')) {
      if (EMBED) { try { window.parent.postMessage({ type: 'ts-toggle-sticky' }, '*'); } catch {} return; }
      if (window.ipc && window.ipc.postMessage) window.ipc.postMessage(JSON.stringify({ type: 'toggle-sticky' }));
      return;
    }
  });

  // Desktop shell bridge (tao + wry) and uTools embed bridge. All guarded so the plain web build stays untouched.
  if (window.__DESKTOP__ || EMBED) {
    const stickyBtn = $('#btn-sticky');
    if (stickyBtn) stickyBtn.hidden = false;
    window.addEventListener('ts:quick-add', () => {
      clearSearch();
      if (state.view !== 'all') {
        state.view = 'all';
        state.projectId = null;
        state.tag = null;
        state.layout = TL.layoutOnCategoryEnter({ rememberLayout: state.rememberLayout, defaultLayout: state.defaultLayout, currentLayout: state.layout });
        saveJSON(VIEW_KEY, { view: state.view, projectId: state.projectId, tag: state.tag });
      }
      applyViewFilter().then(render).then(() => { $('#quick-input')?.focus(); });
    });
    window.addEventListener('ts:goto', (e) => {
      clearSearch();
      const loc = TL.migrateLocation(e.detail || 'focus');
      state.view = loc.view;
      state.projectId = loc.projectId || null;
      state.tag = loc.tag || null;
      if (TL.isCategoryView(state.view)) {
        if (loc.layout) state.layout = loc.layout;
        state.layout = TL.layoutOnCategoryEnter({ rememberLayout: state.rememberLayout, defaultLayout: state.defaultLayout, currentLayout: state.layout });
      }
      applyViewFilter().then(render);
    });
    // Desktop pushes ts:refresh when a reminder fires; never re-render underneath
    // the field the user is currently typing in.
    window.addEventListener('ts:refresh', () => { if (!isEditingField()) reloadTasksOnly().catch(() => {}); });
    if (EMBED) {
      // Messages from the uTools plugin shell (index.html) arrive as postMessage.
      window.addEventListener('message', (e) => {
        const d = e.data || {};
        if (d.type === 'ts-host-event') window.dispatchEvent(new CustomEvent(d.name, { detail: d.detail }));
        if (d.type === 'ts-host-refresh') refresh();
      });
    }
  }

  let searchTimer = null;
  function syncSearchUI() {
    const box = $('#search');
    if (box && box.value !== state.search) box.value = state.search;
    const clear = $('#search-clear');
    if (clear) clear.hidden = !state.search;
  }
  function clearSearch() {
    clearTimeout(searchTimer);
    state.search = '';
    syncSearchUI();
  }
  $('#search').addEventListener('input', (e) => {
    state.search = e.target.value;
    syncSearchUI();
    clearTimeout(searchTimer);
    searchTimer = setTimeout(async () => { await applyViewFilter(); render(); }, 200);
  });
  $('#search').addEventListener('keydown', async (e) => {
    if (e.key === 'Escape' && state.search) {
      e.preventDefault();
      clearSearch();
      await applyViewFilter();
      render();
    }
  });
  $('#search-clear').addEventListener('click', async () => {
    clearSearch();
    await applyViewFilter();
    render();
    $('#search')?.focus();
  });

  document.addEventListener('keydown', (e) => {
    if (e.key === 'F5') { e.preventDefault(); refresh(); return; }
    if (e.key === 'Escape' && state.modal) { state.modal = null; renderModal(); return; }
    const mod = e.ctrlKey || e.metaKey;
    if (mod && e.key === '/') { e.preventDefault(); $('#quick-input')?.focus(); return; }
    if (mod && e.key.toLowerCase() === 'k') { e.preventDefault(); $('#search')?.focus(); return; }
    if (mod && e.key.toLowerCase() === 'n') { e.preventDefault(); openModal(null); return; }
    // 1..5 switch main views
    if (!mod && !e.target.matches('input,textarea,select') && /^[1-5]$/.test(e.key)) {
      clearSearch();
      state.view = ['today', 'inbox', 'planned', 'all', 'done'][Number(e.key) - 1];
      state.layout = TL.layoutOnCategoryEnter({ rememberLayout: state.rememberLayout, defaultLayout: state.defaultLayout, currentLayout: state.layout });
      applyViewFilter().then(render);
    }
  });

  // ------------------------------------------------------------ theme (web + native window chrome + persistence)
  function applyTheme(t, persist) {
    const theme = t === 'dark' ? 'dark' : 'light';
    document.documentElement.dataset.theme = theme;
    try { localStorage.setItem('ts.theme', theme); } catch {}
    // desktop shell: recolor native caption bar / window border (we're in Electron-free WebView2; IPC bridge or window.ipc)
    try {
      if (window.ipc && window.ipc.postMessage) window.ipc.postMessage(JSON.stringify({ type: 'theme', theme }));
    } catch {}
    if (persist) api('POST', '/api/meta', { key: 'theme', value: theme }).catch(() => {});
  }

  function isEditingField() {
    const a = document.activeElement;
    if (!a) return false;
    const field = a.tagName === 'INPUT' || a.tagName === 'TEXTAREA' || a.tagName === 'SELECT' || a.isContentEditable;
    if (!field) return false;
    // An empty, focused quick-add box is just a blinking caret; background refreshes
    // keep its focus and are invisible. Once there is a draft, pause them entirely.
    if (a.id === 'quick-input') return a.value.trim() !== '';
    if (a.id === 'search') return false; // lives outside the re-rendered area
    return true;
  }
  let composing = false;
  document.addEventListener('compositionstart', () => { composing = true; }, true);
  document.addEventListener('compositionend', () => { composing = false; }, true);

  // ------------------------------------------------------------ init
  (async function init() {
    applyTheme(localStorage.getItem('ts.theme') || 'light', true);
    try { const h = await api('GET', '/api/health'); $('#ver').textContent = 'v' + (h.version || ''); } catch {}
    try {
      const sv = loadJSON(VIEW_KEY, null);
      const raw = params.get('view') ? { view: params.get('view') } : (sv || {});
      const loc = TL.migrateLocation(raw);
      state.view = loc.view;
      state.projectId = loc.projectId || null;
      state.tag = loc.tag || null;
      await loadLayoutSettings(loc.layout);
      const queryLayout = params.get('layout');
      if (TL.isLayout(queryLayout)) state.layout = queryLayout;
      saveJSON(VIEW_KEY, { view: state.view, projectId: state.projectId, tag: state.tag });
      try { localStorage.removeItem('ts.view'); } catch {} // drop the legacy saved view (old default was today)
    } catch {}
    await refresh();
    $('#quick-input')?.focus();
    setInterval(tickFocus, 500);
    setInterval(async () => {
      // light auto-refresh every 30s; skip while a dialog is open or the user is typing
      if (!state.modal && !document.hidden && !composing && !isEditingField()) { try { await reloadTasksOnly(); } catch {} }
    }, 30000);
    // Resume paused focus
    if (state.focus?.mode === 'break' && state.focus.running) state.focus.startedAt = Date.now();
  })();
})();
