const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const vm = require("node:vm");
const context = vm.createContext({});
vm.runInContext(fs.readFileSync("Settings.js", "utf8"), context);

test("fresh settings enable a lean DeepSeek tagger", () => {
  const value = JSON.parse(JSON.stringify(context.fresh()));
  assert.deepEqual(value, {
    llm: {
      enabled: true,
      model: "opencode/deepseek-v4.1-flash-free",
      batch: 20,
      timeout: 120,
      prompt: "",
    },
    automations: {enabled: true},
  });
});

test("normalise fills missing and invalid fields but keeps valid choices", () => {
  const value = JSON.parse(JSON.stringify(context.normalise({
    llm: {model: "custom/model", batch: 5, timeout: 1, nonsense: true},
  })));
  assert.equal(value.llm.enabled, true);
  assert.equal(value.llm.model, "custom/model");
  assert.equal(value.llm.batch, 5);
  assert.equal(value.llm.timeout, 120);
  assert.equal(JSON.parse(JSON.stringify(context.normalise(null))).llm.enabled, true);
  assert.equal(context.normalise({llm: null}).llm.enabled, true);
});

test("automations can be switched off through settings", () => {
  assert.equal(JSON.parse(JSON.stringify(context.normalise({}))).automations.enabled, true);
  assert.equal(JSON.parse(JSON.stringify(context.normalise({automations: {enabled: false}}))).automations.enabled, false);
  assert.equal(JSON.parse(JSON.stringify(context.normalise({automations: null}))).automations.enabled, true);
  const logic = vm.createContext({});
  vm.runInContext(fs.readFileSync("Logic.js", "utf8"), logic);
  assert.deepEqual(JSON.parse(JSON.stringify(logic.fresh().settings)).automations, {enabled: true});
});

test("a custom instruction is kept but capped", () => {
  assert.equal(context.normalise({llm: {prompt: "Prefer project tags"}}).llm.prompt, "Prefer project tags");
  assert.equal(context.normalise({llm: {prompt: "x".repeat(4000)}}).llm.prompt.length, 2000);
});

test("fresh and migrated workspaces both carry settings", () => {
  const logic = vm.createContext({});
  vm.runInContext(fs.readFileSync("Logic.js", "utf8"), logic);
  const expected = JSON.parse(JSON.stringify(context.fresh()));
  assert.deepEqual(JSON.parse(JSON.stringify(logic.fresh().settings)), expected);
  const migrated = logic.migrate(logic.fresh());
  assert.deepEqual(JSON.parse(JSON.stringify(migrated.settings)), expected);
});

test("the shell exposes settings through the data command", () => {
  const service = fs.readFileSync("Service.qml", "utf8");
  assert.match(service, /import "Settings\.js" as Settings/);
  assert.match(service, /if \(cmd === "settings"\) return JSON\.stringify\(root\.workspace\.settings \|\| \{\}\);/);
  assert.match(service, /if \(cmd === "settings-set"\)/);
});
