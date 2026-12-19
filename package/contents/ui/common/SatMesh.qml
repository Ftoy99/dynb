import QtQuick
import "sim.js" as Sim

// Satellite constellation along the top edge: faint laser mesh between nearest
// neighbours, bright pulses where a message is routed hop by hop, and now and
// then a ground uplink beam from the radio tower.
Item {
    id: root
    property int seed: 9
    property int n: 26
    property real groundX: 0.335
    property real groundY: 0.31
    readonly property real s: height / 1440
    property var sim: Sim.createSatMesh({ seed: seed, n: n, aspect: width > 0 && height > 0 ? width / height : 16 / 9,
                                          ground: { x: groundX, y: groundY } })
    readonly property var laserColors: ["#ff5fc4", "#5ff4ff"]

    Repeater {
        id: links
        model: root.sim.maxLinks
        Item {
            id: link
            property real on: 0
            property real hot: 0
            property color col: root.laserColors[0]
            visible: on > 0.01 || hot > 0.01
            transformOrigin: Item.Left
            height: 1
            // idle mesh: thin pale line
            Rectangle { y: -0.5 * root.s; width: parent.width; height: Math.max(1, 1 * root.s); color: "#e4eaff"; opacity: 0.3 * link.on }
            // active laser: glow + core
            Rectangle { y: -3.5 * root.s; width: parent.width; height: 7 * root.s; radius: height / 2; color: link.col; opacity: 0.3 * link.hot }
            Rectangle { y: -1 * root.s; width: parent.width; height: 2 * root.s; color: Qt.lighter(link.col, 1.35); opacity: link.hot }
        }
    }
    Item {
        id: uplink
        property real on: 0
        property color col: root.laserColors[0]
        visible: on > 0.01
        transformOrigin: Item.Left
        Rectangle { y: -3 * root.s; width: parent.width; height: 6 * root.s; radius: height / 2; color: uplink.col; opacity: 0.25 * uplink.on }
        Rectangle { y: -0.75 * root.s; width: parent.width; height: 1.5 * root.s; color: Qt.lighter(uplink.col, 1.4); opacity: uplink.on }
    }
    Repeater {
        id: sats
        model: root.n
        Item {
            property real glint: 0
            Rectangle { x: -4 * root.s; y: -0.6 * root.s; width: 8 * root.s; height: 1.2 * root.s; color: "#c9d4ff"; opacity: 0.6 }  // panel
            Rectangle { x: -1.7 * root.s; y: -1.7 * root.s; width: 4.2 * root.s; height: width; radius: width / 2; color: "#ffffff"; opacity: 1 }
            Rectangle {
                width: (5 + 14 * parent.glint) * root.s; height: width; radius: width / 2
                x: -width / 2; y: -height / 2
                color: "#ffffff"; opacity: 0.55 * parent.glint
            }
        }
    }

    function place(l, x1, y1, x2, y2) {
        l.x = x1; l.y = y1;
        l.width = Math.sqrt((x2 - x1) * (x2 - x1) + (y2 - y1) * (y2 - y1));
        l.rotation = Math.atan2(y2 - y1, x2 - x1) * 180 / Math.PI;
    }
    function tick(dt) {
        Sim.stepSatMesh(sim, dt);
        var W = width, H = height, i, ss = sim.sats;
        for (i = 0; i < n; i++) {
            var it = sats.itemAt(i), p = ss[i];
            if (!it) continue;
            it.x = p.x * W; it.y = p.y * H; it.glint = p.glint;
        }
        for (i = 0; i < sim.maxLinks; i++) {
            var l = links.itemAt(i), d = sim.slots[i];
            if (!l) continue;
            if (d.a < 0) { l.on = 0; l.hot = 0; continue; }
            l.on = d.on; l.hot = d.hot;
            if (l.on <= 0.01 && l.hot <= 0.01) continue;
            var a = ss[d.a], b = ss[d.b];
            place(l, a.x * W, a.y * H, b.x * W, b.y * H);
            l.col = laserColors[d.color];
        }
        var u = sim.uplink;
        uplink.on = u.on;
        if (u.on > 0.01 && u.sat >= 0) {
            place(uplink, groundX * W, groundY * H, ss[u.sat].x * W, ss[u.sat].y * H);
            uplink.col = laserColors[u.color];
        }
    }
}
