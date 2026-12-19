import QtQuick
import "sim.js" as Sim

// Painterly cloud band: hundreds of jagged brush dabs painted once into a
// canvas twice the screen width, then drifted sideways in a seamless loop.
// Only the paint is CPU work; the drift is a GPU translate.
Item {
    id: root
    property int seed: 1
    property real period: 400          // seconds for one full loop
    property real speedMul: 1
    property real yMin: 0.04
    property real yMax: 0.55
    property int clusters: 12
    property real alphaMul: 1.0
    property real dabScale: 1.0
    property var light: ["#ffe3f3", "#ffc4e6", "#f7a6dc", "#d9c8ff"]
    property var mid: ["#ff6fb8", "#e45aa8", "#b9a2f2", "#8ec0ff", "#c47ee0"]
    property var dark: ["#3f5ac6", "#5a6fd8", "#7b7fe0", "#4c4fb0", "#6a5ac0"]

    Canvas {
        id: cv
        width: root.width * 2
        height: root.height
        renderTarget: Canvas.Image
        onPaint: root.paintClouds(getContext("2d"))
        NumberAnimation on x {
            id: drift
            from: 0; to: -root.width
            duration: Math.max(1000, root.period * 1000 / Math.max(0.05, root.speedMul))
            loops: Animation.Infinite
            running: root.width > 0 && root.visible
        }
    }
    onWidthChanged: { cv.requestPaint(); drift.restart() }
    onHeightChanged: cv.requestPaint()

    function dab(c, x, y, w, h, ang, col, a, r) {
        c.save();
        c.translate(x, y); c.rotate(ang);
        c.globalAlpha = a; c.fillStyle = col;
        c.beginPath();
        c.moveTo(-w / 2 + r() * w * 0.15, -h / 2);
        c.lineTo(w / 2, -h / 2 + r() * h * 0.4);
        c.lineTo(w / 2 - r() * w * 0.2, h / 2);
        c.lineTo(-w / 2 - r() * w * 0.1, h / 2 - r() * h * 0.3);
        c.closePath(); c.fill();
        c.restore();
    }
    function pick(arr, r) { return arr[Math.floor(r() * arr.length) % arr.length]; }
    function paintClouds(c) {
        c.reset();
        var W = root.width, H = root.height;
        if (W <= 0 || H <= 0) return;
        var s = H / 1440 * root.dabScale, r = Sim.makeRng(root.seed);
        for (var k = 0; k < root.clusters; k++) {
            var cx = r() * W, cy = (root.yMin + r() * (root.yMax - root.yMin)) * H;
            var cw = (220 + r() * 620) * s, ch = (40 + r() * 140) * s;
            var n = 40 + Math.floor(r() * 60);
            for (var i = 0; i < n; i++) {
                var gx = (r() + r() + r() - 1.5) / 1.5, gy = (r() + r() + r() - 1.5) / 1.5;
                var x = cx + gx * cw, y = cy + gy * ch;
                var rel = gy;                       // -1 top .. +1 bottom of the cloud
                var col = rel < -0.25 ? pick(root.light, r) : (rel < 0.35 ? pick(root.mid, r) : pick(root.dark, r));
                if (r() < 0.12) col = pick(root.mid, r);
                var w = (40 + r() * 170) * s * (1 - Math.abs(gx) * 0.45);
                var h = (6 + r() * 26) * s;
                var ang = (r() - 0.5) * 0.35 - 0.06;
                var a = (0.35 + r() * 0.5) * root.alphaMul;
                for (var off = -1; off <= 1; off++) {
                    var xx = x + off * W;
                    if (xx > -w && xx < 2 * W + w) root.dab(c, xx, y, w, h, ang, col, a, r);
                }
            }
        }
        // wind streaks
        for (var j = 0; j < 10; j++) {
            var sx = r() * W, sy = (root.yMin + r() * (root.yMax - root.yMin)) * H;
            var sc = pick(root.mid, r), sw = (200 + r() * 400) * s;
            for (var o2 = 0; o2 <= 1; o2++)
                root.dab(c, sx + o2 * W, sy, sw, 3 * s, -0.05 - r() * 0.08, sc, 0.35 * root.alphaMul, r);
        }
    }
    function tick(dt) { }   // TODO: drive motion from the scene tick
}
