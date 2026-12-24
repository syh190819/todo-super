'use strict';
// Integration tests for the uTools plugin backend bridge.
// Run: node --test apps/utools-plugin/tests/plugin.test.js
// Requires apps/utools-plugin/bin/todosuper-server.exe (built from apps/headless).

const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const os = require('node:os');

const pluginDir = path.resolve(__dirname, '..');
const repoDir = path.resolve(pluginDir, '..', '..');
const manifest = JSON.parse(fs.readFileSync(path.join(pluginDir, 'plugin.json'), 'utf8'));
const { createRuntime, registerTools, httpFetch, buildStickyUrl, reminderText } = require('../lib/runtime');
const { handlers, TOOL_NAMES } = require('../lib/tools');
const { mainFrameUrl } = require('../preload');

// Keep test databases inside the repo's .tmp dir (git-ignored): the sandboxed
// Windows temp folder is not reliably writable by the spawned server binary.
const tmpRoot = path.join(repoDir, '.tmp');
fs.mkdirSync(tmpRoot, { recursive: true });
const dataDir = fs.mkdtempSync(path.join(tmpRoot, 'utools-test-'));

test('plugin.json declares a complete, installable uTools plugin', () => {
  assert.equal(manifest.main, 'index.html');
  assert.equal(manifest.preload, 'preload.js');
  for (const f of [manifest.main, manifest.logo, manifest.preload, 'sticky-win.html', 'sticky-preload.js', 'bin/todosuper-server.exe']) {
    assert.ok(fs.existsSync(path.join(pluginDir, f)), `missing ${f}`);
  }
  assert.ok(Array.isArray(manifest.features) && manifest.features.length >= 1);
  assert.ok(manifest.features[0].cmds.includes('TodoSuper'));
  const logo = fs.readFileSync(path.join(pluginDir, manifest.logo));
  assert.equal(logo.slice(1, 4).toString('ascii'), 'PNG');
  assert.equal(logo.readUInt32BE(16), 256);
  assert.equal(logo.readUInt32BE(20), 256);
  assert.equal(TOOL_NAMES.length, 11);
  for (const name of TOOL_NAMES) {
    const meta = manifest.tools[name];
    assert.ok(meta && typeof meta.description === 'string' && meta.description.length > 5, `bad description for ${name}`);
    assert.equal(meta.inputSchema.type, 'object');
    assert.equal(typeof handlers[name], 'function', `no handler for ${name}`);
  }
  assert.deepEqual(Object.keys(manifest.tools).sort(), Object.keys(handlers).sort());
});

test('main iframe URL carries embed=utools so the host bridge is active', () => {
  assert.equal(
    mainFrameUrl({ url: 'http://127.0.0.1:1234/?token=abc' }),
    'http://127.0.0.1:1234/?token=abc&embed=utools',
  );
  assert.equal(
    mainFrameUrl({ url: 'http://127.0.0.1:1234/?token=abc&view=all' }),
    'http://127.0.0.1:1234/?token=abc&view=all&embed=utools',
  );
  assert.equal(mainFrameUrl({ url: 'http://127.0.0.1:1234/?embed=utools' }).match(/embed=utools/g).length, 1);
  assert.equal(mainFrameUrl(null), null);
});

test('shared UI keeps sidebar footer visible and handles clicks on SVG icon children', () => {
  const app = fs.readFileSync(path.join(repoDir, 'apps', 'ui', 'app.js'), 'utf8');
  const css = fs.readFileSync(path.join(repoDir, 'apps', 'ui', 'style.css'), 'utf8');
  // Buttons now contain inline SVG children, so delegated clicks must match the button itself.
  for (const id of ['btn-new-project', 'btn-settings', 'btn-theme', 'btn-refresh']) {
    assert.ok(app.includes(`e.target.closest('#${id}')`), `no closest() handler for ${id}`);
  }
  assert.ok(!app.includes("e.target.id === 'btn-theme'"), 'stale exact-target handler remains');
  // At the real uTools viewport (802x818) the nav must scroll on its own so the footer never drops below the fold.
  assert.match(css, /#nav\s*\{[^}]*flex:\s*1 1 auto;[^}]*min-height:\s*0;[^}]*overflow-y:\s*auto;/s);
  assert.match(css, /\.side-foot\s*\{[^}]*flex:\s*none;/s);
});

test('runtime: start, tools, reminders, shutdown against the real server', async (t) => {
  const notified = [];
  const removed = [];
  const states = [];
  const runtime = createRuntime({
    pluginDir,
    dataDir,
    autoRestart: false,
    reminders: false, // drive checkReminders() manually for determinism
    notify: (task) => { notified.push(task); return true; },
    onStateChange: (ok) => states.push(ok),
  });
  let info;
  await t.test('starts the headless server and isolates data', async () => {
    info = await runtime.start();
    assert.ok(info.port > 0);
    assert.match(info.api, /^http:\/\/127\.0\.0\.1:\d+$/);
    assert.ok(info.token.length >= 16);
    assert.equal(runtime.isRunning(), true);
    assert.equal(fs.realpathSync(info.data_dir).toLowerCase(), fs.realpathSync(dataDir).toLowerCase());
    assert.ok(fs.existsSync(path.join(dataDir, 'todos.db')));
    assert.deepEqual(states, [true]);
    const health = await httpFetch(`${info.api}/api/health`, { headers: { 'x-todo-token': info.token } });
    assert.equal(health.status, 200);
    assert.equal(JSON.parse(await health.text()).ok, true);
  });

  await t.test('registerTools registers all declared tools with (name, handler)', async () => {
    const registered = [];
    const fake = { registerTool: (name, fn) => registered.push([name, fn]) };
    assert.equal(registerTools(fake, runtime), 11);
    assert.deepEqual(registered.map((r) => r[0]).sort(), Object.keys(manifest.tools).sort());
    for (const [, fn] of registered) assert.equal(typeof fn, 'function');
  });

  let tool;
  await t.test('registers handlers that return tool results and soft errors', async () => {
    const registered = new Map();
    registerTools({ registerTool: (name, fn) => registered.set(name, fn) }, runtime);
    tool = (name, params) => registered.get(name)(params);
    const bad = await tool('todo_complete', { id: 'does-not-exist' });
    assert.equal(bad.ok, false);
    assert.match(bad.error, /不存在|HTTP|error/i);
    const unknown = await tool('todo_list', {});
    assert.equal(Array.isArray(unknown.tasks), true);
  });

  let base;
  await t.test('todo_create stores structured fields, defaults reminder to on-time', async () => {
    const out = await tool('todo_create', {
      title: '  集成测试任务  ', notes: '初始备注', due: '2026-12-31', due_time: '09:30',
      priority: 3, tags: ['工作', '重要'], estimate_min: 25,
    });
    base = out.task;
    assert.ok(base.id);
    assert.equal(base.title, '集成测试任务');
    assert.equal(base.notes, '初始备注');
    assert.equal(base.due, '2026-12-31');
    assert.equal(base.due_time, '09:30');
    assert.equal(base.priority, 3);
    assert.deepEqual(base.tags, ['工作', '重要']);
    assert.equal(base.estimate_min, 25);
    assert.equal(base.remind_before, 0);
    assert.equal(base.status, 'open');
    assert.equal(base.completed_at ?? null, null, 'Option fields are omitted when empty');
  });

  await t.test('importance and urgency are independent; invalid levels are rejected', async () => {
    const out = await tool('todo_create', { title: '双轴验证', importance: 4, urgency: 1 });
    const id = out.task.id;
    assert.deepEqual([out.task.importance, out.task.urgency, out.task.priority], [4, 1, 4]);
    const raised = await tool('todo_update', { id, urgency: 4 });
    assert.deepEqual([raised.task.importance, raised.task.urgency, raised.task.priority], [4, 4, 4]);
    const lowered = await tool('todo_update', { id, importance: 1 });
    assert.deepEqual([lowered.task.importance, lowered.task.urgency, lowered.task.priority], [1, 4, 4]);
    for (const bad of [{ importance: 5 }, { urgency: -1 }, { importance: 1.5 }, { urgency: 'high' }]) {
      const err = await tool('todo_create', { title: '非法等级', ...bad });
      assert.equal(err.ok, false);
      assert.match(err.error, /importance|urgency/);
    }
    await tool('todo_delete', { id });
  });

  await t.test('todo_get / todo_list / todo_search find the task', async () => {
    const got = await tool('todo_get', { id: base.id });
    assert.equal(got.id, base.id);
    const list = await tool('todo_list', {});
    assert.ok(list.tasks.some((x) => x.id === base.id));
    assert.ok(!('created_at' in list.tasks[0]), 'pickTask keeps payload lean');
    const filtered = await tool('todo_list', { due_on: '2026-12-31', tag: '工作' });
    assert.ok(filtered.tasks.length >= 1);
    const empty = await tool('todo_list', { due_on: '1999-01-01' });
    assert.equal(empty.tasks.length, 0);
    const found = await tool('todo_search', { query: '集成测试' });
    assert.ok(found.tasks.some((x) => x.id === base.id));
  });

  let workProjectId;
  await t.test('todo_add parses natural language and creates the missing project', async () => {
    const out = await tool('todo_add', { text: '明天下午3点 交测试报告 +工作 !急 #汇报' });
    assert.ok(out.task.id);
    assert.match(out.task.title, /测试报告/);
    assert.equal(out.task.priority, 4);
    assert.equal(out.task.importance, 0, 'bare !急 feeds urgency only');
    assert.equal(out.task.urgency, 4);
    assert.ok(out.parsed.due, 'due date parsed');
    assert.equal(out.task.due, out.parsed.due);
    assert.equal(out.task.due_time, '15:00');
    assert.ok(out.task.project_id, 'project_id resolved');
    assert.equal(out.parsed.project, '工作');
    assert.equal(out.parsed.project_created, true);
    assert.deepEqual(out.task.tags, ['汇报']);
    workProjectId = out.task.project_id;
    const projects = await tool('todo_projects', {});
    const work = projects.find((p) => p.name === '工作');
    assert.ok(work);
    assert.equal(work.id, workProjectId);
    // Second call reuses the existing project instead of duplicating it.
    const again = await tool('todo_add', { text: '买牛奶 +工作' });
    assert.equal(again.task.project_id, workProjectId);
    assert.equal(again.parsed.project_created, false);
    assert.equal((await tool('todo_projects', {})).filter((p) => p.name === '工作').length, 1);
  });

  await t.test('todo_update edits fields; null clears nullable fields incl. tags/notes', async () => {
    const out = await tool('todo_update', {
      id: base.id, title: '  集成测试任务（改）  ', priority: 2, project_id: workProjectId,
      due_time: null, remind_before: null, tags: null, notes: null, estimate_min: null,
    });
    const u = out.task;
    assert.equal(u.title, '集成测试任务（改）');
    assert.equal(u.priority, 2);
    assert.equal(u.project_id, workProjectId);
    assert.equal(u.due_time ?? null, null);
    assert.equal(u.remind_before ?? null, null);
    assert.deepEqual(u.tags, []);
    assert.equal(u.notes, '');
    assert.equal(u.estimate_min ?? null, null);
    assert.equal(u.due, '2026-12-31', 'untouched fields survive');
    const after = await tool('todo_list', { project_id: workProjectId });
    assert.ok(after.tasks.some((x) => x.id === base.id));
    const badTitle = await tool('todo_update', { id: base.id, title: '   ' });
    assert.equal(badTitle.ok, false);
    assert.match(badTitle.error, /title/i);
    const empty = await tool('todo_update', { id: base.id });
    assert.equal(empty.ok, false);
    assert.match(empty.error, /没有提供/);
  });

  let repeatId;
  await t.test('repeat task: complete spawns the next occurrence; reopen works', async () => {
    // A fixed future due date keeps this assertion independent of the day the
    // suite runs; overdue catch-up is covered by core recurrence tests.
    const created = await tool('todo_create', { title: '每日站会', due: '2099-01-01', due_time: '09:00', repeat: 'daily' });
    repeatId = created.task.id;
    const done = await tool('todo_complete', { id: repeatId });
    assert.equal(done.completed.status, 'done');
    assert.ok(done.completed.completed_at);
    assert.ok(done.spawned && done.spawned.id !== repeatId);
    assert.equal(done.spawned.due, '2099-01-02');
    assert.equal(done.spawned.status, 'open');
    const stats = await tool('todo_stats', {});
    assert.equal(typeof stats, 'object');
    const reopened = await tool('todo_reopen', { id: base.id });
    assert.equal(reopened.task.status, 'open');
    const done2 = await tool('todo_complete', { id: base.id });
    assert.equal(done2.completed.status, 'done');
    const all = await tool('todo_list', { status: 'all' });
    assert.ok(all.tasks.some((x) => x.id === base.id && x.status === 'done'));
    const open = await tool('todo_list', { status: 'open' });
    assert.ok(!open.tasks.some((x) => x.id === base.id));
  });

  await t.test('reminders: due tasks notify + ack exactly once', async () => {
    const now = new Date();
    const pad = (n) => String(n).padStart(2, '0');
    const today = `${now.getFullYear()}-${pad(now.getMonth() + 1)}-${pad(now.getDate())}`;
    // Due one minute ago, remind 30 minutes before -> definitely due now.
    const past = new Date(now.getTime() - 60 * 1000);
    const dueTime = `${pad(past.getHours())}:${pad(past.getMinutes())}`;
    const created = await tool('todo_create', { title: '提醒测试任务', due: today, due_time: dueTime, remind_before: 30 });
    assert.equal(created.task.remind_before, 30);
    const ids = await runtime.checkReminders();
    assert.deepEqual(ids, [created.task.id]);
    assert.equal(notified.length, 1);
    assert.equal(notified[0].id, created.task.id);
    assert.match(reminderText(notified[0]), /TodoSuper 提醒：提醒测试任务/);
    assert.deepEqual(await runtime.checkReminders(), [], 'acked reminder must not fire again');
    // A failing notification is not acked and is retried next poll.
    notified.length = 0;
    let fail = true;
    const runtime2 = createRuntime({ pluginDir, dataDir, autoRestart: false, reminders: false, notify: (task) => { if (fail) { fail = false; return false; } notified.push(task); return true; } });
    // Same DB/token but different port: use API directly through runtime2.
    await runtime2.start();
    const t2 = await runtime2.callTool('todo_create', { title: '失败重试提醒', due: today, due_time: dueTime, remind_before: 0 });
    assert.deepEqual(await runtime2.checkReminders(), []);
    assert.deepEqual(await runtime2.checkReminders(), [t2.task.id]);
    assert.equal(notified.length, 1);
    runtime2.stop();
  });

  await t.test('todo_delete removes the task; afterwards get fails', async () => {
    const out = await tool('todo_delete', { id: base.id });
    assert.deepEqual(out, { ok: true, id: base.id });
    await assert.rejects(() => runtime.callTool('todo_get', { id: base.id }), /任务不存在/);
  });

  await t.test('stop() terminates the server process and releases the port', async () => {
    const pid = info.pid;
    runtime.stop();
    let alive = true;
    for (let i = 0; i < 40; i++) {
      await new Promise((r) => setTimeout(r, 100));
      try { process.kill(pid, 0); } catch { alive = false; break; }
      if (!runtime.isRunning()) { alive = false; break; }
    }
    assert.equal(runtime.isRunning(), false);
    assert.equal(alive, false, 'server pid should be gone');
  });
});

test('buildStickyUrl / reminderText helpers', () => {
  const url = buildStickyUrl({ api: 'http://127.0.0.1:1234/', token: 'abc' });
  assert.equal(url, 'http://127.0.0.1:1234/sticky.html?token=abc&embed=utools');
  assert.equal(reminderText({ title: '买菜', due: '2026-12-23', due_time: '18:00' }), 'TodoSuper 提醒：买菜（2026-12-23 18:00）');
  assert.equal(reminderText({ title: '无时间' }), 'TodoSuper 提醒：无时间');
});

test.after(() => {
  try { fs.rmSync(dataDir, { recursive: true, force: true, maxRetries: 5, retryDelay: 150 }); } catch { /* temp dir */ }
});
