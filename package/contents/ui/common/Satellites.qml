import QtQuick
import "sim.js" as Sim

// Satellite train crossing the high sky; laser messages hop along the chain.
Item {
    id: root
    property int seed: 31
    property int n: 14
    property real yMin: 0.06
    property real yMax: 0.3
    readonly property real s: height / 1440
    property var sim: Sim.createSatTrain({ seed: seed, n: n, yMin: yMin, yMax: yMax })
    readonly property var laserColors: ["#ff5fc4", "#5ff4ff"]

    Repeater {
        id: links
        model: root.n - 1
        Item {
            id: link
            property real on: 0
            property color col: root.laserColors[0]
            visible: on > 0.01
            opacity: on
            transformOrigin: Item.Left
            height: 1
            Rectangle { y: -3 * root.s; width: parent.width; height: 6 * root.s; radius: height / 2; color: link.col; opacity: 0.25 }
            Rectangle { y: -0.75 * root.s; width: parent.width; height: 1.5 * root.s; color: Qt.lighter(link.col, 1.4) }
        }
    }
    Repeater {
        id: sats
        model: root.n
        Item {
            property real glint: 0
            Rectangle { x: -1.6 * root.s; y: -1.6 * root.s; width: 3.2 * root.s; height: width; radius: width / 2; color: "#f4f6ff"; opacity: 0.9 }
            Rectangle {
                width: (4 + 12 * parent.glint) * root.s; height: width; radius: width / 2
                x: -width / 2; y: -height / 2
                color: "#ffffff"; opacity: 0.5 * parent.glint
            }
        }
    }

    function tick(dt) {
        Sim.stepSatTrain(sim, dt);
        var W = width, H = height, i;
        for (i = 0; i < n; i++) {
            var it = sats.itemAt(i), sat = sim.sats[i];
            if (!it) continue;
            it.visible = sim.active && sat.x > -0.02 && sat.x < 1.02;
            if (!it.visible) continue;
            it.x = sat.x * W; it.y = sat.y * H; it.glint = sat.glint;
        }
        for (i = 0; i < n - 1; i++) {
            var l = links.itemAt(i), d = sim.links[i];
            if (!l) continue;
            l.on = sim.active ? d.on : 0;
            if (l.on <= 0.01) continue;
            var a = sim.sats[i], b = sim.sats[i + 1];
            var x1 = a.x * W, y1 = a.y * H, x2 = b.x * W, y2 = b.y * H;
            l.x = x1; l.y = y1;
            l.width = Math.sqrt((x2 - x1) * (x2 - x1) + (y2 - y1) * (y2 - y1));
            l.rotation = Math.atan2(y2 - y1, x2 - x1) * 180 / Math.PI;
            l.col = laserColors[d.color];
        }
    }
}
