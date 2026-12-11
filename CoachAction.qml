pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls

AbstractButton {
    id: root
    property bool primary: false
    property bool quiet: false
    Theme { id: theme }
    implicitHeight: 36
    implicitWidth: label.implicitWidth + 26
    padding: 12
    hoverEnabled: true
    // Tab reaches every action, but a mouse click must not leave a focus ring
    // on a control that is no longer the active one.
    focusPolicy: Qt.TabFocus
    Accessible.name: text
    background: Rectangle {
        radius: 8
        color: root.down ? theme.raised : root.primary ? theme.accent
            : root.hovered ? theme.hover : root.quiet ? "transparent" : theme.surface
        border.width: root.activeFocus ? 2 : root.quiet || root.primary ? 0 : 1
        border.color: root.activeFocus ? theme.accent : theme.border
        opacity: root.enabled ? 1 : 0.4
    }
    contentItem: Label {
        id: label
        textFormat: Text.PlainText
        text: root.text
        font.family: theme.font
        font.pixelSize: 13
        font.weight: Font.Medium
        color: root.primary && !root.down ? theme.background : theme.text
        opacity: root.enabled ? 1 : 0.45
        horizontalAlignment: Text.AlignHCenter
        verticalAlignment: Text.AlignVCenter
    }
}
