# Saturn standalone

The non-Omarchy Saturn app. A Rust core owns the workspace and exposes a
versioned JSON-RPC socket; a GTK4 + libadwaita view draws it. No Qt, no Python,
no webview.

Status: **v0.6.0 4-space studio (Today · Notes · Calendar · Coach).** The GTK
app uses Saturn's warm editorial palette across four dedicated spaces:
- **Today** — 3-column command center with date-grouped Tasks, Quick Daily
  Capture, Focus dial, and a full-height Schedule & Content feed.
- **Notes** — Obsidian-style 2-pane Notes Studio with instant search, tags,
  Daily filter, Reading / Split / Edit Markdown modes, live syntax styling,
  interactive checklists, and `Ctrl+V` pasted images saved in
  `~/.local/share/saturn/assets/`.
- **Calendar** — Month & Agenda planner combining Events, Due Tasks, and
  structured Content Ideas (`channel`, pipeline `status`, agent `notes`,
  `noteId`) readable by AI agents over JSON-RPC.
- **Coach** — sources, evidence-linked memory synthesis, moments, conversation,
  and inline video playback.

There is a tray icon, `saturn toggle`, and live socket updates. Mail, calendar
sync, vault sync and AI tags remain in the Omarchy plugin.

## Layout

```
standalone/
  Cargo.toml                 workspace
  assets/saturn.png          brand mark embedded in the header
  crates/saturn-core/        model, store, JSON-RPC server, CLI
  crates/saturn-gtk/         GTK4 + libadwaita card workspace (binary: saturn)
  docker/Dockerfile.dev      GTK + Xvfb + Openbox build/test image
  packaging/                 .desktop, AppStream metainfo, icon, PKGBUILD
```

The core reads and writes the same `$XDG_DATA_HOME/saturn/workspace.json`
(schema 2) as the plugin, so both see the same tasks and notes. Unknown fields
are preserved on a round trip.

## Build

Ubuntu/Debian:

```sh
sudo apt install build-essential pkg-config libgtk-4-dev libadwaita-1-dev
```

Arch:

```sh
sudo pacman -S base-devel pkg-config gtk4 libadwaita
```

Coach uses a current `yt-dlp` for YouTube captions and streams, FFmpeg for
clip extraction, `poppler-utils` for PDF text, and the `opencode` CLI for
model calls. GTK video playback needs GStreamer and codecs.

If the distribution's `yt-dlp` is outdated, Saturn prefers an optional
per-user copy at `~/.local/share/saturn-tools/bin/yt-dlp`. Install or update
it independently of the system package with:

```sh
UV_TOOL_DIR="$HOME/.local/share/saturn-tools/uv" \
UV_TOOL_BIN_DIR="$HOME/.local/share/saturn-tools/bin" \
uv tool install --upgrade --with yt-dlp-ejs yt-dlp
```

Coach in this build supports YouTube, PDF, TXT and Markdown sources, plus
evidence-linked memory synthesis with ephemeral FTS5 context retrieval before
reviews and after questions. EPUB import is not ported yet.
**Watch moment** waits for the player, seeks to the first cited passage and
pauses after the last. If streaming or seeking fails, Saturn requests just
the cited range as a temporary clip and plays it in the same pane. Only
**Open on YouTube** launches a browser. If playback fails, update `yt-dlp`
and retry; the transcript and moments remain available.

Back navigation works with the mouse back button, Escape, Delete, Backspace,
Alt+Backspace and Alt+Left. It steps out of a task, the Coach pane or a dialog
before hiding the workspace. Plain Delete and Backspace only step back when no
text field has focus, so typing is never interrupted.

A native
global-shortcut portal binding is next; bind `saturn toggle` in your desktop's
keyboard settings for now.

Then:

```sh
cd standalone
cargo build --release
cargo test
```

Binaries: `target/release/saturn-core` and `target/release/saturn`.

### Docker dev image

The host does not need GTK development packages. The dev image has GTK,
libadwaita, Xvfb, Openbox, xdotool and ImageMagick, so the view can be built,
tested and screenshotted in a container:

```sh
docker build -t saturn-dev -f docker/Dockerfile.dev docker/
mkdir -p ~/.cache/saturn-dev/cargo ~/.cache/saturn-dev/target

docker run --rm --user "$(id -u):$(id -g)" \
  -e HOME=/tmp -e CARGO_HOME=/cache/cargo -e CARGO_TARGET_DIR=/cache/target \
  -v "$PWD/..":/repo -v "$HOME/.cache/saturn-dev":/cache \
  -w /repo/standalone saturn-dev cargo test --workspace

docker run --rm --user "$(id -u):$(id -g)" \
  -e HOME=/tmp -e CARGO_HOME=/cache/cargo -e CARGO_TARGET_DIR=/cache/target \
  -v "$PWD/..":/repo -v "$HOME/.cache/saturn-dev":/cache \
  -w /repo/standalone saturn-dev cargo build --workspace
```

A headless screenshot run uses the same image with `Xvfb`, `openbox` and
`import`; see the command in the repository history if you need to reproduce
the layout.

## Run

```sh
./target/release/saturn-core serve     # one process, one writer
./target/release/saturn                # the GTK view, spawns the core if needed
```

The view calls `socket_path()` and starts `saturn-core` from its own directory
when nothing is listening. The socket is
`$XDG_RUNTIME_DIR/saturn/core.sock` with mode `0600`.

The app keeps a tray icon (StatusNotifierItem) and hides on close instead of
quitting. A second launch talks to the running instance:

```sh
saturn          # open the workspace
saturn toggle   # show or hide it (bind this to your desktop shortcut)
saturn quit     # stop the app
```

The tray has Open and Quit. A native global-shortcut portal is the next step;
until then bind `saturn toggle` in your desktop's keyboard settings.

For development, keep the standalone app away from the live plugin data:

```sh
export XDG_DATA_HOME="$PWD/.dev/data"
export XDG_RUNTIME_DIR="$PWD/.dev/run"
mkdir -p "$XDG_RUNTIME_DIR"
chmod 700 "$XDG_RUNTIME_DIR"
cargo run -p saturn-core -- serve
cargo run -p saturn-gtk
```

## API

JSON-RPC 2.0, one object per line. Requests carry an `id`; responses echo it.
Mutations broadcast a notification to every connected view.

| Method | Params | Result |
|---|---|---|
| `ping` | — | `{pong, version, schema}` |
| `workspace.get` | — | the whole workspace document |
| `tasks.list` | — | `{tasks}` (all, including done and archived) |
| `tasks.open` | — | `{tasks}` (open only) |
| `tasks.get` | `{id}` | `{task}` |
| `tasks.add` | `{title, due?}` | `{task}` |
| `tasks.set` | `{id, title?, body?, tags?, due?}` | `{task}`; `due: ""` clears |
| `tasks.toggle` | `{id}` | `{task}` |
| `tasks.archive` | `{id}` | `{task}` |
| `tasks.restore` | `{id}` | `{task}` |
| `notes.list` | — | `{daily, library}` |
| `notes.save` | `{id?, title, body, date?, tags?, pinned?}` | `{note}` |
| `notes.archive`, `notes.restore` | `{id}` | `{note}` |
| `notes.daily` | `{date, body}` | `{ok}`; empty body removes the day |
| `events.list` | — | `{events}` (local, not archived, by start) |
| `events.add` | `{title, start?, end?, allDay?, kind?, channel?, status?, notes?, noteId?, taskId?}` | `{event}` (`kind: "event" \| "content"`) |
| `events.set` | `{id, title?, start?, end?, allDay?, kind?, channel?, status?, notes?, noteId?, taskId?}` | `{event}` |
| `events.archive` | `{id}` | `{event}` |
| `focus.get` | — | `{focus}` |
| `focus.start` | `{title?, duration?}` | `{focus}` |
| `focus.stop` | — | `{focus}` |
| `focus.update` | `{elapsed?, running?}` | `{focus}` |
| `settings.get` | — | `{settings}` |
| `settings.set` | `{patch}` | `{settings}`; recursive merge |
| `coach.list` | — | `{sources, status, model}` |
| `coach.detail` | `{id}` | source, passages, guidance, conversation |
| `coach.progress` | `{id}` | `{status, completed, total, advice}` |
| `coach.add` | `{kind, value, focus?}` | starts import + review |
| `coach.resume` | `{id}` | resumes an incomplete review |
| `coach.pause` | `{id?}` | pauses the worker |
| `coach.feedback` | `{id, action}` | `keep`, `dismiss` or `restore` |
| `coach.ask` | `{id, question, guidance?}` | starts a grounded answer |
| `coach.kept` | — | kept guidance grouped by source |
| `coach.play` | `{id}` | resolves a video stream |
| `coach.setModel` | `{model}` | `provider/model` |
| `coach.memory` | — | refreshes grounded coaching memory |
| `coach.memories` | — | active evidence-backed memories |
| `coach.status` | — | `{busy, phase, message, play}` |

Events: `tasks.changed`, `notes.changed`, `events.changed`, `focus.changed`,
`settings.changed`, each as
`{"jsonrpc":"2.0","method":"tasks.changed","params":{}}`.

CLI for debugging:

```sh
saturn-core status
saturn-core call tasks.add '{"title":"From the shell"}'
saturn-core call tasks.list
```

## Compatibility

- `workspace.json` schema 2, same defaults as the plugin (`initialize.fresh()`).
- Unknown top-level keys and unknown task/note/event fields survive.
- An unknown schema version is refused without touching the file.
- The core takes a file lock and writes atomically (`0600`, temp + rename).
  The plugin does not share that lock yet; until it becomes an RPC client,
  avoid running both writers on the same workspace.

## Packaging

The `.deb` is built from the release binaries with cargo-deb:

```sh
cargo build --release --workspace
cargo install cargo-deb          # once
cargo deb -p saturn-gtk --no-build
```

Metadata lives in `crates/saturn-gtk/Cargo.toml`; the desktop entry, AppStream
metainfo and icon are in `packaging/`. CI builds and uploads the `.deb`.
`packaging/PKGBUILD` is the secondary Arch target. No Flatpak.

## License

GPL-3.0-or-later for the standalone app; see `LICENSE`. The Omarchy plugin
remains `UNLICENSED` for now; see the root `README.md`.
