import QtQuick
import QtQuick.Particles

// Far-off nuclear plant: two hyperboloid cooling towers, containment dome and a
// striped stack, with slow steam plumes leaning in the wind and red aviation lights.
Item {
    id: root
    property real wind: 0.3
    property real speedMul: 1
    property real baseY: 0.87
    readonly property real s: height / 1440
    readonly property var towers: [{ x: 0.8, h: 0.36, bw: 0.07 }, { x: 0.858, h: 0.315, bw: 0.06 }]

    Canvas {
        id: cv
        anchors.fill: parent
        renderTarget: Canvas.Image
        onWidthChanged: requestPaint()
        onHeightChanged: requestPaint()
        onPaint: {
            var c = getContext("2d"); c.reset();
            var W = width, H = height, s = root.s, by = root.baseY * H;
            // containment dome + turbine hall
            var dx = 0.91 * W, dr = 0.032 * H;
            c.fillStyle = "#a6a9e8";
            c.fillRect(dx - dr, by - 0.19 * H, 2 * dr, 0.19 * H);
            c.beginPath(); c.arc(dx, by - 0.19 * H, dr, Math.PI, 0); c.fill();
            c.fillStyle = "rgba(255,190,230,0.5)"; c.fillRect(dx + dr - 3 * s, by - 0.19 * H, 3 * s, 0.19 * H);
            c.fillStyle = "#9da2e2"; c.fillRect(dx + dr, by - 0.1 * H, 0.05 * W, 0.1 * H);
            // stack
            var sx = 0.945 * W - 1.5 * s, sh = 0.4 * H;
            for (var k = 0; k < 8; k++) {
                c.fillStyle = k % 2 === 0 ? "#b8b6ee" : "#e69bc8";
                c.fillRect(sx, by - sh + k * 0.0125 * H, 9 * s, 0.0125 * H);
            }
            c.fillStyle = "#b8b6ee"; c.fillRect(sx, by - sh + 0.1 * H, 9 * s, sh - 0.1 * H);
            // cooling towers
            for (var i = 0; i < root.towers.length; i++) {
                var t = root.towers[i], cx = t.x * W, h = t.h * H, bw = t.bw * H, tw = bw * 0.64, ty = by - h;
                var g = c.createLinearGradient(cx - bw, 0, cx + bw, 0);
                g.addColorStop(0, "#959de2"); g.addColorStop(0.6, "#b9b7f0"); g.addColorStop(0.9, "#f4bde6"); g.addColorStop(1, "#ffd0ee");
                c.fillStyle = g;
                c.beginPath();
                c.moveTo(cx - bw, by);
                c.quadraticCurveTo(cx - bw * 0.42, by - h * 0.62, cx - tw, ty);
                c.lineTo(cx + tw, ty);
                c.quadraticCurveTo(cx + bw * 0.42, by - h * 0.62, cx + bw, by);
                c.closePath(); c.fill();
                c.fillStyle = "#8a90d6"; c.fillRect(cx - tw, ty, 2 * tw, 3 * s);
                c.fillStyle = "rgba(255,205,235,0.9)"; c.fillRect(cx + tw - 2 * s, ty, 2 * s, 3 * s);
                c.fillStyle = "rgba(120,125,200,0.35)";
                c.fillRect(cx - tw * 0.95, ty + 0.03 * H, 2 * tw * 0.95, 1.5 * s);
            }
            // sunrise haze: fades the base into the skyline colour
            var hz = c.createLinearGradient(0, by - 0.4 * H, 0, by);
            hz.addColorStop(0, "rgba(220,190,240,0)"); hz.addColorStop(1, "rgba(214,172,226,0.7)");
            c.fillStyle = hz; c.fillRect(0.7 * W, by - 0.4 * H, 0.3 * W, 0.4 * H);
        }
    }
    property bool plume: true
    ParticleSystem { id: ps; running: root.visible && root.plume }
    ImageParticle {
        system: ps
        source: "../../images/puff_soft.svg"
        color: "#cfc8e6"; alpha: 0.08; colorVariation: 0.02
        entryEffect: ImageParticle.Fade
    }
    Gravity { system: ps; angle: 0; magnitude: (0.8 + 3 * root.wind) * root.s }
    Wander { system: ps; xVariance: 20 * root.s; pace: 4 * root.s }
    Repeater {
        model: root.towers.length
        Emitter {
            readonly property var t: root.towers[index]
            system: ps
            enabled: root.visible && root.plume
            x: t.x * root.width - width / 2; y: (root.baseY - t.h) * root.height - 4 * root.s
            width: t.bw * root.height * 1.1; height: 4 * root.s
            emitRate: 2.2 * root.speedMul; lifeSpan: 18000; lifeSpanVariation: 3000
            size: 46 * root.s; endSize: 110 * root.s; sizeVariation: 10 * root.s
            velocity: AngleDirection { angle: 270; angleVariation: 10; magnitude: 7 * root.s; magnitudeVariation: 2 * root.s }
        }
    }
    Repeater {   // aviation lights
        model: root.towers.length + 1
        Rectangle {
            readonly property bool stack: index === root.towers.length
            x: (stack ? 0.945 * root.width + 3 * root.s : root.towers[index].x * root.width) - width / 2
            y: (stack ? root.baseY - 0.4 : root.baseY - root.towers[index].h) * root.height - height
            width: 5 * root.s; height: width; radius: width / 2; color: "#ff3d6a"
            SequentialAnimation on opacity {
                loops: Animation.Infinite
                PauseAnimation { duration: 300 * index }
                NumberAnimation { to: 1; duration: 150 }
                PauseAnimation { duration: 700 }
                NumberAnimation { to: 0.15; duration: 500 }
                PauseAnimation { duration: 900 }
            }
        }
    }
    function tick(dt) { }   // TODO: drive motion from the scene tick
}
