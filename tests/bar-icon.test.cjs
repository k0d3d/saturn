const test = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");

const bar = fs.readFileSync("BarWidget.qml", "utf8");

test("the bar icon is a theme-coloured glyph from the plugin's own font", () => {
  assert.match(
    bar,
    /FontLoader\s*\{[^}]*?source:\s*Qt\.resolvedUrl\("assets\/SaturnIcons\.ttf"\)/,
    "the plugin font must be loaded"
  );
  assert.match(bar, /text:\s*"\\ue900"/, "the button must draw the Saturn codepoint");
  assert.match(bar, /fontFamily:\s*\w+\.name/, "the button must use the loaded font family");
});

test("the bar icon no longer rasterises the logo", () => {
  assert.doesNotMatch(bar, /saturn\.png/);
  assert.doesNotMatch(bar, /iconComponent/);
});
