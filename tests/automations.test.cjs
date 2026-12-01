const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const vm = require("node:vm");

const logic = vm.createContext({});
vm.runInContext(fs.readFileSync("Logic.js", "utf8"), logic);
const visual = vm.createContext({});
vm.runInContext(fs.readFileSync("Visual.js", "utf8"), visual);
const plain = (value) => JSON.parse(JSON.stringify(value));

const ms = (text) => new Date(text + "Z").getTime();

test("automation rows merge into existing days without mutating them", () => {
  const days = [{date: "2026-12-01", label: "Tue 2 Dec", events: [{start_ms: ms("2026-12-01T09:00"), end_ms: ms("2026-12-01T10:00")}]}];
  const rows = [
    {title: "Batch 7 resume", start_ms: ms("2026-12-01T20:30"), end_ms: ms("2026-12-01T20:45"), all_day: false, calendar: "OpenCode", kind: "once", outcome: null},
    {title: "Hourly tidy", start_ms: ms("2026-12-03T11:00"), end_ms: ms("2026-12-03T11:15"), all_day: false, calendar: "OpenCode", kind: "repeat", outcome: null},
  ];
  const merged = logic.mergeAutomationDays(days, rows);
  assert.equal(merged.length, 2);
  assert.equal(merged[0].date, "2026-12-01");
  assert.equal(merged[0].events.length, 2);
  assert.deepEqual(merged[0].events.map(e => e.start_ms).sort((a, b) => a - b),
    [ms("2026-12-01T09:00"), ms("2026-12-01T20:30")]);
  assert.equal(merged[1].date, "2026-12-03");
  assert.match(merged[1].label, /Dec/);
  // The input days are untouched.
  assert.equal(days.length, 1);
  assert.equal(days[0].events.length, 1);
});

test("merged days stay sorted and rows without timestamps are ignored", () => {
  const days = [{date: "2026-12-03", label: "Thu 4 Dec", events: []}];
  const rows = [
    {title: "broken", start_ms: "soon", end_ms: 0},
    {title: "Cron standup", start_ms: ms("2026-12-01T09:30"), end_ms: ms("2026-12-01T09:45")},
  ];
  const merged = logic.mergeAutomationDays(days, rows);
  assert.deepEqual(merged.map(d => d.date), ["2026-12-01", "2026-12-03"]);
  assert.equal(merged[0].events.length, 1);
});

test("failed automations feed the attention dot for a day", () => {
  const now = ms("2026-12-01T12:00:00");
  assert.deepEqual(plain(visual.automationAttention([
    {outcome: "failed", start_ms: ms("2026-12-01T06:00")},
  ], now)), {level: 1, count: 1, reason: "automation"});
  assert.equal(visual.automationAttention([
    {outcome: "fired", start_ms: ms("2026-12-01T06:00")},
  ], now).level, 0);
  assert.equal(visual.automationAttention([
    {outcome: "failed", start_ms: ms("2026-11-29T06:00")},
  ], now).level, 0);
  assert.equal(visual.automationAttention([], now).level, 0);
});

test("the shell pulls a derived automation feed and never persists it", () => {
  const service = fs.readFileSync("Service.qml", "utf8");
  assert.match(service, /property var automationRows: \(\[\]\)/);
  assert.match(service, /function refreshAutomations\(\)/);
  assert.match(service, /scripts\/automations_feed\.py/);
  assert.match(service, /"feed", "7", "7"/);
  assert.match(service, /Logic\.mergeAutomationDays\(days, root\.automationRows\)/);
  // The feed is an overlay on provider days, never written to the workspace.
  assert.doesNotMatch(service, /automationRows[\s\S]{0,200}workspace\.events/);
});

test("the events card uses icon-based status, source tabs and an upcoming view", () => {
  const dash = fs.readFileSync("Dashboard.qml", "utf8");
  assert.match(dash, /property string eventView: "upcoming"/);
  assert.match(dash, /property string eventSourceFilter: "all"/);
  assert.match(dash, /Logic\.eventRows\(/);
  assert.match(dash, /Logic\.eventCounts\(/);
  assert.match(dash, /Logic\.filterEvents\(/);
  assert.match(dash, /name: "repeat"/);
  assert.match(dash, /name: "circle-dot"/);
  assert.match(dash, /name: "pause"/);
  assert.match(dash, /"Paused"/);
  assert.match(dash, /attention: dash\.eventAttention/);
  const events = dash.slice(dash.indexOf('role: "events"'), dash.indexOf('role: "mail"'));
  assert.doesNotMatch(events, /"∞"|"◦"/);
  const save = dash.slice(dash.indexOf("function saveState()"), dash.indexOf("function close()"));
  for (const key of ["eventView", "eventSourceFilter"]) assert.match(save, new RegExp(key));
});

test("a stale restored day snaps back to today when today is available", () => {
  const dash = fs.readFileSync("Dashboard.qml", "utf8");
  assert.match(dash, /dash\.calendarDate < dash\.store\.calendarToday[\s\S]{0,160}dash\.calendarDate = dash\.store\.calendarToday/);
});

test("upcoming groups by day so headers never jump back and forth", () => {
  const days = [
    {date: "2026-12-01", label: "Dec 1, 2026", events: [
      {title: "G1", start_ms: 1, all_day: true, source: "google"},
      {title: "O1", start_ms: 4, source: "opencode"}]},
    {date: "2026-12-02", label: "Dec 2, 2026", events: [
      {title: "G2", start_ms: 2, all_day: true, source: "google"},
      {title: "O2", start_ms: 5, source: "opencode"}]},
  ];
  const rows = logic.eventRows(days, "upcoming", "2026-12-01", ms("2026-12-01T12:00"));
  assert.deepEqual(plain(rows.map(r => r.title)), ["G2", "O2", "G1", "O1"]);
  assert.deepEqual(plain(rows.map(r => r.dayDate)), ["2026-12-02", "2026-12-02", "2026-12-01", "2026-12-01"]);
  assert.deepEqual(plain(rows.map(r => r.groupStart)), [true, false, true, false]);
});

test("earlier runs are newest first so scrolling reveals older events", () => {
  const days = [
    {date: "2026-11-24", label: "Mon 24 Nov", events: [{title: "Oldest", start_ms: ms("2026-11-24T22:00"), source: "opencode", outcome: "fired"}]},
    {date: "2026-11-25", label: "Tue 25 Nov", events: [{title: "Newer", start_ms: ms("2026-11-25T21:00"), source: "opencode", outcome: "failed"}]},
    {date: "2026-12-01", label: "Mon 1 Dec", events: [{title: "Tonight", start_ms: ms("2026-12-01T20:30"), source: "opencode"}]},
  ];
  const rows = logic.eventRows(days, "upcoming", "2026-12-01", ms("2026-12-01T12:00"));
  assert.deepEqual(plain(rows.map(r => r.title)), ["Tonight", "Newer", "Oldest"]);
  assert.equal(rows[1].groupLabel, "Earlier");
  assert.equal(rows[2].groupStart, false);
});

test("upcoming puts future events before earlier runs", () => {
  const days = [
    {date: "2026-11-25", label: "Wed 25 Nov", events: [{title: "Old", start_ms: ms("2026-11-25T21:00"), source: "opencode", outcome: "failed"}]},
    {date: "2026-12-01", label: "Tue 1 Dec", events: [{title: "Tonight", start_ms: ms("2026-12-01T20:30"), source: "opencode"}]},
    {date: "2026-12-02", label: "Wed 2 Dec", events: [{title: "Tomorrow", start_ms: ms("2026-12-02T06:00"), source: "opencode"}]},
  ];
  const rows = logic.eventRows(days, "upcoming", "2026-12-01", ms("2026-12-01T12:00"));
  assert.deepEqual(plain(rows.map(r => r.title)), ["Tomorrow", "Tonight", "Old"]);
  assert.equal(rows[2].groupLabel, "Earlier");
  assert.equal(rows[2].dayLabel, "Wed 25 Nov");
  assert.equal(rows[2].groupStart, true);
});

test("event rows are source-normalized, filtered and grouped across days", () => {
  const days = [
    {date: "2026-12-01", label: "Tue 1 Dec", events: [
      {title: "A", start_ms: 1}, {title: "B", start_ms: 2, source: "opencode"}]},
    {date: "2026-12-02", label: "Wed 2 Dec", events: [
      {title: "C", start_ms: 3, source: "opencode"}]},
  ];
  assert.deepEqual(plain(logic.withSource(days[0].events, "google")).map(r => r.source), ["google", "opencode"]);
  assert.equal(logic.withSource([{localId: "x"}], "google")[0].source, "local");
  const normalized = days.map(d => Object.assign({}, d, {events: logic.withSource(d.events, "google")}));
  const all = logic.eventRows(normalized, "upcoming", "2026-12-01", 0);
  assert.deepEqual(plain(all.map(r => r.title)), ["C", "A", "B"]);
  assert.equal(all[0].groupStart, true);
  assert.equal(all[1].groupStart, true);
  assert.equal(all[0].dayLabel, "Wed 2 Dec");
  assert.deepEqual(plain(logic.eventRows(normalized, "day", "2026-12-02", 0).map(r => r.title)), ["C"]);
  assert.deepEqual(plain(logic.eventCounts(all)), {all: 3, opencode: 2, google: 1});
  assert.deepEqual(plain(logic.filterEvents(all, "opencode").map(r => r.title)), ["C", "B"]);
});

test("the launcher exposes automations alongside the other feeds", () => {
  const launcher = fs.readFileSync("bin/saturn", "utf8");
  assert.match(launcher, /automations\)/);
  assert.match(launcher, /automations_feed\.py/);
  assert.match(launcher, /automations \[list\|feed/);
});
