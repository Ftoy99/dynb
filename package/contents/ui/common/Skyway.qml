import QtQuick
import "sim.js" as Sim

// Plain concrete flyover in front of the near blocks: solid parapet, simple
// pillars, two lanes of ordinary cars (white headlights, small red tail lights).
Item {
    id: root
    property int seed: 21
    property int cars: 14
    readonly property real s: height / 1440
    readonly property real deckY: 0.768
    readonly property var colors: ["#d9dcec", "#7f8fc4", "#a87f9c", "#56608f"]
    property var traffic: Sim.createTraffic({ seed: seed, n: cars })

    Canvas {
        id: deck
        anchors.fill: parent
        renderTarget: Canvas.Image
        onWidthChanged: requestPaint()
        onHeightChanged: requestPaint()
        onPaint: {
            var c = getContext("2d"); c.reset();
            var W = width, H = height, s = root.s, y = root.deckY * H;
            // plain pillars
            c.fillStyle = "#59639a";
            for (var px = 0.06; px < 1.0; px += 0.16)
                c.fillRect(px * W - 7 * s, y + 14 * s, 14 * s, (0.87 - root.deckY) * H);
            c.fillStyle = "#6a74a8";
            for (var q = 0.06; q < 1.0; q += 0.16) c.fillRect(q * W - 10 * s, y + 12 * s, 20 * s, 5 * s);
            // solid parapet
            c.fillStyle = "#8a93bd"; c.fillRect(0, y - 5 * s, W, 5 * s);
            c.fillStyle = "#a3abd0"; c.fillRect(0, y - 5 * s, W, 1.5 * s);
            // deck slab
            c.fillStyle = "#6f79ac"; c.fillRect(0, y, W, 12 * s);
            c.fillStyle = "#555f94"; c.fillRect(0, y + 9 * s, W, 3 * s);
        }
    }
    Repeater {
        id: carRep
        model: root.cars
        Item {
            id: car
            property real len: 0.015
            property int dir: 1
            property int col: 0
            // cars drive behind the parapet: only the upper body shows above it
            y: root.deckY * root.height - 5 * root.s - height + 1 * root.s
            width: len * root.width; height: 11 * root.s
            z: -1
            Rectangle {   // lower body
                x: 0; y: parent.height * 0.4; width: parent.width; height: parent.height * 0.6
                radius: 2 * root.s; color: root.colors[car.col]
            }
            Rectangle {   // cabin
                x: car.dir > 0 ? parent.width * 0.2 : parent.width * 0.3; y: 0
                width: parent.width * 0.5; height: parent.height * 0.55; radius: 2.5 * root.s
                color: root.colors[car.col]
                Rectangle { anchors.fill: parent; anchors.margins: 1.5 * root.s; radius: 2 * root.s; color: "#2b3470"; opacity: 0.75 }
            }
            Rectangle {   // headlight
                width: 3 * root.s; height: 2.5 * root.s; radius: 1 * root.s; color: "#ffffff"
                x: car.dir > 0 ? parent.width - width : 0; y: parent.height * 0.55
            }
            Rectangle {   // tail light
                width: 2.5 * root.s; height: 2.5 * root.s; radius: 1 * root.s; color: "#d63a45"
                x: car.dir > 0 ? 0 : parent.width - width; y: parent.height * 0.55
            }
        }
    }
    function tick(dt) {
        Sim.stepTraffic(traffic, dt);
        for (var i = 0; i < traffic.cars.length; i++) {
            var c = traffic.cars[i], it = carRep.itemAt(i);
            if (!it) continue;
            it.x = c.x * width; it.len = c.len; it.dir = c.lane === 0 ? 1 : -1; it.col = c.col;
        }
    }
}
