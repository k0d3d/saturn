const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");

const dash = fs.readFileSync("Dashboard.qml", "utf8");

test("the hover preview is gone", () => {
  assert.doesNotMatch(dash, /taskPreview|queueTaskPreview|clearTaskPreview|previewTimer|previewPosition/);
});

test("clicking a task toggles inline expansion in the grid", () => {
  assert.match(dash, /property string expandedTaskId: ""/);
  assert.match(dash, /function toggleTaskExpand\(/);
  assert.match(dash, /dash\.toggleTaskExpand\(taskRow\.task\.id\)/);
  assert.match(dash, /focusedCard !== "tasks"\) dash\.toggleTaskExpand/);
});

test("an expanded row grows to reveal the task body", () => {
  assert.match(dash, /property bool expanded: !!task\.id && dash\.expandedTaskId === task\.id/);
  assert.match(dash, /height: isHeader \? 36 : \(expanded \? [^:]+ : 46\)/);
  assert.match(dash, /visible: taskRow\.expanded[\s\S]{0,500}taskRow\.task\.body/);
});

test("every task expands; bodyless ones show metadata instead of a placeholder", () => {
  const fn = dash.slice(dash.indexOf("function toggleTaskExpand("), dash.indexOf("// One flat model"));
  assert.doesNotMatch(fn, /trim\(\)/);
  assert.match(dash, /text: "Added " \+/);
  assert.match(dash, /visible: taskRow\.expanded && !taskRow\.task\.body/);
  assert.doesNotMatch(dash, /taskRow\.task\.body \|\| "No notes on this task\."/);
});

test("an expand icon sits before the focus action", () => {
  assert.match(dash, /iconName: taskRow\.expanded \? "chevron-down" : "chevron-right"/);
  const icon = dash.indexOf('iconName: taskRow.expanded ? "chevron-down" : "chevron-right"');
  const focus = dash.indexOf('iconName: "play"');
  assert.ok(icon > 0 && icon < focus);
});

test("expanded rows get breathing room at the top", () => {
  assert.match(dash, /Layout\.topMargin: taskRow\.expanded \? 8 : 0/);
});

test("the title click also toggles expansion", () => {
  const hits = dash.match(/dash\.toggleTaskExpand\(taskRow\.task\.id\)/g) || [];
  assert.ok(hits.length >= 2);
});

test("expanded controls sit on the title line", () => {
  assert.match(dash, /Layout\.alignment: taskRow\.expanded \? Qt\.AlignTop : Qt\.AlignVCenter/);
});

test("an expanded row shows the whole title instead of eliding it", () => {
  assert.match(dash, /maximumLineCount: taskRow\.expanded \? 0 : 1/);
  assert.match(dash, /elide: taskRow\.expanded \? Text\.ElideNone : Text\.ElideRight/);
  assert.match(dash, /wrapMode: taskRow\.expanded \? Text\.Wrap : Text\.NoWrap/);
  assert.match(dash, /Layout\.preferredHeight: taskRow\.expanded \? -1 : 46/);
});
