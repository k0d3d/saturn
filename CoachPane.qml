pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Dialogs

Rectangle {
    id: root
    required property var coach
    color: theme.background
    Theme { id: theme }
    property string section: "library"
    property string selectedAdvice: ""
    property string pendingAdvice: ""
    property string lastHidden: ""
    property string lastHiddenTitle: ""
    property bool conversationOpen: false
    // Everything here is per-screen workspace state, restored on relaunch.
    property string draftUrl: ""
    property string draftFocus: ""
    property string draftQuestion: ""
    property var positions: ({})
    property var pendingScroll: ({})
    readonly property bool detailReady: !!coach.selected && coach.detail.id === coach.selected
    readonly property var passages: detailReady ? (coach.detail.passages || []) : []
    readonly property var visibleAdvice: detailReady ? (coach.detail.guidance || []).filter(g => !g.dismissed).sort((a, b) => a.first - b.first) : []
    readonly property var advice: visibleAdvice.find(g => g.id === selectedAdvice) || null
    readonly property bool isVideo: detailReady && coach.detail.kind === "youtube"
    readonly property bool foregroundBusy: coach.busy && ["youtube", "book", "resume", "ask"].indexOf(coach.pendingAction) >= 0
    readonly property var livePositions: {
        var copy = Object.assign({}, positions);
        var live = player.control ? player.control.positionSeconds : 0;
        if (coach.selected && live > 0) copy[coach.selected] = live;
        return copy;
    }
    readonly property real resumePosition: positions[coach.selected] || -1
    readonly property var savedState: ({
        section: section, source: coach.selected, advice: selectedAdvice,
        url: draftUrl, focus: draftFocus, question: draftQuestion,
        transcript: firstVisible(reader), moments: firstVisible(adviceList),
        shelfY: shelf.contentY, conversationY: conversation.contentItem ? conversation.contentItem.contentY : 0,
        positions: livePositions
    })
    function firstVisible(view) {
        return view && view.count ? view.indexAt(1, view.contentY + 4) : -1;
    }
    readonly property var keptAdvice: {
        var items = [];
        for (const group of coach.keptGroups)
            for (const item of (group.guidance || [])) items.push({item: item, title: group.title || "", source: group.id || ""});
        return items;
    }
    readonly property string progressText: {
        if (coach.pendingAction === "ask") return "Thinking about your question…";
        if (coach.pendingAction === "recover") return "Restoring your session…";
        if (!detailReady || !coach.detail.total) return "Opening source and reading its text…";
        return "Finding useful moments · " + (coach.detail.completed || 0) + " / " + coach.detail.total + " sections";
    }
    function clock(value) { return Math.floor(value / 60) + ":" + ("0" + Math.floor(value % 60)).slice(-2); }
    function passage(index) { return index >= 0 && index < passages.length ? passages[index] : null; }
    function span(item) {
        var a = item ? passage(item.first) : null;
        return a ? (isVideo ? clock(a.start) : a.label || "Read passage") : "";
    }
    function openSource(id, adviceId) {
        pendingAdvice = adviceId || "";
        selectedAdvice = "";
        conversationOpen = false;
        if (coach.selected !== id) coach.selectSource(id);
        section = "source";
        applyPending();
    }
    function applyPending() {
        if (!detailReady || !pendingAdvice) return;
        selectedAdvice = pendingAdvice;
        pendingAdvice = "";
        revealMoment(selectedAdvice);
    }
    // An expanded moment is taller than the list, so bring its bottom (where
    // Watch moment and Keep live) into view once it has grown.
    function revealMoment(id) {
        var index = visibleAdvice.findIndex(g => g.id === id);
        if (index < 0) return;
        Qt.callLater(function() {
            if (index < adviceList.count) adviceList.positionViewAtIndex(index, ListView.End);
        });
    }
    function restore(state) {
        if (!state || !state.section) return;
        root.section = state.section === "source" && !coach.selected ? "library" : state.section;
        pendingAdvice = state.advice || "";
        draftUrl = state.url || "";
        draftFocus = state.focus || "";
        draftQuestion = state.question || "";
        positions = state.positions || {};
        pendingScroll = {
            transcript: state.transcript >= 0 ? state.transcript : -1,
            moments: state.moments >= 0 ? state.moments : -1,
            shelfY: state.shelfY || 0,
            conversationY: state.conversationY || 0
        };
        if (question) question.text = draftQuestion;
        applyPending();
        applyScroll();
        Qt.callLater(function() { applyScroll(); });
    }
    function applyScroll() {
        if (!detailReady) return;
        var saved = pendingScroll;
        pendingScroll = ({});
        if (saved.transcript >= 0 && reader.count > saved.transcript)
            reader.positionViewAtIndex(saved.transcript, ListView.Beginning);
        if (saved.moments >= 0 && adviceList.count > saved.moments)
            adviceList.positionViewAtIndex(saved.moments, ListView.Beginning);
        if (saved.shelfY > 0) shelf.contentY = Math.min(saved.shelfY, Math.max(0, shelf.contentHeight - shelf.height));
        if (saved.conversationY > 0 && conversation.contentItem)
            conversation.contentItem.contentY = Math.min(saved.conversationY,
                Math.max(0, conversation.contentItem.contentHeight - conversation.contentItem.height));
    }
    function goBack() {
        if (intake.opened) { intake.close(); return true; }
        if (section !== "library") { section = "library"; return true; }
        return false;
    }
    function choose(id) {
        selectedAdvice = selectedAdvice === id ? "" : id;
        if (selectedAdvice) revealMoment(id);
    }
    function jump(item) {
        var p = passage(item.first);
        if (!p) return;
        if (isVideo && player.control) player.control.jump(p.start);
        else reader.positionViewAtIndex(item.first, ListView.Beginning);
    }
    function keep(item) {
        lastHidden = "";
        coach.auxiliary("feedback", [item.id, item.kept ? "restore" : "keep"]);
    }
    function dismiss(item) {
        if (selectedAdvice === item.id) selectedAdvice = "";
        lastHidden = item.id;
        lastHiddenTitle = item.title;
        coach.auxiliary("feedback", [item.id, "dismiss"]);
    }
    function undoDismiss() {
        var id = lastHidden;
        lastHidden = "";
        if (id) coach.auxiliary("feedback", [id, "restore"]);
    }
    function submitUrl() {
        if (coach.busy || !url.text.trim()) return;
        coach.invoke("youtube", [url.text.trim(), focusField.text]);
        url.clear();
        intake.close();
    }
    function ask() {
        if (coach.busy || !question.text.trim() || !detailReady) return;
        coach.invoke("ask", [coach.selected, question.text.trim(), selectedAdvice]);
        question.clear();
        conversationOpen = true;
    }
    Connections {
        target: root.coach
        function onOpened() {
            root.selectedAdvice = ""; root.lastHidden = ""; root.conversationOpen = false; root.section = "source";
        }
        function onClipboardUrlChanged() {
            if (!root.coach.clipboardUrl) return;
            if (!intake.opened) intake.open();
            url.text = root.coach.clipboardUrl;
            url.forceActiveFocus();
        }
        function onDetailChanged() { root.applyPending(); root.applyScroll(); }
    }
    // Keep the last playback position per source; no disk I/O until state is saved.
    Timer {
        interval: 1000
        repeat: true
        running: root.visible && root.isVideo && player.control && player.control.positionSeconds > 1
        onTriggered: {
            var copy = Object.assign({}, positions);
            copy[coach.selected] = player.control.positionSeconds;
            positions = copy;
        }
    }
    FileDialog {
        id: book
        title: "Choose a book"
        nameFilters: ["Books (*.epub *.pdf *.txt *.md)"]
        onAccepted: {
            root.coach.invoke("book", [decodeURIComponent(selectedFile.toString().replace(/^file:\/\//, "")), focusField.text]);
            intake.close();
        }
    }
    component Copy: Label {
        textFormat: Text.PlainText
        color: theme.text; font.family: theme.font; font.pixelSize: 14
        wrapMode: Text.WordWrap
    }
    component Quiet: Copy { color: theme.muted; font.pixelSize: 12 }
    component Tab: CoachAction {
        property bool selected: false
        quiet: !selected
        primary: false
    }

    ColumnLayout {
        anchors.fill: parent; anchors.margins: 20
        spacing: 18
        RowLayout {
            Layout.fillWidth: true
            Copy { text: "Coach"; font.pixelSize: 23; font.weight: Font.DemiBold }
            Item { Layout.preferredWidth: 12 }
            Tab { text: "Library"; selected: root.section === "library"; onClicked: root.section = "library" }
            Tab { text: "Kept"; selected: root.section === "guidance"; onClicked: { root.section = "guidance"; root.coach.readKept(); } }
            Item { Layout.fillWidth: true }
            CoachBusy {
                visible: root.foregroundBusy
                implicitWidth: 22; implicitHeight: 22
                running: root.visible && root.foregroundBusy
            }
            Quiet {
                visible: root.foregroundBusy
                Layout.maximumWidth: 400
                text: root.progressText
                maximumLineCount: 1; elide: Text.ElideRight
            }
            CoachAction { visible: root.foregroundBusy; text: "Cancel"; quiet: true; onClicked: root.coach.auxiliary("pause", []) }
            CoachAction { text: "+  Add source"; onClicked: { intake.open(); url.forceActiveFocus(); } }
        }
        Copy { Layout.fillWidth: true; visible: !!root.coach.error; text: root.coach.error; color: theme.urgent }
        RowLayout {
            visible: !root.coach.busy && root.detailReady && ["paused", "error", "ready", "partial"].indexOf(root.coach.detail.status) >= 0
            Layout.fillWidth: true
            Quiet { Layout.fillWidth: true; text: root.coach.detail.error || "Coaching review is unfinished. You can keep watching or resume the review." }
            CoachAction { text: "Resume review"; onClicked: root.coach.invoke("resume", [root.coach.selected]) }
        }

        // Browsing has a bounded shelf of source-sized tiles, not stretched rows.
        ColumnLayout {
            visible: root.section !== "source"
            Layout.fillWidth: true; Layout.fillHeight: true
            Layout.maximumWidth: 1120
            Layout.alignment: Qt.AlignHCenter
            spacing: 20
            ColumnLayout {
                Layout.fillWidth: true; spacing: 6
                Copy { text: root.section === "guidance" ? "Worth coming back to" : "Your library"; font.pixelSize: 24 }
                Quiet { text: root.section === "guidance" ? "The ideas you chose to keep." : "Pick something to watch or read. Coaching stays alongside."; font.pixelSize: 14 }
            }
            GridView {
                id: shelf
                Layout.fillWidth: true; Layout.fillHeight: true
                clip: true
                cellWidth: width / Math.max(1, Math.floor(width / 300))
                cellHeight: root.section === "guidance" ? 232 : 184
                model: root.section === "guidance" ? root.keptAdvice : root.coach.sources
                ScrollBar.vertical: ScrollBar {}
                delegate: ItemDelegate {
                    id: tile
                    required property var modelData
                    width: shelf.cellWidth - 14; height: shelf.cellHeight - 14
                    padding: 20
                    hoverEnabled: true
                    background: Rectangle {
                        radius: 12; color: tile.hovered ? theme.raised : theme.surface
                        border.width: 1; border.color: tile.activeFocus ? theme.accent : theme.border
                    }
                    contentItem: ColumnLayout {
                        spacing: 12
                        Quiet { text: root.section === "guidance" ? "KEPT IDEA" : tile.modelData.kind === "youtube" ? "▶  VIDEO" : "▤  BOOK"; color: theme.accent }
                        Copy {
                            Layout.fillWidth: true
                            text: root.section === "guidance"
                                ? (tile.modelData && tile.modelData.item ? tile.modelData.item.title : "")
                                : (tile.modelData ? tile.modelData.title : "")
                            font.pixelSize: 16; font.weight: Font.DemiBold
                            maximumLineCount: 3; elide: Text.ElideRight
                        }
                        Item { Layout.fillHeight: true }
                        Quiet {
                            Layout.fillWidth: true; maximumLineCount: 2; elide: Text.ElideRight
                            text: root.section === "guidance"
                                ? (tile.modelData && tile.modelData.title ? tile.modelData.title : "")
                                : (tile.modelData && tile.modelData.status === "complete" ? "Ready to explore  →"
                                    : (tile.modelData ? tile.modelData.status : ""))
                        }
                    }
                    onClicked: {
                        if (!tile.modelData) return;
                        if (root.section === "guidance") root.openSource(tile.modelData.source, tile.modelData.item && tile.modelData.item.id);
                        else root.openSource(tile.modelData.id);
                    }
                }
                ColumnLayout {
                    anchors.centerIn: parent
                    visible: shelf.count === 0
                    spacing: 16
                    Copy { text: root.section === "guidance" ? "Your kept ideas will live here." : "What are you learning today?"; font.pixelSize: 20 }
                    CoachAction {
                        Layout.alignment: Qt.AlignHCenter; visible: root.section === "library"
                        text: "Add a video or book"; primary: true
                        onClicked: { intake.open(); url.forceActiveFocus(); }
                    }
                }
            }
        }

        RowLayout {
            visible: root.section === "source"
            Layout.fillWidth: true; Layout.fillHeight: true
            spacing: 22
            // The shelf stays available on roomy desktops, without stealing reading width.
            ColumnLayout {
                visible: root.width >= 1400
                Layout.preferredWidth: 200; Layout.maximumWidth: 200
                Layout.fillHeight: true
                spacing: 14
                Quiet { text: "YOUR SOURCES"; color: theme.accent }
                ListView {
                    id: sourceShelf
                    Layout.fillWidth: true; Layout.fillHeight: true
                    clip: true; spacing: 8
                    model: root.coach.sources
                    ScrollBar.vertical: ScrollBar {}
                    delegate: ItemDelegate {
                        id: sourceTile
                        required property var modelData
                        width: sourceShelf.width
                        height: sourceLabel.implicitHeight + 28
                        padding: 12
                        background: Rectangle {
                            radius: 8
                            color: root.coach.selected === sourceTile.modelData.id ? theme.raised : sourceTile.hovered ? theme.surface : "transparent"
                        }
                        contentItem: Copy {
                            id: sourceLabel
                            text: sourceTile.modelData ? sourceTile.modelData.title : ""; font.pixelSize: 13
                            maximumLineCount: 4; elide: Text.ElideRight
                        }
                        onClicked: root.openSource(modelData.id)
                    }
                }
            }
            ColumnLayout {
                Layout.fillWidth: true; Layout.fillHeight: true
                spacing: 14
                Copy {
                    Layout.fillWidth: true
                    text: root.detailReady ? root.coach.detail.title : "Opening source…"
                    font.pixelSize: 20; font.weight: Font.DemiBold
                    maximumLineCount: 2; elide: Text.ElideRight
                }
                CoachBusy {
                    visible: !root.detailReady && root.coach.detailLoading
                    running: visible && root.visible
                    Layout.alignment: Qt.AlignHCenter
                }
                Loader {
                    id: player
                    readonly property CoachPlayer control: item as CoachPlayer
                    Layout.fillWidth: true
                    Layout.preferredHeight: Math.min(width * 9 / 16 + 58, root.height * 0.64)
                    active: root.isVideo
                    visible: active
                    sourceComponent: CoachPlayer {
                        stream: root.coach.streamSource === root.coach.selected ? root.coach.streamUrl : ""
                        resolving: root.coach.streamLoading && root.coach.streamSource === root.coach.selected
                        resolveError: root.coach.streamError
                        resumeAt: root.resumePosition
                        playingAllowed: root.visible && root.section === "source"
                        onRequestStream: root.coach.resolveStream()
                    }
                }
                RowLayout {
                    Layout.fillWidth: true
                    Quiet { Layout.fillWidth: true; text: root.isVideo ? "TRANSCRIPT" : "READING"; color: theme.accent }
                    CoachAction {
                        visible: root.isVideo
                        text: "Open on YouTube ↗"; quiet: true
                        onClicked: Qt.openUrlExternally(root.coach.detail.origin)
                    }
                }
                ListView {
                    id: reader
                    Layout.fillWidth: true; Layout.fillHeight: true
                    Layout.minimumHeight: 70
                    clip: true; spacing: root.isVideo ? 8 : 22
                    model: root.passages
                    ScrollBar.vertical: ScrollBar {}
                    delegate: ItemDelegate {
                        id: paragraph
                        required property var modelData
                        required property int index
                        width: reader.width
                        height: passageRow.implicitHeight + 14
                        padding: 7
                        background: Rectangle {
                            radius: 5
                            color: root.advice && paragraph.index >= root.advice.first && paragraph.index <= root.advice.last
                                ? theme.surface : "transparent"
                        }
                        contentItem: RowLayout {
                            id: passageRow
                            spacing: 14
                            Quiet {
                                visible: root.isVideo; text: root.clock(paragraph.modelData.start || 0)
                                Layout.preferredWidth: 48; Layout.alignment: Qt.AlignTop
                                color: theme.accent
                            }
                            Copy {
                                Layout.fillWidth: true
                                text: paragraph.modelData.text
                                font.pixelSize: root.isVideo ? 14 : 17
                                lineHeight: 1.4
                            }
                        }
                        onClicked: if (root.isVideo && player.control) player.control.jump(modelData.start)
                    }
                }
            }
            Rectangle {
                Layout.preferredWidth: Math.min(390, root.width * 0.34)
                Layout.minimumWidth: 280
                Layout.fillHeight: true
                radius: 12; color: theme.surface
                border.width: 1; border.color: theme.border
                ColumnLayout {
                    anchors.fill: parent; anchors.margins: 16; spacing: 12
                    RowLayout {
                        Layout.fillWidth: true
                        Copy { text: "Alongside"; font.pixelSize: 18; font.weight: Font.DemiBold }
                        Item { Layout.fillWidth: true }
                        Quiet { text: root.visibleAdvice.length + " moments" }
                    }
                    RowLayout {
                        Tab { text: "Moments"; selected: !root.conversationOpen; onClicked: root.conversationOpen = false }
                        Tab { text: "Conversation"; selected: root.conversationOpen; onClicked: root.conversationOpen = true }
                    }
                    RowLayout {
                        visible: !!root.lastHidden
                        Layout.fillWidth: true
                        Quiet {
                            Layout.fillWidth: true; maximumLineCount: 1; elide: Text.ElideRight
                            text: "Hidden · " + root.lastHiddenTitle
                        }
                        CoachAction { text: "Undo"; quiet: true; onClicked: root.undoDismiss() }
                    }
                    ListView {
                        id: adviceList
                        visible: !root.conversationOpen
                        Layout.fillWidth: true; Layout.fillHeight: true
                        clip: true; spacing: 8
                        model: root.visibleAdvice
                        ScrollBar.vertical: ScrollBar {}
                        delegate: Rectangle {
                            id: moment
                            required property var modelData
                            readonly property bool expanded: root.selectedAdvice === modelData.id
                            width: adviceList.width
                            height: momentColumn.implicitHeight + 24
                            radius: 9; color: expanded ? theme.raised : "transparent"
                            ColumnLayout {
                                id: momentColumn
                                anchors.left: parent.left; anchors.right: parent.right; anchors.top: parent.top
                                anchors.margins: 12; spacing: 10
                                ItemDelegate {
                                    id: momentHeading
                                    Layout.fillWidth: true
                                    padding: 0
                                    background: Item {}
                                    contentItem: ColumnLayout {
                                        id: heading; spacing: 6
                                        Quiet { text: root.span(moment.modelData) + (moment.modelData.kept ? "  ·  Kept" : ""); color: theme.accent }
                                        Copy {
                                            Layout.fillWidth: true
                                            text: moment.modelData ? moment.modelData.title : ""
                                            font.pixelSize: 14; font.weight: Font.DemiBold
                                            color: momentHeading.hovered || momentHeading.activeFocus ? theme.accent : theme.text
                                        }
                                    }
                                    onClicked: root.choose(moment.modelData.id)
                                }
                                Copy { visible: moment.expanded; Layout.fillWidth: true; text: moment.modelData.body; lineHeight: 1.3 }
                                Quiet { visible: moment.expanded; text: "WHY THIS FITS YOU"; color: theme.accent }
                                Copy { visible: moment.expanded; Layout.fillWidth: true; text: moment.modelData.why; font.pixelSize: 13; lineHeight: 1.3 }
                                RowLayout {
                                    visible: moment.expanded
                                    CoachAction { text: root.isVideo ? "▶  Watch moment" : "Read passage"; onClicked: root.jump(moment.modelData) }
                                    CoachAction { text: moment.modelData.kept ? "Kept ✓" : "Keep"; onClicked: root.keep(moment.modelData) }
                                }
                                CoachAction { visible: moment.expanded; text: "Not relevant"; quiet: true; onClicked: root.dismiss(moment.modelData) }
                            }
                        }
                        Quiet {
                            anchors.centerIn: parent; width: parent.width - 24
                            visible: adviceList.count === 0
                            horizontalAlignment: Text.AlignHCenter
                            text: root.coach.busy ? "Useful moments will appear here as the review progresses."
                                : "No moments yet. You can still ask about what you’re reading."
                        }
                    }
                    ScrollView {
                        id: conversation
                        visible: root.conversationOpen
                        Layout.fillWidth: true; Layout.fillHeight: true
                        clip: true
                        TextArea {
                            readOnly: true; textFormat: TextEdit.PlainText
                            wrapMode: TextEdit.Wrap
                            color: theme.text; font.family: theme.font; font.pixelSize: 14
                            background: Item {}
                            text: (root.coach.detail.conversation || []).map(m => (m.role === "user" ? "You" : "Saturn") + "\n" + m.text).join("\n\n")
                                || "Ask a question, work through an idea, or tell Saturn what it misunderstood."
                            onTextChanged: if (root.conversationOpen) cursorPosition = length
                        }
                    }
                    Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: 132
                        radius: 10; color: theme.background
                        border.width: question.activeFocus ? 2 : 1
                        border.color: question.activeFocus ? theme.accent : theme.border
                        ColumnLayout {
                            anchors.fill: parent; anchors.margins: 10; spacing: 4
                            ScrollView {
                                Layout.fillWidth: true; Layout.fillHeight: true
                                clip: true
                                TextArea {
                                id: question
                                placeholderText: root.advice ? "Ask about this moment…" : "Ask about what you’re learning…"
                                Accessible.name: "Ask Saturn"
                                textFormat: TextEdit.PlainText; wrapMode: TextEdit.Wrap
                                color: theme.text; placeholderTextColor: theme.muted
                                selectionColor: theme.accent; selectedTextColor: theme.background
                                font.family: theme.font; font.pixelSize: 13
                                background: Item {}
                                Keys.onPressed: event => {
                                    if ((event.key === Qt.Key_Return || event.key === Qt.Key_Enter) && !(event.modifiers & Qt.ShiftModifier)) {
                                        root.ask(); event.accepted = true;
                                    }
                                }
                                onTextChanged: root.draftQuestion = question.text
                                }
                            }
                            RowLayout {
                                Layout.fillWidth: true
                                Quiet { Layout.fillWidth: true; text: "Enter to send · Shift+Enter for a new line"; font.pixelSize: 10 }
                                CoachAction {
                                    text: "↑"; primary: true
                                    Accessible.name: "Send question"
                                    enabled: root.detailReady && !root.coach.busy && question.text.trim().length > 0
                                    onClicked: root.ask()
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    Popup {
        id: intake
        anchors.centerIn: parent
        width: Math.min(540, root.width - 40)
        padding: 24
        modal: true; focus: true
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
        onOpened: {
            url.text = root.draftUrl;
            focusField.text = root.draftFocus;
            url.forceActiveFocus();
        }
        background: Rectangle { color: theme.background; radius: 16; border.width: 1; border.color: theme.border }
        Overlay.modal: Rectangle { color: "#99000000" }
        contentItem: ColumnLayout {
            spacing: 16
            RowLayout {
                Layout.fillWidth: true
                Copy { Layout.fillWidth: true; text: "Bring something to learn from"; font.pixelSize: 20; font.weight: Font.DemiBold }
                CoachAction { text: "×"; quiet: true; Accessible.name: "Close add source"; onClicked: intake.close() }
            }
            Quiet { Layout.fillWidth: true; text: "Watch or read with coaching grounded in your work."; font.pixelSize: 13 }
            ColumnLayout {
                Layout.fillWidth: true; spacing: 7
                Copy { text: "YouTube link"; font.pixelSize: 13 }
                CoachInput {
                    id: url; Layout.fillWidth: true
                    placeholderText: "Paste a video link"
                    Accessible.name: "YouTube link"
                    onAccepted: root.submitUrl()
                    onTextChanged: root.draftUrl = text
                }
            }
            ColumnLayout {
                Layout.fillWidth: true; spacing: 7
                Copy { text: "What are you working on?"; font.pixelSize: 13 }
                CoachInput {
                    id: focusField; Layout.fillWidth: true
                    placeholderText: "Optional — give the coaching a focus"
                    Accessible.name: "Coaching focus"
                    onTextChanged: root.draftFocus = text
                }
            }
            RowLayout {
                Layout.fillWidth: true
                CoachAction { text: "Choose a book…"; enabled: !root.coach.busy; onClicked: book.open() }
                Item { Layout.fillWidth: true }
                CoachAction { text: "Add video"; primary: true; enabled: !root.coach.busy && url.text.trim().length > 0; onClicked: root.submitUrl() }
            }
            Quiet { Layout.fillWidth: true; text: "Videos stream here. Books: EPUB, PDF, TXT or Markdown." }
        }
    }
}
