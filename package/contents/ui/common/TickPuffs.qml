import QtQuick

// Tick-driven particles: a fixed pool of Images moved from the scene's 30 Hz tick.
// Replaces QtQuick.Particles, whose animation runs at the monitor refresh rate and
// forces the whole scene to redraw 144 times a second.
//
// emit({ x, y, vx, vy, life, size, endSize, alpha, rot, vrot, src })   (pixels, seconds)
// step(dt, ax, ay, wander, friction)   ax/ay = shared acceleration (px/s^2)
// rate(key, perSecond, dt) -> how many to emit this tick (keeps the fraction)
Item {
    id: root
    property int pool: 60
    property var sources: []          // image urls; emit picks one by o.src index or at random
    property real fadeIn: 0.12        // fraction of life
    property real fadeOut: 0.3
    property var p: []
    property var acc: ({})
    property int live: 0
    function rnd() { return Math.random(); }
    function rate(key, perSec, dt) {
        var a = (acc[key] || 0) + perSec * dt, n = Math.floor(a);
        acc[key] = a - n; return n;
    }
    function emit(o) {
        if (p.length === 0) for (var k = 0; k < pool; k++) p.push({ on: false });
        for (var i = 0; i < pool; i++) {
            var q = p[i];
            if (q.on) continue;
            q.on = true; q.age = 0;
            q.x = o.x; q.y = o.y; q.vx = o.vx || 0; q.vy = o.vy || 0;
            q.life = o.life || 5; q.size = o.size || 10; q.endSize = o.endSize === undefined ? q.size : o.endSize;
            q.alpha = o.alpha === undefined ? 1 : o.alpha; q.rot = o.rot || 0; q.vrot = o.vrot || 0;
            var it = rep.itemAt(i);
            if (it) it.src = sources.length ? sources[o.src === undefined ? Math.floor(rnd() * sources.length) : o.src] : "";
            live++;
            return true;
        }
        return false;
    }
    // emit with Qt-Particles-style direction (angle deg: 0 = right, 90 = down)
    function emitDir(x, y, ang, angVar, mag, magVar, o) {
        var a = (ang + (rnd() * 2 - 1) * angVar) * Math.PI / 180, m = mag + (rnd() * 2 - 1) * magVar;
        o.x = x; o.y = y; o.vx = Math.cos(a) * m; o.vy = Math.sin(a) * m;
        return emit(o);
    }
    function clear() { for (var i = 0; i < p.length; i++) { p[i].on = false; var it = rep.itemAt(i); if (it) it.visible = false; } live = 0; }
    function step(dt, ax, ay, wander, friction) {
        if (live === 0) return;
        ax = ax || 0; ay = ay || 0; wander = wander || 0; friction = friction || 0;
        var n = 0;
        for (var i = 0; i < p.length; i++) {
            var q = p[i];
            if (!q.on) continue;
            var it = rep.itemAt(i);
            q.age += dt;
            if (q.age >= q.life) { q.on = false; if (it) it.visible = false; continue; }
            n++;
            q.vx += (ax + (rnd() * 2 - 1) * wander) * dt; q.vy += (ay + (rnd() * 2 - 1) * wander * 0.5) * dt;
            if (friction > 0) { var f = Math.max(0, 1 - friction * dt); q.vx *= f; q.vy *= f; }
            q.x += q.vx * dt; q.y += q.vy * dt; q.rot += q.vrot * dt;
            if (!it) continue;
            var u = q.age / q.life, sz = q.size + (q.endSize - q.size) * u;
            var fa = Math.min(1, u / fadeIn, (1 - u) / fadeOut);
            it.x = q.x - 32; it.y = q.y - 32; it.scale = sz / 64; it.rotation = q.rot;
            it.opacity = q.alpha * fa; it.visible = true;
        }
        live = n;
    }
    Repeater {
        id: rep
        model: root.pool
        Image {
            property url src
            source: src
            visible: false
            width: 64; height: 64; sourceSize.width: 64; sourceSize.height: 64
            smooth: true
        }
    }
}
