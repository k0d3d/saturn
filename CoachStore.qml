pragma ComponentBehavior: Bound
import QtQuick
import Quickshell.Io

// Coach's only bridge to the backend. Every call is a one-shot script that
// prints one JSON object; nothing here keeps a socket or a model session alive.
Item {
    id: root
    property bool active: false
    property bool ready: false
    property var sources: []
    property var keptGroups: []
    property var detail: ({})
    property string selected: ""
    property string error: ""
    property int cleanupPending: 0
    property string modelName: ""
    readonly property bool busy: work.running
    property string pendingAction: ""
    property var pendingArgs: []
    property string readKey: ""
    property string auxAction: ""
    property string clipboardUrl: ""
    property string streamUrl: ""
    property string streamSource: ""
    readonly property bool streamLoading: streaming.running
    property string streamError: ""
    property string streamKey: ""
    property string queuedStream: ""
    readonly property bool detailLoading: reading.running
    // Detail is large (passages), so it is read on change rather than polled.
    property int knownCompleted: -1
    property string knownStatus: ""
    signal updated()
    // Re-selecting the same source must still take the pane to it.
    signal opened(string id)
    readonly property string script: Qt.resolvedUrl("scripts/coach.py").toString().replace("file://", "")
    function invoke(action, args) {
        // One long job at a time; the backend worker lock enforces this too.
        if (work.running) return;
        error = "";
        pendingAction = action;
        pendingArgs = args || [];
        work.command = ["/usr/bin/python3", script, action].concat(pendingArgs);
        work.running = true;
    }
    function selectSource(id) {
        selected = id;
        opened(id);
        detail = ({});
        knownCompleted = -1;
        knownStatus = "";
        streamUrl = "";
        streamSource = "";
        streamError = "";
        readDetail();
    }
    function refresh() { if (!listing.running) listing.running = true; }
    function readDetail() {
        if (!selected || reading.running) return;
        readKey = selected;
        reading.command = ["/usr/bin/python3", script, "detail", selected];
        reading.running = true;
    }
    function readKept() {
        if (!kept.running) kept.running = true;
    }
    function auxiliary(action, args) {
        if (action === "play") { resolveStream(); return; }
        if (action === "pause") {
            if (!pausing.running) pausing.running = true;
            return;
        }
        if (aux.running) return;
        auxAction = action;
        if (action === "clipboard") clipboardUrl = "";
        aux.command = ["/usr/bin/python3", script, action].concat(args || []);
        aux.running = true;
    }
    function resolveStream() {
        if (!selected) return;
        if (streaming.running) {
            if (streamKey !== selected) queuedStream = selected;
            return;
        }
        queuedStream = "";
        streamError = "";
        streamUrl = "";
        streamSource = selected;
        streamKey = selected;
        streaming.command = ["/usr/bin/python3", script, "play", selected];
        streaming.running = true;
    }
    function decode(text) {
        try { return JSON.parse(text); }
        catch (_) { error = "Coach returned an unreadable response."; return {}; }
    }
    onActiveChanged: if (active) { refresh(); readDetail(); readKept(); }
    onReadyChanged: if (ready) invoke("recover", []);
    onSelectedChanged: streamUrl = "";
    Timer { interval: 10000; running: root.active; repeat: true; onTriggered: root.refresh() }
    Timer { interval: 2000; running: root.active && root.busy && !!root.selected; repeat: true; onTriggered: root.poll() }
    // Durable cleanup retries only after a recorded failure, and never while a
    // job holds the worker: recover would otherwise refuse and clear the flag.
    Timer { interval: 60000; running: root.ready && !root.busy && root.cleanupPending > 0; repeat: true; onTriggered: root.invoke("recover", []) }
    function poll() {
        if (progress.running || !selected) return;
        progress.command = ["/usr/bin/python3", script, "progress", selected];
        progress.running = true;
    }
    Process {
        id: work
        stdout: SplitParser {
            onRead: data => {
                var value = root.decode(data);
                if (value.source) { root.selectSource(value.source); }
                if (value.error) root.error = value.error;
            }
        }
        stderr: StdioCollector {}
        onExited: (exitCode, exitStatus) => {
            if (exitCode !== 0 && !root.error) root.error = "Coach stopped unexpectedly. Resume to recover completed work.";
            root.refresh();
            root.readDetail();
        }
    }
    Process {
        id: listing
        command: ["/usr/bin/python3", root.script, "list"]
        stdout: StdioCollector {
            onStreamFinished: {
                var value = root.decode(text);
                if (value.sources) root.sources = value.sources;
                root.cleanupPending = value.cleanupPending || 0;
                root.modelName = value.model || "";
            }
        }
    }
    Process {
        id: kept
        command: ["/usr/bin/python3", root.script, "kept"]
        stdout: StdioCollector {
            onStreamFinished: {
                var value = root.decode(text);
                if (value.groups) root.keptGroups = value.groups;
            }
        }
    }
    Process {
        id: reading
        onExited: if (root.readKey !== root.selected) root.readDetail()
        stdout: StdioCollector {
            onStreamFinished: {
                var value = root.decode(text);
                if (root.readKey !== root.selected || !value.id) return;
                root.detail = value;
                root.knownCompleted = value.completed || 0;
                root.knownStatus = value.status || "";
                root.updated();
            }
        }
    }
    Process {
        id: progress
        stdout: StdioCollector {
            onStreamFinished: {
                var value = root.decode(text);
                if (value.error || value.id !== root.selected) return;
                // Only a finished section or a status change needs the payload.
                if (value.completed !== root.knownCompleted || value.status !== root.knownStatus) root.readDetail();
            }
        }
    }
    Process {
        id: pausing
        command: ["/usr/bin/python3", root.script, "pause"]
        stdout: StdioCollector {
            onStreamFinished: {
                var value = root.decode(text);
                if (value.error) root.error = value.error;
            }
        }
    }
    Process {
        id: streaming
        stdout: StdioCollector {
            onStreamFinished: {
                if (root.streamKey !== root.selected) return;
                try {
                    const value = JSON.parse(text);
                    root.streamError = value.error || (value.url ? "" : "No playable stream was returned.");
                    if (value.url) root.streamUrl = value.url;
                } catch (_) { root.streamError = "Could not prepare this video. Try again."; }
            }
        }
        onExited: (exitCode, exitStatus) => {
            if (root.queuedStream && root.queuedStream === root.selected) { root.resolveStream(); return; }
            if (root.streamKey !== root.selected) return;
            if (!root.streamUrl && !root.streamError) root.streamError = "Could not prepare this video. Try again.";
        }
    }
    Process {
        id: aux
        stdout: StdioCollector {
            onStreamFinished: {
                var value = root.decode(text);
                if (value.error) root.error = value.error;
                if (root.auxAction === "clipboard" && value.url) root.clipboardUrl = value.url;
                root.refresh();
                if (root.auxAction === "feedback") { root.readDetail(); root.readKept(); }
            }
        }
    }
}
