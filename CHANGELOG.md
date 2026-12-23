# Changelog

## Unreleased

- Added status filter pills with live counts (`All`, `Open`, `Idea`, `Scripted`, `Production`, `Ready`, `Published / Done`) and semantic status colors across the Calendar month grid, Day Inspector, Agenda, and Today Schedule card, plus a `Shorts` channel preset.

- Major standalone UX/UI upgrade (`v0.6.0`) — evolved the shell into a 4-space native studio (**Today · Notes · Calendar · Coach**):
  - **Notes Studio:** Replaced the cramped bottom-right Library card and modal note dialog with a dedicated 2-pane Obsidian-style studio featuring instant search, tag pills, Daily notes filter, snippet + image thumbnail cards, Reading / Split / Edit Markdown modes (`Ctrl+E`), live editor syntax styling, formatting toolbar, clickable `- [ ]` checklists, and `Ctrl+V` pasted images stored under `~/.local/share/saturn/assets/`.
  - **Calendar & Content Pipeline:** Upgraded Events into a full Month + Agenda calendar with toggleable **Content Ideas**, **Events**, and **Due Tasks** layers, inline Day Inspector, task scheduling onto dates, and structured Content Idea fields (`kind: "content"`, `channel`, `status`, `notes`, `noteId`) exposed over JSON-RPC (`events.add`, `events.set`, `events.archive`, `notes.archive`, `notes.restore`) for AI agents to inspect and run content pipelines.
  - **Visual & Today refresh:** Proportional prose typography (`Inter`/`Cantarell`) for notes and UI, `Fira Code` reserved for code and metadata, deeper warm charcoal surface elevation, removed unused Omarchy nav tabs, and expanded the Today right column into a full-height Schedule & Content feed.

- Ported Coach's evidence-linked memory-synthesis pass and ephemeral FTS5 context retrieval into `saturn-core`: reviews and follow-up questions now synthesize and refresh grounded memories from tasks, notes, daily notes, user statements and source focuses, cache unchanged batches by fingerprint, retire stale memories when cited records change, and expose `coach.memory` and `coach.memories` over JSON-RPC.

- The Saturn agent skill now covers the standalone app too: detect the `saturn-core` daemon with `saturn-core status`, call its JSON-RPC API with `saturn-core call`, and never mix plugin and standalone writers. Install it with `scripts/install-opencode-skill.sh`.

- Added back-navigation shortcuts: the mouse back button, Escape, Delete, Backspace, Alt+Backspace and Alt+Left step out of a task, the Coach pane or a dialog before hiding the workspace. Plain Delete and Backspace leave text editing alone.

- Coach is now a pane inside the standalone app's main window instead of a separate floating window. The Workspace/Coach tabs share the header and window, Escape returns to the workspace, and the selected source is highlighted in the shelf.
- Watch moment plays the cited passage inside Saturn, downloading a temporary clip if streaming or seeking fails. Only the separate Open on YouTube button launches a browser. Coach highlights the active moment, formats "Why this fits you" as a labelled section and shows spinners during imports, reviews and video loading.
- The standalone app now remembers its UI state across launches (task filter, tag filter, selected task, note day, and the Coach window, source and tabs) in its own `standalone-ui.json`. Escape backs out of a task or Coach and then hides the window. Task and library-note edits auto-save, so the Save buttons are now Done. Task titles wrap to multiple lines in the list and detail editor, and the Tags tab is a real tag cloud that filters the list.
- The standalone GTK app now has Coach: a source shelf with YouTube, PDF, TXT and Markdown import, resumable section review through OpenCode, timestamped transcripts, moments with Keep/Not relevant, a grounded conversation, a Kept shelf and inline video with an Open-on-YouTube fallback. The app also gained a tray icon, `saturn toggle`/`quit`, and live socket updates so tasks, events, focus and the library refresh when another view writes.
- The standalone GTK app is now a card workspace instead of stock tabs: Saturn's warm palette and type, a brand header with rotating taglines, date-grouped tasks with Today/Upcoming/All/Done/Archive/Tags filters, circular checks, tag meta, a debounced daily note with Ctrl+Enter-to-task, an Upcoming/Day events card with an Earlier section, a clickable focus dial with presets, and editable library notes. A Docker dev image builds, tests and screenshots the view without host GTK development packages.
- Added **Coach**, a pane next to Insights and Connections. Add a YouTube video or an EPUB/PDF/TXT/Markdown book, and Coach finds the parts worth your time, tied to your own tasks, notes and memories. Nothing is analysed until you submit it; typing or pasting a link only fills the field. Each moment shows its transcript timecode or passage and why it fits you, and a kept idea survives.
- Reworked Coach around watching and reading: the video or book is the main surface with a bounded coaching panel alongside, Library and Kept are tiles rather than full-width rows, and **Add source** is a compact labelled form. Buttons and inputs have proper hit areas, focus and spacing; the model name is no longer shown in the pane.
- Fixed inline video playback failing with "Could not open file": stream URLs are now resolved with YouTube's embedded client, whose URLs can be opened by a plain media player, with the old client kept as a fallback.
- Fixed Coach "Watch moment" after a stream error: a stale, failed URL is now resolved again before seeking, so another moment retries playback instead of showing "Could not open file" forever. Expanded moments also scroll their actions into view, so Watch moment and Keep are not clipped at the bottom of the panel.
- Coach now restores playback position (per source), unsent drafts and scroll positions with the rest of the per-screen state. Reopening seeks to where you stopped without playing on its own.
- "Not relevant" is now a real signal: kept and dismissed titles are passed to later section reviews so dismissed ideas are not offered again, and hiding a moment can be undone from the panel.
- Added loading states to Coach: preparing a stream, buffering, opening a source and a running review or answer each show a spinner, and a stream that fails can be retried. Playback starts only when you ask for it and pauses when you leave the source.
- Fixed Coach opening through `saturn coachSource` (and any pane requested over IPC) being overridden by the saved-state restore when that pane was closed last time. An explicitly requested pane and source now win.
- Coach reviews long sources in resumable sections. Each section commits atomically, so a paused, failed or interrupted run never repeats completed work and never writes half a section. Pause stops the run that is active, not just the next one.
- YouTube playback happens inside the pane: the source is resolved to a single progressive stream and **Watch moment** seeks to that moment, with transcript timestamps seeking too. **Open on YouTube** deep-links instead when a stream is unavailable.
- Added hidden, evidence-linked memory. An LLM writes short, scoped memories from tasks, notes and the questions you type; each cites the exact records it came from, is retired when its evidence changes, and is superseded (never deleted) by an explicit correction. Nothing is inferred from viewing or keeping advice. Its store and scripts stay ready for a Memory surface later.
- Coach calls OpenCode through owned sessions: the session is recorded before it is created, denied every tool, archived, then interrupted and deleted. A crash leaves the record behind, and further runs stay blocked until cleanup succeeds — `saturn coach recover` retries. No orphaned or dangling sessions.
- Fixed Coach reviews aborting on a single bad section: citations the model invented are now pruned instead of failing the section, a missing `evidence` field is tolerated, and a section that still fails is reported as `partial` with **Resume**, keeping every section already committed. A 40-minute talk no longer loses seven minutes of work to one malformed answer.
- Fixed YouTube caption fetches failing with HTTP 429: tracks are requested one at a time with the original (`en-orig`) first, retried once, and rate limiting is reported as "try again in a minute" rather than a raw extractor traceback.
- Fixed a detached Coach run cancelling itself with `Paused`: only the parent-death signal is used now, so background jobs are not mistaken for orphans.
- Fixed the pane warning about pending OpenCode cleanup while a job was still running; a live job's own session is no longer counted as stale.
- Coach defaults to the paid `opencode-go/deepseek-v4.1-flash` rather than inheriting `settings.llm.model`: the free tagging model hits a shared quota and dies mid-review. The choice is per-store, so changing it never changes task tagging.
- Added `saturn coach` commands so agents and the shell share one backend: `youtube`, `book`, `list`, `detail`, `resume`, `pause`, `ask`, `feedback`, `play`, `clipboard`, `recover` and `set-model`.
- Fixed Events ordering: Upcoming groups by day (all-day first, then timed) so date headers never jump back and forth, and the whole list is now newest-first — future days run from the latest back to today, then the Earlier section continues backwards — so scrolling down always reveals earlier events.
- Reworked the Events card: Lucide icons now mark one-shot vs recurring automations, paused jobs and fired/failed outcomes with text labels; source tabs (`All`, `OpenCode`, `Google`, `Local`) carry live counts and filter the list; a new Upcoming view groups events across all merged days so tomorrow's automation is visible without paging. Day view and Today shortcut remain, and both view and filter persist in ui-state.
- OpenCode automations now appear in the Events card as derived, read-only events: `◦` marks one-shot runs, `∞` recurring ones, fired runs dim with their outcome, and a failure in the last day raises the card's attention dot. The feed is pulled from OpenCode's local database and merged onto the agenda without ever being persisted or synced; `saturn automations list|feed` exposes it from the shell and `settings.automations.enabled` turns it off.
- Task titles are now tagged automatically. The shell and the offline API both derive lowercase tags from meaningful title words on add, and renaming adds new words without wiping curated tags. A scheduled background pass refines them via OpenCode's DeepSeek model and turns them into graph edges; run it hourly from a user timer, with `settings.llm` (model, hours, batch, timeout, prompt) configurable through `saturn data settings-set` until a settings screen exists.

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
