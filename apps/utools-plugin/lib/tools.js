'use strict';
// AI tool layer for the TodoSuper uTools plugin.
// Descriptions + JSON Schemas live in ../plugin.json ("tools"); this module owns
// the behaviour so it can be unit/integration tested against the real backend
// without launching uTools. Pure Node (no Electron imports).

const plugin = require('../plugin.json');

class ApiError extends Error {
  constructor(message, status) {
    super(message);
    this.name = 'ApiError';
    this.status = status;
  }
}

/** Minimal HTTP client for the token-protected local todo-core API. */
function createClient({ api, token, fetchImpl }) {
  const base = String(api || '').replace(/\/$/, '');
  const doFetch = fetchImpl || globalThis.fetch;
  async function request(method, path, body) {
    const headers = {};
    if (token) headers['x-todo-token'] = token;
    if (body !== undefined) headers['Content-Type'] = 'application/json';
    let res;
    try {
      res = await doFetch(base + path, {
        method,
        headers,
        body: body === undefined ? undefined : JSON.stringify(body),
      });
    } catch (e) {
      throw new ApiError(`无法连接 TodoSuper 后台：${e && e.message ? e.message : e}`, 0);
    }
    const text = await res.text();
    let data = null;
    try { data = text ? JSON.parse(text) : null; } catch { data = text; }
    if (!res.ok) {
      const msg = (data && typeof data === 'object' && data.error) || (typeof data === 'string' && data) || `HTTP ${res.status}`;
      throw new ApiError(msg, res.status);
    }
    return data;
  }
  return {
    get: (path) => request('GET', path),
    post: (path, body) => request('POST', path, body === undefined ? {} : body),
    patch: (path, body) => request('PATCH', path, body),
    del: (path) => request('DELETE', path),
  };
}

function enc(value) { return encodeURIComponent(String(value)); }

function pickTask(t) {
  if (!t || typeof t !== 'object') return t;
  return {
    id: t.id, title: t.title, notes: t.notes, due: t.due, due_time: t.due_time,
    priority: t.priority, importance: t.importance, urgency: t.urgency,
    status: t.status, project_id: t.project_id, tags: t.tags,
    repeat: t.repeat, estimate_min: t.estimate_min, remind_before: t.remind_before,
    reminded: t.reminded, completed_at: t.completed_at,
  };
}

function requireString(params, key) {
  const v = params[key];
  if (typeof v !== 'string' || !v.trim()) throw new Error(`缺少必填参数 ${key}（非空字符串）`);
  return v.trim();
}

function buildQuery(pairs) {
  const parts = [];
  for (const [k, v] of Object.entries(pairs)) {
    if (v !== undefined && v !== null && v !== '') parts.push(`${enc(k)}=${enc(v)}`);
  }
  return parts.length ? `?${parts.join('&')}` : '';
}

/** Resolve a project name to an id, creating the project when missing (same as UI quick-add). */
async function resolveOrCreateProject(client, name) {
  const clean = String(name || '').trim().replace(/^#/, '');
  if (!clean) return null;
  const projects = await client.get('/api/projects');
  const found = (projects || []).find((p) => p && p.name === clean);
  if (found) return { id: found.id, created: false };
  const created = await client.post('/api/projects', { name: clean });
  return { id: created.id, created: true };
}

const handlers = {
  async todo_list(params, client) {
    const limit = Number.isInteger(params.limit) ? Math.min(500, Math.max(1, params.limit)) : 100;
    const query = buildQuery({
      status: params.status || 'open', project: params.project_id, tag: params.tag,
      due_before: params.due_before, due_on: params.due_on, q: params.q,
      overdue: params.overdue === true ? '1' : undefined, limit,
    });
    const tasks = await client.get(`/api/tasks${query}`);
    return { count: tasks.length, tasks: tasks.map(pickTask) };
  },

  async todo_search(params, client) {
    const query = requireString(params, 'query');
    const limit = Number.isInteger(params.limit) ? Math.min(200, Math.max(1, params.limit)) : 30;
    const tasks = await client.get(`/api/search${buildQuery({ q: query, status: 'all', limit })}`);
    return { count: tasks.length, tasks: tasks.map(pickTask) };
  },

  async todo_get(params, client) {
    return pickTask(await client.get(`/api/tasks/${enc(requireString(params, 'id'))}`));
  },

  async todo_create(params, client) {
    const title = requireString(params, 'title');
    const body = { title, notes: typeof params.notes === 'string' ? params.notes : '' };
    for (const key of ['due', 'due_time', 'project_id', 'repeat']) {
      if (typeof params[key] === 'string' && params[key].trim()) body[key] = params[key].trim();
      else body[key] = null;
    }
    body.priority = Number.isInteger(params.priority) ? params.priority : 0;
    for (const key of ['importance', 'urgency']) {
      if (Object.prototype.hasOwnProperty.call(params, key) && params[key] !== undefined) {
        if (!Number.isInteger(params[key]) || params[key] < 0 || params[key] > 4) {
          throw new Error(`${key} 必须是 0 到 4 的整数`);
        }
        body[key] = params[key];
      }
    }
    body.tags = Array.isArray(params.tags) ? params.tags.filter((x) => typeof x === 'string') : [];
    body.estimate_min = Number.isInteger(params.estimate_min) ? params.estimate_min : null;
    if (Number.isInteger(params.remind_before)) body.remind_before = params.remind_before;
    else if (params.remind_before === null) body.remind_before = null;
    else body.remind_before = body.due && body.due_time ? 0 : null;
    if (Number.isInteger(params.priority) && (params.priority < 0 || params.priority > 4)) {
      throw new Error('priority 必须在 0 到 4 之间');
    }
    const task = await client.post('/api/tasks', body);
    return { task: pickTask(task) };
  },

  async todo_add(params, client) {
    const raw = requireString(params, 'text');
    const draft = await client.get(`/api/parse?text=${enc(raw)}`);
    const title = String(draft.title || raw).trim();
    if (!title) throw new Error('没有解析出任务标题');
    let projectId = null;
    let projectCreated = false;
    if (draft.project) {
      const resolved = await resolveOrCreateProject(client, draft.project);
      projectId = resolved.id;
      projectCreated = resolved.created;
    }
    const body = {
      title,
      notes: typeof draft.notes === 'string' ? draft.notes : '',
      due: draft.due || null,
      due_time: draft.due_time || null,
      priority: Number.isInteger(draft.priority) ? draft.priority : 0,
      importance: Number.isInteger(draft.importance) ? draft.importance : 0,
      urgency: Number.isInteger(draft.urgency) ? draft.urgency : 0,
      project_id: projectId,
      tags: Array.isArray(draft.tags) ? draft.tags : [],
      repeat: draft.repeat || null,
      estimate_min: Number.isInteger(draft.estimate_min) ? draft.estimate_min : null,
      remind_before: draft.due && draft.due_time ? 0 : null,
    };
    const task = await client.post('/api/tasks', body);
    return {
      task: pickTask(task),
      parsed: {
        title: draft.title || raw, due: draft.due || null, due_time: draft.due_time || null,
        priority: draft.priority || 0, importance: draft.importance || 0, urgency: draft.urgency || 0,
        tags: body.tags, repeat: body.repeat,
        estimate_min: body.estimate_min, project: draft.project || null, project_created: projectCreated,
      },
    };
  },

  async todo_update(params, client) {
    const id = requireString(params, 'id');
    const body = {};
    for (const key of ['title', 'notes', 'due', 'due_time', 'priority', 'importance', 'urgency', 'project_id', 'tags', 'repeat', 'estimate_min', 'remind_before', 'status']) {
      if (Object.prototype.hasOwnProperty.call(params, key) && params[key] !== undefined) body[key] = params[key];
    }
    // title cannot be cleared and must stay non-empty.
    if (Object.prototype.hasOwnProperty.call(body, 'title')) {
      if (typeof body.title !== 'string' || !body.title.trim()) throw new Error('title 不能为空；不能通过 todo_update 清除标题');
      body.title = body.title.trim();
    }
    // Rust models notes as Option<String> and tags as Option<Vec<String>>: JSON null
    // deserialises to None (no change), so "clear" must be sent as "" / [].
    if (Object.prototype.hasOwnProperty.call(body, 'tags') && body.tags === null) body.tags = [];
    if (Object.prototype.hasOwnProperty.call(body, 'notes') && body.notes === null) body.notes = '';
    if (Object.prototype.hasOwnProperty.call(body, 'project_id') && typeof body.project_id === 'string') {
      body.project_id = body.project_id.trim() || null;
    }
    if (Object.prototype.hasOwnProperty.call(body, 'status') && !['open', 'done', 'cancelled'].includes(body.status)) {
      throw new Error('status 只能是 open、done 或 cancelled');
    }
    if (Object.prototype.hasOwnProperty.call(body, 'priority')) {
      if (!Number.isInteger(body.priority) || body.priority < 0 || body.priority > 4) throw new Error('priority 必须是 0 到 4 的整数');
    }
    for (const key of ['importance', 'urgency']) {
      if (Object.prototype.hasOwnProperty.call(body, key) && (!Number.isInteger(body[key]) || body[key] < 0 || body[key] > 4)) {
        throw new Error(`${key} 必须是 0 到 4 的整数`);
      }
    }
    if (!Object.keys(body).length) throw new Error('没有提供要更新的字段');
    const task = await client.patch(`/api/tasks/${enc(id)}`, body);
    return { task: pickTask(task) };
  },

  async todo_complete(params, client) {
    const id = requireString(params, 'id');
    const outcome = await client.post(`/api/tasks/${enc(id)}/complete`, {});
    return {
      completed: pickTask(outcome.completed),
      ...(outcome.spawned ? { spawned: pickTask(outcome.spawned) } : {}),
    };
  },

  async todo_reopen(params, client) {
    const id = requireString(params, 'id');
    return { task: pickTask(await client.post(`/api/tasks/${enc(id)}/reopen`, {})) };
  },

  async todo_delete(params, client) {
    const id = requireString(params, 'id');
    await client.del(`/api/tasks/${enc(id)}`);
    return { ok: true, id };
  },

  async todo_stats(_params, client) {
    return client.get('/api/stats');
  },

  async todo_projects(_params, client) {
    return client.get('/api/projects');
  },
};

/** Names declared in plugin.json; every one must have a handler (asserted by tests). */
const TOOL_NAMES = Object.keys(plugin.tools || {});

module.exports = { createClient, handlers, TOOL_NAMES, ApiError, plugin };
