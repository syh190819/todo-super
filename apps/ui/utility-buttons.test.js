'use strict';
// Run: node --test apps/ui/utility-buttons.test.js
// Regression guard for the topbar utility buttons (番茄钟 / 统计).
// They used to render as 18x14px blank pills because the inline SVG had no
// ico-svg sizing class and the buttons hid their label. Keep icon + visible text.
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const html = fs.readFileSync(path.join(__dirname, 'index.html'), 'utf8');
const css = fs.readFileSync(path.join(__dirname, 'style.css'), 'utf8');

function buttonById(id) {
  const start = html.indexOf(`id="${id}"`);
  assert.notEqual(start, -1, `${id} must exist`);
  return html.slice(html.lastIndexOf('<button', start), html.indexOf('</button>', start) + 9);
}

for (const [id, label] of [['btn-pomodoro', '番茄钟'], ['btn-stats', '统计']]) {
  test(`${id} is an icon + visible-text utility button`, () => {
    const b = buttonById(id);
    assert.match(b, /class="btn util-btn"/);
    assert.match(b, /<svg class="ico-svg"[^>]*viewBox="0 0 24 24"/);
    assert.match(b, new RegExp(`<span>${label}</span>`));
    assert.match(b, new RegExp(`aria-label="${label}"`));
    assert.match(b, /aria-pressed="(true|false)"/);
  });
}

test('utility buttons use a dedicated class with intrinsic icon sizing and no-wrap padding', () => {
  assert.match(css, /\.btn\.util-btn\s*\{[^}]*padding:\s*6px 10px;[^}]*flex:\s*none;[^}]*white-space:\s*nowrap;/s);
  assert.match(css, /\.btn\.util-btn\.active\s*\{/);
  assert.doesNotMatch(css, /\.btn\.icon\.active\s*\{/);
});

test('topbar can wrap at narrow widths without shrinking actions or hiding the search box', () => {
  assert.match(css, /\.topbar\s*\{[^}]*flex-wrap:\s*wrap;[^}]*row-gap:\s*8px;/s);
  assert.match(css, /\.topbar \.actions\s*\{[^}]*flex-wrap:\s*nowrap;[^}]*min-width:\s*0;/s);
  assert.match(css, /\.topbar \.actions \.search-box\s*\{[^}]*flex:\s*0 1 240px;[^}]*min-width:\s*120px;/s);
});
