# Saturn's visual language

Saturn is one fullscreen workspace. There is no collapsed or pinned panel:
the bar opens the same five-card grid on every display, and each card can
expand to fill that workspace.

The grid is deliberately asymmetric and stable. Tasks take the tall left
column; Notepad and Focus share the middle; Events and Mail share the right.
Cards do not reorder themselves when counts change. Narrow widths keep the same
slots in a two-column arrangement and let each card scroll internally.

## One cue, one meaning

| Cue | Meaning | Where it appears |
| --- | --- | --- |
| Exposed layers behind a card | Volume band: 1–2, 3–7, or 8+ items. Never one layer per item. | Tasks, notes, events, mail |
| Small dot, top-left | Needs attention. Accent for unread mail or work due today; urgent colour for overdue tasks. | Tasks, mail |
| Surface lift on hover | Interactive surface, not importance. Only the stack and highlight move. | Every card |
| `⤢` / `×` control | Expands that card to the full workspace, or returns to the grid. | Every card |

Cards are borderless. Separation comes from solid surface contrast, spacing and
the exposed stack layers — not outlines. Volume and urgency are independent: a
card can hold many notes and be calm, or hold one overdue task and need
attention.

The header subtitle rotates through twenty lines: original aphorisms and
attributed quotations about time as an absolute constraint, attention and work.
It opens on a random line and changes every nine seconds with a short fade.

The pure rules live in `Visual.js`. `grid()`, `volume()`, `attention()` and
`forDay()` are unit tested in `tests/visual.test.cjs`. `grid()` returns
non-overlapping rectangles that fit the viewport at desktop and narrow widths.
`Service.qml` exposes `notesForDay()` as a derived, never-persisted query.

## Expanding a card

Hover a card and use `⤢`, or press `1`–`5` anywhere in the workspace:

1. Tasks
2. Notepad
3. Focus
4. Events
5. Mail

The selected card animates from its grid slot to 84% of the workspace over
220 ms; the other cards fade out and return as a `SWITCH` rail in the remaining
strip. Each tile shows its icon, name and a live caption (todo count, timer,
events today, unread mail); clicking one swaps focus without returning to the
grid. `Esc` or `0` returns to the grid from a card; the header `×` closes the
workspace. Escape is a window shortcut, so it works even while a text field owns
focus: one press leaves a focused card, the next closes the workspace. Closing
saves the open card, selected note or task, day and tab per screen to a local
`ui-state.json`, so the next launch reopens that view. A card's controls never
move during hover; only the surface and its stack are animated.

Controls are text-first. Filters and view switches are tabs with an animated
underline, task actions appear only on hover, and the Focus card is driven by a
clickable timer dial rather than a row of Start/Pause buttons. The daily note is
still the hub: library notes dated to the selected day appear beneath it as compact
linked pills. Click a pill to open the note. Expanded, the editor keeps 40% of
the card and the rest becomes a board of tinted note cards; each shows its date,
title and a short preview.

## Screens and workspaces

Saturn opens on the monitor that has focus, not on every monitor. Opening it on
one screen leaves the others free. It is bound to the workspace it was opened
on: changing that monitor's active workspace dismisses it, so a full-screen
layer never sits over a workspace you moved to.

## Motion

- Expanding or collapsing a card animates its position and size over 220 ms.
- Stack layers settle by 3 px on hover over 140 ms.
- View changes fade the incoming pane in over 180 ms.
- Completing a task gives a 190 ms bounce on the check control. Completed work
  stays visible.
- Durations go through `Style.duration()`, so Omarchy's animation toggle turns
  them off. No pointer-following, parallax or continuous tilt loops.

## Frosted backdrop

Frost is on by default and can be toggled with the **Frost** button. It uses a
single `ScreencopyView` still plus `QtQuick.Effects.MultiEffect`, captured once
when the workspace opens. There is no live screen capture loop. Until the
capture lands, the workspace stays opaque, so text never flashes against an
unprepared backdrop.

The tint is deliberately light — background at 48%, a 0.05 dim and a 0.55 blur —
so the desktop still reads through and the workspace feels like an overlay
rather than a flat screen.

Why a still instead of compositor blur: Saturn is a layer-shell panel, and the
screencopy route works across the compositors Omarchy supports without editing
Hyprland config. The trade-off is that the blurred desktop is a snapshot from
open, not a live view. It keeps input latency predictable.

## Coach

Coach is a pane, not a card: it is opened when you want it and closed when you
are done. The top bar gains a **Coach** tab beside Insights and Connections; the
five-card grid and keys `1`–`5` are untouched. `Esc` returns to the workspace the
same way the other panes do.

Coach is watch/read-first: a compact source shelf on wide desktops, the main
video or book in the center, and a bounded coaching panel alongside. Videos play
in full; choosing an idea expands its explanation without interrupting playback.
**Watch moment** explicitly seeks and resumes. Transcript timestamps also seek.
Books expose the full text, with **Read passage** jumping to the cited section.

**Library** and **Kept** use bounded tiles. **Add source** opens a compact,
labeled form for a video link and optional focus, or a book picker. Pasting only
edits the field; submission is explicit. Buttons have visible hit areas and
keyboard focus, and the conversation composer supports multiple lines.

The coaching panel switches between chronological **Moments** and
**Conversation**. Expanded moments show **Why this fits you**, **Keep**, and
**Not relevant**. Generated guidance is stored per section so Cancel and Resume
never repeat finished work; Keep marks an idea for the Kept view. A dismissed
idea is hidden with an **Undo** affordance, and both kept and dismissed titles
are named in later section reviews so Coach does not re-offer what was rejected.
Model configuration and memory have no UI here.

Playback position is kept per source, along with unsent drafts (the add-source
link, focus and question) and scroll positions for the transcript, moments,
shelf and conversation. Reopening Coach seeks to the saved position without
starting playback; only an explicit action plays the video.

Memory has no surface yet, by design. Coach writes it, reviews it before each
run, and the pane never shows it. When the Memory surface ships it reads the
same store; nothing else has to change.

The player is lazy-loaded for video sources and pauses when Coach is hidden or
the user returns to Library. Playback starts only on an explicit action. Stream
resolution has its own process, loader, error message and retry action; Qt media
loading, buffering and stalls show a loader too. Opening sources and foreground
coaching jobs have distinct loading indicators. Review progress lives in the
header so it does not push the player or actions around.

## Performance budget

- One blur effect, active only while the workspace is visible.
- No per-frame JavaScript, no perpetual animations, and at most three stack
  layers per card.
- The notes library and Connections pane are created on first open and then
  hidden, so they never delay the initial workspace paint. Mail loads on first
  expansion; the collapsed card shows a cheap summary.
- Volume and attention are recalculated from existing arrays on store changes.
- Long lists remain `ListView`-based and virtualised.
- Measure open, expand/collapse, scroll and typing with frost on and off at the
  display frame budget (16.7 ms at 60 Hz, 8.3 ms at 120 Hz).

## Tasks card

The task row is the interaction. A single click selects it; double-click the
title or the due text to edit in place. `Enter` commits, `Esc` cancels. The check
circle completes the task; focus and archive appear only while the row is
hovered. There are no persistent per-row action buttons.

Filters are text tabs with counts. The composer is two inline fields — task and
optional due date — with `Enter` to add. `N` focuses the composer, even when the
grid is showing.

Rows are grouped by the day they were created, newest group first, with a quiet
uppercase date header and a count. Tasks with no creation stamp close the list
under `Older`. Checking or archiving a task rebuilds the list; the viewport
stays anchored to the rows you were looking at instead of jumping to the top,
and when the row you just checked leaves the view the next row takes its place.

Expanded Tasks is one card split into two panes, not two cards. The list side is
40% and a shade darker; the detail side is 60% and is the card surface itself. A
single hairline runs from the card's top edge to its bottom edge between them.
The right pane has no border or radius of its own: the full title, metadata,
body and connections sit directly on the card. The list truncates; the pane
never does. `Edit` turns the title and the note into fields in that pane and
puts the cursor at the end of the title; `Save` (or `Ctrl`/`Cmd`+`Enter`) writes
both, and `Cancel` or `Escape` leaves the task untouched. Double-clicking a row
still renames the title in the list without leaving the grid.

A `Tags` tab turns the list pane into a tag cloud: chips sized by how often a tag
appears. Picking one switches to `All` with that tag filtered and selects the
first match; the filter can be cleared from the row above the list. While
browsing Tags the detail pane explains the mode instead of showing a stale task.

Minimal hairline borders (10% text alpha, accent at 50% for selection) give the
rows and the pane edges without heavier card chrome.

Clicking a row in the grid view expands it in place, and clicking again
collapses it. A chevron before the focus action makes the affordance explicit
and stays visible while the row is open. Every task expands: rows with notes
show the body, while rows without notes show when the task was added and its
tags, so nothing ever expands into an empty placeholder. The title wraps in
full, the row gets extra top padding, and the check, due date and actions ride
the title's first line instead of drifting to the middle of the block. In the
expanded card, clicking still selects the task; the detail pane already owns
the body there.

Actions use Lucide stroke icons tinted to the theme: play for focus, pencil for
edit, archive/undo for the task. Tags are interactive — clicking one filters the
list to that tag, shows a clear control, and updates the tab counts; clicking it
again clears the filter. Below the body, `CONNECTED` lists the selected task's
graph neighbours (tasks and notes), each clickable.

Tags arrive in two passes. Adding or renaming a task derives them instantly from
the title's meaningful words — no syntax to learn, and the words stay in the
title. An hourly timer asks OpenCode's DeepSeek model at configured hours to
refine them against the existing tag vocabulary; curated tags are preserved.
Those tags are the graph nodes, so refining them also redraws `CONNECTED`. The
schedule and model live in `workspace.settings.llm` until a settings screen
exists.

## Events card

Provider events stay as they are. OpenCode automations join them as derived
entries with Lucide stroke icons: `repeat.svg` for a recurring `every`/`cron`
run, `circle-dot.svg` for a one-shot `at` run, `pause.svg` for a paused job,
and `check` / `alert-triangle` for fired / failed outcomes. Every icon has a
text label alongside it — colour is never the only cue.

The card opens on **Upcoming**, a date-grouped list spanning every merged day.
It is newest-first throughout: future days run from the latest back to today,
and older runs from the lookback window continue backwards under one **Earlier**
header, so scrolling down always reveals earlier events (their outcomes stay
visible). **Day** restores the single-day view with chevrons and **Today**. A row of source tabs
(`All · OpenCode · Google · Local …`) carries live counts and filters the list;
picking the active source again clears it. Fired runs dim to 55% and append
their outcome to the OpenCode label; a failed run keeps the urgent tint and
raises the card's attention dot for a day. Derived rows are read-only: no
archive glyph, no calendar hand-off, and they never touch `workspace.json` or a
synced provider.

## Notepad card

Current shared hierarchy: all workspace cards use the same subdued surface.
Accent is reserved for selection and meaningful state, not category fills.
Decorative stacked-card shadows are removed. Expanded navigation is a compact,
low-contrast list with 16px icons and 13px labels. Card headings are 18px.
Date navigation uses one relative label and small unboxed chevrons; New note
sits beside it. The editor uses 16px body text.

New note and Edit open inside the expanded Notepad card. The standalone Notes
destination is removed from the header; legacy open-notes commands route into
Notepad. The editor suppresses library headings, search and archive tabs.

The expanded card has one home view: **Board**. It lists every active library
note and dated daily note, across dates. Card dates are relative — `Today`,
`Yesterday`, `3 days ago`, then a compact calendar date. Daily notes use relative
titles too.

`New note` is an action, not a tab. It opens a draft in the embedded editor for
today. Clicking any card — library or daily — opens that note in the same
embedded editor. There are no Write/Board tabs.

From an editor, `‹ Board`, the close control, and Escape all return to Board.
Escape on Board returns to the workspace. While a note is open, small chevrons
browse to the previous or next note/date without going back to Board. Saving
stays in the editor; leaving saves automatically.

The daily writing surface is no longer a separate mode. Daily notes are cards
like any other, edited in the shared editor with a date field. The collapsed
card still shows the current day's writing and its linked-note pills, with the
word count and `Ctrl+Enter → task` hint.

Wiki references (`[[Title]]`) are graph syntax. Previews strip the brackets; the
reading view shows them as legible, clickable pills that open the matching task
or note.

## Open design questions

Card interactions are being designed one card at a time. The current grid is a
base, not a final component spec.

- **Expanded Tasks right pane** — deliberately open beyond the selected task.
  Candidates to evaluate: related notes from the knowledge graph, a day agenda,
  or a task board. Keep the full title and body first.
- **Focus** — dial interaction beyond start/pause: drag to set duration, preset
  memory, session history.
- **Events** — inline capture versus a compact agenda; how much calendar
  context belongs in the card.
- **Mail** — summary card versus reading surface; which actions deserve direct
  manipulation.

## Not in this pass

- `@` autocomplete popup and mention chips in the notes editor.
- Per-card "changed since you last looked" markers; they need per-feature
  revision counters rather than one global revision.
- Visual treatments for Insights and Connections beyond the shared reveal.
- An automatic graph reindex after writing a mention. Graph commands refresh on
  read, so a mention becomes an edge on the next graph query.
