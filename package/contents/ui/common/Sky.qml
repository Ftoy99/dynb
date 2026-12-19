import QtQuick

// Dawn sky: deep blue top fading to lavender and a pink horizon, with a slow
// breathing sun glow below the skyline on the right.
Item {
    id: root
    Rectangle {
        anchors.fill: parent
        gradient: Gradient {
            GradientStop { position: 0.00; color: "#2643a8" }
            GradientStop { position: 0.28; color: "#4673de" }
            GradientStop { position: 0.52; color: "#8794ea" }
            GradientStop { position: 0.68; color: "#c49fe6" }
            GradientStop { position: 0.80; color: "#f2aed6" }
            GradientStop { position: 0.90; color: "#ffd2cc" }
        }
    }
    Canvas {
        id: glow
        anchors.fill: parent
        onWidthChanged: requestPaint()
        onHeightChanged: requestPaint()
        onPaint: {
            var c = getContext("2d"); c.reset();
            var x = width * 0.72, y = height * 0.88, r = height * 0.75;
            var g = c.createRadialGradient(x, y, 0, x, y, r);
            g.addColorStop(0.0, "rgba(255,226,196,0.85)");
            g.addColorStop(0.25, "rgba(255,170,205,0.45)");
            g.addColorStop(1.0, "rgba(255,150,210,0)");
            c.fillStyle = g; c.fillRect(0, 0, width, height);
        }
        SequentialAnimation on opacity {
            loops: Animation.Infinite
            NumberAnimation { to: 0.8; duration: 11000; easing.type: Easing.InOutSine }
            NumberAnimation { to: 1.0; duration: 11000; easing.type: Easing.InOutSine }
        }
    }
    function tick(dt) { }   // TODO: drive motion from the scene tick
}
