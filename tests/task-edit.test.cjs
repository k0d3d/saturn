const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");

const dash = fs.readFileSync("Dashboard.qml", "utf8");
const service = fs.readFileSync("Service.qml", "utf8");

test("editing loads both the title and the notes draft", () => {
  const fn = dash.slice(dash.indexOf("function editTask("), dash.indexOf("function editDue("));
  assert.match(fn, /dash\.taskDraft = task\.title \|\| ""/);
  assert.match(fn, /dash\.taskBodyDraft = task\.body \|\| ""/);
});

test("saving writes the title and the body", () => {
  const fn = dash.slice(dash.indexOf("function commitTask("), dash.indexOf("function cancelTaskEdit("));
  assert.match(fn, /renameTask\(id, dash\.taskDraft\)/);
  assert.match(fn, /setTaskBody\(id, dash\.taskBodyDraft\)/);
});

test("cancelling drops the drafts without touching the task", () => {
  const fn = dash.slice(dash.indexOf("function cancelTaskEdit("), dash.indexOf("function commitDue("));
  assert.match(fn, /dash\.editingTaskId = ""/);
  assert.match(fn, /dash\.taskBodyDraft = ""/);
  assert.doesNotMatch(fn, /renameTask|setTaskBody/);
});

test("the detail pane edits the title in place", () => {
  assert.match(dash, /id: detailTitleField/);
  assert.match(dash, /visible: !!dash\.selectedTask && dash\.editingTaskId === dash\.selectedTask\.id/);
  assert.match(dash, /id: detailTitleField[\s\S]*?text: dash\.taskDraft/);
  assert.match(dash, /id: detailTitleField[\s\S]*?onAccepted: dash\.commitTask\(\)/);
});

test("the detail pane edits notes in place", () => {
  assert.match(dash, /id: detailBodyField/);
  assert.match(dash, /id: detailBodyField[\s\S]*?text: dash\.taskBodyDraft/);
  assert.match(dash, /placeholderText: "Add a note/);
  assert.match(dash, /textFormat: TextEdit\.PlainText/);
  assert.match(dash, /Qt\.ControlModifier[\s\S]*?dash\.commitTask\(\)/);
});

test("the edit action focuses the detail title", () => {
  const action = dash.slice(dash.indexOf('icon: "pencil"; text: "Edit"'));
  assert.match(action.slice(0, 160), /dash\.editTask\(dash\.selectedTask, true\)/);
  const fn = dash.slice(dash.indexOf("function editTask("), dash.indexOf("function editDue("));
  assert.match(fn, /detailTitleField\.forceActiveFocus\(\)/);
});

test("save and cancel controls appear only while editing", () => {
  assert.match(dash, /icon: "check"; text: "Save"/);
  assert.match(dash, /icon: "x"; text: "Cancel"/);
  const save = dash.slice(dash.indexOf('icon: "check"; text: "Save"') - 240, dash.indexOf('icon: "check"; text: "Save"'));
  assert.match(save, /dash\.editingTaskId === dash\.selectedTask\.id/);
});

test("the service persists a task body", () => {
  const fn = service.slice(service.indexOf("function setTaskBody("), service.indexOf("// Tags are lowercased"));
  assert.match(fn, /t\.body = text/);
  assert.match(fn, /changed\(true, true\)/);
  assert.match(fn, /slice\(0, 10000\)/);
});

test("body edits reach the shell and the offline API", () => {
  assert.match(service, /if \(cmd === "body"\)/);
  assert.match(service, /"set-body": "body"/);
  const api = fs.readFileSync("scripts/workspace_api.py", "utf8");
  assert.match(api, /'set-body'/);
  assert.match(api, /item\['body'\] = str\(args\[1\]/);
});
