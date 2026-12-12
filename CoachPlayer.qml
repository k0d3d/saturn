pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtMultimedia

Rectangle {
    id: root
    property string stream: ""
    property bool resolving: false
    property string resolveError: ""
    property bool playingAllowed: false
    property real pendingSeek: -1
    property real resumeAt: -1
    property bool pendingResume: true
    property bool playRequested: false
    readonly property real positionSeconds: player.position / 1000
    readonly property bool loading: !failure && (resolving || player.mediaStatus === MediaPlayer.LoadingMedia
        || player.mediaStatus === MediaPlayer.BufferingMedia || player.mediaStatus === MediaPlayer.StalledMedia)
    readonly property string failure: resolving ? "" : resolveError || (player.error !== MediaPlayer.NoError ? player.errorString : "")
    signal requestStream()
    color: "#101112"
    radius: 12
    clip: true
    Theme { id: theme }

    function clock(seconds) {
        return Math.floor(seconds / 60) + ":" + ("0" + Math.floor(seconds % 60)).slice(-2);
    }
    function jump(seconds) {
        pendingSeek = seconds;
        pendingResume = false;
        playRequested = true;
        // Stream URLs expire. A failed or missing source must be resolved again
        // before the requested moment can be sought and played.
        if (!stream || failure) { if (!resolving) requestStream(); return; }
        applyRequest();
    }
    function applyRequest() {
        if (!playingAllowed || !stream) return;
        if (pendingSeek >= 0 && player.seekable) {
            player.setPosition(pendingSeek * 1000);
            pendingSeek = -1;
        }
        if (playRequested) player.play();
    }
    function toggle() {
        if (failure) { playRequested = true; if (!resolving) requestStream(); return; }
        if (player.playbackState === MediaPlayer.PlayingState || (loading && playRequested)) {
            playRequested = false;
            player.pause();
        } else {
            playRequested = true;
            if (!stream) { if (!resolving) requestStream(); }
            else applyRequest();
        }
    }
    onPlayingAllowedChanged: if (!playingAllowed) { playRequested = false; player.pause(); }
    onStreamChanged: {
        player.stop();
        player.source = stream;
        pendingResume = true;
        applyRequest();
    }
    Component.onDestruction: player.stop()
    MediaPlayer {
        id: player
        videoOutput: output
        audioOutput: AudioOutput { id: audio }
        onMediaStatusChanged: {
            if (mediaStatus === MediaPlayer.LoadedMedia) {
                // Restore the saved position without starting playback; only
                // an explicit Watch or Watch moment starts the video.
                if (pendingResume && root.resumeAt > 0 && player.seekable) player.setPosition(root.resumeAt * 1000);
                pendingResume = false;
                root.applyRequest();
            }
            if (mediaStatus === MediaPlayer.EndOfMedia) root.playRequested = false;
        }
        onSeekableChanged: if (player.seekable) root.applyRequest()
    }
    VideoOutput { id: output; anchors.fill: parent; anchors.bottomMargin: 58 }
    ColumnLayout {
        anchors.centerIn: output
        width: Math.min(420, root.width - 48)
        spacing: 12
        CoachBusy {
            Layout.alignment: Qt.AlignHCenter
            implicitWidth: 38; implicitHeight: 38
            running: root.visible && root.loading
            visible: root.loading
        }
        Label {
            Layout.fillWidth: true
            textFormat: Text.PlainText
            text: root.failure ? root.failure : root.resolving ? "Preparing video…"
                : root.loading ? "Buffering video…" : !root.stream ? "Watch at your own pace" : ""
            color: "#dddddd"; font.family: theme.font; font.pixelSize: 14
            horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap
            visible: text !== ""
        }
        CoachAction {
            Layout.alignment: Qt.AlignHCenter
            visible: !!root.failure || (!root.stream && !root.loading)
            text: root.failure ? "Retry video" : "▶  Watch video"
            primary: true
            onClicked: { root.playRequested = true; root.requestStream(); }
        }
    }
    RowLayout {
        anchors.left: parent.left; anchors.right: parent.right; anchors.bottom: parent.bottom
        anchors.margins: 12
        spacing: 12
        CoachAction {
            text: player.playbackState === MediaPlayer.PlayingState ? "Ⅱ" : "▶"
            Accessible.name: player.playbackState === MediaPlayer.PlayingState ? "Pause video" : "Play video"
            enabled: !root.failure
            onClicked: root.toggle()
        }
        Label {
            textFormat: Text.PlainText; text: root.clock(player.position / 1000)
            color: "#dddddd"; font.family: theme.font; font.pixelSize: 12
        }
        Slider {
            id: seek
            Layout.fillWidth: true
            from: 0; to: Math.max(1, player.duration)
            value: player.position
            enabled: player.seekable
            onMoved: player.setPosition(value)
            Accessible.name: "Video position"
            background: Rectangle {
                x: seek.leftPadding; y: seek.topPadding + seek.availableHeight / 2 - 2
                width: seek.availableWidth; height: 4; radius: 2; color: "#404344"
                Rectangle { width: seek.visualPosition * parent.width; height: parent.height; radius: 2; color: theme.accent }
            }
            handle: Rectangle {
                x: seek.leftPadding + seek.visualPosition * (seek.availableWidth - width)
                y: seek.topPadding + seek.availableHeight / 2 - height / 2
                width: 12; height: 12; radius: 6; color: theme.accent
            }
        }
        Label {
            textFormat: Text.PlainText; text: root.clock(player.duration / 1000)
            color: "#dddddd"; font.family: theme.font; font.pixelSize: 12
        }
        CoachAction {
            text: audio.muted ? "Unmute" : "Mute"
            onClicked: audio.muted = !audio.muted
        }
    }
}
