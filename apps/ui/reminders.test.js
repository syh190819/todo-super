'use strict';
// Run: node --test apps/ui/reminders.test.js
// Regression guard for the reminder UX contract:
// - new tasks with a deadline default to "remind at due time" (0 minutes);
// - an unchecked reminder or a missing date/time saves remind_before=null;
// - desktop Settings exposes a test-notification button that shows reason codes.
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const app = fs.readFileSync(path.join(__dirname, 'app.js'), 'utf8');

test('new tasks default to an enabled on-time reminder and existing null reminders stay off', () => {
  assert.match(app, /remind_on:\s*task \? task\.remind_before != null : true/);
  assert.match(app, /remind_before:\s*task && task\.remind_before != null \? String\(task\.remind_before\) : \(task \? '' : '0'\)/);
  assert.match(app, /id="m-remind-on"/);
  assert.match(app, /0 表示截止时提醒。未填时间则不提醒。/);
});

test('save computes remind_before from checkbox + date/time and validates the integer range', () => {
  assert.match(app, /if \(mm\.remind_on && mm\.due && mm\.due_time\) \{/);
  assert.match(app, /const minutes = mm\.remind_before === '' \? 0 : Number\(mm\.remind_before\);/);
  assert.match(app, /!Number\.isInteger\(minutes\) \|\| minutes < 0 \|\| minutes > 10080/);
  assert.match(app, /remindBefore = minutes;/);
  assert.match(app, /remind_before: remindBefore/);
});

test('desktop Settings has a test-notification button wired to the desktop-only endpoint', () => {
  assert.match(app, /id="s-notify-test"/);
  assert.match(app, /api\('POST', '\/api\/notify\/test', \{\}\)/);
  assert.match(app, /发送失败（\$\{r\.code\}）：\$\{r\.message\}/);
  assert.match(app, /同时写入 desktop\.log/);
});
