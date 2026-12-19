import QtQuick
import "sim.js" as Sim

// Cherry tree built as a branch hierarchy. Each tick does forward kinematics:
// every branch sways with the wind (more toward the tips, gusts bend it) and
// with its own small oscillation; blossom clusters ride on the branch ends.
Item {
    id: root
    property int seed: 77
    property real baseX: 0.05          // trunk base, fraction of width
    property real baseY: 0.905         // trunk base, fraction of height
    property real size: 1.0            // overall scale (height units)
    property real wind: 0.3
    property real t: 0
    property real gx: 0                // smoothed gust level 0..1
    property real flutter: 0           // gust energy that decays slowly after the gust
    property var phs: []               // accumulated oscillation phases
    readonly property real s: height / 1440
    property var br: []                // {p, rel, len, th, d, ph, fr, amp}
    property var tips: []              // branch indices that carry a blossom cluster
    property var perchIdx: []          // mid-depth branches birds can sit on
    property var perches: []           // live perch points {x, y} as fractions of width/height
    readonly property var cols: ["#ffb3dc", "#ff8fca", "#f472b6", "#ffd1ea", "#e85aa8", "#c86bd8"]

    function build() {
        var r = Sim.makeRng(seed), B = [], T = [];
        function grow(parent, rel, len, th, d) {
            var i = B.length;
            B.push({ p: parent, rel: rel, len: len, th: th, d: d, ph: r() * 6.28, fr: 0.6 + r() * 0.7, amp: 0.4 + r() * 0.6 });
            if (d >= 4 || len < 0.022) { T.push(i); return; }
            var kids = d === 0 ? 3 : (r() < 0.65 ? 2 : 3);
            for (var k = 0; k < kids; k++) {
                var spread = kids === 2 ? (k ? 1 : -1) * (18 + r() * 18) : (k - 1) * (26 + r() * 12);
                grow(i, spread + (r() - 0.5) * 8 + (d === 0 ? 6 : 0), len * (0.66 + r() * 0.14), th * 0.62, d + 1);
            }
            if (d >= 2 && r() < 0.45) T.push(i);
        }
        grow(-1, 5, 0.15 * size, 0.019 * size, 0);
        // rest pose (height units) to pick perches right of the trunk, on screen
        var RA = [], RX = [], PI = [], c = [];
        for (var m = 0; m < B.length; m++) {
            var pa = B[m].p < 0 ? 0 : RA[B[m].p], px = B[m].p < 0 ? 0 : RX[B[m].p];
            RA.push(pa + B[m].rel);
            var mid = px + 0.55 * B[m].len * Math.sin(RA[m] * Math.PI / 180);
            RX.push(px + B[m].len * Math.sin(RA[m] * Math.PI / 180));
            var aa = Math.abs(RA[m]);
            if ((B[m].d === 2 || B[m].d === 3) && mid > 0.03 && aa > 25 && aa < 110 && B[m].len > 0.025) c.push(m);
        }
        for (var cc = 0; cc < c.length && PI.length < 4; cc += Math.max(1, Math.floor(c.length / 4))) PI.push(c[cc]);
        br = B; tips = T; perchIdx = PI;
    }
    Component.onCompleted: build()

    Repeater {
        id: limbs
        model: root.br.length
        Rectangle {
            property var b: root.br[index]
            width: Math.max(1.5, b.th * root.height)
            height: b.len * root.height + width * 0.4
            radius: width / 2
            antialiasing: true
            color: "#241a3e"
            transformOrigin: Item.Bottom
            Rectangle {          // sunrise rim on the right side
                x: parent.width * 0.62; width: parent.width * 0.28; height: parent.height; radius: width / 2
                color: "#ff8cc6"; opacity: 0.35
            }
        }
    }
    Repeater {
        id: blooms
        model: root.tips.length
        Item {
            id: bloom
            property real rad: (0.035 + 0.025 * (root.br[root.tips[index]].d >= 4 ? 1 : 1.3)) * root.height * root.size
            width: 1; height: 1
            Canvas {
                id: cv
                x: -width / 2; y: -height / 2
                width: bloom.rad * 2.4; height: bloom.rad * 2
                renderTarget: Canvas.Image
                onWidthChanged: requestPaint()
                onPaint: {
                    var c = getContext("2d"); c.reset();
                    var r = Sim.makeRng(root.seed * 31 + index * 7 + 1), s = root.s, R = bloom.rad;
                    var cx = width / 2, cy = height / 2;
                    for (var i = 0; i < 120; i++) {
                        var a = r() * 6.283, d = Math.sqrt(r()) * R;
                        var x = cx + Math.cos(a) * d * 1.15, y = cy + Math.sin(a) * d * 0.8;
                        var top = (y - cy) / R;
                        c.globalAlpha = 0.5 + r() * 0.45;
                        c.fillStyle = top < -0.25 ? root.cols[Math.floor(r() * 2) * 3] : root.cols[Math.floor(r() * root.cols.length)];
                        var sz = (4 + r() * 9) * s;
                        c.beginPath(); c.ellipse(x - sz / 2, y - sz / 2, sz, sz * 0.8); c.fill();
                    }
                }
            }
        }
    }

    // forward kinematics: angles in degrees from vertical, clockwise positive
    function tick(dt) {
        t += dt;
        var B = br, n = B.length, H = height, W = width;
        if (!n) return;
        var gt = Math.max(0, Math.min(1, (wind - 0.4) / 0.8));
        gx += (gt - gx) * Math.min(1, dt * 1.5);
        flutter = Math.max(gx, flutter * Math.exp(-dt / 2.6));
        if (phs.length !== n) { phs = []; for (var q = 0; q < n; q++) phs.push(B[q].ph); }
        var ang = new Array(n), ex = new Array(n), ey = new Array(n), sx = new Array(n), sy = new Array(n);
        var spd = 1.8 * (1 + 0.35 * flutter);
        for (var i = 0; i < n; i++) {
            var b = B[i];
            phs[i] += dt * b.fr * spd;
            var sway = (wind * 1.5 + gx * 3) * (b.d * 0.8 + 0.25)
                     + b.amp * (0.5 + wind + 0.9 * flutter) * Math.sin(phs[i]) * (0.4 + b.d * 0.55);
            var bx, by, pa;
            if (b.p < 0) { bx = baseX * W; by = baseY * H; pa = 0; }
            else { bx = ex[b.p]; by = ey[b.p]; pa = ang[b.p]; }
            var a = pa + b.rel + sway;
            ang[i] = a; sx[i] = bx; sy[i] = by;
            var rad = a * Math.PI / 180, L = b.len * H;
            ex[i] = bx + L * Math.sin(rad); ey[i] = by - L * Math.cos(rad);
            var it = limbs.itemAt(i);
            if (it) { it.x = bx - it.width / 2; it.y = by - it.height; it.rotation = a; }
        }
        var P = [];
        for (var pi = 0; pi < perchIdx.length; pi++) {
            var m2 = perchIdx[pi];
            P.push({ x: (sx[m2] + 0.55 * (ex[m2] - sx[m2])) / W, y: (sy[m2] + 0.55 * (ey[m2] - sy[m2]) - 0.5 * B[m2].th * H) / H });
        }
        perches = P;
        for (var k = 0; k < tips.length; k++) {
            var bl = blooms.itemAt(k), j = tips[k];
            if (!bl) continue;
            bl.x = ex[j]; bl.y = ey[j];
            bl.rotation = (ang[j] - B[j].rel) * 0.35;
            bl.scale = 1 + (0.03 * wind + 0.02 * flutter) * Math.sin(phs[j] * 2.5);
            bl.rotation += 2.5 * flutter * Math.sin(phs[j] * 1.7 + 1);
        }
    }
}
