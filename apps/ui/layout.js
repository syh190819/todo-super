/* Pure display-layout rules shared by the web UI and Node tests.
 *
 * A "category" chooses WHICH tasks are in scope (today, a list, a tag…).
 * A "layout" chooses HOW that same set is drawn (list, matrix, kanban, calendar).
 * Settings choose the baseline layout and whether the last explicit choice wins.
 */
(function (root, factory) {
  const api = factory();
  if (typeof module === 'object' && module.exports) module.exports = api;
  else root.TodoLayout = api;
})(typeof globalThis !== 'undefined' ? globalThis : this, function () {
  'use strict';
  const LAYOUTS = ['list', 'quadrant', 'board', 'calendar'];
  const LAYOUT_LABELS = { list: '列表', quadrant: '四象限', board: '看板', calendar: '日历' };
  const CATEGORY_VIEWS = ['all', 'today', 'inbox', 'planned', 'done', 'project', 'tag'];
  const UTILITY_VIEWS = ['focus', 'stats'];
  const DEFAULT_LAYOUT = 'list';
  const STATUSES = ['open', 'done', 'cancelled'];

  const isLayout = (v) => LAYOUTS.includes(v);
  const isCategoryView = (v) => CATEGORY_VIEWS.includes(v);
  const normalizeDefault = (v) => (isLayout(v) ? v : DEFAULT_LAYOUT);
  const layoutLabel = (v) => LAYOUT_LABELS[normalizeDefault(v)];

  function resolveInitialLayout({ defaultLayout, rememberLayout, lastLayout, legacyLayout } = {}) {
    const base = normalizeDefault(defaultLayout);
    if (rememberLayout !== false) {
      if (isLayout(lastLayout)) return lastLayout;
      if (isLayout(legacyLayout)) return legacyLayout;
    }
    return base;
  }

  // Clicking a category: "remember last" keeps the global current layout;
  // otherwise every entry falls back to the configured default.
  function layoutOnCategoryEnter({ rememberLayout, defaultLayout, currentLayout } = {}) {
    if (rememberLayout !== false && isLayout(currentLayout)) return currentLayout;
    return normalizeDefault(defaultLayout);
  }

  // Old builds had quadrant/board/calendar as views. They become the "全部"
  // category drawn in that layout; focus/stats stay useful utility pages.
  function migrateLocation(loc = {}) {
    const view = loc.view;
    if (LAYOUTS.includes(view)) {
      return { view: 'all', layout: view, projectId: null, tag: null, legacyLayout: true };
    }
    if (isCategoryView(view)) {
      return { view, layout: null, projectId: loc.projectId || null, tag: loc.tag || null, legacyLayout: false };
    }
    if (UTILITY_VIEWS.includes(view)) {
      return { view, layout: null, projectId: null, tag: null, legacyLayout: false };
    }
    return { view: 'all', layout: null, projectId: null, tag: null, legacyLayout: false };
  }

  function axisLevel(t, axis) {
    const n = Number(t && t[axis]);
    return Number.isFinite(n) ? Math.max(0, Math.min(4, n)) : Math.max(0, Math.min(4, Number(t && t.priority) || 0));
  }
  const isImportant = (t) => axisLevel(t, 'importance') >= 3;
  const isUrgent = (t) => axisLevel(t, 'urgency') >= 3;
  function quadOf(t) {
    const imp = isImportant(t), urg = isUrgent(t);
    return imp && urg ? 'q1' : imp ? 'q2' : urg ? 'q3' : 'q4';
  }

  function groupByQuadrant(tasks) {
    const out = { q1: [], q2: [], q3: [], q4: [] };
    for (const t of tasks || []) out[quadOf(t)].push(t);
    return out;
  }
  function groupByStatus(tasks) {
    const out = { open: [], done: [], cancelled: [] };
    for (const t of tasks || []) {
      const status = STATUSES.includes(t.status) ? t.status : 'open';
      out[status].push(t);
    }
    return out;
  }
  function groupByDate(tasks) {
    const dated = {};
    const undated = [];
    for (const t of tasks || []) {
      if (t.due) (dated[t.due] || (dated[t.due] = [])).push(t);
      else undated.push(t);
    }
    return { dated, undated };
  }
  // Every layout partitions the SAME scoped array — no layout adds hidden
  // open-only/date-only/status-only filters or fetches extra tasks.
  function partition(tasks, layout) {
    if (layout === 'quadrant') return groupByQuadrant(tasks);
    if (layout === 'board') return groupByStatus(tasks);
    if (layout === 'calendar') return groupByDate(tasks);
    return { list: (tasks || []).slice() };
  }

  // Dropping into a matrix cell changes only the two axes, and only when the
  // card actually changes quadrant. High levels are preserved on the positive
  // axis; the negative axis is lowered just enough (< threshold 3).
  function quadrantPatch(task, target) {
    if (!['q1', 'q2', 'q3', 'q4'].includes(target)) return null;
    if (quadOf(task) === target) return null;
    let importance = axisLevel(task, 'importance');
    let urgency = axisLevel(task, 'urgency');
    const wantImportant = target === 'q1' || target === 'q2';
    const wantUrgent = target === 'q1' || target === 'q3';
    importance = wantImportant ? Math.max(importance, 3) : Math.min(importance, 2);
    urgency = wantUrgent ? Math.max(urgency, 3) : Math.min(urgency, 2);
    return { importance, urgency };
  }

  // Dragging between kanban status columns uses the semantic endpoints so a
  // move to done keeps repeating-task spawning and reopen clears completed_at.
  function statusAction(from, to) {
    if (!STATUSES.includes(to) || !STATUSES.includes(from) || from === to) return null;
    if (to === 'open') return { method: 'POST', suffix: '/reopen' };
    if (to === 'done' && from === 'open') return { method: 'POST', suffix: '/complete' };
    return { method: 'PATCH', suffix: '', body: { status: to } };
  }

  return {
    LAYOUTS, LAYOUT_LABELS, CATEGORY_VIEWS, UTILITY_VIEWS, DEFAULT_LAYOUT, STATUSES,
    isLayout, isCategoryView, normalizeDefault, layoutLabel,
    resolveInitialLayout, layoutOnCategoryEnter, migrateLocation,
    axisLevel, isImportant, isUrgent, quadOf,
    groupByQuadrant, groupByStatus, groupByDate, partition,
    quadrantPatch, statusAction,
  };
});
