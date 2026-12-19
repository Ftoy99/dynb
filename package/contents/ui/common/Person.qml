import QtQuick
import QtQuick.Shapes

// One commuter, cyclist or dog walker, drawn from simple shapes. Origin = feet.
// Two-segment limbs (thigh/shin, upper arm/forearm) give a proper walk/run
// cycle with knee bend and body bob; poses come from the crowd sim state
// (walk, toVend, buy, lean, chat, watch, photo) and short actions (sip, wave).
// Cyclists pedal with two-bone IK legs on a real bike frame.
Item {
    id: p
    property real h: 120
    property real phase: 0
    property string mode: "walk"
    property int face: 1
    property bool drink: false
    property bool cyclist: false
    property bool phone: false
    property bool run: false
    property bool dog: false
    property string act: ""
    property real st: 0               // seconds in current state
    property real flash: 0            // camera flash 0..1
    property int pid: 0
    property int tint: 0
    property int style: 0              // random look seed, re-rolled each time the person re-enters
    width: 1; height: 1

    // ---------------- cast: outfit picked from pid/tint (0 salaryman, 1 trench, 2 dress, 3 casual, 4 puffer, 5 student)
    // every part is picked independently from the style seed: mix-and-match look
    function hh(k) { var x = (style ^ Math.imul(k + 1, 0x9e3779b1)) >>> 0; x = Math.imul(x ^ (x >>> 16), 0x45d9f3b) >>> 0; x = Math.imul(x ^ (x >>> 15), 0x2c1b3c6d) >>> 0; return (x ^ (x >>> 16)) >>> 0; }
    readonly property color accent: ["#ff6fb5", "#6fe0ff", "#c38bff", "#ffd36f", "#ff8f8f", "#8fffc8"][hh(22) % 6]
    readonly property color rim: "#ff92cc"
    readonly property color ink: "#161b46"
    readonly property int outfit: hh(0) % 6
    function pick(arr, k) { return arr[hh(k + 10) % arr.length]; }
    readonly property bool fem: outfit === 2 || (outfit === 5 && hh(20) % 2 === 0)
    readonly property bool hoodie: outfit === 3 && hh(26) % 2 === 0
    readonly property bool scarf: outfit === 1 || outfit === 4 || (outfit !== 2 && hh(23) % 4 === 0)
    readonly property bool capOn: outfit === 3 && hh(24) % 3 === 0
    readonly property color topCol: outfit === 0 ? pick(["#2a3366", "#33305f", "#243b66", "#3b2e5e", "#2d3a5c"], 0)
        : outfit === 1 ? pick(["#a496c4", "#b4a2b0", "#97a5cc", "#bfa9b8", "#9aa8b8"], 1)
        : outfit === 2 ? pick(["#8f7fd0", "#c49ad8", "#7f9ad0", "#c9a8b8", "#9a8fd8"], 2)
        : outfit === 3 ? pick(["#2f8da6", "#d0679f", "#7a6ad0", "#3a9a9a", "#5470c8"], 3)
        : outfit === 4 ? pick(["#6a4fb0", "#2f9aa8", "#c7609c", "#4f64c4", "#7e58b8"], 4)
        : pick(["#2b3a7a", "#3e2f6e", "#25507a", "#35306a"], 5)
    readonly property color legCol: outfit === 3 ? pick(["#3a5fa8", "#324f90", "#44649e", "#2c4682"], 6)
        : fem && outfit !== 5 ? pick(["#2b2450", "#251f4a", "#2f2a58"], 6) : pick(["#1b2150", "#232a5c", "#2b2455", "#1f2a52"], 6)
    readonly property color skirtCol: outfit === 1 ? topCol
        : outfit === 2 ? pick(["#6b3f8f", "#2f7a8c", "#5a3d8f", "#8a3f7a", "#33508f"], 7)
        : pick(["#5b2f70", "#2a3f7a", "#6a3560", "#3a3a80"], 7)
    readonly property bool hasSkirt: outfit === 1 || outfit === 2 || (outfit === 5 && hh(20) % 2 === 0)
    readonly property real skirtLen: (outfit === 1 ? 0.31 : (outfit === 2 ? 0.44 : 0.38)) - 0.02 * (hh(25) % 3)
    readonly property color coat: topCol
    readonly property color skin: pick(["#d4a3b8", "#b9849f", "#9c7396", "#c49aa8"], 8)
    readonly property color hair: pick(["#141838", "#2a1f45", "#3a2236", "#1d3a50", "#2c2238", "#e8c97a", "#f2dc9a", "#d9b26a"], 9)   // last three: blonde
    // 0 short, 1 long, 2 bun, 3 ponytail
    readonly property int hairStyle: [[0, 0, 0, 3], [0, 1, 1, 2], [1, 2, 1, 2], [0, 3, 0, 2], [1, 0, 3, 0], [3, 1, 3, 2]][outfit][hh(21) % 4]
    readonly property color shoe: outfit === 3 ? accent : ink
    readonly property real torsoW: outfit === 4 ? 0.29 : (outfit === 3 && hoodie ? 0.26 : (outfit === 1 ? 0.25 : 0.24))
    readonly property real torsoBot: outfit === 4 ? 0.1 : (outfit === 3 ? 0.08 : 0.05)
    readonly property real armK: outfit === 4 ? 1.3 : (hoodie ? 1.12 : 1.0)

    // ---------------- gait
    readonly property bool moving: mode === "walk" || mode === "toVend"
    readonly property real sinP: Math.sin(phase)
    readonly property real cosP: Math.cos(phase)
    readonly property real gA: moving ? (run ? 40 : 24) : 0
    readonly property real kB: moving ? (run ? 90 : 40) : 0
    readonly property bool crouching: mode === "buy" && st > 1.2 && st < 2.4
    readonly property real crouch: crouching ? 0.1 * h : 0
    readonly property real bob: moving ? -(run ? 0.03 : 0.012) * h * Math.cos(2 * phase)
                                       : 0.004 * h * Math.sin(st * 1.7 + pid)
    readonly property real hipY: -0.49 * h + crouch + bob
    readonly property real tilt: run ? 10 : (crouching ? 24 : (dog && moving ? 4 : 2))
    readonly property bool talking: mode === "chat" && ((Math.floor(st / 1.8) + pid) % 2 === 0)

    readonly property real thighF: crouching ? -60 : (moving ? -gA * sinP : 3)
    readonly property real kneeF: crouching ? 95 : kB * Math.max(0, cosP)
    readonly property real thighB: crouching ? -25 : (moving ? gA * sinP : -3)
    readonly property real kneeB: crouching ? 70 : kB * Math.max(0, -cosP)

    readonly property var pose: computePose()
    function computePose() {
        var a = gA * 0.85 * sinP, fo = run ? -100 : -16;
        var r = { uf: a, ff: fo, ub: -a, fb: fo, head: run ? -6 : 0 };
        if (dog && moving) { r.uf = -22 + a * 0.2; r.ff = -30; }
        if (phone && moving) { r.uf = -25; r.ff = -95; r.head = 12; }
        if (mode === "buy") {
            if (st < 1.2) { r.uf = -78; r.ff = -12; r.head = -4; }
            else if (st < 2.4) { r.uf = -15; r.ff = -15; r.ub = 10; r.head = 20; }
            else { r.uf = -30; r.ff = -105; r.ub = -20; r.fb = -90; r.head = 8; }
        } else if (mode === "lean") {
            r.uf = -55; r.ff = -40; r.ub = -45; r.fb = -40; r.head = -6 + 7 * Math.sin(st * 0.6);
        } else if (mode === "chat") {
            if (talking) { r.uf = -35 + 18 * Math.sin(st * 3.1 + pid); r.ff = -70 + 30 * Math.sin(st * 4.7); r.head = 5 * Math.sin(st * 5); }
            else { r.uf = 4; r.ff = -10; r.head = 3 + 3 * Math.sin(st * 1.3); if (drink) { r.uf = -20; r.ff = -80; } }
        } else if (mode === "watch") {
            r.uf = -70; r.ff = -100; r.head = 22;
        } else if (mode === "photo") {
            r.uf = -125; r.ff = -35; r.ub = -110; r.fb = -55; r.head = -14;
        }
        if (act === "sip") { r.uf = -40; r.ff = -145; r.head = -16; }
        else if (act === "wave") { r.uf = -165; r.ff = -20 + 28 * Math.sin(st * 14); r.head = 8; }
        return r;
    }
    // front hand position in body coords (for the leash)
    function handF() {
        var d2r = Math.PI / 180, t = tilt * d2r, L = 0.165 * h;
        var sx = 0.34 * h * Math.sin(t), sy = hipY - 0.34 * h * Math.cos(t);
        var a1 = t + pose.uf * d2r, a2 = a1 + pose.ff * d2r;
        return [sx - L * Math.sin(a1) - L * Math.sin(a2), sy + L * Math.cos(a1) + L * Math.cos(a2)];
    }

    // ---------------- cyclist IK
    readonly property real bR: 0.16 * h
    readonly property var bb: [-0.02 * h, -0.2 * h]
    readonly property var hip: [-0.1 * h, -0.57 * h]
    function ikLeg(off) {
        var c = phase + off, px = bb[0] + 0.075 * h * Math.cos(c), py = bb[1] + 0.075 * h * Math.sin(c);
        var l1 = 0.27 * h, l2 = 0.28 * h, dx = px - hip[0], dy = py - hip[1];
        var d = Math.min(Math.sqrt(dx * dx + dy * dy), l1 + l2 - 0.5);
        var al = Math.atan2(dy, dx), be = Math.acos(Math.max(-1, Math.min(1, (l1 * l1 + d * d - l2 * l2) / (2 * l1 * d))));
        var k1 = [hip[0] + l1 * Math.cos(al - be), hip[1] + l1 * Math.sin(al - be)];
        var k2 = [hip[0] + l1 * Math.cos(al + be), hip[1] + l1 * Math.sin(al + be)];
        var k = k1[0] > k2[0] ? k1 : k2;          // knee forward
        return { kx: k[0], ky: k[1], px: px, py: py };
    }
    readonly property var legA: cyclist ? ikLeg(0) : null
    readonly property var legB: cyclist ? ikLeg(Math.PI) : null

    // segment from (x1,y1) to (x2,y2)
    component Seg: Rectangle {
        property real x1; property real y1; property real x2; property real y2
        property real w: 0.06 * p.h
        x: x1 - w / 2; y: y1; width: w; radius: w / 2
        height: Math.sqrt((x2 - x1) * (x2 - x1) + (y2 - y1) * (y2 - y1)) + w * 0.3
        transformOrigin: Item.Top
        rotation: Math.atan2(-(x2 - x1), y2 - y1) * 180 / Math.PI
        antialiasing: true
    }

    // tapered garment hanging from the hip (coat tail, dress, pleated skirt); swings with the gait
    component Skirt: Item {
        property real len: 0.3 * p.h
        property real topW: 0.24 * p.h
        property real botW: 0.36 * p.h
        property color col: "#444"
        property color hemCol: "transparent"
        property int pleats: 0
        property real sw: 0
        property real flare: 0
        property bool rimOn: true
        width: 0; height: 0
        rotation: sw
        transform: Scale { origin.x: 0; origin.y: 0; xScale: 1 + flare }
        Shape {
            preferredRendererType: Shape.CurveRenderer
            ShapePath {
                fillColor: col; strokeColor: "transparent"
                startX: -topW / 2; startY: 0
                PathLine { x: topW / 2; y: 0 }
                PathLine { x: botW / 2; y: len }
                PathLine { x: -botW / 2; y: len }
                PathLine { x: -topW / 2; y: 0 }
            }
            ShapePath {
                strokeColor: hemCol; strokeWidth: Math.max(1.5, 0.018 * p.h); fillColor: "transparent"
                capStyle: ShapePath.FlatCap
                startX: -botW / 2; startY: len - 0.01 * p.h
                PathLine { x: botW / 2; y: len - 0.01 * p.h }
            }
            ShapePath {
                strokeColor: rimOn ? p.rim : "transparent"; strokeWidth: Math.max(1.5, 0.022 * p.h); fillColor: "transparent"
                capStyle: ShapePath.RoundCap
                startX: topW / 2; startY: 0.03 * p.h
                PathLine { x: botW / 2; y: len }
            }
        }
        Repeater {
            model: pleats
            Rectangle {
                readonly property real tx: -topW / 2 + (index + 0.5) * topW / pleats
                readonly property real bx: -botW / 2 + (index + 0.5) * botW / pleats
                x: tx; y: 0; width: Math.max(1, 0.012 * p.h); height: len
                transformOrigin: Item.Top
                rotation: -Math.atan2(bx - tx, len) * 180 / Math.PI
                color: Qt.darker(col, 1.35); opacity: 0.7
            }
        }
    }

    // ground shadow
    Rectangle {
        x: -width / 2; y: -height / 2
        width: (p.cyclist ? 0.95 : 0.42) * p.h; height: 0.045 * p.h; radius: height / 2
        color: "#0a0c24"; opacity: 0.3
    }

    Item {
        id: body
        transform: Scale { xScale: p.face; origin.x: 0 }

        // ======================= walker
        Item {
            visible: !p.cyclist

            // ---- dog on a leash
            Item {
                id: dogItem
                visible: p.dog
                x: 0.5 * p.h
                readonly property real dp: p.phase * 1.7
                readonly property bool trot: p.moving
                Repeater {
                    model: 4
                    Rectangle {
                        x: [-0.13, -0.08, 0.09, 0.14][index] * p.h; y: -0.17 * p.h
                        width: 0.035 * p.h; height: 0.17 * p.h; radius: width / 2
                        color: index % 2 ? "#232858" : "#1a1e4a"
                        transformOrigin: Item.Top
                        rotation: dogItem.trot ? 28 * Math.sin(dogItem.dp + [0, Math.PI, Math.PI, 0][index]) : 0
                    }
                }
                Rectangle { x: -0.16 * p.h; y: -0.28 * p.h; width: 0.34 * p.h; height: 0.13 * p.h; radius: height / 2; color: "#232858"
                            rotation: dogItem.trot ? 2 * Math.sin(dogItem.dp * 2) : 0 }
                Rectangle { x: -0.1 * p.h; y: -0.285 * p.h; width: 0.24 * p.h; height: 0.025 * p.h; radius: height / 2; color: p.rim; opacity: 0.45 }
                Item {          // tail
                    x: -0.15 * p.h; y: -0.25 * p.h
                    rotation: -50 + 28 * Math.sin(p.phase * 3 + p.st * 9)
                    Rectangle { x: -0.015 * p.h; y: -0.13 * p.h; width: 0.03 * p.h; height: 0.13 * p.h; radius: width / 2; color: "#232858" }
                }
                Item {          // head (sniffs when stopped)
                    x: 0.16 * p.h; y: -0.25 * p.h
                    rotation: dogItem.trot ? -5 + 4 * Math.sin(dogItem.dp * 2) : 35 + 10 * Math.sin(p.st * 7)
                    Rectangle { x: -0.02 * p.h; y: -0.1 * p.h; width: 0.13 * p.h; height: 0.12 * p.h; radius: 0.05 * p.h; color: "#262c5e" }
                    Rectangle { x: 0.08 * p.h; y: -0.05 * p.h; width: 0.09 * p.h; height: 0.06 * p.h; radius: 0.025 * p.h; color: "#262c5e" }
                    Rectangle { x: 0.0 * p.h; y: -0.13 * p.h; width: 0.045 * p.h; height: 0.08 * p.h; radius: width / 2; color: "#1a1e4a"
                                rotation: -20 + 15 * Math.sin(p.phase * 2) }
                    Rectangle { x: 0.0; y: -0.005 * p.h; width: 0.06 * p.h; height: 0.018 * p.h; color: p.accent }   // collar
                }
            }
            Seg {          // leash
                visible: p.dog
                readonly property var hp: p.handF()
                x1: hp[0]; y1: hp[1]; x2: 0.68 * p.h; y2: -0.26 * p.h
                w: Math.max(1, 0.012 * p.h); color: p.accent; opacity: 0.85
            }

            // ---- legs (back first)
            Repeater {
                model: 2
                Item {
                    readonly property bool front: index === 1
                    x: 0; y: p.hipY
                    rotation: front ? p.thighF : p.thighB
                    Rectangle { x: -0.05 * p.h; y: -0.02 * p.h; width: 0.1 * p.h; height: 0.28 * p.h; radius: width / 2
                                color: Qt.darker(p.legCol, parent.front ? 1.0 : 1.4) }
                    Item {
                        y: 0.245 * p.h
                        rotation: parent.front ? p.kneeF : p.kneeB
                        Rectangle { x: -0.042 * p.h; y: -0.01 * p.h; width: 0.084 * p.h; height: 0.25 * p.h; radius: width / 2
                                    color: Qt.darker(p.legCol, parent.parent.front ? 1.0 : 1.4) }
                        Rectangle { x: -0.045 * p.h; y: 0.215 * p.h; width: 0.13 * p.h; height: 0.045 * p.h; radius: height / 2
                                    color: p.shoe }
                    }
                }
            }

            // ---- coat tail / dress / skirt (over the legs, under the torso)
            readonly property real swing: p.moving ? -0.2 * p.gA * p.sinP : 1.3 * Math.sin(p.st * 1.5 + p.pid)
            readonly property real fl: p.moving ? 0.09 * Math.abs(p.sinP) : 0
            Skirt {
                visible: p.hasSkirt
                y: p.hipY - 0.03 * p.h
                len: p.skirtLen * p.h; topW: 0.21 * p.h; botW: (p.outfit === 2 ? 0.40 : 0.34) * p.h
                col: Qt.darker(p.skirtCol, 1.4); sw: -parent.swing * 0.8; flare: parent.fl; rimOn: false
            }
            Skirt {
                visible: p.hasSkirt
                y: p.hipY - 0.03 * p.h
                len: p.skirtLen * p.h; topW: 0.23 * p.h; botW: (p.outfit === 2 ? 0.37 : 0.33) * p.h
                col: p.skirtCol; sw: parent.swing; flare: parent.fl * 0.6
                hemCol: p.outfit === 2 ? p.accent : (p.outfit === 1 ? Qt.darker(p.skirtCol, 1.3) : "transparent")
                pleats: p.outfit === 5 ? 5 : 0
            }

            // ---- upper body (tilts around the hip)
            Item {
                id: upper
                y: p.hipY
                rotation: p.tilt
                // back arm (+ briefcase / tote)
                Item {
                    y: -0.34 * p.h
                    rotation: p.pose.ub
                    Rectangle { x: -0.035 * p.h * p.armK; y: -0.02 * p.h; width: 0.07 * p.h * p.armK; height: 0.19 * p.h; radius: width / 2; color: Qt.darker(p.topCol, 1.4) }
                    Item {
                        y: 0.165 * p.h
                        rotation: p.pose.fb
                        Rectangle { x: -0.03 * p.h * p.armK; y: -0.01 * p.h; width: 0.06 * p.h * p.armK; height: 0.18 * p.h; radius: width / 2; color: Qt.darker(p.topCol, 1.5) }
                        Rectangle { x: -0.028 * p.h; y: 0.15 * p.h; width: 0.056 * p.h; height: 0.058 * p.h; radius: width / 2; color: Qt.darker(p.skin, 1.3) }   // hand
                        Item {
                            y: 0.17 * p.h
                            visible: !p.dog && p.mode !== "photo" && (p.outfit === 0 || p.outfit === 2)
                            rotation: -(p.tilt + p.pose.ub + p.pose.fb)
                            Rectangle { x: -0.012 * p.h; y: -0.01 * p.h; width: 0.024 * p.h; height: 0.05 * p.h; color: p.ink }
                            Rectangle {      // tote handle
                                visible: p.outfit === 2
                                x: -0.035 * p.h; y: 0.0; width: 0.07 * p.h; height: 0.09 * p.h; radius: 0.03 * p.h
                                color: "transparent"; border.color: "#6a4a80"; border.width: Math.max(1, 0.011 * p.h)
                            }
                            Rectangle {      // briefcase (salaryman) or tote
                                x: p.outfit === 0 ? -0.08 * p.h : -0.07 * p.h; y: p.outfit === 0 ? 0.03 * p.h : 0.06 * p.h
                                width: (p.outfit === 0 ? 0.17 : 0.14) * p.h; height: (p.outfit === 0 ? 0.12 : 0.15) * p.h; radius: 0.015 * p.h
                                color: p.outfit === 0 ? "#5a3350" : "#d6c2ec"
                                Rectangle { visible: p.outfit === 0; x: 0; y: parent.height * 0.4; width: parent.width; height: Math.max(1, 0.01 * p.h); color: "#2a1830" }
                                Rectangle { visible: p.outfit === 2; x: 0; y: 0; width: parent.width; height: 0.03 * p.h; color: p.accent }
                            }
                        }
                    }
                }
                // backpack (casual)
                Rectangle {
                    visible: p.outfit === 3
                    x: -0.2 * p.h; y: -0.37 * p.h; width: 0.13 * p.h; height: 0.3 * p.h; radius: 0.045 * p.h
                    color: Qt.darker(p.accent, 1.5)
                    Rectangle { x: 0.02 * p.h; y: 0.17 * p.h; width: 0.09 * p.h; height: 0.07 * p.h; radius: 0.02 * p.h; color: Qt.darker(p.accent, 1.9) }
                }
                // torso: jacket / coat / hoodie / puffer
                Rectangle { x: -0.15 * p.h; y: -0.4 * p.h; width: 0.1 * p.h; height: 0.1 * p.h; radius: width / 2    // hood bulge
                            visible: p.hoodie; color: p.topCol }
                Rectangle { x: -p.torsoW / 2 * p.h; y: -0.39 * p.h; width: p.torsoW * p.h; height: (0.39 + p.torsoBot) * p.h; radius: 0.07 * p.h; color: p.topCol }
                Rectangle { x: (p.torsoW / 2 - 0.04) * p.h; y: -0.36 * p.h; width: 0.026 * p.h; height: (0.31 + p.torsoBot) * p.h; radius: width / 2; color: p.rim; opacity: 0.55 }
                // neck
                Rectangle { x: -0.01 * p.h; y: -0.44 * p.h; width: 0.06 * p.h; height: 0.07 * p.h; color: Qt.darker(p.skin, 1.2) }
                // salaryman + student: white shirt, collar, tie
                Rectangle { visible: p.outfit === 0 || p.outfit === 5; x: 0.01 * p.h; y: -0.385 * p.h; width: 0.09 * p.h; height: 0.2 * p.h; radius: 0.02 * p.h; color: "#e6ecff" }
                Rectangle { visible: p.outfit === 0 || p.outfit === 5; x: -0.02 * p.h; y: -0.425 * p.h; width: 0.1 * p.h; height: 0.045 * p.h; radius: 0.015 * p.h; color: "#f4f7ff" }
                Rectangle { visible: p.outfit === 0; x: 0.046 * p.h; y: -0.38 * p.h; width: 0.026 * p.h; height: 0.17 * p.h; radius: 0.01 * p.h; color: p.accent }
                Rectangle { visible: p.outfit === 5; x: 0.04 * p.h; y: -0.38 * p.h; width: 0.04 * p.h; height: 0.04 * p.h; radius: 0.01 * p.h; color: p.accent }   // bow
                Rectangle { visible: p.outfit === 0 || p.outfit === 5; x: 0.005 * p.h; y: -0.385 * p.h; width: 0.02 * p.h; height: 0.2 * p.h; radius: width / 2; color: Qt.darker(p.topCol, 1.5) }   // lapel
                Rectangle { visible: p.outfit === 0 || p.outfit === 5; x: 0.085 * p.h; y: -0.385 * p.h; width: 0.018 * p.h; height: 0.2 * p.h; radius: width / 2; color: Qt.darker(p.topCol, 1.5) }
                // trench: belt, collar, pocket line
                Rectangle { visible: p.outfit === 1; x: -0.125 * p.h; y: -0.1 * p.h; width: 0.25 * p.h; height: 0.04 * p.h; color: Qt.darker(p.topCol, 1.5) }
                Rectangle { visible: p.outfit === 1; x: 0.0; y: -0.41 * p.h; width: 0.1 * p.h; height: 0.1 * p.h; radius: 0.02 * p.h; color: Qt.darker(p.topCol, 1.3); rotation: 8 }
                Rectangle { visible: p.outfit === 1; x: 0.05 * p.h; y: -0.34 * p.h; width: 0.012 * p.h; height: 0.3 * p.h; color: Qt.darker(p.topCol, 1.4); opacity: 0.8 }
                // dress: dress bodice at the cardigan front
                Rectangle { visible: p.outfit === 2; x: 0.03 * p.h; y: -0.37 * p.h; width: 0.07 * p.h; height: 0.3 * p.h; radius: 0.02 * p.h; color: p.skirtCol }
                // casual: hoodie pocket + strings / tee stripe
                Rectangle { visible: p.hoodie; x: -0.07 * p.h; y: -0.1 * p.h; width: 0.15 * p.h; height: 0.08 * p.h; radius: 0.02 * p.h; color: Qt.darker(p.topCol, 1.3) }
                Rectangle { visible: p.hoodie; x: 0.04 * p.h; y: -0.36 * p.h; width: 0.012 * p.h; height: 0.1 * p.h; radius: width / 2; color: "#e9eeff" }
                Rectangle { visible: p.outfit === 3 && !p.hoodie; x: -0.12 * p.h; y: -0.24 * p.h; width: 0.24 * p.h; height: 0.04 * p.h; color: "#e9eeff"; opacity: 0.85 }
                // puffer: quilting bands, hem
                Repeater {
                    model: p.outfit === 4 ? 3 : 0
                    Rectangle { x: -0.14 * p.h; y: (-0.26 + index * 0.12) * p.h; width: 0.28 * p.h; height: Math.max(1.5, 0.014 * p.h); color: Qt.darker(p.topCol, 1.5); opacity: 0.85 }
                }
                // student shoulder bag strap + bag
                Rectangle { visible: p.outfit === 5; x: 0.05 * p.h; y: -0.37 * p.h; width: Math.max(2, 0.025 * p.h); height: 0.4 * p.h; transformOrigin: Item.Top; rotation: 20; color: "#4b2c48" }
                Rectangle { visible: p.outfit === 5; x: -0.19 * p.h; y: -0.04 * p.h; width: 0.14 * p.h; height: 0.1 * p.h; radius: 0.02 * p.h; color: "#6a3a60"
                            Rectangle { x: 0; y: 0; width: parent.width; height: 0.035 * p.h; radius: 0.02 * p.h; color: p.accent; opacity: 0.8 } }
                // scarf: trench, puffer, some casuals
                Rectangle { visible: p.scarf; x: -0.11 * p.h; y: -0.43 * p.h; width: 0.21 * p.h; height: 0.075 * p.h; radius: height / 2; color: p.accent }
                Rectangle { visible: p.scarf; x: 0.03 * p.h; y: -0.4 * p.h; width: 0.05 * p.h; height: 0.2 * p.h; radius: 0.015 * p.h; color: p.accent
                            rotation: p.moving ? 4 * p.sinP : 0; transformOrigin: Item.Top }
                // head
                Item {
                    x: 0.01 * p.h; y: -0.39 * p.h
                    rotation: p.pose.head
                    // hair behind
                    Rectangle { x: -0.095 * p.h; y: -0.185 * p.h; width: 0.09 * p.h; height: (p.hairStyle === 1 ? 0.34 : 0.13) * p.h; radius: 0.04 * p.h; color: p.hair }
                    Rectangle { visible: p.hairStyle === 2; x: -0.125 * p.h; y: -0.21 * p.h; width: 0.075 * p.h; height: width; radius: width / 2; color: p.hair }   // bun
                    Item {          // ponytail
                        visible: p.hairStyle === 3
                        x: -0.08 * p.h; y: -0.16 * p.h
                        rotation: 25 + (p.moving ? 14 * Math.sin(p.phase * 2) : 4 * Math.sin(p.st * 2))
                        Rectangle { x: -0.02 * p.h; y: 0; width: 0.045 * p.h; height: 0.21 * p.h; radius: width / 2; color: p.hair }
                    }
                    Rectangle { x: -0.075 * p.h; y: -0.175 * p.h; width: 0.15 * p.h; height: 0.17 * p.h; radius: 0.075 * p.h; color: p.skin }
                    Rectangle { x: -0.082 * p.h; y: -0.19 * p.h; width: 0.13 * p.h; height: 0.095 * p.h; radius: 0.045 * p.h; color: p.hair }   // hair top
                    Rectangle { x: 0.03 * p.h; y: -0.185 * p.h; width: 0.045 * p.h; height: 0.04 * p.h; radius: 0.02 * p.h; color: p.hair }   // fringe
                    Rectangle { x: 0.035 * p.h; y: -0.1 * p.h; width: 0.014 * p.h; height: 0.014 * p.h; radius: width / 2; color: p.ink }   // eye
                    // beanie (puffer)
                    Rectangle { visible: p.outfit === 4; x: -0.09 * p.h; y: -0.21 * p.h; width: 0.175 * p.h; height: 0.09 * p.h; radius: 0.035 * p.h; color: p.accent }
                    Rectangle { visible: p.outfit === 4; x: -0.095 * p.h; y: -0.135 * p.h; width: 0.185 * p.h; height: 0.026 * p.h; radius: 0.01 * p.h; color: Qt.darker(p.accent, 1.3) }
                    Rectangle { visible: p.outfit === 4; x: -0.03 * p.h; y: -0.245 * p.h; width: 0.05 * p.h; height: width; radius: width / 2; color: Qt.lighter(p.accent, 1.2) }
                    // cap or headphones (casual)
                    Rectangle { visible: p.capOn; x: -0.085 * p.h; y: -0.21 * p.h; width: 0.16 * p.h; height: 0.085 * p.h; radius: 0.04 * p.h; color: Qt.darker(p.topCol, 1.2) }
                    Rectangle { visible: p.capOn; x: 0.04 * p.h; y: -0.14 * p.h; width: 0.085 * p.h; height: 0.022 * p.h; radius: height / 2; color: Qt.darker(p.topCol, 1.5) }
                    Item {
                        visible: p.outfit === 3 && !p.capOn
                        x: -0.085 * p.h; y: -0.205 * p.h; width: 0.17 * p.h; height: 0.09 * p.h; clip: true
                        Rectangle { width: 0.17 * p.h; height: 0.18 * p.h; radius: width / 2; color: "transparent"; border.color: p.accent; border.width: Math.max(1.5, 0.014 * p.h) }
                    }
                    Rectangle { visible: p.outfit === 3 && !p.capOn; x: -0.05 * p.h; y: -0.125 * p.h; width: 0.05 * p.h; height: 0.065 * p.h; radius: 0.02 * p.h; color: p.accent }
                    Rectangle { x: 0.05 * p.h; y: -0.15 * p.h; width: 0.02 * p.h; height: 0.1 * p.h; radius: width / 2; color: p.rim; opacity: 0.65 }
                }
                // front arm (+ can / phone)
                Item {
                    y: -0.34 * p.h
                    rotation: p.pose.uf
                    Rectangle { x: -0.035 * p.h * p.armK; y: -0.02 * p.h; width: 0.07 * p.h * p.armK; height: 0.19 * p.h; radius: width / 2; color: Qt.darker(p.topCol, 1.05) }
                    Item {
                        y: 0.165 * p.h
                        rotation: p.pose.ff
                        Rectangle { x: -0.03 * p.h * p.armK; y: -0.01 * p.h; width: 0.06 * p.h * p.armK; height: 0.18 * p.h; radius: width / 2; color: p.topCol }
                        Rectangle { x: -0.028 * p.h; y: 0.15 * p.h; width: 0.056 * p.h; height: 0.058 * p.h; radius: width / 2; color: p.skin }   // hand
                        Rectangle {          // canned coffee
                            visible: p.drink && !p.phone && p.mode !== "photo" || (p.mode === "buy" && p.st > 2.4)
                            x: -0.035 * p.h; y: 0.15 * p.h; width: 0.065 * p.h; height: 0.1 * p.h; radius: 0.015 * p.h
                            color: p.tint % 2 ? "#ff6fb5" : "#6fe0ff"
                        }
                        Rectangle {          // phone
                            visible: p.phone || p.mode === "photo"
                            x: -0.03 * p.h; y: 0.15 * p.h; width: 0.06 * p.h; height: 0.09 * p.h; radius: 0.01 * p.h
                            color: "#9ff4ff"
                            Rectangle { anchors.centerIn: parent; width: parent.width * 3; height: width; radius: width / 2; color: "#9ff4ff"; opacity: 0.18 }
                            Rectangle {      // camera flash
                                anchors.centerIn: parent; width: p.h * (0.3 + 0.9 * p.flash); height: width; radius: width / 2
                                color: "#ffffff"; opacity: 0.85 * p.flash; visible: p.flash > 0.01
                            }
                        }
                    }
                }
            }
        }

        // ======================= cyclist
        Item {
            visible: p.cyclist
            // back leg
            Seg { x1: p.hip[0]; y1: p.hip[1]; x2: p.legB ? p.legB.kx : 0; y2: p.legB ? p.legB.ky : 0; w: 0.09 * p.h; color: Qt.darker(p.legCol, 1.4) }
            Seg { x1: p.legB ? p.legB.kx : 0; y1: p.legB ? p.legB.ky : 0; x2: p.legB ? p.legB.px : 0; y2: p.legB ? p.legB.py : 0; w: 0.075 * p.h; color: Qt.darker(p.legCol, 1.5) }
            // wheels
            Repeater {
                model: 2
                Item {
                    x: (index === 0 ? -0.37 : 0.37) * p.h; y: -p.bR
                    Rectangle { x: -p.bR; y: -p.bR; width: 2 * p.bR; height: width; radius: width / 2
                                color: "transparent"; border.color: p.ink; border.width: Math.max(2, 0.028 * p.h); antialiasing: true }
                    Rectangle { x: -p.bR * 0.86; y: -p.bR * 0.86; width: 1.72 * p.bR; height: width; radius: width / 2
                                color: "transparent"; border.color: "#3a4290"; border.width: Math.max(1, 0.008 * p.h); antialiasing: true }
                    Item {
                        rotation: p.phase * 57.3 * 1.6
                        Repeater {
                            model: 4
                            Rectangle { x: -p.bR * 0.85; y: -0.5; width: 1.7 * p.bR; height: Math.max(1, 0.006 * p.h); color: "#5560b0"; opacity: 0.8
                                        rotation: index * 45; antialiasing: true }
                        }
                    }
                    Rectangle { x: -0.02 * p.h; y: -0.02 * p.h; width: 0.04 * p.h; height: width; radius: width / 2; color: "#5560b0" }
                }
            }
            // frame
            Shape {
                preferredRendererType: Shape.CurveRenderer
                ShapePath {
                    strokeColor: p.accent; strokeWidth: Math.max(2, 0.03 * p.h); fillColor: "transparent"
                    capStyle: ShapePath.RoundCap; joinStyle: ShapePath.RoundJoin
                    startX: -0.37 * p.h; startY: -p.bR
                    PathLine { x: p.bb[0]; y: p.bb[1] }               // chain stay
                    PathLine { x: -0.12 * p.h; y: -0.5 * p.h }        // seat tube
                    PathLine { x: -0.37 * p.h; y: -p.bR }             // seat stay
                    PathMove { x: -0.12 * p.h; y: -0.5 * p.h }
                    PathLine { x: 0.27 * p.h; y: -0.5 * p.h }         // top tube
                    PathLine { x: p.bb[0]; y: p.bb[1] }               // down tube
                    PathMove { x: 0.27 * p.h; y: -0.5 * p.h }
                    PathLine { x: 0.37 * p.h; y: -p.bR }              // fork
                    PathMove { x: 0.27 * p.h; y: -0.5 * p.h }
                    PathLine { x: 0.25 * p.h; y: -0.6 * p.h }         // stem
                    PathLine { x: 0.31 * p.h; y: -0.61 * p.h }        // bar
                }
            }
            Rectangle { x: -0.19 * p.h; y: -0.545 * p.h; width: 0.15 * p.h; height: 0.035 * p.h; radius: height / 2; color: p.ink }   // saddle
            // crank + pedals
            Seg { x1: p.bb[0]; y1: p.bb[1]; x2: p.legA ? p.legA.px : 0; y2: p.legA ? p.legA.py : 0; w: 0.025 * p.h; color: "#8a93d8" }
            Seg { x1: p.bb[0]; y1: p.bb[1]; x2: p.legB ? p.legB.px : 0; y2: p.legB ? p.legB.py : 0; w: 0.025 * p.h; color: "#5560b0" }
            // rider torso, head, arm
            Seg { x1: 0.16 * p.h; y1: -0.93 * p.h; x2: p.hip[0]; y2: p.hip[1]; w: 0.22 * p.h; color: p.coat }
            Seg { x1: 0.16 * p.h; y1: -0.88 * p.h; x2: 0.25 * p.h; y2: -0.74 * p.h; w: 0.065 * p.h; color: Qt.darker(p.topCol, 1.1) }
            Seg { x1: 0.25 * p.h; y1: -0.74 * p.h; x2: 0.3 * p.h; y2: -0.61 * p.h; w: 0.055 * p.h; color: Qt.darker(p.topCol, 1.1) }
            Rectangle { x: 0.145 * p.h; y: -0.95 * p.h; width: 0.06 * p.h; height: 0.06 * p.h; color: Qt.darker(p.skin, 1.2) }   // neck
            Rectangle { x: -0.18 * p.h; y: -0.93 * p.h; width: 0.12 * p.h; height: 0.2 * p.h; radius: 0.04 * p.h; rotation: -12; visible: p.hh(27) % 2 === 0; color: Qt.darker(p.accent, 1.5) }   // backpack
            Rectangle { x: 0.28 * p.h; y: -0.66 * p.h; width: 0.05 * p.h; height: 0.05 * p.h; radius: width / 2; color: p.skin }   // hand
            Rectangle { x: 0.15 * p.h; y: -1.09 * p.h; width: 0.15 * p.h; height: 0.17 * p.h; radius: 0.075 * p.h; color: p.skin }
            Rectangle { x: 0.2 * p.h; y: -0.84 * p.h; width: 0.2 * p.h; height: 0.04 * p.h; radius: 0.02 * p.h; color: p.accent }   // scarf
            Rectangle { x: 0.14 * p.h; y: -1.11 * p.h; width: 0.17 * p.h; height: 0.09 * p.h; radius: 0.045 * p.h; color: p.hh(28) % 2 ? "#6fe0ff" : "#ff6fb5" }   // helmet
            Rectangle { x: 0.25 * p.h; y: -1.06 * p.h; width: 0.02 * p.h; height: 0.1 * p.h; radius: width / 2; color: p.rim; opacity: 0.65 }
            // front leg
            Seg { x1: p.hip[0]; y1: p.hip[1]; x2: p.legA ? p.legA.kx : 0; y2: p.legA ? p.legA.ky : 0; w: 0.1 * p.h; color: p.legCol }
            Seg { x1: p.legA ? p.legA.kx : 0; y1: p.legA ? p.legA.ky : 0; x2: p.legA ? p.legA.px : 0; y2: p.legA ? p.legA.py : 0; w: 0.08 * p.h; color: Qt.darker(p.legCol, 1.1) }
            // lights: white front lamp, blinking red rear
            Rectangle { x: 0.33 * p.h; y: -0.55 * p.h; width: 0.04 * p.h; height: 0.03 * p.h; radius: 0.01 * p.h; color: "#f4fbff" }
            Rectangle { x: 0.3 * p.h; y: -0.59 * p.h; width: 0.14 * p.h; height: 0.11 * p.h; radius: width / 2; color: "#bff4ff"; opacity: 0.3 }
            Rectangle { x: -0.47 * p.h; y: -0.42 * p.h; width: 0.035 * p.h; height: 0.03 * p.h; radius: 0.01 * p.h; color: "#ff3b5c"
                        opacity: Math.floor(p.phase * 0.6) % 2 ? 1 : 0.25 }
        }
    }
}
