import QtQuick
import QtQuick.Shapes

// Visible wind: anime-style white wind lines (some curl into a loop) drifting
// across the lower half, plus a soft gust front that sweeps over the screen
// when a gust starts. Streaks are static curves that only move and fade, so
// the per-frame cost is a handful of item moves.
Item {
    id: root
    property real wind: 0.3
    property bool enableFront: false   // gust sweep band (off: calm default)
    property int pool: 8
    property real yMin: 0.40
    property real yMax: 0.97
    readonly property real s: height / 1440
    property var st: []
    property double rs: 9
    property real base: 0.3        // slow average of wind
    property real gust: 0          // smoothed gust level 0..1
    property real frontX: -1       // gust front position (fraction of width), <0 = idle
    property real frontA: 0
    property real spawnAcc: 0
    property real cool: 0

    function rnd() { rs = (rs * 16807) % 2147483647; return (rs - 1) / 2147483646; }

    // wavy line of length L with an optional curl at the end (all in px)
    function mkPath(L, a, curl) {
        var h = a * 2.2 + (curl ? L * 0.05 : 0), p = "M 0 " + h;
        var y1 = h - a, y2 = h + a * 0.8;
        p += " C " + (L * 0.25) + " " + y1 + " " + (L * 0.5) + " " + y2 + " " + (L * 0.75) + " " + (h - a * 0.2);
        if (!curl) return p + " S " + (L * 0.92) + " " + (h + a * 0.5) + " " + L + " " + h;
        var r = L * 0.06;
        p += " C " + (L * 0.85) + " " + (h - a * 0.5) + " " + (L - r * 0.2) + " " + (h - a * 0.2) + " " + L + " " + h;
        p += " C " + (L + r * 1.8) + " " + (h + r * 0.1) + " " + (L + r * 1.6) + " " + (h - r * 2.6) + " " + (L + r * 0.2) + " " + (h - r * 2.2);
        p += " C " + (L - r * 1.0) + " " + (h - r * 1.9) + " " + (L - r * 0.8) + " " + (h - r * 0.3) + " " + (L + r * 0.5) + " " + (h - r * 0.2);
        return p;
    }

    // soft gust front: a tilted band with a horizontal white gradient
    Rectangle {
        id: front
        visible: root.frontX > -0.5
        width: root.width * 0.16; height: root.height * 1.5
        y: -root.height * 0.2
        x: root.frontX * (root.width * 1.4) - root.width * 0.2
        rotation: 14; transformOrigin: Item.Center
        opacity: root.frontA * 0.07
        gradient: Gradient {
            orientation: Gradient.Horizontal
            GradientStop { position: 0.0; color: "#00ffffff" }
            GradientStop { position: 0.7; color: "#ccffffff" }
            GradientStop { position: 1.0; color: "#00ffffff" }
        }
    }

    Repeater {
        id: rep
        model: root.pool
        Shape {
            id: sh
            property string d: ""
            visible: false
            width: 10; height: 10
            preferredRendererType: Shape.CurveRenderer
            ShapePath {
                strokeColor: "#ffffff"; strokeWidth: 2.2 * root.s; fillColor: "transparent"; capStyle: ShapePath.RoundCap
                PathSvg { path: sh.d }
            }
        }
    }

    function spawn(i, w, xs) {
        var a = st[i], it = rep.itemAt(i);
        var L = (0.07 + rnd() * 0.12) * width;
        var A = (3 + rnd() * 7) * s;
        var curl = rnd() < 0.4;
        a.on = true; a.age = 0; a.life = 2.2 + rnd() * 1.4 - 0.5 * gust;
        a.x = xs; a.y = yMin + rnd() * (yMax - yMin);
        a.v = (0.06 + 0.2 * w + 0.16 * gust) * (0.85 + rnd() * 0.3);
        a.peak = 0.18 + 0.17 * gust;
        it.d = mkPath(L, A, curl);
        it.width = L * 1.4; it.height = A * 4 + L * 0.2;
    }

    function tick(dt) {
        if (st.length === 0) for (var k = 0; k < pool; k++) st.push({ on: false, age: 0, life: 1, x: 0, y: 0, v: 0, peak: 0 });
        var w = Math.max(0, wind);
        var prev = base;
        base += (w - base) * Math.min(1, dt * 0.35);
        var rise = w - base;
        gust += (Math.max(0, Math.min(1, (w - 0.4) / 0.8)) - gust) * Math.min(1, dt * 3);
        // gust start: wind climbing fast above its slow average
        cool -= dt;
        if (enableFront && frontX < 0 && cool <= 0 && rise > 0.12 && w > 0.5) {
            frontX = 0; frontA = 1; cool = 8;
            for (var j = 0; j < pool; j++) if (!st[j].on && rnd() < 0.35) spawn(j, w, -0.1 + rnd() * 0.5);
        }
        if (frontX >= 0) {
            frontX += dt * (0.16 + 0.1 * gust);
            frontA = Math.min(1, (1 - frontX / 1.0) * 2.2) * Math.min(1, 0.4 + gust * 2);
            if (frontX > 1) { frontX = -1; frontA = 0; }
        }
        // ambient streaks: few in calm, many in a gust
        spawnAcc += dt * (0.12 + 0.3 * w + 2.2 * gust);
        for (var i = 0; i < pool; i++) {
            var a = st[i], it = rep.itemAt(i);
            if (!it) continue;
            if (!a.on) {
                it.visible = false;
                if (spawnAcc >= 1) { spawnAcc -= 1; spawn(i, w, -0.15 + rnd() * 0.8); }
                else continue;
            }
            a.age += dt; a.x += a.v * dt;
            if (a.age > a.life) { a.on = false; it.visible = false; continue; }
            var f = a.age / a.life;
            it.visible = true;
            it.x = a.x * width; it.y = a.y * height;
            it.opacity = Math.sin(Math.PI * f) * a.peak;
        }
        if (spawnAcc > 3) spawnAcc = 3;
    }
}
