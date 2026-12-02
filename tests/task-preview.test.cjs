const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const vm = require("node:vm");

const logic = vm.createContext({});
vm.runInContext(fs.readFileSync("Logic.js", "utf8"), logic);
const plain = (value) => JSON.parse(JSON.stringify(value));
const dash = fs.readFileSync("Dashboard.qml", "utf8");

test("preview position is clamped inside the card", () => {
  assert.deepEqual(plain(logic.previewPosition(900, 500, 380, 200, 1000, 600)),
    {x: 608, y: 388});
  assert.deepEqual(plain(logic.previewPosition(-20, -10, 380, 200, 1000, 600)),
    {x: 12, y: 12});
});

test("task rows queue a delayed preview without a ToolTip", () => {
  assert.match(dash, /property var previewTask: \(null\)/);
  assert.match(dash, /function queueTaskPreview\(/);
  assert.match(dash, /function clearTaskPreview\(/);
  assert.match(dash, /id: previewTimer/);
  assert.match(dash, /queueTaskPreview\(taskRow\.task, taskRow\)/);
});

test("no preview appears while the Tasks card is expanded", () => {
  const queue = dash.slice(dash.indexOf("function queueTaskPreview("), dash.indexOf("function clearTaskPreview("));
  assert.match(queue, /focusedCard === "tasks"/);
  assert.match(dash, /onFocusedCardChanged:[\s\S]{0,200}clearTaskPreview\(\)/);
});

test("the preview lifts its card above neighbours in grid view", () => {
  assert.match(dash, /role: "tasks"[\s\S]{0,700}z: dash\.focusedCard === "tasks" \? 10 : \(dash\.previewTask \? 5 : 0\)/);
});

test("the preview is a custom surface showing title and body", () => {
  const start = dash.indexOf("id: taskPreview");
  assert.notEqual(start, -1);
  const preview = dash.slice(start, dash.indexOf('role: "focus"'));
  assert.match(preview, /previewTask\.title/);
  assert.match(preview, /previewTask\.body/);
  assert.match(preview, /visible: !!dash\.previewTask\s*\n\s*opacity: 1/);
  assert.match(preview, /No notes on this task/);
  assert.match(dash, /dash\.previewPos = Logic\.previewPosition\(/);
  assert.doesNotMatch(preview, /ToolTip/);
});
