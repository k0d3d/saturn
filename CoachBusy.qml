pragma ComponentBehavior: Bound
import QtQuick
import QtQuick.Controls
import qs.Commons as Commons

BusyIndicator {
    id: root
    Theme { id: theme }
    implicitWidth: 28
    implicitHeight: 28
    Accessible.name: "Loading"
    contentItem: Item {
        id: ring
        Repeater {
            model: 10
            Rectangle {
                required property int index
                width: Math.max(3, ring.width * 0.12); height: width; radius: width / 2
                x: ring.width / 2 + Math.cos(index * Math.PI / 5) * ring.width * 0.35 - width / 2
                y: ring.height / 2 + Math.sin(index * Math.PI / 5) * ring.height * 0.35 - height / 2
                color: theme.accent
                opacity: 0.2 + index * 0.08
            }
        }
        RotationAnimator on rotation {
            from: 0; to: 360
            duration: Math.max(1, Commons.Style.duration(900))
            loops: Animation.Infinite
            running: root.running && root.visible && Commons.Style.duration(900) > 0
        }
    }
}
