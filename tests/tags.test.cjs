const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");

const service = fs.readFileSync("Service.qml", "utf8");
const api = fs.readFileSync("scripts/workspace_api.py", "utf8");

test("a new task starts with no guessed tags", () => {
  assert.match(service, /tags: \[\],/);
  assert.doesNotMatch(service, /Tags\.fromTitle|Tags\.mergeTags/);
  assert.doesNotMatch(service, /import "Tags\.js"/);
  assert.match(api, /'tags': \[\],/);
  assert.doesNotMatch(api, /tags_from_title/);
});

test("adding or renaming asks the model for tags", () => {
  const add = service.slice(service.indexOf("function addTask("), service.indexOf("function findTask("));
  assert.match(add, /requestTagRefinement\(\)/);
  const rename = service.slice(service.indexOf("function renameTask("), service.indexOf("function setTaskTags("));
  assert.match(rename, /requestTagRefinement\(\)/);
});

test("a debounced pass runs the model and reloads the workspace", () => {
  assert.match(service, /function requestTagRefinement\(\)[\s\S]*?tagDebounce\.restart\(\)/);
  assert.match(service, /id: tagDebounce; interval: 2500/);
  assert.match(service, /id: tagProcess/);
  assert.match(service, /scripts\/llm_tags\.py/);
  assert.match(service, /onExited: function\(code\) \{ if \(code === 0\) storage\.reload\(\); \}/);
});

test("the tag pass honours the llm-off switch", () => {
  const fn = service.slice(service.indexOf("function requestTagRefinement("), service.indexOf("function refineTags("));
  assert.match(fn, /config\.enabled === false/);
});

test("a safety timer sweeps anything the fast path missed", () => {
  assert.match(service, /Timer \{ interval: 900000; repeat: true; running: root\.ready; onTriggered: root\.refineTags\(\) \}/);
});

test("the tag cloud counts only live tasks", () => {
  const logic = fs.readFileSync("Logic.js", "utf8");
  const fn = logic.slice(logic.indexOf("function tagCloud("), logic.indexOf("function dayLabel("));
  assert.match(fn, /if \(task\.archived\) return;/);
});
