import QtQuick
import QtQuick.Particles
import "sim.js" as Sim
// Skyline: hazy far layer (varied silhouettes) with a lattice radio tower, and a
// mixed near city: office + glass towers, apartment blocks (balconies, AC, water
// tanks, solar heaters), old pitched-roof houses, an art-deco stepped tower, a
// construction site with a turning crane, and a drone-pad tower with chasing lights.
// Static parts are painted once; only window lights, crane, sign colours, pad
// lights, the train and steam move.
Item {
    id: root
    property int seed: 11
    property real speedMul: 1
    readonly property real s: height / 1440
    readonly property real baseY: 0.87      // skyline base (hidden behind the railing)
    readonly property real viaY: 0.818      // viaduct deck top
    property var near: []
    property var spots: []
    property var vents: []
    property var bridges: []
    property var signs: []
    property var pads: []
    property var crane: null
    property var rng: Sim.makeRng(seed * 7 + 1)
    property var train: Sim.createTrain({ seed: seed + 5 })
    property real windowRate: 1.2           // toggles per second, whole city
    property real hue: 0                    // neon sign colour cycle
    property real pulse: 0                  // drone pad chase lights
    NumberAnimation on pulse { from: 0; to: 1; duration: 1800; loops: Animation.Infinite; running: root.visible }

    // window grid of one zone (fractions of the scene); used for painting and light spots
    function winGrid(z) {
        var W = width, H = height;
        var gx = (z.cw || 11) * s / W, gy = (z.ch || 16) * s / H;
        var ww = (z.ww || 4) * s / W, wh = (z.wh || 6) * s / H;
        var cols = Math.max(1, Math.floor((z.w - 0.006) / gx)), lim = Math.min(viaY - 0.01, z.y1 || 9);
        var out = [];
        for (var yy = z.y0; yy < lim; yy += gy)
            for (var c = 0; c < cols; c++)
                out.push({ x: z.x + 0.004 + c * gx, y: yy, w: ww, h: wh });
        return out;
    }

    function mk(t, x, r) {
        var o = { x: x, kind: t, roof: r(), zones: [] }, lowX = x >= 0.73;
        if (t === "office" || t === "glass" || t === "apartment") {
            if (t === "office") {
                o.w = 0.026 + r() * 0.034;
                o.top = lowX ? 0.72 + r() * 0.05 : 0.60 + r() * 0.16;
                if (!lowX && r() < 0.14) o.top = 0.52 + r() * 0.08;
            } else if (t === "glass") {
                o.w = 0.022 + r() * 0.016;
                o.top = lowX ? 0.70 + r() * 0.06 : 0.50 + r() * 0.17;
            } else {
                o.w = 0.034 + r() * 0.02;
                o.top = lowX ? 0.725 + r() * 0.04 : 0.66 + r() * 0.08;
            }
            if (x + o.w > 0.305 && x < 0.365 && o.top < 0.68) o.top = 0.68 + r() * 0.04;   // keep the radio tower base visible
            if (t === "office") o.zones.push({ x: x, w: o.w, y0: o.top + 0.02 });
            else if (t === "glass") o.zones.push({ x: x, w: o.w, y0: o.top + 0.035, cw: 6, ch: 18, ww: 2.5, wh: 9, p: 0.12 });
            else o.zones.push({ x: x, w: o.w, y0: o.top + 0.028, cw: 14, ch: 21, ww: 6, wh: 9, p: 0.2 });
        } else if (t === "house") {
            o.w = 0.02 + r() * 0.014;
            o.roofH = 0.024 + r() * 0.012;
            o.top = 0.722 + r() * 0.03;
            o.zones.push({ x: x, w: o.w, y0: o.top + o.roofH + 0.007, cw: 9, ch: 14, ww: 4, wh: 6, p: 0.3 });
        } else if (t === "deco") {
            o.w = 0.064;
            o.top = 0.50 + r() * 0.03;
            o.spire = 0.07;
            o.bodyTop = o.top + o.spire;
            var bh = baseY - o.bodyTop, cx = x + o.w / 2;
            var tf = [[0.46, 1], [0.70, 0.76], [0.88, 0.54], [1, 0.32]];
            o.tiers = [];
            for (var k = 0; k < tf.length; k++) o.tiers.push({ y: o.bodyTop + (1 - tf[k][0]) * bh, wf: tf[k][1] });
            for (k = 0; k < tf.length; k++) {
                var wk = o.w * tf[k][1];
                if (k < tf.length - 1) {
                    var bw = (wk - o.w * tf[k + 1][1]) / 2;
                    o.zones.push({ x: cx - wk / 2, w: bw, y0: o.tiers[k].y + 0.012, cw: 8, ww: 3 });
                    o.zones.push({ x: cx + o.w * tf[k + 1][1] / 2, w: bw, y0: o.tiers[k].y + 0.012, cw: 8, ww: 3 });
                } else o.zones.push({ x: cx - wk / 2, w: wk, y0: o.tiers[k].y + 0.014, cw: 8, ww: 3 });
            }
        } else if (t === "dome") {
            o.w = 0.054;
            o.bodyTop = 0.748;
            var rr = o.w * 0.34 * width / height;
            o.domeR = rr; o.drumH = 0.012;
            o.top = o.bodyTop - o.drumH - rr - 0.024;
            o.zones.push({ x: x + 0.012, w: o.w - 0.024, y0: o.bodyTop + 0.009, cw: 12, ch: 18, ww: 4, wh: 8, p: 0.3 });
        } else if (t === "crane") {
            o.w = 0.05;
            o.top = 0.712;
            o.zones.push({ x: x, w: o.w, y0: o.top + 0.052, p: 0.3 });
            o.mast = { x: x + o.w * 0.78, y: 0.575 };
        } else if (t === "futA") {
            o.w = 0.034;
            o.top = 0.47 + r() * 0.03;
            o.zones.push({ x: x, w: o.w, y0: o.top + 0.3 * (baseY - o.top), cw: 8, ch: 16, ww: 3, wh: 6 });
        } else if (t === "futB") {
            o.w = 0.032;
            o.top = 0.50 + r() * 0.03;
            o.zones.push({ x: x, w: o.w, y0: o.top + 0.035 + o.w * width / height / 2, cw: 8, ch: 16, ww: 3, wh: 6 });
        } else if (t === "futC") {
            o.w = 0.03;
            o.top = 0.625 + r() * 0.02;
            o.zones.push({ x: x, w: o.w, y0: o.top + 0.03, cw: 8, ch: 16, ww: 3, wh: 6 });
        }
        return o;
    }

    function pick(x, r) {
        var v = r();
        if (x >= 0.73) return v < 0.22 ? "office" : (v < 0.36 ? "glass" : (v < 0.66 ? "apartment" : "house"));
        return v < 0.32 ? "office" : (v < 0.56 ? "glass" : (v < 0.84 ? "apartment" : "house"));
    }

    function build() {
        if (width <= 0 || height <= 0) return;
        var r = Sim.makeRng(seed), b = [], x = -0.02, W = width, H = height;
        var feats = [
            { x: 0.185, t: "glass" }, { x: 0.235, t: "apartment" },
            { x: 0.37, t: "deco" }, { x: 0.455, t: "glass" }, { t: "office", chain: 1 },
            { x: 0.60, t: "apartment" }, { x: 0.655, t: "futC" }, { x: 0.715, t: "crane" }
        ], fi = 0, bridges = [], signs = [], pads = [], crane = null, prev = null;
        while (x < 1.02) {
            var f = null, t;
            if (fi < feats.length && (feats[fi].chain || x >= feats[fi].x)) { f = feats[fi]; fi++; t = f.t; }
            else t = pick(x, r);
            var bb = mk(t, x, r);
            b.push(bb);
            if (t === "futC") pads.push({ x0: bb.x - 0.012, x1: bb.x + bb.w + 0.012, y: bb.top });
            if (t === "crane") crane = bb.mast;
            prev = bb;
            x += bb.w + r() * 0.008;
        }
        // window light spots follow each building's zones
        var sp = [], vs = [];
        for (var i = 0; i < b.length; i++) {
            var q = b[i];
            for (var zi = 0; zi < q.zones.length; zi++) {
                var z = q.zones[zi], g = winGrid(z);
                for (var gi = 0; gi < g.length; gi++) {
                    if (r() < (z.p || 0.16)) {
                        var hue = r(), cell = g[gi];
                        sp.push({ x: cell.x, y: cell.y, w: cell.w, h: cell.h,
                                  c: hue < 0.55 ? "#ffd9a8" : (hue < 0.8 ? "#ff9fd6" : "#9fe8ff"), on: r() < 0.55 });
                    }
                }
            }
            if ((q.kind === "office" || q.kind === "apartment") && q.roof > 0.55)
                vs.push({ x: q.x + q.w * (0.3 + 0.4 * r()), y: q.top - 0.004 });
        }
        // neon signs / ads on a few building faces (above the viaduct, never behind the vending machine)
        for (i = 0; i < b.length && signs.length < 7; i++) {
            q = b[i];
            if (["office", "glass", "apartment", "deco"].indexOf(q.kind) < 0 || q.w < 0.03 || q.x > 0.74) continue;
            if (r() > 0.55) continue;
            var lo = root.viaY - 0.05, hi = q.top + 0.03;
            if (lo - hi < 0.06) continue;
            if (r() < 0.5) signs.push({ x: q.x + (r() < 0.5 ? 0.004 : q.w - 0.013), y: hi + r() * (lo - hi - 0.07), w: 0.009, h: 0.07, v: true, off: r(), on: 1 });
            else { var bw = q.w * (0.5 + 0.3 * r()); signs.push({ x: q.x + (q.w - bw) / 2, y: hi + r() * (lo - hi - 0.03), w: bw, h: 0.022, v: false, off: r(), on: 1 }); }
        }
        // spread the caps evenly across the whole skyline (not left-first)
        while (sp.length > 320) sp.splice(Math.floor(r() * sp.length), 1);
        vs = vs.filter(function (v) { return v.x < 0.7; });   // no roof steam behind the vending machine (user)
        while (vs.length > 4) vs.splice(Math.floor(r() * vs.length), 1);
        bridges = bridges;
        root.bridges = bridges; root.signs = signs; root.pads = pads; root.crane = crane;
        near = b; spots = sp; vents = vs;
        farCv.requestPaint(); nearCv.requestPaint();
    }
    Timer { id: rebuild; interval: 150; onTriggered: root.build() }
    onWidthChanged: rebuild.restart()
    onHeightChanged: rebuild.restart()
    Component.onCompleted: build()

    // ---------------- far skyline + tower
    Canvas {
        id: farCv
        anchors.fill: parent
        renderTarget: Canvas.Image
        onPaint: {
            var c = getContext("2d"); c.reset();
            var W = width, H = height, r = Sim.makeRng(root.seed + 100), x = -0.01, S = root.s;
            var g = c.createLinearGradient(0, H * 0.55, 0, H * root.baseY);
            g.addColorStop(0, "#a9b0f0"); g.addColorStop(1, "#d6b2ea");
            c.fillStyle = g;
            var bt = H * root.baseY;
            while (x < 1.01) {
                var w = 0.015 + r() * 0.035, top = 0.66 + r() * 0.12, v = r();
                if (x < 0.7 && r() < 0.12) top = 0.57 + r() * 0.07;
                var X = x * W, PW = w * W + 1, Y = top * H, PH = bt - Y;
                c.beginPath();
                if (v < 0.2) {                       // plain (+ rooftop box)
                    c.rect(X, Y, PW, PH);
                    if (r() < 0.4) c.rect(X + PW * 0.3, Y - 0.02 * H, PW * 0.4, 0.02 * H);
                } else if (v < 0.34) {               // stepped
                    c.rect(X, Y + 0.03 * H, PW, PH - 0.03 * H);
                    c.rect(X + PW * 0.2, Y + 0.012 * H, PW * 0.6, 0.02 * H);
                    c.rect(X + PW * 0.34, Y - 0.012 * H, PW * 0.32, 0.026 * H);
                } else if (v < 0.44) {               // slanted roof
                    c.moveTo(X, Y + 0.02 * H); c.lineTo(X + PW, Y - 0.01 * H); c.lineTo(X + PW, bt); c.lineTo(X, bt);
                } else if (v < 0.54) {               // pitched roof
                    c.rect(X, Y + 0.022 * H, PW, PH - 0.022 * H);
                    c.moveTo(X - 2 * S, Y + 0.023 * H); c.lineTo(X + PW / 2, Y - 0.008 * H); c.lineTo(X + PW + 2 * S, Y + 0.023 * H);
                } else if (v < 0.64) {               // needle spire
                    c.rect(X, Y, PW, PH);
                    c.rect(X + PW / 2 - 1.2 * S, Y - 0.05 * H, 2.4 * S, 0.05 * H);
                    c.rect(X + PW * 0.2, Y - 0.006 * H, PW * 0.6, 0.006 * H);
                } else if (v < 0.74) {               // dome
                    var dr = Math.min(PW * 0.4, 0.03 * H);
                    c.rect(X, Y + dr, PW, PH - dr);
                    c.arc(X + PW / 2, Y + dr, dr, Math.PI, 2 * Math.PI, false);
                } else if (v < 0.88) {               // tapered
                    c.moveTo(X, bt); c.lineTo(X + PW * 0.2, Y); c.lineTo(X + PW * 0.8, Y); c.lineTo(X + PW, bt);
                    c.rect(X + PW / 2 - 1 * S, Y - 0.025 * H, 2 * S, 0.025 * H);
                } else {                             // rounded top
                    var rr2 = PW / 2;
                    c.moveTo(X, bt); c.lineTo(X, Y + rr2); c.arc(X + rr2, Y + rr2, rr2, Math.PI, 2 * Math.PI, false); c.lineTo(X + PW, bt);
                }
                c.closePath(); c.fill();
                x += w;
            }
            // lattice radio tower
            var tx = 0.335 * W, tb = root.baseY * H, tt = 0.36 * H, tw = 0.024 * W;
            c.strokeStyle = "#8f8ee0"; c.lineWidth = 1.6 * root.s;
            c.beginPath();
            c.moveTo(tx - tw, tb); c.lineTo(tx - 1.5 * root.s, tt);
            c.moveTo(tx + tw, tb); c.lineTo(tx + 1.5 * root.s, tt);
            var steps = 14;
            for (var i = 0; i <= steps; i++) {
                var f = i / steps, yy = tb + (tt - tb) * f, half = tw * (1 - f) + 1.5 * root.s * f;
                c.moveTo(tx - half, yy); c.lineTo(tx + half, yy);
                if (i < steps) {
                    var f2 = (i + 1) / steps, y2 = tb + (tt - tb) * f2, h2 = tw * (1 - f2) + 1.5 * root.s * f2;
                    c.moveTo(tx - half, yy); c.lineTo(tx + h2, y2);
                    c.moveTo(tx + half, yy); c.lineTo(tx - h2, y2);
                }
            }
            c.stroke();
            c.fillStyle = "#9c98e6";
            c.fillRect(tx - tw * 0.55, tb + (tt - tb) * 0.42, tw * 1.1, 6 * root.s);
            c.fillRect(tx - tw * 0.3, tb + (tt - tb) * 0.72, tw * 0.6, 4 * root.s);
            c.fillRect(tx - 1 * root.s, tt - 0.05 * H, 2 * root.s, 0.05 * H);
        }
    }
    Rectangle {          // tower beacon
        x: 0.335 * root.width - width / 2; y: 0.31 * root.height - height / 2
        width: 6 * root.s; height: width; radius: width / 2; color: "#ff4d7a"
        SequentialAnimation on opacity {
            loops: Animation.Infinite
            NumberAnimation { to: 1; duration: 120 }
            PauseAnimation { duration: 500 }
            NumberAnimation { to: 0.1; duration: 400 }
            PauseAnimation { duration: 1100 }
        }
    }

    // ---------------- near buildings: paint helpers
    function body(c, x, y, w, h, c0, c1) {
        var g = c.createLinearGradient(0, y, 0, y + h);
        g.addColorStop(0, c0); g.addColorStop(1, c1);
        c.fillStyle = g; c.fillRect(x, y, w, h);
    }
    function edges(c, x, y, w, h) {
        c.fillStyle = "rgba(255,170,220,0.35)"; c.fillRect(x + w - 3 * s, y, 3 * s, h);
        c.fillStyle = "rgba(20,25,80,0.25)"; c.fillRect(x, y, 2 * s, h);
    }
    function unlit(c, bb, col) {
        c.fillStyle = col;
        for (var zi = 0; zi < bb.zones.length; zi++) {
            var g = winGrid(bb.zones[zi]);
            for (var i = 0; i < g.length; i++) c.fillRect(g[i].x * width, g[i].y * height, g[i].w * width, g[i].h * height);
        }
    }
    function rrect(c, x, y, w, h, r) {
        c.beginPath(); c.moveTo(x + r, y); c.lineTo(x + w - r, y); c.arc(x + w - r, y + r, r, -Math.PI / 2, 0, false);
        c.lineTo(x + w, y + h - r); c.arc(x + w - r, y + h - r, r, 0, Math.PI / 2, false);
        c.lineTo(x + r, y + h); c.arc(x + r, y + h - r, r, Math.PI / 2, Math.PI, false);
        c.lineTo(x, y + r); c.arc(x + r, y + r, r, Math.PI, 1.5 * Math.PI, false); c.closePath();
    }
    function clipBands(c, x, y, w, h) {   // thin horizontal light bands
        c.fillStyle = "rgba(255,255,255,0.22)";
        for (var yy = y + 26 * s; yy < root.viaY * height; yy += 40 * s) c.fillRect(x, yy, w, 1.5 * s);
    }

    function drawOffice(c, bb) {
        var x = bb.x * width, w = bb.w * width, y = bb.top * height, h = (baseY - bb.top) * height;
        body(c, x, y, w, h, bb.roof > 0.5 ? "#5b78d8" : "#4a6ad0", "#2c3f92");
        edges(c, x, y, w, h);
        unlit(c, bb, "rgba(25,35,95,0.45)");
        c.fillStyle = "#3a52b0";
        if (bb.roof < 0.3) c.fillRect(x + w * 0.2, y - 8 * s, w * 0.25, 8 * s);
        else if (bb.roof < 0.55) { c.fillRect(x + w * 0.6, y - 16 * s, 2 * s, 16 * s); c.fillRect(x + w * 0.6 - 3 * s, y - 16 * s, 8 * s, 2 * s); }
        else if (bb.roof > 0.8) c.fillRect(x + w * 0.25, y - 12 * s, 9 * s, 12 * s);
        else { c.fillRect(x + w * 0.15, y - 6 * s, w * 0.7, 6 * s); c.fillRect(x + w * 0.3, y - 12 * s, w * 0.4, 6 * s); }
    }

    function drawGlass(c, bb) {
        var x = bb.x * width, w = bb.w * width, y = bb.top * height, h = (baseY - bb.top) * height, dh = 0.014 * height;
        c.beginPath(); c.moveTo(x, y + dh); c.lineTo(x + w, y); c.lineTo(x + w, y + h); c.lineTo(x, y + h); c.closePath();
        var g = c.createLinearGradient(0, y, 0, y + h);
        g.addColorStop(0, "#8fd4fa"); g.addColorStop(0.5, "#4f82e0"); g.addColorStop(1, "#2f4cb8");
        c.fillStyle = g; c.fill();
        c.save(); c.clip();
        c.strokeStyle = "rgba(215,242,255,0.3)"; c.lineWidth = 1 * s; c.beginPath();
        for (var xx = x + 4 * s; xx < x + w; xx += 6 * s) { c.moveTo(xx, y); c.lineTo(xx, y + h); }
        c.stroke();
        c.fillStyle = "rgba(255,255,255,0.17)";
        c.beginPath(); c.moveTo(x + w * 0.5, y); c.lineTo(x + w, y); c.lineTo(x, y + w * 1.1); c.lineTo(x, y + w * 0.55); c.closePath(); c.fill();
        c.beginPath(); c.moveTo(x + w, y + w * 0.9); c.lineTo(x + w, y + w * 1.2); c.lineTo(x, y + w * 2.3); c.lineTo(x, y + w * 1.95); c.closePath(); c.fill();
        c.restore();
        edges(c, x, y + dh, w, h - dh);
        c.strokeStyle = "#ffd0ec"; c.lineWidth = 2 * s; c.beginPath(); c.moveTo(x, y + dh); c.lineTo(x + w, y); c.stroke();
        c.fillStyle = "#e9ecfb"; c.fillRect(x + w * 0.7, y - 18 * s, 1.6 * s, 18 * s);
        unlit(c, bb, "rgba(20,45,130,0.4)");
    }

    function drawApartment(c, bb) {
        var x = bb.x * width, w = bb.w * width, y = bb.top * height, h = (baseY - bb.top) * height;
        body(c, x, y, w, h, "#8a74d8", "#4a3d9e");
        edges(c, x, y, w, h);
        unlit(c, bb, "rgba(40,28,105,0.45)");
        var g = winGrid(bb.zones[0]), lastY = -1, n = 0;
        for (var i = 0; i < g.length; i++) {
            var gy = g[i].y * height, gx = g[i].x * width, gw = g[i].w * width, gh = g[i].h * height;
            if (gy !== lastY) {       // balcony slab + railing, once per floor
                c.fillStyle = "rgba(255,205,238,0.55)"; c.fillRect(x, gy + gh + 1.5 * s, w, 2.5 * s);
                c.fillStyle = "rgba(255,205,238,0.2)"; c.fillRect(x, gy + gh - 3 * s, w, 3 * s);
                lastY = gy;
            }
            if ((i * 7 + 3) % 11 === 0) {     // AC unit
                c.fillStyle = "#d3d6f6"; c.fillRect(gx + gw + 2 * s, gy + gh - 4.5 * s, 5 * s, 4.5 * s);
                c.fillStyle = "#8a8fd8"; c.fillRect(gx + gw + 2 * s, gy + gh - 2 * s, 5 * s, 1 * s);
            }
        }
        var ry = y - 3 * s;
        c.fillStyle = "#6a5cc0"; c.fillRect(x - 1.5 * s, ry, w + 3 * s, 3 * s);
        // water tank on legs
        var tx = x + w * (0.1 + 0.12 * bb.roof);
        c.fillStyle = "#4a3d9e"; c.fillRect(tx + 1 * s, ry - 5 * s, 1.5 * s, 5 * s); c.fillRect(tx + 8.5 * s, ry - 5 * s, 1.5 * s, 5 * s);
        c.fillStyle = "#e4e8ff"; c.fillRect(tx, ry - 16 * s, 11 * s, 11 * s);
        c.beginPath(); c.arc(tx + 5.5 * s, ry - 16 * s, 5.5 * s, Math.PI, 2 * Math.PI, false); c.fill();
        c.fillStyle = "rgba(255,150,210,0.55)"; c.fillRect(tx + 8 * s, ry - 16 * s, 3 * s, 11 * s);
        // solar water heater: tilted panel + small tank
        var sx = x + w * 0.52, pc = c;
        pc.fillStyle = "#e4e8ff"; pc.fillRect(sx + 1 * s, ry - 16 * s, 12 * s, 4.5 * s);
        pc.fillStyle = "#4a3d9e"; pc.fillRect(sx + 3 * s, ry - 12 * s, 1.5 * s, 9 * s);
        pc.beginPath(); pc.moveTo(sx, ry - 2 * s); pc.lineTo(sx + 16 * s, ry - 2 * s); pc.lineTo(sx + 14 * s, ry - 11 * s); pc.lineTo(sx - 2 * s, ry - 11 * s); pc.closePath();
        pc.fillStyle = "#26359a"; pc.fill();
        pc.strokeStyle = "#bfe9ff"; pc.lineWidth = 1 * s; pc.stroke();
        pc.beginPath(); pc.moveTo(sx + 4 * s, ry - 11 * s); pc.lineTo(sx + 5.5 * s, ry - 2 * s); pc.moveTo(sx + 8 * s, ry - 11 * s); pc.lineTo(sx + 10.5 * s, ry - 2 * s); pc.stroke();
        if (bb.holo) {           // posts of the roof billboard
            c.fillStyle = "#3a2f86";
            c.fillRect(x + w * 0.16, y - 0.032 * height, 2.5 * s, 0.032 * height);
            c.fillRect(x + w * 0.82, y - 0.032 * height, 2.5 * s, 0.032 * height);
        }
    }

    function drawHouse(c, bb) {
        var x = bb.x * width, w = bb.w * width, y = bb.top * height, rh = bb.roofH * height;
        var by = y + rh, bh = baseY * height - by;
        var wall = bb.roof < 0.34 ? "#ffa6cf" : (bb.roof < 0.67 ? "#c9a8f2" : "#a9ccff");
        var roof = bb.roof < 0.34 ? "#8a52c8" : (bb.roof < 0.67 ? "#e65b86" : "#3f5cd2");
        c.fillStyle = wall; c.fillRect(x, by, w, bh);
        c.fillStyle = "rgba(60,40,140,0.25)"; c.fillRect(x, by, 2 * s, bh);
        c.fillStyle = "rgba(255,255,255,0.28)"; c.fillRect(x + w - 3 * s, by, 3 * s, bh);
        // chimney behind the roof
        c.fillStyle = "#6a4fb8"; c.fillRect(x + w * 0.68, y + rh * 0.1, 4 * s, rh * 0.6);
        c.beginPath(); c.moveTo(x - 3 * s, by); c.lineTo(x + w / 2, y); c.lineTo(x + w + 3 * s, by); c.closePath();
        c.fillStyle = roof; c.fill();
        c.fillStyle = "rgba(255,255,255,0.18)";
        c.beginPath(); c.moveTo(x + w / 2, y); c.lineTo(x + w + 3 * s, by); c.lineTo(x + w / 2, by); c.closePath(); c.fill();
        unlit(c, bb, "rgba(70,40,130,0.45)");
    }

    function drawDeco(c, bb) {
        var x = bb.x * width, w = bb.w * width, H = height, cx = x + w / 2, bt = baseY * H;
        var tiers = bb.tiers;
        for (var k = 0; k < tiers.length; k++) {
            var tw = w * tiers[k].wf, ty = tiers[k].y * H;
            body(c, cx - tw / 2, ty, tw, bt - ty, k % 2 ? "#6a8be8" : "#5b78d8", "#2c3f92");
            edges(c, cx - tw / 2, ty, tw, bt - ty);
            c.fillStyle = "#ffd0ec"; c.fillRect(cx - tw / 2 - 1.5 * s, ty - 1.5 * s, tw + 3 * s, 3 * s);   // cornice
            c.fillStyle = "rgba(255,140,205,0.5)";      // vertical light fins
            for (var fx = cx - tw / 2 + 5 * s; fx < cx + tw / 2 - 3 * s; fx += 10 * s) c.fillRect(fx, ty + 4 * s, 1.5 * s, Math.min(bt - ty, 0.06 * H));
        }
        var ty0 = tiers[tiers.length - 1].y * H, tw0 = w * tiers[tiers.length - 1].wf;
        // crown: fan + spire
        c.fillStyle = "#ffd0ec";
        c.beginPath(); c.moveTo(cx - tw0 * 0.5, ty0); c.lineTo(cx - 3 * s, ty0 - 0.02 * H); c.lineTo(cx + 3 * s, ty0 - 0.02 * H); c.lineTo(cx + tw0 * 0.5, ty0); c.closePath(); c.fill();
        c.fillStyle = "#5b78d8";
        c.beginPath(); c.moveTo(cx - 4 * s, ty0 - 0.02 * H); c.lineTo(cx, bb.top * H); c.lineTo(cx + 4 * s, ty0 - 0.02 * H); c.closePath(); c.fill();
        c.fillStyle = "#ffd0ec"; c.fillRect(cx - 0.8 * s, bb.top * H, 1.6 * s, (ty0 - bb.top * H - 0.02 * H) * 0.6);
        unlit(c, bb, "rgba(25,35,95,0.45)");
    }

    function drawDome(c, bb) {
        var x = bb.x * width, w = bb.w * width, H = height, y = bb.bodyTop * H, bt = baseY * H, cx = x + w / 2;
        var r = bb.domeR * H, dh = bb.drumH * H;
        // side towers
        var tw = w * 0.14;
        body(c, x - tw * 0.4, y - 0.035 * H, tw, bt - y + 0.035 * H, "#f0c4e8", "#8a78d0");
        body(c, x + w - tw * 0.6, y - 0.035 * H, tw, bt - y + 0.035 * H, "#f0c4e8", "#8a78d0");
        c.fillStyle = "#4f6fd8";
        c.beginPath(); c.moveTo(x - tw * 0.5, y - 0.035 * H); c.lineTo(x + tw * 0.1, y - 0.065 * H); c.lineTo(x + tw * 0.7, y - 0.035 * H); c.closePath(); c.fill();
        c.beginPath(); c.moveTo(x + w - tw * 0.7, y - 0.035 * H); c.lineTo(x + w - tw * 0.1, y - 0.065 * H); c.lineTo(x + w + tw * 0.5, y - 0.035 * H); c.closePath(); c.fill();
        // body + columns
        body(c, x, y, w, bt - y, "#f6d2ee", "#8a78d0");
        edges(c, x, y, w, bt - y);
        c.fillStyle = "rgba(120,90,200,0.35)";
        for (var cxx = x + 6 * s; cxx < x + w - 4 * s; cxx += 9 * s) c.fillRect(cxx, y + 3 * s, 2 * s, 0.043 * H);
        c.fillStyle = "#ffd0ec"; c.fillRect(x - 2 * s, y - 2 * s, w + 4 * s, 4 * s);
        // drum + dome + lantern
        c.fillStyle = "#e8bfe6"; c.fillRect(cx - r * 0.85, y - dh, r * 1.7, dh);
        c.beginPath(); c.arc(cx, y - dh, r, Math.PI, 2 * Math.PI, false); c.closePath();
        var g = c.createLinearGradient(cx - r, 0, cx + r, 0);
        g.addColorStop(0, "#5aa6f2"); g.addColorStop(0.55, "#8fdcf8"); g.addColorStop(1, "#ff9fd0");
        c.fillStyle = g; c.fill();
        c.fillStyle = "rgba(255,255,255,0.28)";
        c.beginPath(); c.arc(cx, y - dh, r, 1.15 * Math.PI, 1.4 * Math.PI, false); c.lineTo(cx, y - dh); c.closePath(); c.fill();
        c.fillStyle = "#ffd0ec"; c.fillRect(cx - 3 * s, y - dh - r - 9 * s, 6 * s, 9 * s);
        c.fillRect(cx - 0.8 * s, y - dh - r - 24 * s, 1.6 * s, 15 * s); c.fillRect(cx - 4 * s, y - dh - r - 20 * s, 8 * s, 1.6 * s);
        unlit(c, bb, "rgba(60,40,130,0.4)");
    }

    function drawCrane(c, bb) {
        var x = bb.x * width, w = bb.w * width, H = height, y = bb.top * H, bt = baseY * H, cy = y + 0.044 * H;
        body(c, x, cy, w, bt - cy, "#5e6fd0", "#2c3f92");
        edges(c, x, cy, w, bt - cy);
        unlit(c, bb, "rgba(25,35,95,0.45)");
        // open concrete frame above the clad part
        c.fillStyle = "#4a4fa8";
        c.fillRect(x, y, w, 3 * s); c.fillRect(x, y + 0.022 * H, w, 3 * s); c.fillRect(x, cy - 2 * s, w, 3 * s);
        for (var i = 0; i <= 4; i++) c.fillRect(x + i * (w - 2.5 * s) / 4, y, 2.5 * s, cy - y);
        c.strokeStyle = "#ffa6d2"; c.lineWidth = 1.2 * s; c.beginPath();
        for (var j = 0; j < 4; j += 2) { var bx = x + j * w / 4, bw = w / 4; c.moveTo(bx, y + 3 * s); c.lineTo(bx + bw, y + 0.022 * H); c.moveTo(bx + bw, y + 0.022 * H + 3 * s); c.lineTo(bx + 2 * bw, cy - 2 * s); }
        c.stroke();
        // lattice mast + head
        var mx = bb.mast.x * width, my = bb.mast.y * H;
        c.fillStyle = "#ff7aa8"; c.fillRect(mx - 3 * s, my, 1.8 * s, bt - my); c.fillRect(mx + 1.2 * s, my, 1.8 * s, bt - my);
        c.strokeStyle = "#e85d92"; c.lineWidth = 1 * s; c.beginPath();
        for (var yy = my; yy < bt - 8 * s; yy += 9 * s) { c.moveTo(mx - 3 * s, yy); c.lineTo(mx + 3 * s, yy + 9 * s); c.moveTo(mx + 3 * s, yy); c.lineTo(mx - 3 * s, yy + 9 * s); }
        c.stroke();
        c.fillStyle = "#ffb6d8"; c.fillRect(mx - 4 * s, my + 5 * s, 8 * s, 9 * s);
        c.strokeStyle = "#ff7aa8"; c.lineWidth = 1.5 * s; c.beginPath();
        c.moveTo(mx - 3 * s, my); c.lineTo(mx, my - 18 * s); c.lineTo(mx + 3 * s, my); c.stroke();
    }

    function drawFutA(c, bb) {
        var x = bb.x * width, w = bb.w * width, y = bb.top * height, h = (baseY - bb.top) * height;
        c.beginPath(); c.moveTo(x, y + h); c.lineTo(x, y + h * 0.3);
        c.quadraticCurveTo(x, y + h * 0.1, x + w * 0.92, y);
        c.quadraticCurveTo(x + w, y + h * 0.08, x + w, y + h * 0.22);
        c.lineTo(x + w, y + h); c.closePath();
        var g = c.createLinearGradient(0, y, 0, y + h);
        g.addColorStop(0, "#9fd2ff"); g.addColorStop(0.5, "#5f86ea"); g.addColorStop(1, "#33409c");
        c.fillStyle = g; c.fill();
        c.save(); c.clip(); clipBands(c, x, y, w, h); c.restore();
        edges(c, x, y + h * 0.3, w, h * 0.7);
        c.strokeStyle = "#ffd0ec"; c.lineWidth = 2 * s; c.beginPath(); c.moveTo(x, y + h * 0.3);
        c.quadraticCurveTo(x, y + h * 0.1, x + w * 0.92, y); c.stroke();
        unlit(c, bb, "rgba(20,35,120,0.4)");
    }

    function drawFutB(c, bb) {
        var x = bb.x * width, w = bb.w * width, y = bb.top * height, h = (baseY - bb.top) * height, r = w / 2;
        c.beginPath(); c.moveTo(x, y + h); c.lineTo(x, y + r); c.arc(x + r, y + r, r, Math.PI, 2 * Math.PI, false); c.lineTo(x + w, y + h); c.closePath();
        var g = c.createLinearGradient(0, y, 0, y + h);
        g.addColorStop(0, "#ffc0e6"); g.addColorStop(0.45, "#9c78e6"); g.addColorStop(1, "#3a3fa8");
        c.fillStyle = g; c.fill();
        c.save(); c.clip();
        c.fillStyle = "rgba(255,255,255,0.35)";
        for (var yy = y + r + 8 * s; yy < root.viaY * height; yy += 28 * s) c.fillRect(x, yy, w, 2 * s);
        c.fillStyle = "rgba(255,255,255,0.2)"; c.fillRect(x + w * 0.6, y, w * 0.14, h);
        c.restore();
        edges(c, x, y + r, w, h - r);
        c.fillStyle = "#ffe0f4"; c.fillRect(x + r - 1 * s, y - 22 * s, 2 * s, 22 * s);
        c.beginPath(); c.arc(x + r, y - 22 * s, 3 * s, 0, 2 * Math.PI, false); c.fillStyle = "#ff5fa8"; c.fill();
        // halo ring
        c.save(); c.translate(x + r, y + r * 1.9); c.scale(1, 0.2);
        c.beginPath(); c.arc(0, 0, r * 1.8, 0, 2 * Math.PI, false);
        c.strokeStyle = "#ffe0f4"; c.lineWidth = 3 * s / 0.2; c.stroke(); c.restore();
        unlit(c, bb, "rgba(40,30,130,0.4)");
    }

    function drawFutC(c, bb) {
        var x = bb.x * width, w = bb.w * width, y = bb.top * height, h = (baseY - bb.top) * height;
        body(c, x, y, w, h, "#7da4f0", "#33409c");
        edges(c, x, y, w, h);
        c.fillStyle = "rgba(255,140,205,0.55)"; c.fillRect(x + w * 0.5 - 1 * s, y, 2 * s, h);
        unlit(c, bb, "rgba(20,35,120,0.4)");
        // rooftop drone pad
        var p = pads[0], px0 = (bb.x - 0.012) * width, px1 = (bb.x + bb.w + 0.012) * width;
        for (var i = 0; i < pads.length; i++) if (Math.abs(pads[i].y - bb.top) < 1e-6) p = pads[i];
        px0 = p.x0 * width; px1 = p.x1 * width;
        c.strokeStyle = "#cfd6ff"; c.lineWidth = 1.5 * s; c.beginPath();
        c.moveTo(px0 + 4 * s, y + 6 * s); c.lineTo(x + w * 0.25, y + 18 * s); c.moveTo(px1 - 4 * s, y + 6 * s); c.lineTo(x + w * 0.75, y + 18 * s); c.stroke();
        c.fillStyle = "#7a86d8"; c.fillRect(px0, y + 3 * s, px1 - px0, 2.5 * s);
        c.fillStyle = "#e6ebff"; c.fillRect(px0, y - 2 * s, px1 - px0, 4 * s);
        c.save(); c.translate((px0 + px1) / 2, y - 2.5 * s); c.scale(1, 0.18);
        c.beginPath(); c.arc(0, 0, w * 0.28, 0, 2 * Math.PI, false); c.fillStyle = "#ff6fb5"; c.fill();
        c.beginPath(); c.arc(0, 0, w * 0.16, 0, 2 * Math.PI, false); c.fillStyle = "#e6ebff"; c.fill(); c.restore();
    }

    function drawBridge(c, br) {
        var x0 = br.x0 * width - 2 * s, x1 = br.x1 * width + 2 * s, y = br.y * height, h = (br.thin ? 0.011 : 0.017) * height;
        var g = c.createLinearGradient(0, y, 0, y + h);
        g.addColorStop(0, "#d8f0ff"); g.addColorStop(1, "#6f8be6");
        rrect(c, x0, y, x1 - x0, h, h / 2); c.fillStyle = g; c.fill();
        c.fillStyle = "#fff3c8";
        for (var xx = x0 + 9 * s; xx < x1 - 9 * s; xx += 8 * s) c.fillRect(xx, y + h * 0.38, 4 * s, h * 0.28);
        c.strokeStyle = "#ffd0ec"; c.lineWidth = 1.5 * s; c.beginPath(); c.moveTo(x0 + h / 2, y + 1 * s); c.lineTo(x1 - h / 2, y + 1 * s); c.stroke();
        c.strokeStyle = "#cfd6ff"; c.lineWidth = 1.2 * s; c.beginPath();
        c.moveTo(x0 + 3 * s, y + h); c.lineTo(x0 + 3 * s + 9 * s, y + h + 10 * s); c.moveTo(x1 - 3 * s, y + h); c.lineTo(x1 - 12 * s, y + h + 10 * s);
        c.stroke();
    }

    function drawSign(c, d) {
        var x = d.x * width, y = d.y * height, w = d.w * width, h = d.h * height;
        c.fillStyle = "#2a2f7a"; rrect(c, x - 2 * s, y - 2 * s, w + 4 * s, h + 4 * s, 3 * s); c.fill();
    }

    // ---------------- near buildings
    Canvas {
        id: nearCv
        anchors.fill: parent
        renderTarget: Canvas.Image
        onPaint: {
            var c = getContext("2d"); c.reset();
            var W = width, H = height, s = root.s, b = root.near;
            for (var i = 0; i < b.length; i++) {
                var k = b[i].kind;
                if (k === "office") root.drawOffice(c, b[i]);
                else if (k === "glass") root.drawGlass(c, b[i]);
                else if (k === "apartment") root.drawApartment(c, b[i]);
                else if (k === "house") root.drawHouse(c, b[i]);
                else if (k === "deco") root.drawDeco(c, b[i]);
                else if (k === "dome") root.drawDome(c, b[i]);
                else if (k === "crane") root.drawCrane(c, b[i]);
                else if (k === "futA") root.drawFutA(c, b[i]);
                else if (k === "futB") root.drawFutB(c, b[i]);
                else if (k === "futC") root.drawFutC(c, b[i]);
            }
            for (i = 0; i < root.bridges.length; i++) root.drawBridge(c, root.bridges[i]);
            for (i = 0; i < root.signs.length; i++) root.drawSign(c, root.signs[i]);
            // viaduct: deck + pillars
            c.fillStyle = "#2a3478";
            c.fillRect(0, root.viaY * H, W, 0.011 * H);
            c.fillStyle = "rgba(255,160,215,0.45)";
            c.fillRect(0, root.viaY * H, W, 1.5 * s);
            c.fillStyle = "#26306e";
            for (var px = 0.02; px < 1.0; px += 0.085) c.fillRect(px * W, root.viaY * H, 0.008 * W, (root.baseY - root.viaY) * H);
        }
    }

    // ---------------- window lights
    Repeater {
        id: winRep
        model: root.spots.length
        Rectangle {
            readonly property var d: root.spots[index]
            property bool on: d ? d.on : false
            x: d ? d.x * root.width : 0; y: d ? d.y * root.height : 0
            width: d ? d.w * root.width : 0; height: d ? d.h * root.height : 0
            color: d ? d.c : "white"
            opacity: on ? 0.95 : 0
            Behavior on opacity { NumberAnimation { duration: 700 } }
        }
    }

    // ---------------- neon signs / ads (colour drifts cyan -> violet -> pink)
    Repeater {
        id: signRep
        model: root.signs.length
        Item {
            readonly property var d: root.signs[index]
            readonly property color col: Qt.hsla(0.5 + 0.42 * (0.5 + 0.5 * Math.sin(2 * Math.PI * (root.hue + (d ? d.off : 0)))), 0.9, 0.66, 1)
            property real lit: 1
            opacity: lit
            x: d ? d.x * root.width : 0; y: d ? d.y * root.height : 0
            width: d ? d.w * root.width : 0; height: d ? d.h * root.height : 0
            Rectangle {
                x: -4 * root.s; y: -4 * root.s; width: parent.width + 8 * root.s; height: parent.height + 8 * root.s
                radius: 5 * root.s; color: parent.col; opacity: 0.22
            }
            Rectangle { anchors.fill: parent; radius: 2 * root.s; color: parent.col; opacity: d && d.v ? 0.95 : 0.8 }
            Rectangle {
                x: 2 * root.s; y: 2 * root.s; width: parent.width - 4 * root.s; height: parent.height * 0.4
                radius: 1.5 * root.s; color: "white"; opacity: 0.35
            }
            Repeater {      // fake lettering: dark glyph blocks along the sign
                model: d ? (d.v ? 4 : Math.max(3, Math.round(d.w * root.width / (9 * root.s)))) : 0
                Rectangle {
                    readonly property bool vert: d && d.v
                    readonly property real cell: vert ? parent.height / 4 : parent.width / Math.max(3, Math.round(d.w * root.width / (9 * root.s)))
                    x: vert ? parent.width * 0.22 : index * cell + cell * 0.2
                    y: vert ? index * cell + cell * 0.18 : parent.height * 0.25
                    width: vert ? parent.width * 0.56 : cell * (0.45 + 0.3 * ((index * 7 + 3) % 5) / 4)
                    height: vert ? cell * 0.64 : parent.height * 0.5
                    radius: 1 * root.s; color: "#1d1f5c"; opacity: 0.55
                }
            }
        }
    }

    // ---------------- drone pad chase lights
    Repeater {
        model: root.pads.length
        Item {
            readonly property var d: root.pads[index]
            x: d ? d.x0 * root.width : 0; y: d ? d.y * root.height - 5 * root.s : 0
            width: d ? (d.x1 - d.x0) * root.width : 0; height: 3 * root.s
            Repeater {
                model: 7
                Rectangle {
                    width: 3 * root.s; height: 3 * root.s; radius: 1.5 * root.s
                    color: index % 2 ? "#ff6fb5" : "#9fe8ff"
                    x: index * (parent.width - width) / 6
                    opacity: 0.2 + 0.8 * Math.max(0, Math.sin((root.pulse - index / 7) * Math.PI * 2))
                }
            }
        }
    }

    // ---------------- construction crane (turning jib, swinging load)
    Item {
        id: craneItem
        readonly property var cr: root.crane
        visible: cr !== null && cr !== undefined
        x: cr ? cr.x * root.width : 0
        y: cr ? cr.y * root.height : 0
        property real ang: 0
        property real sway: 0
        readonly property real cs: Math.cos(ang)
        readonly property real jibL: 0.058 * root.width
        readonly property real cjL: 0.018 * root.width
        NumberAnimation on ang { from: 0; to: Math.PI * 2; duration: 150000; loops: Animation.Infinite; running: root.visible }
        SequentialAnimation on sway {
            loops: Animation.Infinite; running: root.visible
            NumberAnimation { to: 5; duration: 2300; easing.type: Easing.InOutSine }
            NumberAnimation { to: -5; duration: 2300; easing.type: Easing.InOutSine }
        }
        Item {
            transform: Scale { xScale: craneItem.cs }
            Rectangle { x: 0; y: -1.5 * root.s; width: craneItem.jibL; height: 3 * root.s; color: "#ff7aa8" }
            Rectangle { x: 0; y: 4 * root.s; width: craneItem.jibL; height: 1.5 * root.s; color: "#e85d92" }
            Rectangle { x: -craneItem.cjL; y: -1.5 * root.s; width: craneItem.cjL; height: 3 * root.s; color: "#ff7aa8" }
            Rectangle { x: -craneItem.cjL; y: 1.5 * root.s; width: 8 * root.s; height: 9 * root.s; color: "#3a2f86" }
        }
        Item {
            x: 0.72 * craneItem.jibL * craneItem.cs; y: 5 * root.s
            rotation: craneItem.sway
            Rectangle { x: -0.5 * root.s; width: 1 * root.s; height: (24 + 10 * Math.sin(craneItem.ang * 6)) * root.s; color: "#3a2f86" }
            Rectangle {
                x: -6 * root.s; y: (24 + 10 * Math.sin(craneItem.ang * 6)) * root.s
                width: 12 * root.s; height: 8 * root.s; color: "#ff6fb5"
                Rectangle { y: parent.height - 2 * root.s; width: parent.width; height: 2 * root.s; color: "#c8387f" }
            }
        }
        Rectangle {
            x: -2 * root.s; y: -21 * root.s; width: 4 * root.s; height: 4 * root.s; radius: 2 * root.s; color: "#ff4d7a"
            SequentialAnimation on opacity {
                loops: Animation.Infinite; running: root.visible
                NumberAnimation { to: 1; duration: 150 }
                PauseAnimation { duration: 700 }
                NumberAnimation { to: 0.15; duration: 400 }
                PauseAnimation { duration: 900 }
            }
        }
    }

    // ---------------- rooftop steam
    ParticleSystem { id: steamSys; running: root.visible }
    ImageParticle {
        system: steamSys
        source: "../../images/puff.svg"
        color: "#c9c3e3"; alpha: 0.03; colorVariation: 0.03; opacity: 0.45
        entryEffect: ImageParticle.Fade
    }
    Wander { system: steamSys; xVariance: 25 * root.s; pace: 10 * root.s }
    Repeater {
        model: root.vents.length
        Emitter {
            system: steamSys
            enabled: root.visible
            x: root.vents[index].x * root.width; y: root.vents[index].y * root.height
            width: 5 * root.s; height: 2
            emitRate: 4 * root.speedMul; lifeSpan: 8000; lifeSpanVariation: 1500
            size: 7 * root.s; endSize: 42 * root.s; sizeVariation: 3 * root.s
            velocity: AngleDirection { angle: 272; angleVariation: 6; magnitude: 9 * root.s; magnitudeVariation: 3 * root.s }
            acceleration: PointDirection { x: 2.5 * root.s; y: 1 * root.s; xVariation: 1 * root.s }
        }
    }

    // ---------------- train
    Item {
        id: trainItem
        y: root.viaY * root.height - 0.024 * root.height
        height: 0.024 * root.height
        width: root.train.cars * root.train.carLen * root.width
        visible: false
        Repeater {
            model: root.train.cars
            Item {
                x: index * root.train.carLen * root.width
                width: root.train.carLen * root.width - 3 * root.s
                height: trainItem.height
                Rectangle { anchors.fill: parent; radius: 3 * root.s; color: "#e9ecfb" }
                Rectangle { y: parent.height * 0.68; width: parent.width; height: parent.height * 0.12; color: "#ff6fb5" }
                Rectangle { y: parent.height - 2 * root.s; width: parent.width; height: 2 * root.s; color: "#b9bde0" }
                Row {
                    x: 6 * root.s; y: parent.height * 0.18; spacing: 5 * root.s
                    Repeater {
                        model: 6
                        Rectangle { width: 9 * root.s; height: trainItem.height * 0.36; radius: 1.5 * root.s
                                    color: (index * 7 + parent.parent.x) % 3 < 1 ? "#ffe2b0" : "#bfe9ff" }
                    }
                }
            }
        }
    }

    function tick(dt) {
        Sim.stepTrain(train, dt);
        trainItem.visible = train.active;
        if (train.active) trainItem.x = train.x * width;
        hue = (hue + dt / 24) % 1;
        // neon: rare stutter (a sign blinks off for a moment)
        for (var si = 0; si < signs.length; si++) {
            var sg = signRep.itemAt(si);
            if (!sg) continue;
            if (sg.lit < 1) sg.lit = Math.min(1, sg.lit + dt * (rng() < 0.3 ? 0 : 6));
            else if (rng() < 0.02 * dt) sg.lit = 0.15;
        }
        if (spots.length > 0 && rng() < windowRate * dt) {
            var it = winRep.itemAt(Math.floor(rng() * spots.length));
            if (it) it.on = !it.on;
        }
    }
}
