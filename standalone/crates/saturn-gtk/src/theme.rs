//! Saturn's standalone stylesheet: warm editorial charcoal palette, gold accent,
//! proportional prose typography for Notes, and color-coded Calendar layers.

pub const CSS: &str = r#"
@define-color sat_bg #22211e;
@define-color sat_sidebar #1c1b18;
@define-color sat_surface #2b2925;
@define-color sat_surface_2 #35322c;
@define-color sat_line rgba(255, 255, 255, 0.065);
@define-color sat_text #efe7d8;
@define-color sat_muted #b3a58e;
@define-color sat_faded #7f7462;
@define-color sat_accent #d8ac52;
@define-color sat_info #84b8a8;
@define-color sat_urgent #cf6654;

window.saturn {
  background-color: @sat_bg;
  color: @sat_text;
  font-family: "Inter", "Cantarell", sans-serif;
  font-size: 13px;
}

.saturn-root {
  background-color: @sat_bg;
}

.brand-title {
  font-size: 26px;
  font-weight: 800;
  color: @sat_text;
  letter-spacing: -0.02em;
}

.brand-tagline {
  font-family: "Fira Code", monospace;
  font-size: 11px;
  color: @sat_muted;
}

.nav {
  background: none;
  border: none;
  border-bottom: 2px solid transparent;
  border-radius: 0;
  box-shadow: none;
  color: @sat_muted;
  font-size: 13px;
  font-weight: 500;
  padding: 6px 4px;
}

.nav:hover {
  color: @sat_text;
}

.nav-active {
  color: @sat_text;
  font-weight: 600;
  border-bottom: 2px solid @sat_accent;
}

.window-close {
  background: none;
  border: none;
  border-radius: 7px;
  box-shadow: none;
  color: @sat_muted;
  font-size: 16px;
  padding: 2px 8px;
}

.window-close:hover {
  background-color: rgba(255, 255, 255, 0.07);
  color: @sat_text;
}

.card {
  background-color: @sat_surface;
  border: 1px solid @sat_line;
  border-radius: 14px;
  box-shadow: 0 4px 16px rgba(0, 0, 0, 0.22);
}

.attention {
  color: @sat_urgent;
  font-size: 9px;
}

.accent-btn {
  background-color: rgba(216, 172, 82, 0.16);
  border: 1px solid rgba(216, 172, 82, 0.45);
  border-radius: 8px;
  box-shadow: none;
  color: #f3d796;
  font-size: 12px;
  font-weight: 600;
  padding: 5px 12px;
}

.accent-btn:hover {
  background-color: rgba(216, 172, 82, 0.25);
  border-color: @sat_accent;
  color: @sat_text;
}

.segmented {
  background-color: rgba(0, 0, 0, 0.22);
  border: 1px solid @sat_line;
  border-radius: 9px;
  padding: 2px;
}

.seg-btn {
  background: none;
  border: none;
  border-radius: 7px;
  box-shadow: none;
  color: @sat_muted;
  font-size: 11px;
  font-weight: 500;
  padding: 4px 10px;
}

.seg-btn:hover {
  color: @sat_text;
}

.seg-btn:checked {
  background-color: @sat_surface_2;
  color: @sat_text;
  font-weight: 600;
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
  font-size: 11px;
}

list > row.moment-active {
  background-color: rgba(216, 172, 82, 0.12);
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
  letter-spacing: 0.11em;
  padding: 8px 6px 3px 6px;
}

row.task-row {
  border-radius: 9px;
  background-color: transparent;
  margin: 1px 0;
}

row.task-row:hover {
  background-color: rgba(239, 231, 216, 0.045);
}

list > row:selected {
  background-color: rgba(216, 172, 82, 0.12);
}

row.task-row:selected {
  background-color: rgba(216, 172, 82, 0.11);
}

.task-title {
  color: @sat_text;
  font-size: 13px;
}

.task-title.done {
  color: @sat_faded;
}

.task-meta {
  font-family: "Fira Code", monospace;
  font-size: 10px;
  color: @sat_faded;
}

.tag-pill {
  background-color: rgba(255, 255, 255, 0.05);
  border: 1px solid rgba(255, 255, 255, 0.065);
  border-radius: 999px;
  box-shadow: none;
  color: @sat_muted;
  font-size: 11px;
  padding: 3px 10px;
}

.tag-pill:hover {
  background-color: rgba(255, 255, 255, 0.09);
  color: @sat_text;
}

.tag-pill:checked {
  background-color: rgba(216, 172, 82, 0.18);
  border-color: rgba(216, 172, 82, 0.50);
  color: @sat_text;
}

.tag-label {
  font-family: "Fira Code", monospace;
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
  border: 1px solid transparent;
  border-radius: 7px;
  box-shadow: none;
  color: @sat_muted;
  font-size: 11px;
  padding: 4px 9px;
}

.tab:hover {
  background-color: rgba(255, 255, 255, 0.05);
  color: @sat_text;
}

.tab:checked {
  background-color: rgba(216, 172, 82, 0.14);
  border-color: rgba(216, 172, 82, 0.35);
  color: @sat_text;
}

.filter-tab {
  background: none;
  border: none;
  border-bottom: 2px solid transparent;
  border-radius: 0;
  box-shadow: none;
  color: @sat_muted;
  font-size: 11px;
  padding: 4px 7px;
}

.filter-tab:hover {
  color: @sat_text;
}

.filter-tab:checked {
  background: none;
  color: @sat_text;
  font-weight: 600;
  border-bottom: 2px solid @sat_accent;
}

.add-entry {
  background-color: rgba(0, 0, 0, 0.22);
  border: 1px solid rgba(255, 255, 255, 0.065);
  border-radius: 9px;
  color: @sat_text;
  font-size: 12.5px;
  min-height: 22px;
  padding: 7px 11px;
}

.add-entry:focus {
  border-color: rgba(216, 172, 82, 0.55);
}

.editor {
  background-color: rgba(0, 0, 0, 0.20);
  border: 1px solid rgba(255, 255, 255, 0.05);
  border-radius: 10px;
  color: @sat_text;
  font-family: "Inter", "Cantarell", sans-serif;
  font-size: 13px;
  padding: 10px;
}

textview.editor text {
  background-color: transparent;
  color: @sat_text;
}

/* ---------- Notes Studio ---------- */

.notes-studio {
  background-color: @sat_bg;
  border-top: 1px solid @sat_line;
}

.notes-sidebar {
  background-color: @sat_sidebar;
  border-right: 1px solid @sat_line;
  padding: 14px 14px 10px 18px;
}

.notes-canvas {
  background-color: @sat_bg;
}

.notes-empty-title {
  font-size: 18px;
  font-weight: 600;
  color: @sat_text;
}

.notes-topbar {
  padding: 14px 24px 8px 24px;
  border-bottom: 1px solid @sat_line;
}

.notes-title-entry {
  background: transparent;
  border: none;
  box-shadow: none;
  color: #f6efe0;
  font-size: 22px;
  font-weight: 700;
  letter-spacing: -0.015em;
  padding: 2px 0;
}

.notes-daily-heading {
  color: #f6efe0;
  font-size: 20px;
  font-weight: 700;
}

.notes-metabar {
  padding: 6px 24px;
  border-bottom: 1px solid @sat_line;
  background-color: rgba(0, 0, 0, 0.09);
}

.tags-inline-entry {
  background: transparent;
  border: none;
  box-shadow: none;
  color: @sat_accent;
  font-family: "Fira Code", monospace;
  font-size: 11px;
  padding: 2px 4px;
}

.notes-toolbar {
  padding: 6px 22px;
  border-bottom: 1px solid @sat_line;
  background-color: rgba(255, 255, 255, 0.02);
}

.fmt-btn {
  background: transparent;
  border: 1px solid transparent;
  border-radius: 6px;
  box-shadow: none;
  color: @sat_muted;
  font-family: "Fira Code", monospace;
  font-size: 11px;
  font-weight: 600;
  padding: 3px 8px;
}

.fmt-btn:hover {
  background-color: @sat_surface_2;
  border-color: @sat_line;
  color: @sat_text;
}

row.note-card-row {
  border-radius: 10px;
  margin: 2px 0;
  border: 1px solid transparent;
  background-color: transparent;
}

row.note-card-row:hover {
  background-color: rgba(239, 231, 216, 0.04);
}

row.note-card-active {
  background-color: @sat_surface;
  border-color: rgba(216, 172, 82, 0.30);
}

.note-row-title {
  color: @sat_text;
  font-size: 13.5px;
  font-weight: 600;
}

.note-row-snippet {
  color: @sat_muted;
  font-size: 11.5px;
}

.note-row-meta {
  font-family: "Fira Code", monospace;
  font-size: 10px;
  color: @sat_faded;
}

.note-row-thumb {
  border-radius: 6px;
  border: 1px solid @sat_line;
}

.notes-editor {
  background-color: transparent;
  color: @sat_text;
  font-family: "Inter", "Cantarell", sans-serif;
  font-size: 14.5px;
}

.attachments-bar {
  background-color: @sat_sidebar;
  border-top: 1px solid @sat_line;
}

.attachment-chip {
  background-color: @sat_surface;
  border: 1px solid @sat_line;
  border-radius: 8px;
  padding: 5px 10px 5px 6px;
}

.attachment-chip:hover {
  border-color: rgba(216, 172, 82, 0.45);
}

/* ---------- Rendered Markdown ---------- */

.md-canvas {
  padding: 24px 28px 40px 28px;
}

.md-empty {
  color: @sat_faded;
  font-size: 13.5px;
  font-style: italic;
}

.md-h1 {
  font-size: 25px;
  font-weight: 800;
  color: #f6efe0;
  margin-top: 8px;
  margin-bottom: 2px;
  letter-spacing: -0.02em;
}

.md-h2 {
  font-size: 19px;
  font-weight: 700;
  color: @sat_text;
  margin-top: 8px;
  margin-bottom: 1px;
}

.md-h3 {
  font-size: 15.5px;
  font-weight: 700;
  color: @sat_accent;
  margin-top: 6px;
}

.md-h4 {
  font-size: 14px;
  font-weight: 700;
  color: @sat_info;
  margin-top: 4px;
}

.md-paragraph {
  font-size: 14.5px;
  color: #e6decb;
}

.md-quote {
  border-left: 3px solid @sat_accent;
  background-color: rgba(216, 172, 82, 0.06);
  border-radius: 0 8px 8px 0;
  padding: 10px 14px;
}

.md-quote-text {
  color: @sat_muted;
  font-style: italic;
  font-size: 14px;
}

.md-code-block {
  background-color: @sat_sidebar;
  border: 1px solid @sat_line;
  border-radius: 10px;
  padding: 12px 14px;
}

.md-code-lang {
  font-family: "Fira Code", monospace;
  font-size: 9.5px;
  font-weight: 700;
  color: @sat_faded;
  letter-spacing: 0.10em;
}

.md-code-text {
  font-family: "Fira Code", monospace;
  font-size: 12.5px;
  color: #d6e4de;
}

.md-list-row {
  margin-left: 6px;
}

.md-list-marker {
  color: @sat_accent;
  font-weight: 700;
  font-size: 14px;
  min-width: 16px;
}

.md-rule {
  background-color: rgba(255, 255, 255, 0.08);
  min-height: 1px;
  margin-top: 6px;
  margin-bottom: 6px;
}

.md-image-card {
  background-color: @sat_sidebar;
  border: 1px solid @sat_line;
  border-radius: 12px;
  padding: 8px;
}

.md-image {
  border-radius: 8px;
}

.md-image-caption {
  font-size: 11px;
  color: @sat_muted;
  padding-left: 4px;
}

/* ---------- Calendar & Content Pipeline ---------- */

.cal-toolbar {
  padding: 2px 0 4px 0;
}

.cal-month-title {
  font-size: 17px;
  font-weight: 700;
  color: @sat_text;
}

.cal-weekday {
  font-family: "Fira Code", monospace;
  font-size: 10px;
  font-weight: 700;
  color: @sat_faded;
  letter-spacing: 0.12em;
  padding-bottom: 4px;
}

.cal-cell {
  background-color: #24221e;
  border: 1px solid rgba(255, 255, 255, 0.045);
  border-radius: 10px;
  padding: 6px 7px;
  min-height: 82px;
}

.cal-cell:hover {
  background-color: #2f2c27;
  border-color: rgba(255, 255, 255, 0.10);
}

.cal-cell-outside {
  background-color: rgba(28, 27, 24, 0.55);
  opacity: 0.52;
}

.cal-cell-today {
  border-color: rgba(216, 172, 82, 0.55);
}

.cal-cell-selected {
  background-color: rgba(216, 172, 82, 0.11);
  border-color: @sat_accent;
}

.cal-day-num {
  font-family: "Fira Code", monospace;
  font-size: 11px;
  font-weight: 600;
  color: @sat_muted;
  padding: 1px 5px;
  border-radius: 999px;
}

.cal-day-num-today {
  background-color: @sat_accent;
  color: @sat_bg;
  font-weight: 700;
}

.cal-chip {
  font-size: 10.5px;
  font-weight: 500;
  padding: 2px 6px;
  border-radius: 5px;
}

.cal-chip-content {
  background-color: rgba(127, 166, 196, 0.16);
  color: #b4d2e8;
}

.cal-chip-idea {
  background-color: rgba(127, 166, 196, 0.16);
  color: #b4d2e8;
}

.cal-chip-scripted {
  background-color: rgba(224, 169, 79, 0.20);
  color: #f4d396;
}

.cal-chip-production {
  background-color: rgba(181, 143, 214, 0.20);
  color: #dec7f5;
}

.cal-chip-ready {
  background-color: rgba(94, 201, 167, 0.24);
  color: #93edd0;
  font-weight: 600;
}

.cal-chip-published {
  background-color: rgba(109, 181, 119, 0.15);
  color: #9ad4a2;
}

.cal-chip-event {
  background-color: rgba(216, 172, 82, 0.18);
  color: #f0d28c;
}

.cal-chip-task {
  background-color: rgba(255, 255, 255, 0.08);
  color: #dfd5c3;
}

.cal-chip-task-done {
  background-color: rgba(109, 181, 119, 0.12);
  color: #8ab590;
}

.cal-chip-overdue {
  background-color: rgba(207, 102, 84, 0.22);
  color: #f2a294;
}

.cal-more {
  font-family: "Fira Code", monospace;
  font-size: 9.5px;
  color: @sat_faded;
  padding-left: 4px;
}

.cal-day-heading {
  font-size: 16px;
  font-weight: 700;
  color: @sat_text;
}

.cal-editor-card {
  background-color: @sat_sidebar;
  border: 1px solid rgba(216, 172, 82, 0.28);
  border-radius: 12px;
  padding: 12px;
}

.layer-pill {
  background-color: rgba(255, 255, 255, 0.04);
  border: 1px solid @sat_line;
  border-radius: 999px;
  box-shadow: none;
  color: @sat_faded;
  font-size: 11px;
  padding: 4px 10px;
}

.layer-content:checked {
  background-color: rgba(132, 184, 168, 0.16);
  border-color: rgba(132, 184, 168, 0.45);
  color: #a9dbcb;
}

.layer-event:checked {
  background-color: rgba(216, 172, 82, 0.16);
  border-color: rgba(216, 172, 82, 0.45);
  color: #f0d28c;
}

.layer-task:checked {
  background-color: rgba(255, 255, 255, 0.10);
  border-color: rgba(255, 255, 255, 0.22);
  color: @sat_text;
}

.status-filter-bar {
  padding: 2px 0 2px 0;
}

.status-pill {
  background-color: rgba(255, 255, 255, 0.035);
  border: 1px solid @sat_line;
  border-radius: 999px;
  box-shadow: none;
  color: @sat_muted;
  font-family: "Fira Code", monospace;
  font-size: 10.5px;
  padding: 3px 10px;
}

.status-pill:hover {
  background-color: rgba(255, 255, 255, 0.07);
  color: @sat_text;
}

.status-pill-all:checked,
.status-pill-open:checked {
  background-color: rgba(239, 231, 216, 0.13);
  border-color: rgba(239, 231, 216, 0.35);
  color: @sat_text;
  font-weight: 600;
}

.status-pill-idea:checked {
  background-color: rgba(127, 166, 196, 0.20);
  border-color: rgba(127, 166, 196, 0.55);
  color: #b4d2e8;
  font-weight: 600;
}

.status-pill-scripted:checked {
  background-color: rgba(224, 169, 79, 0.22);
  border-color: rgba(224, 169, 79, 0.55);
  color: #f4d396;
  font-weight: 600;
}

.status-pill-production:checked {
  background-color: rgba(181, 143, 214, 0.22);
  border-color: rgba(181, 143, 214, 0.55);
  color: #dec7f5;
  font-weight: 600;
}

.status-pill-ready:checked {
  background-color: rgba(94, 201, 167, 0.24);
  border-color: rgba(94, 201, 167, 0.60);
  color: #93edd0;
  font-weight: 600;
}

.status-pill-done:checked,
.status-pill-published:checked {
  background-color: rgba(109, 181, 119, 0.20);
  border-color: rgba(109, 181, 119, 0.55);
  color: #9ad4a2;
  font-weight: 600;
}

.status-badge {
  font-family: "Fira Code", monospace;
  font-size: 9.5px;
  font-weight: 700;
  letter-spacing: 0.06em;
  padding: 1px 6px;
  border-radius: 5px;
}

.status-badge-idea {
  background-color: rgba(127, 166, 196, 0.16);
  color: #b4d2e8;
}

.status-badge-scripted {
  background-color: rgba(224, 169, 79, 0.20);
  color: #f4d396;
}

.status-badge-production {
  background-color: rgba(181, 143, 214, 0.20);
  color: #dec7f5;
}

.status-badge-ready {
  background-color: rgba(94, 201, 167, 0.24);
  color: #93edd0;
}

.status-badge-published,
.status-badge-done {
  background-color: rgba(109, 181, 119, 0.18);
  color: #9ad4a2;
}

.status-badge-overdue {
  background-color: rgba(207, 102, 84, 0.22);
  color: #f2a294;
}

.status-badge-open {
  background-color: rgba(255, 255, 255, 0.07);
  color: @sat_muted;
}

.dot-content,
.dot-idea {
  color: #7fa6c4;
  font-size: 10px;
}

.dot-scripted {
  color: #e0a94f;
  font-size: 10px;
}

.dot-production {
  color: #b58fd6;
  font-size: 10px;
}

.dot-ready {
  color: #5ec9a7;
  font-size: 10px;
}

.dot-published {
  color: #6db577;
  font-size: 10px;
}

.dot-event {
  color: @sat_accent;
  font-size: 10px;
}

/* ---------- Focus & Misc ---------- */

.focus-title {
  color: @sat_text;
  font-size: 13px;
}

.dial-time {
  font-family: "Fira Code", monospace;
  font-size: 44px;
  font-weight: 500;
  color: @sat_text;
}

.dial-hint {
  font-family: "Fira Code", monospace;
  font-size: 10px;
  color: @sat_faded;
}

.preset {
  background: none;
  border: none;
  border-radius: 6px;
  box-shadow: none;
  color: #c9bda6;
  font-family: "Fira Code", monospace;
  font-size: 11px;
  padding: 3px 7px;
}

.preset:hover {
  background-color: rgba(255, 255, 255, 0.06);
  color: @sat_text;
}

.preset-active {
  background-color: rgba(216, 172, 82, 0.16);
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
  font-family: "Fira Code", monospace;
  font-size: 10px;
  color: @sat_faded;
}

.library-title {
  color: @sat_text;
  font-size: 12.5px;
}

.library-meta {
  font-family: "Fira Code", monospace;
  font-size: 10.5px;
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
  background-color: rgba(255, 255, 255, 0.14);
  border-radius: 999px;
  min-height: 4px;
  min-width: 4px;
}

.dialog {
  background-color: @sat_bg;
  color: @sat_text;
}

paned > separator {
  background-color: @sat_line;
  min-width: 1px;
  min-height: 1px;
}

dropdown > button {
  background-color: rgba(0, 0, 0, 0.22);
  border: 1px solid rgba(255, 255, 255, 0.065);
  border-radius: 9px;
  box-shadow: none;
  color: @sat_text;
  font-size: 12px;
  padding: 5px 10px;
}

dropdown > button:hover {
  border-color: rgba(216, 172, 82, 0.45);
}

dropdown popover > contents {
  background-color: @sat_surface;
  border: 1px solid @sat_line;
  color: @sat_text;
}
"#;
