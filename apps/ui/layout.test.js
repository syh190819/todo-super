'use strict';
// Run: node --test apps/ui/layout.test.js
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const L = require('./layout.js');

test('layout settings: default, remembered last choice, and legacy migration', () => {
  assert.equal(L.DEFAULT_LAYOUT, 'list');
  assert.equal(L.normalizeDefault('bogus'), 'list');
  assert.equal(L.normalizeDefault('board'), 'board');
  assert.equal(L.resolveInitialLayout({ defaultLayout: 'calendar', rememberLayout: true, lastLayout: 'board' }), 'board');
  assert.equal(L.resolveInitialLayout({ defaultLayout: 'calendar', rememberLayout: false, lastLayout: 'board' }), 'calendar');
  assert.equal(L.resolveInitialLayout({ defaultLayout: 'today', rememberLayout: true, lastLayout: 'bogus' }), 'list');
  assert.equal(L.resolveInitialLayout({ defaultLayout: 'calendar', rememberLayout: true, lastLayout: null, legacyLayout: 'board' }), 'board');
  assert.equal(L.resolveInitialLayout({ defaultLayout: 'calendar', rememberLayout: false, lastLayout: null, legacyLayout: 'board' }), 'calendar');
});

test('entering a category: remember=true keeps current layout; remember=false always uses default', () => {
  assert.equal(L.layoutOnCategoryEnter({ rememberLayout: true, defaultLayout: 'list', currentLayout: 'quadrant' }), 'quadrant');
  assert.equal(L.layoutOnCategoryEnter({ rememberLayout: false, defaultLayout: 'calendar', currentLayout: 'quadrant' }), 'calendar');
  assert.equal(L.layoutOnCategoryEnter({ rememberLayout: true, defaultLayout: 'calendar', currentLayout: 'bogus' }), 'calendar');
  assert.equal(L.layoutOnCategoryEnter({ rememberLayout: true, defaultLayout: 'calendar' }), 'calendar');
});

test('old top-level layout views migrate to the 全部 category with that layout', () => {
  for (const layout of ['quadrant', 'board', 'calendar']) {
    const loc = L.migrateLocation({ view: layout });
    assert.equal(loc.view, 'all');
    assert.equal(loc.layout, layout);
    assert.equal(loc.legacyLayout, true);
  }
  const tagged = L.migrateLocation({ view: 'tag', tag: '工作' });
  assert.equal(tagged.view, 'tag');
  assert.equal(tagged.tag, '工作');
  assert.equal(tagged.layout, null);
  assert.equal(L.migrateLocation({ view: 'focus' }).view, 'focus');
  assert.equal(L.migrateLocation({ view: 'stats' }).view, 'stats');
  assert.equal(L.migrateLocation({ view: 'nonsense' }).view, 'all');
  assert.equal(L.migrateLocation({}).view, 'all');
});

function sampleTasks() {
  return [
    { id: 'a', status: 'open', due: '2026-12-23', importance: 4, urgency: 4 },
    { id: 'b', status: 'open', due: '2026-12-24', importance: 3, urgency: 0 },
    { id: 'c', status: 'done', due: '2026-12-23', importance: 0, urgency: 3 },
    { id: 'd', status: 'cancelled', due: null, importance: 1, urgency: 1 },
    { id: 'e', status: 'done', due: '2026-12-25', priority: 3 },
    { id: 'f', status: 'open', due: null, importance: 2, urgency: 3 },
    { id: 'g', status: 'cancelled', due: '2026-12-24', importance: 1, urgency: 0 },
  ];
}

test('every layout is a partition of exactly the same scoped set — no layout adds or drops tasks', () => {
  const tasks = sampleTasks();
  const ids = tasks.map((t) => t.id).sort();
  const layouts = ['list', 'quadrant', 'board', 'calendar'];
  for (const layout of layouts) {
    const groups = L.partition(tasks, layout);
    const seen = Object.values(groups).flatMap((g) => (Array.isArray(g) ? g : Object.values(g).flat())).map((t) => t.id).sort();
    assert.deepEqual(seen, ids, `${layout} must not drop or duplicate tasks`);
  }
  // The input is never mutated.
  assert.deepEqual(tasks.map((t) => t.id), ['a', 'b', 'c', 'd', 'e', 'f', 'g']);
  // Unknown layouts still return the full set.
  assert.deepEqual(L.partition(tasks, 'unknown').list.map((t) => t.id), tasks.map((t) => t.id));
  assert.deepEqual(L.partition(null, 'board'), { open: [], done: [], cancelled: [] });
});

test('quadrants use independent importance and urgency thresholds at level 3', () => {
  const g = L.partition(sampleTasks(), 'quadrant');
  assert.deepEqual(g.q1.map((t) => t.id), ['a', 'e']); // legacy priority fallback feeds both axes
  assert.deepEqual(g.q2.map((t) => t.id), ['b']);
  assert.deepEqual(g.q3.map((t) => t.id), ['c', 'f']);
  assert.deepEqual(g.q4.map((t) => t.id), ['d', 'g']);
  assert.equal(L.quadOf({ importance: 2, urgency: 4 }), 'q3');
  assert.equal(L.quadOf({ importance: 3, urgency: 2 }), 'q2');
  assert.equal(L.quadOf({ priority: 3, urgency: 3 }), 'q1');
});

test('dragging between quadrants changes only the two axes, keeps high positive levels and clamps negatives', () => {
  assert.deepEqual(L.quadrantPatch({ importance: 4, urgency: 0 }, 'q1'), { importance: 4, urgency: 3 });
  assert.deepEqual(L.quadrantPatch({ importance: 4, urgency: 4 }, 'q4'), { importance: 2, urgency: 2 });
  assert.deepEqual(L.quadrantPatch({ importance: 1, urgency: 1 }, 'q2'), { importance: 3, urgency: 1 });
  assert.deepEqual(L.quadrantPatch({ importance: 1, urgency: 1 }, 'q3'), { importance: 1, urgency: 3 });
  assert.equal(L.quadrantPatch({ importance: 4, urgency: 3 }, 'q1'), null); // same quadrant: no request
  assert.equal(L.quadrantPatch({ importance: 0, urgency: 0 }, 'nope'), null);
});

test('dragging between status columns uses semantic endpoints', () => {
  assert.deepEqual(L.statusAction('open', 'done'), { method: 'POST', suffix: '/complete' });
  assert.deepEqual(L.statusAction('done', 'open'), { method: 'POST', suffix: '/reopen' });
  assert.deepEqual(L.statusAction('cancelled', 'open'), { method: 'POST', suffix: '/reopen' });
  assert.deepEqual(L.statusAction('open', 'cancelled'), { method: 'PATCH', suffix: '', body: { status: 'cancelled' } });
  assert.deepEqual(L.statusAction('done', 'cancelled'), { method: 'PATCH', suffix: '', body: { status: 'cancelled' } });
  assert.deepEqual(L.statusAction('cancelled', 'done'), { method: 'PATCH', suffix: '', body: { status: 'done' } });
  assert.equal(L.statusAction('open', 'open'), null);
  assert.equal(L.statusAction('open', 'bogus'), null);
  const b = L.partition(sampleTasks(), 'board');
  assert.deepEqual(Object.keys(b).sort(), ['cancelled', 'done', 'open']);
  assert.deepEqual(b.open.map((t) => t.id), ['a', 'b', 'f']);
  assert.deepEqual(b.done.map((t) => t.id), ['c', 'e']);
  assert.deepEqual(b.cancelled.map((t) => t.id), ['d', 'g']);
});

test('calendar groups every status by due date and returns undated tasks separately', () => {
  const g = L.partition(sampleTasks(), 'calendar');
  assert.deepEqual(Object.keys(g.dated).sort(), ['2026-12-23', '2026-12-24', '2026-12-25']);
  assert.deepEqual(g.dated['2026-12-23'].map((t) => t.id), ['a', 'c']);
  assert.deepEqual(g.undated.map((t) => t.id), ['d', 'f']);
});

test('shared UI wires categories to layouts and embeds the new script everywhere', () => {
  const ui = path.resolve(__dirname);
  const repo = path.resolve(ui, '..', '..');
  const app = fs.readFileSync(path.join(ui, 'app.js'), 'utf8');
  const css = fs.readFileSync(path.join(ui, 'style.css'), 'utf8');
  const html = fs.readFileSync(path.join(ui, 'index.html'), 'utf8');
  // Layout switches are no longer sidebar navigation items.
  for (const legacy of ['quadrant', 'board', 'calendar']) {
    assert.ok(!app.includes(`navItem('${legacy}'`), `sidebar still has ${legacy}`);
  }
  for (const id of ['btn-pomodoro', 'btn-stats']) {
    assert.ok(html.includes(`id="${id}"`), `missing topbar utility ${id}`);
    assert.ok(app.includes(`#${id}`), `missing handler for ${id}`);
  }
  assert.ok(html.indexOf('/layout.js') > 0 && html.indexOf('/layout.js') < html.indexOf('/app.js'));
  assert.ok(!app.includes("state.view === 'board'") && !app.includes("state.view === 'calendar'"), 'board/calendar must be layouts, not views');
  for (const needle of ["data-layout=", 'default_layout', 'remember_layout', 'last_layout', 'data-quad-zone', 'data-status-col', 'data-drag-kind', 'ondrop', 'ondragover']) {
    assert.ok(app.includes(needle), `app.js missing ${needle}`);
  }
  for (const cls of ['.layout-bar', '.layout-btn.active', '.board-col.drag-over', '.quad.drag-over', '.calendar-undated', '.btn.util-btn.active']) {
    assert.ok(css.includes(cls), `style.css missing ${cls}`);
  }
  for (const rel of ['apps/desktop/src/main.rs', 'apps/headless/src/main.rs']) {
    const rs = fs.readFileSync(path.join(repo, rel), 'utf8');
    assert.ok(rs.includes('const UI_LAYOUT: &str = include_str!("../../ui/layout.js");'), `${rel}: no UI_LAYOUT`);
    assert.ok(rs.includes('write(ui_dir.join("layout.js"), UI_LAYOUT)'), `${rel}: does not write layout.js`);
  }
});
