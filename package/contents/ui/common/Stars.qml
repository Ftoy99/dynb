import QtQuick
import "sim.js" as Sim

// Static star field (painted once) plus a few twinkling stars.
Item {
    id: root
    property int seed: 21
    property int count: 260
    property int twinkles: 36
    readonly property real s: height / 1440
    Canvas {
        anchors.fill: parent
        renderTarget: Canvas.Image
        onWidthChanged: requestPaint()
        onHeightChanged: requestPaint()
        onPaint: {
            var c = getContext("2d"); c.reset();
            var r = Sim.makeRng(root.seed);
            for (var i = 0; i < root.count; i++) {
                var y = Math.pow(r(), 1.6) * height * 0.62, x = r() * width;
                c.globalAlpha = (0.25 + r() * 0.6) * (1 - y / (height * 0.65));
                c.fillStyle = r() < 0.15 ? "#ffd6f0" : "#ffffff";
                var d = (0.8 + r() * 1.8) * root.s;
                c.fillRect(x, y, d, d);
            }
        }
    }
    Repeater {
        model: root.twinkles
        Rectangle {
            readonly property var r: Sim.makeRng(root.seed * 97 + index)
            x: r() * root.width
            y: Math.pow(r(), 1.5) * root.height * 0.5
            width: (2 + r() * 3) * root.s; height: width; radius: width / 2
            color: index % 5 === 0 ? "#ffc8ec" : "#ffffff"
            opacity: 0.2
            SequentialAnimation on opacity {
                loops: Animation.Infinite
                PauseAnimation { duration: 500 + index * 337 % 4000 }
                NumberAnimation { to: 1.0; duration: 900 + index * 53 % 900; easing.type: Easing.InOutSine }
                NumberAnimation { to: 0.15; duration: 1400 + index * 71 % 1600; easing.type: Easing.InOutSine }
            }
        }
    }
    function tick(dt) { }   // TODO: drive motion from the scene tick
}
