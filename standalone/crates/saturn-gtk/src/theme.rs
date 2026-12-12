//! Saturn's standalone stylesheet. The palette is the app's own, not the
//! Omarchy theme, so the GTK app keeps Saturn's look on any desktop.

pub const CSS: &str = r#"
@define-color sat_bg #262522;
@define-color sat_surface #32302b;
@define-color sat_surface_2 #3a3731;
@define-color sat_line rgba(255, 255, 255, 0.06);
@define-color sat_text #ece3d2;
@define-color sat_muted #ab9e88;
@define-color sat_faded #7d7260;
@define-color sat_accent #d4a94e;
@define-color sat_info #8fb5a8;
@define-color sat_urgent #c4604e;

window.saturn {
  background-color: @sat_bg;
  color: @sat_text;
  font-family: "Cantarell";
  font-size: 13px;
}

.saturn-root {
  background-color: @sat_bg;
}

.brand-title {
  font-size: 28px;
  font-weight: 800;
  color: @sat_text;
}

.brand-tagline {
  font-family: "Fira Code";
  font-size: 11px;
  color: @sat_muted;
}

.nav {
  background: none;
  border: none;
  border-bottom: 1px solid transparent;
  border-radius: 0;
  box-shadow: none;
  color: @sat_muted;
  font-size: 12px;
  padding: 4px 2px;
}

.nav:hover {
  color: @sat_text;
}

.nav-active {
  color: @sat_text;
  border-bottom: 1px solid @sat_accent;
}

.window-close {
  background: none;
  border: none;
  border-radius: 7px;
  box-shadow: none;
  color: @sat_muted;
  font-size: 16px;
  padding: 2px 7px;
}

.window-close:hover {
  background-color: rgba(255, 255, 255, 0.06);
  color: @sat_text;
}

.card {
  background-color: @sat_surface;
  border: 1px solid rgba(255, 255, 255, 0.045);
  border-radius: 14px;
  box-shadow: 0 2px 10px rgba(0, 0, 0, 0.16);
}

.attention {
  color: @sat_urgent;
  font-size: 9px;
}

.coach-pane {
  background-color: @sat_bg;
}

.coach-spinner {
  color: @sat_accent;
}

.why-heading {
  color: @sat_info;
  font-size: 9px;
  font-weight: 700;
  letter-spacing: 0.12em;
}

.why-text {
  color: @sat_muted;
  font-size: 10px;
}

list > row.moment-active {
  background-color: rgba(212, 169, 78, 0.12);
}

.card-title {
  font-size: 11px;
  font-weight: 700;
  color: @sat_muted;
  letter-spacing: 0.12em;
}

.card-count {
  font-size: 11px;
  color: @sat_faded;
}

.group-header {
  font-size: 10px;
  font-weight: 700;
  color: @sat_faded;
  letter-spacing: 0.12em;
  padding: 10px 8px 4px 8px;
}

row.task-row {
  border-radius: 9px;
  background-color: transparent;
  margin: 1px 0;
}

row.task-row:hover {
  background-color: rgba(232, 223, 206, 0.045);
}

list > row:selected { background-color: rgba(212, 169, 78, 0.12); }

row.task-row:selected {
  background-color: rgba(208, 165, 74, 0.10);
}

.task-title {
  color: @sat_text;
  font-size: 13px;
}

.task-title.done {
  color: @sat_faded;
}

.task-meta {
  font-family: "Fira Code";
  font-size: 10px;
  color: @sat_faded;
}

.tag-pill {
  background-color: rgba(255, 255, 255, 0.05);
  border: 1px solid rgba(255, 255, 255, 0.06);
  border-radius: 999px;
  box-shadow: none;
  color: @sat_muted;
  padding: 2px 9px;
}

.tag-pill:hover {
  background-color: rgba(255, 255, 255, 0.08);
  color: @sat_text;
}

.tag-pill:checked {
  background-color: rgba(212, 169, 78, 0.16);
  border-color: rgba(212, 169, 78, 0.45);
  color: @sat_text;
}

.tag-label {
  font-family: "Fira Code";
  font-size: 11px;
}

.tag-size-1 .tag-label { font-size: 10px; }
.tag-size-2 .tag-label { font-size: 11px; }
.tag-size-3 .tag-label { font-size: 12px; }
.tag-size-4 .tag-label { font-size: 13px; }
.tag-size-5 .tag-label { font-size: 14px; }
.tag-size-6 .tag-label { font-size: 15px; }

.tag-clear {
  color: @sat_faded;
}

.check-circle {
  min-width: 18px;
  min-height: 18px;
  padding: 0;
  border: 1px solid #6e6453;
  border-radius: 999px;
  background-color: transparent;
  color: transparent;
  font-size: 10px;
  box-shadow: none;
}

.check-circle:hover {
  border-color: @sat_accent;
}

.check-circle:checked {
  background-color: @sat_accent;
  border-color: @sat_accent;
  color: @sat_bg;
}

.tab {
  background: none;
  border: none;
  border-radius: 7px;
  box-shadow: none;
  color: @sat_muted;
  font-size: 11px;
  padding: 4px 8px;
}

.tab:hover {
  color: @sat_text;
}

.tab:checked {
  background-color: rgba(232, 223, 206, 0.08);
  color: @sat_text;
}

.filter-tab {
  background: none;
  border: none;
  border-bottom: 1px solid transparent;
  border-radius: 0;
  box-shadow: none;
  color: @sat_muted;
  font-size: 11px;
  padding: 4px 6px;
}

.filter-tab:hover {
  color: @sat_text;
}

.filter-tab:checked {
  background: none;
  color: @sat_text;
  border-bottom: 1px solid @sat_accent;
}

.add-entry {
  background-color: rgba(0, 0, 0, 0.18);
  border: 1px solid rgba(255, 255, 255, 0.05);
  border-radius: 9px;
  color: @sat_text;
  font-size: 12px;
  min-height: 20px;
  padding: 7px 10px;
}

.add-entry:focus {
  border-color: rgba(208, 165, 74, 0.55);
}

.editor {
  background-color: rgba(0, 0, 0, 0.16);
  border-radius: 10px;
  color: @sat_text;
  font-family: "Fira Code";
  font-size: 12px;
  padding: 10px;
}

textview.editor text {
  background-color: transparent;
  color: @sat_text;
}

.focus-title {
  color: @sat_text;
  font-size: 13px;
}

.dial-time {
  font-family: "Fira Code";
  font-size: 44px;
  font-weight: 500;
  color: @sat_text;
}

.dial-hint {
  font-family: "Fira Code";
  font-size: 10px;
  color: @sat_faded;
}

.preset {
  background: none;
  border: none;
  border-radius: 6px;
  box-shadow: none;
  color: #c9bda6;
  font-family: "Fira Code";
  font-size: 11px;
  padding: 3px 7px;
}

.preset:hover {
  background-color: rgba(255, 255, 255, 0.05);
  color: @sat_text;
}

.preset-active {
  background-color: rgba(208, 165, 74, 0.14);
  color: @sat_text;
}

.card-title:backdrop,
.task-title:backdrop,
.library-title:backdrop,
.focus-title:backdrop,
.dial-time:backdrop {
  color: @sat_text;
}

.task-meta:backdrop,
.library-meta:backdrop,
.card-count:backdrop,
.status:backdrop,
.group-header:backdrop {
  color: @sat_faded;
}

.status {
  font-family: "Fira Code";
  font-size: 10px;
  color: @sat_faded;
}

.library-title {
  color: @sat_text;
  font-size: 12px;
}

.library-meta {
  font-family: "Fira Code";
  font-size: 10px;
  color: @sat_faded;
}

list,
listview,
list > row {
  background-color: transparent;
  color: @sat_text;
}

scrolledwindow {
  background-color: transparent;
}

textview,
textview text {
  background-color: transparent;
  color: @sat_text;
}

progressbar trough {
  background-color: rgba(255, 255, 255, 0.06);
  border-radius: 3px;
  min-height: 4px;
}

progressbar progress {
  background-color: @sat_accent;
  border-radius: 3px;
  min-height: 4px;
}

scrollbar {
  background: transparent;
}

scrollbar slider {
  background-color: rgba(255, 255, 255, 0.12);
  border-radius: 999px;
  min-height: 4px;
  min-width: 4px;
}

.dialog {
  background-color: @sat_bg;
  color: @sat_text;
}
"#;
