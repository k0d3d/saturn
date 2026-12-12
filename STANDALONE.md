# Saturn standalone

Status: **v0.1 skeleton built.** The architecture was agreed on 2026-12-11 and
the first end-to-end slice now lives in [`standalone/`](standalone/): a Rust
core daemon and a GTK4/libadwaita view. The Omarchy plugin is unchanged.

## Decisions

- **No Qt in the standalone app.** QML was the only reason to link Qt; the
  native views do not use it. Qt remains only inside the Omarchy plugin
  (Quickshell), which is unchanged.
- **No Python runtime in the standalone app.** The backend is compiled. Python
  stays in the Omarchy plugin.
- **No Electron, no webview, no shared cross-platform UI toolkit.**
- **Linux first, Ubuntu primary.** Ship a `.deb`; keep the Arch `PKGBUILD`/AUR
  package as a secondary target. No Flatpak.
- **GTK4 + libadwaita now**, WinUI 3 for Windows and SwiftUI for macOS later.
- **One shared Rust core daemon**, views are clients of it.
- **v1 is local-only:** tasks, notes, events, focus, graph, settings.
  Mail, CalDAV, vault sync and AI tags are deferred and stay Omarchy-only.
- **The Omarchy plugin keeps everything Omarchy:** bar widget, shell theming,
  Hyprland integration, mail, calendar sync, vault sync, AI tagging.
- **Single writer.** The core owns `workspace.json`; views never write it.
- **Rust for both the core and the GTK view.** `gtk4-rs` + `libadwaita` keep
  one language across the daemon and the UI, `cargo-deb` gives the `.deb`, and
  the socket keeps the core replaceable later if that ever changes.

## Architecture

```
saturn-core                     one process, one writer
  workspace.json (schema 2)     tasks · notes · events · graph · settings
  JSON-RPC over a local socket  commands + change events, versioned
        │
        ├── Omarchy plugin (unchanged)
        │     Quickshell QML · BarWidget · Hyprland · mail/CalDAV/vault/AI tags
        │
        ├── Saturn GTK (standalone, v1)
        │     GTK4 · libadwaita · tray · hotkey · local-only
        │
        └── later: WinUI 3 (Windows) · SwiftUI (macOS)
```

The plugin and the app can run at the same time on Omarchy: both are clients of
the same core, so they see the same live data. Until the plugin is migrated to
the API (phase 4), it keeps its file locks and atomic writes; do not run both
writers deliberately.

## API

- **Transport:** `$XDG_RUNTIME_DIR/saturn/core.sock` on Linux/macOS,
  `\\.\pipe\saturn` on Windows. Socket mode `0600` inside the `0700`
  runtime directory; a peer-credential check can be added later.
- **Protocol:** JSON-RPC 2.0, one JSON object per line. Version the API
  independently of the workspace schema.
- **Commands:** `ping`, `workspace.get`, `tasks.list`, `tasks.open`,
  `tasks.get`, `tasks.add`, `tasks.set`, `tasks.toggle`, `tasks.archive`,
  `tasks.restore`, `notes.list`, `notes.save`, `notes.daily`, `events.list`,
  `focus.get`, `focus.start`, `focus.stop`, `focus.update`, `settings.get`,
  `settings.set`. The full table is in [`standalone/README.md`](standalone/README.md).
- **Events:** `tasks.changed`, `notes.changed`, `events.changed`,
  `focus.changed`, `settings.changed`. Views rebind from events instead of
  polling.
- **Lifecycle:** the app spawns the core if the socket is absent; on Linux the
  core may also run as a `systemd --user` unit. One instance per user.
- **Compatibility:** the core reads and writes the existing
  `$XDG_DATA_HOME/saturn/workspace.json` (schema 2), so the Omarchy plugin and
  the app share the same data. Schema migrations stay in one place.
- **Deferred commands:** mail, calendar sync, vault sync and tag generation are
  not in the v1 API. They stay inside the Omarchy plugin.

## Views

### Omarchy plugin (existing)

No changes required for the standalone app. It keeps the QML dashboard, the
bar widget, shell theme integration and all Omarchy-only features.

### Saturn GTK (standalone v1)

- GTK4 + libadwaita window with four surfaces: Tasks, Notes, Events and Focus.
  The switch rail is not part of the standalone shell yet.
- System tray via StatusNotifierItem/AppIndicator; Ubuntu ships the AppIndicator
  extension, so this works on a default install.
- Global shortcut: XDG Desktop Portal `GlobalShortcuts` where the desktop
  supports it; otherwise the user binds a custom shortcut to `saturn toggle`.
- Native file dialogs, notifications through the freedesktop portal, and
  `QDesktopServices`-equivalent link opening via `GtkFileLauncher`/`xdg-open`.
- No mail, no calendar sync, no vault sync, no AI tags in v1. The Events card
  shows local events and OpenCode automations only if the local feed is
  available; otherwise it is hidden.

### Windows and macOS (later)

WinUI 3 and SwiftUI views over the same socket, with native tray, hotkeys and
notifications. They do not reuse GTK code.

## View toolkit: GTK4 vs GPUI

Both are native in the sense that matters here: real windows, IME, clipboard,
file dialogs and accessibility, with no webview. The difference is what they
draw and how mature they are.

**GTK4 + libadwaita** — the native toolkit of Ubuntu/GNOME.

- Real Ubuntu look and behaviour, system theme and accent colour.
- Mature a11y (AT-SPI), IME, tray through StatusNotifierItem/AppIndicator.
- `gtk4-rs` bindings are first-class; many GNOME apps are written in Rust now.
- Small `.deb` with GTK shared from the system.
- Cost: Linux-only; Windows/macOS still need WinUI/SwiftUI later.

**GPUI** (Zed's Rust UI framework, Apache-2.0, own repo since December 2026)

- GPU-rendered, one Rust UI codebase for Linux, Windows and macOS; AccessKit
  a11y, IME, native menus on macOS/Windows, file dialogs via the XDG portal.
- GPUI Kit adds 75+ components, tables, docking and headless UI tests.
- Custom-drawn, so Saturn's card design is preserved rather than mapped onto
  GNOME widgets.
- Gaps to plan around: **pre-1.0 with breaking API changes**, no system-tray
  API (add `tray-icon`/`ksni` yourself), Linux blur only on KDE, no app menus
  on Linux, and the renderer needs Vulkan or OpenGL (worse on VMs/remote
  desktops than GTK).
- Packaging is a Rust binary plus Wayland/X11/xkbcommon/fontconfig and a GPU
  driver; no GTK/Qt runtime.

**Decision for v1:** GTK4 + libadwaita on Ubuntu, with the core and the view
both in Rust. GPUI is the candidate if "one UI codebase for all three
platforms" later becomes more important than Ubuntu-native widgets; it is not
a v1 bet on a pre-1.0 framework.

## Implementation

```
standalone/
  Cargo.toml                 workspace
  crates/saturn-core/        model, store, JSON-RPC server, CLI
  crates/saturn-gtk/         GTK4 + libadwaita view (binary: saturn)
```

Build and test (dependencies: Rust, `libgtk-4-dev`, `libadwaita-1-dev`,
`pkg-config`):

```sh
cd standalone
cargo test
cargo build --release
```

Run against an isolated workspace so the live plugin data is untouched:

```sh
export XDG_DATA_HOME="$PWD/.dev/data"
export XDG_RUNTIME_DIR="$PWD/.dev/run"
mkdir -p "$XDG_RUNTIME_DIR" && chmod 700 "$XDG_RUNTIME_DIR"
cargo run -p saturn-core -- serve
cargo run -p saturn-gtk
```

What exists now: schema-2 workspace load/save with unknown-field preservation,
file locking and atomic writes; task add/toggle/archive/edit/due; note create
and edit; local event listing and creation; focus start/stop; settings get/set;
a socket server with change notifications; and a GTK card workspace with
Tasks, Notepad, Focus, Events and Library. The view uses Saturn's own palette
and type, date-grouped tasks, filters, tag meta, a debounced daily note, an
Upcoming/Day events card with an Earlier section, a clickable focus dial and
editable library notes. Task titles wrap across lines, the Tags tab is a tag
cloud that filters the list, edits auto-save, and Escape backs out of a task or
Coach before hiding the window. The app restores its filter, tag, selected
task, note day and Coach source/tabs from its own `standalone-ui.json`. A
`docker/Dockerfile.dev` image builds and screenshots the view without host GTK
development packages.

Coach is ported into the core: SQLite `coach.sqlite` with the plugin schema,
YouTube caption import via `yt-dlp`, PDF/TXT/Markdown books, resumable section
review through `opencode`, guidance with Keep/Dismiss, a grounded conversation,
and a Kept shelf. The GTK Coach pane shares the workspace window. Watch moment
uses `GtkVideo` to play the cited range, extracting a temporary clip with
`yt-dlp` and FFmpeg if the stream cannot seek. Browser playback is manual. The app also
has a StatusNotifierItem tray, `saturn toggle` / `quit`, and a live socket
subscription that refreshes tasks, events, focus and the library when another
view changes them.

What is not built yet: a native global-shortcut portal binding (the tray and
`saturn toggle` are in), the Coach memory-synthesis pass, EPUB import,
graph/insights, and the Omarchy plugin migration to the socket. The
`.deb` recipe is wired and built in CI.

## Packaging

### Ubuntu `.deb` (primary)

- `cargo-deb` metadata in `standalone/crates/saturn-gtk/Cargo.toml`; built from
  the release binaries with `cargo deb -p saturn-gtk --no-build`.
- Runtime dependencies: `libc6`, `libgtk-4-1`, `libadwaita-1-0`,
  `libglib2.0-0t64` (adjust to the target LTS).
- Ships `saturn` (GTK view), `saturn-core`, the desktop entry, AppStream
  metainfo and the icon under `io.github.k0d3d.Saturn` (`standalone/packaging/`).
- Expected package size: **~1–3 MB** (binary + assets), with GTK shared from
  the system.
- CI builds and uploads the `.deb` as the `saturn-deb` artifact.

### Arch (secondary)

`PKGBUILD` in the AUR with `depends=('gtk4' 'libadwaita' 'glib2')`. Same
binaries. No Python, no Qt. Keep the package working even though Ubuntu is the
primary target.

### Fallback and other platforms

- AppImage only as a last-resort portable build; GTK must be bundled there, so
  expect ~80–120 MB.
- Windows: NSIS or MSIX installer, WinUI 3 runtime.
- macOS: `.app` + DMG, codesign and notarize.
- No Flatpak.

## Scope and effort

With sync/mail deferred, the core slice is roughly:

- `workspace_api.py`, `settings.py`, `tags.py`, `saturn_graph.py`,
  `automations_feed.py`;
- the store logic in `Service.qml` and the JS logic in `Logic.js`, `Notes.js`
  and `Dates.js`;
- about **2,000–2,500 lines** of plugin logic. The first Rust slice is
  **~2,300 lines including tests** (core + GTK view).

The deferred Omarchy-only code (`imap_provider`, `caldav_provider`,
`providers`, `hey_mail`, `vault_sync`, `calendar_sync`, `llm_tags`) is about
**1,640 lines** and is not ported in this pass.

## Phases

1. **Core:** workspace model, JSON-RPC server, events, tests. Local-only. **Done.**
2. **GTK view:** the five-card workspace, filters, daily note, events, focus
   dial, library notes. **Card workspace, Coach, tray and live updates done;
   a native global-shortcut portal remains.**
3. **Ubuntu `.deb`** and CI; then the Arch `PKGBUILD`.
4. **Migrate the Omarchy plugin** to the core API when convenient; until then
   it keeps file locking.
5. **Windows and macOS** native views.

## Open questions

- **License:** recommended `GPL-3.0-or-later` for the app and core, with
  `LGPL-3.0-or-later` for the core if it is published as a reusable library.
  No `LICENSE` file exists yet; the current repo is `UNLICENSED`. This must be
  settled before the standalone repo goes public.
- **Tray and hotkey:** StatusNotifierItem on Ubuntu, XDG GlobalShortcuts where
  available, otherwise a user-bound `saturn toggle`.
- **GPUI instead of GTK?** See the comparison above; GTK is the Ubuntu choice
  for v1, GPUI remains the option if one UI for all three platforms wins later.
- **Tray vs hotkey:** whether the app is tray-first or hotkey-first on GNOME.
- **Theme:** whether the GTK app reads the Omarchy palette when it is running on
  Omarchy, or always follows the system/libadwaita theme.

## Non-goals

- Qt, Python or a webview in the standalone app.
- Mail, calendar sync, vault sync or AI tags in v1.
- Flatpak.
- One shared cross-platform UI toolkit.
- Changing the Omarchy plugin's UI or behaviour.
