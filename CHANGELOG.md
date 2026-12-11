# Changelog

## Unreleased

- Started the standalone app in `standalone/`: a Rust `saturn-core` daemon (schema-2 workspace, file locking, atomic writes, JSON-RPC over `$XDG_RUNTIME_DIR/saturn/core.sock`) and a GTK4 + libadwaita view for tasks, notes, local events and focus. It shares `workspace.json` with the plugin but no Qt, Python or webview; mail, calendar/vault sync and AI tags stay in the Omarchy plugin. The `.deb` recipe and CI artifact are wired; tray and hotkey are not built yet.
- The automations feed's lookback window now follows the clock it is given instead of the wall clock, so a run does not drop out of the window when the date moves and the date-sensitive test stays deterministic.
- A quota failure in the AI tagger now sets a 24-hour cooldown instead of retrying every 15 minutes, and every tagging session it can identify (including failed ones) is explicitly archived, so scripted runs no longer pile up as untitled sessions in Session Explorer.
- The bar icon is now Saturn's own glyph in a one-glyph icon font, not a fixed-colour PNG: the shell tints it with the bar's foreground and active colours like every built-in icon, so it follows each Omarchy theme (including a transparent bar) and sits at the same optical size. The dashboard keeps the full-colour animated mark; `scripts/build_icon_font.py` rebuilds `assets/SaturnIcons.ttf` from the simplified outline.
- Checking, archiving or restoring a task no longer throws the task list back to the top. The list remembers the rows at the top of the viewport and re-anchors them after the model rebuilds, and when the row you just checked was the anchor the next visible row takes its place, so the list shifts by exactly one row instead of jumping home.
- The expanded task card is now editable: `Edit` turns the title and the note into fields in the detail pane, focuses the title, and `Save` (or Ctrl/Cmd+Enter) writes both while `Cancel` or Escape discards. Before, `Edit` only swapped the title in the list behind the pane, so it looked like nothing happened, and there was no way to add a note at all. `saturn data set-body <id> "..."` exposes the same edit to agents.
- Clicking a task in the grid now expands the row in place; clicking again collapses it. Every task expands: rows with notes show the body, and rows without notes show when it was added plus its tags. A chevron before the focus action makes the affordance explicit, the whole title wraps, the row gets extra top padding, and the check, due date and actions align to the title line. The expanded card keeps its click-to-select behaviour because its detail pane already shows the body. This replaces the hover preview, which flickered as the pointer crossed rows.
- Fixed Events ordering: Upcoming groups by day (all-day first, then timed) so date headers never jump back and forth, and the whole list is now newest-first — future days run from the latest back to today, then the Earlier section continues backwards — so scrolling down always reveals earlier events.
- Reworked the Events card: Lucide icons now mark one-shot vs recurring automations, paused jobs and fired/failed outcomes with text labels; source tabs (`All`, `OpenCode`, `Google`, `Local`) carry live counts and filter the list; a new Upcoming view groups events across all merged days so tomorrow's automation is visible without paging. Day view and Today shortcut remain, and both view and filter persist in ui-state.
- OpenCode automations now appear in the Events card as derived, read-only events: `◦` marks one-shot runs, `∞` recurring ones, fired runs dim with their outcome, and a failure in the last day raises the card's attention dot. The feed is pulled from OpenCode's local database and merged onto the agenda without ever being persisted or synced; `saturn automations list|feed` exposes it from the shell and `settings.automations.enabled` turns it off.
- Task tags now come from the model alone. Adding or renaming a task queues a quick OpenCode/DeepSeek pass that runs within seconds, and a 15-minute timer catches anything the fast path missed. The old words-in-the-title guess is gone, so tags like `add`, `else` and `use` no longer reach the cloud; near-duplicate spellings fold into one, and `saturn tags retag` rebuilds an existing cloud from the titles. `settings.llm` (model, batch, timeout, prompt) stays in `workspace.json` until a settings screen exists.

- The dashboard header mark is now animated: the SVG is split into back-ring, planet, front-ring and star layers so the two ring bands counter-rotate and the stars twinkle on staggered cycles, with a quiet focus-reactive halo. The bar icon stays a calm static raster.
- Closing the workspace (X, Escape or any other close path) now saves the open card and its navigation per screen to a local `ui-state.json`. Relaunching reopens that card, note, task, day and tab instead of resetting to the five-card grid. The state stays out of the synced workspace file.
- The due-date field now accepts `today`, `tomorrow`, `next <weekday>` and ISO dates. Previously typing `tomorrow` there was silently discarded; both task creation and inline due editing use the same parser as title dates.

- Added a fullscreen, borderless card workspace: asymmetric five-card grid, exposed stack layers for volume, attention dot, session-local last-viewed tick, and animated expand/collapse focus.
- Removed the compact/collapsed workspace and hover-to-open behavior; the bar now opens the full workspace directly.
- Replaced filled button rows with text tabs, hover-only task actions, inline add fields and a clickable Focus timer dial.
- Deferred heavy panes: Notes and Connections load on first open, Mail loads on first expansion, and the frost capture only runs while the workspace is visible.
- Fixed the tint layer painting over the entire workspace; the backdrop is now below the cards, so text and surfaces keep their contrast.
- The daily note now acts as a hub for library notes dated to that day, with a one-click `@Title` insertion that becomes a graph mention.
- Added an optional frosted backdrop: one screencopy captured on open, blurred once, toggleable from the top bar.
- Documented the visual contract, motion rules and performance budget in `UX.md`.
- Added `saturn data set-tags <id> "a,b"` so agents can tag tasks without editing `workspace.json`; tags become tag nodes and `tagged` edges on the next graph refresh.
- Tasks now group by creation date with quiet headers, use a 40/60 list/detail split, and gain minimal hairline borders. The detail pane leads with the full title and body instead of truncating like the list.
- Replaced text glyphs with theme-tinted Lucide SVG icons for focus, edit, archive and restore; the task pane now lists graph-connected tasks and notes, and tags filter the list when clicked.
- Expanded Tasks is now a full-height two-pane split: a darker 40% list side, a borderless 60% detail side on the card itself, and one hairline divider. Added a `Tags` tab with a frequency-sized tag cloud that filters the list.
- A focused card now takes 84% of the workspace; the remaining strip is a `SWITCH` rail of the other cards as clickable mini cards with live captions.
- Escape is a window shortcut, so it closes the workspace even when a text field has focus.
- New Saturn brand mark generated with Recraft V3 SVG on Replicate; the generated navy backdrop was removed so the mark and its mipmapped PNG are transparent in the header and bar.
- The header tagline now rotates through twenty aphorisms and attributed quotations about time, attention and work. Removed the last-viewed bookmark tick from card chrome.
- Every card heading now carries its icon. Notepad was rebuilt around a larger daily editor, compact today's-note pills and an expanded board of tinted note cards; the old full-width linked-note rows are gone.
- Notepad opens on a Board of all library and daily notes, with relative dates. `New note` and clicking a card open the same embedded editor. Back/close/Escape return to Board; chevrons browse between notes. Write/Board tabs and the standalone Notes screen are gone.
- Saturn opens on the focused monitor only; switching monitors closes the previous overlay. Its fullscreen panel no longer requests exclusive keyboard focus, and workspace events recheck its opening workspace.

## 0.8.0

- Renamed the project to **Saturn** and the plugin id to `k0d3d.saturn`; `saturn` is the new command, with deprecated `omapulse` and `omaowl` aliases for one release.
- Migrated local data to `~/.local/share/saturn/` with schema 2: dated/archivable tasks, a tagged note library, sync metadata and an insights hook. Original data is backed up, never deleted.
- Migrated private credentials from `~/.config/omaowl` and `~/.config/oma-pulse` into `~/.config/saturn`, preserving permissions.
- The shell now watches the workspace file and adopts external edits without echoing its own atomic writes back.
- Tasks are now local-only: Todoist, reminders and the task-source switch were removed.
- Added Today / Upcoming / All / Completed / Archive views; completed tasks stay visible and archived tasks can be restored.
- Added local due dates (`tomorrow`, `today`, `next Mon`, `YYYY-MM-DD`) and a `saturn tasks` shell command.
- Added a tagged, dated and searchable Notes library alongside the daily Notepad, with pin/archive/restore and a `saturn notes` shell command.
- Ships an `i18n/en.json` catalog for the new Notes UI strings.
- Removed Messages, Assistant, Codex, Voxtype, Grok/Hey Saturn voice and the Blip/Beeper bridge; the command bar is now a local task/notes launcher. Assistant work moves to OpenCode.
- Deprecated `messages`, `assistant`, `voice*` and `grok*` commands now print a pointer to OpenCode.
- Added `saturn data` for live agent reads/writes and an offline, locked `workspace_api.py` fallback.
- Added an installable OpenCode skill (`skills/saturn/SKILL.md`) with the data schema, command reference and safety rules.
- Added a human-readable Markdown mirror at `~/Documents/saturn/` with local Git commits, `saturn vault` commands, local-first conflict logging and tombstones.
- Added two-way calendar sync: Google Calendar write scope, a CalDAV adapter for cPanel endpoints, local events in the workspace, `saturn calendar` commands and local-first conflict handling.
- Added cPanel IMAP setup guidance and explicit CalDAV connection fields in Connections.
- Hardened calendar sync: Google events use stable provider IDs; local edits are pushed once via snapshots; two-sided changes keep both versions, record a single conflict and resolve when the user edits locally; failures report `ok: false`.
- CalDAV now preserves resource URLs and ETags, resolves absolute hrefs only inside the configured HTTPS calendar and honours `TZID` time zones; archived events are no longer deleted from the remote calendar.
- Fixed a provider race that could show a misleading “Unknown provider.” error instead of the real connection error.
- Google Calendar now requests both `calendar.events` and `calendar.readonly`; the events scope alone cannot read calendar metadata and caused a 403. Reconnect once to grant both.
- Added a local SQLite knowledge graph at `~/.local/share/saturn/graph.sqlite` with `saturn graph` commands, wiki links, tag hubs, agent-created typed edges, path/neighbour queries, explicit `forget` and backups. Edges are authoritative; workspace content stays in `workspace.json`.
- Added `@` mentions as a fourth edge source: unique-title or exact-key resolution with longest-prefix matching, plus `saturn graph backlinks`.
- Added a documentation page at `/docs.html` covering notes, links, the graph and agent use; fixed stale Oma Pulse branding and version on the landing pages.
- Updated launcher, icon, app-menu entry, manifest, documentation and website copy for the new name.

## 0.7.1

- Fixed Todoist helpers waiting for input EOF, which could leave syncing stuck and task checkboxes disabled.
- Read each JSON-line request immediately and bound helper execution to 90 seconds, with a retryable timeout message.
- Added a regression check that holds stdin open and verifies the request still completes.

## 0.7.0

- Added a Connections screen with persistent task, mail and calendar choices.
- Added beta Gmail and Outlook inbox adapters with user-owned OAuth setup, plus TLS IMAP with app-password setup.
- Added beta direct Google Calendar support, including calendar timezone, recurring and multi-day events.
- Preserved HEY, Todoist and OmaCal integrations; local tasks also work with assistant commands.
- Added full weekday names to calendar headings.
- Added connection setup documentation and updated the public website with supported choices and setup requirements.
- New adapters have automated protocol/UI coverage; live provider verification requires configured accounts.

## 0.6.0

- Renamed Oma Owl to **Oma Pulse**, with new branding, a pulse icon and an `omapulse` launcher.
- Retained old commands, plugin identity and data paths for a seamless upgrade.
- Added a fifth website preview card for HEY email: sample messages, open, mark read and Undo.
- Updated public URLs and added a redirect from the old website.
- Added Kosta Hantzis’s social links to a shared footer on every page, including the branded 404 page.

## 0.5.0

First public Omarchy release.

- Native bar plugin, compact workspace, full-screen workspace and command bar.
- Local tasks, daily notes, focus sessions, stopwatch and activity insights.
- Optional Todoist, OmaCal, HEY, Codex and Voxtype connections.
- Full task titles, direct Todoist task links, and event links to the full calendar.
- User-local installer, application launcher, Git-managed updates and backup-preserving prototype migration.
- Safe first-run workspace creation and remembered task-source selection.
- Responsive landing page with an interactive, account-free sample workspace.

## Earlier versions

Versions 0.1–0.4 were local prototypes, not public releases.
