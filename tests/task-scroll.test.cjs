const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");

const dash = fs.readFileSync("Dashboard.qml", "utf8");

function section(start, end) {
  return dash.slice(dash.indexOf(start), dash.indexOf(end));
}

test("the task list re-anchors after its model is rebuilt", () => {
  assert.match(dash, /onModelChanged: Qt\.callLater\(dash\.restoreTaskScroll\)/);
});

test("capture anchors the rows visible at the top of the viewport", () => {
  const fn = section("function captureTaskScroll(", "function restoreTaskScroll(");
  assert.match(fn, /taskList\.contentY <= 0/);
  assert.match(fn, /item\.group/);
  assert.match(fn, /taskList\.itemAtIndex\(i\)/);
  assert.match(fn, /offset: top - row\.y/);
  assert.match(fn, /length < 3/);
});

test("restore picks the first anchor that still exists", () => {
  const fn = section("function restoreTaskScroll(", "// One flat model");
  assert.match(fn, /for \(var a = 0; a < anchors\.length; a\+\+\)/);
  assert.match(fn, /if \(index < 0\) continue;/);
  assert.match(fn, /positionViewAtIndex\(index, ListView\.Beginning\)/);
  assert.match(fn, /taskList\.contentY \+ offset/);
});

test("checking a task captures the scroll before it leaves the view", () => {
  const handler = section("onClicked: {\n                                                    dash.captureTaskScroll();", "Accessible.name: taskRow.task.done");
  assert.match(handler, /dash\.captureTaskScroll\(\);\n\s*dash\.store\.toggleTask/);
});

test("archiving from the row or the detail pane also keeps the place", () => {
  const rowAt = dash.indexOf('if (dash.taskView === "Archive") dash.store.restoreTask(taskRow.task.id);');
  assert.ok(rowAt > 0);
  assert.match(dash.slice(rowAt - 220, rowAt), /dash\.captureTaskScroll\(\);/);
  const detailAt = dash.indexOf('if (dash.selectedTask.archived) dash.store.restoreTask');
  assert.ok(detailAt > 0);
  assert.match(dash.slice(detailAt - 220, detailAt), /dash\.captureTaskScroll\(\);/);
});
