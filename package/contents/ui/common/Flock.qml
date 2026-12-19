import QtQuick
import "sim.js" as Sim

// One flock of birds (boids). Silhouettes with flapping wings.
Item {
    id: root
    property int seed: 51
    property int n: 18
    property real yMin: 0.12
    property real yMax: 0.55
    property real speed: 0.045
    property real birdSize: 9
    property bool startActive: true
    property color tint: "#1d2356"
    readonly property real s: height / 1440
    property var sim: Sim.createFlock({ seed: seed, n: n, yMin: yMin, yMax: yMax, speed: speed,
                                         aspect: width > 0 && height > 0 ? width / height : 16 / 9,
                                         startActive: startActive })
    onWidthChanged: if (height > 0) sim.aspect = width / height
    onHeightChanged: if (height > 0) sim.aspect = width / height

    Repeater {
        id: birds
        model: root.n
        Item {
            id: bird
            property real flap: 0
            property real sz: root.birdSize * root.s
            width: 1; height: 1
            Rectangle {
                x: -bird.sz; y: 0; width: bird.sz; height: Math.max(1.2, bird.sz * 0.2); radius: height / 2
                color: root.tint; transformOrigin: Item.Right; rotation: 18 + 32 * bird.flap
            }
            Rectangle {
                x: 0; y: 0; width: bird.sz; height: Math.max(1.2, bird.sz * 0.2); radius: height / 2
                color: root.tint; transformOrigin: Item.Left; rotation: -18 - 32 * bird.flap
            }
            Rectangle { x: -bird.sz * 0.12; y: -bird.sz * 0.05; width: bird.sz * 0.24; height: bird.sz * 0.3; radius: width / 2; color: root.tint }
        }
    }

    function tick(dt) {
        Sim.stepFlock(sim, dt);
        var W = width, H = height, b = sim.birds;
        for (var i = 0; i < n; i++) {
            var it = birds.itemAt(i);
            if (!it) continue;
            var p = b[i];
            it.visible = sim.active && p !== undefined && p.x > -0.05 && p.x < 1.05;
            if (!it.visible) continue;
            it.x = p.x * W; it.y = p.y * H;
            it.flap = Math.sin(p.phase);
            it.scale = p.size;
            it.rotation = Math.max(-25, Math.min(25, Math.atan2(p.vy / sim.aspect, Math.abs(p.vx)) * 57.3 * (p.vx < 0 ? -1 : 1)));
        }
    }
}
