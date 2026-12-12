pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls

TextField {
    id: root
    Theme { id: theme }
    implicitHeight: 46
    leftPadding: 14
    rightPadding: 14
    color: theme.text
    placeholderTextColor: theme.muted
    selectionColor: theme.accent
    selectedTextColor: theme.background
    font.family: theme.font
    font.pixelSize: 14
    selectByMouse: true
    background: Rectangle {
        radius: 9
        color: theme.surface
        border.width: root.activeFocus ? 2 : 1
        border.color: root.activeFocus ? theme.accent : theme.border
    }
}
