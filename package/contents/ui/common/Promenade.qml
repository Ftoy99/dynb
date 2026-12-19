import QtQuick
import "sim.js" as Sim

// Foreground promenade: tiled walkway, railing, street lamps (flickering, with
// light pools), a cherry tree bending in the wind, an overflowing bin with
// pigeons, birds perching on the railing, the vending machine (display
// flicker, flash on purchase) and the commuters, cyclists and dog walkers.
Item {
    id: root
    property int seed: 61
    property int people: 7
    property int cyclists: 2
    readonly property real binX: 0.405
    property real wind: 0.3
    signal gust()
    property var windSim: Sim.createWind({ seed: seed + 4 })
    property var pigeons: Sim.createPigeons({ seed: seed + 5, homeX: binX, n: 2, rail: 3, tree: 3, railHy: walkY + 0.006 - railTop })
    property real speedMul: 1
    readonly property real s: height / 1440
    readonly property real walkY: 0.905
    readonly property real railTop: 0.842
    readonly property real vendX: 0.86
    readonly property var lampXs: [0.2, 0.36, 0.53, 0.7, 0.975]
    property var crowd: Sim.createCrowd({ seed: seed, n: people, vendX: vendX, cyclists: cyclists, pDog: 0.05 })
    property var flick: [Sim.createFlicker({ seed: seed + 1, rate: 0.04, outRate: 0.004 }),
                         Sim.createFlicker({ seed: seed + 2, rate: 0.03, outRate: 0.003 }),
                         Sim.createFlicker({ seed: seed + 3, rate: 0.35, depth: 0.9, outRate: 0.03 }),   // the bad bulb
                         Sim.createFlicker({ seed: seed + 4, rate: 0.05, outRate: 0.005 }),
                         Sim.createFlicker({ seed: seed + 6, rate: 0.08, depth: 0.6, outRate: 0.008 })]
    property var vendFlick: Sim.createFlicker({ seed: seed + 7, rate: 0.08, depth: 0.4 })
    property real flagT: 0
    property real paperPh: 0

    function laneY(lane) { return (0.918 + 0.06 * lane) * height; }
    function laneH(lane) { return 0.13 * height * (0.92 + 0.25 * lane); }

    // ---------------- static foreground (walkway, railing, lamp poles, tree trunk)
    Canvas {
        id: fg
        anchors.fill: parent
        renderTarget: Canvas.Image
        onWidthChanged: requestPaint()
        onHeightChanged: requestPaint()
        onPaint: {
            var c = getContext("2d"); c.reset();
            var W = width, H = height, s = root.s;
            // walkway
            var g = c.createLinearGradient(0, root.walkY * H, 0, H);
            g.addColorStop(0, "#2a2f66"); g.addColorStop(1, "#14183a");
            c.fillStyle = g; c.fillRect(0, root.walkY * H, W, H);
            // paving tiles: rows grow toward the viewer, joints staggered
            var y0 = root.walkY * H, rh = 0.011 * H, row = 0, r = Sim.makeRng(root.seed + 3);
            while (y0 < H) {
                var tw = rh * 3.4, off = (row % 2) * tw * 0.5;
                c.fillStyle = "rgba(10,12,40,0.55)"; c.fillRect(0, y0, W, Math.max(1, rh * 0.07));
                c.fillStyle = "rgba(255,170,220," + (0.1 - row * 0.012) + ")"; c.fillRect(0, y0 + rh * 0.07, W, Math.max(1, rh * 0.05));
                for (var tx = -off; tx < W; tx += tw) {
                    c.fillStyle = "rgba(10,12,40,0.45)"; c.fillRect(tx, y0, Math.max(1, rh * 0.07), rh);
                    if (r() < 0.25) { c.fillStyle = "rgba(255,255,255," + (0.015 + r() * 0.03) + ")"; c.fillRect(tx + 2, y0 + 2, tw - 4, rh - 3); }
                }
                y0 += rh; rh *= 1.28; row++;
            }
            c.fillStyle = "rgba(255,150,210,0.55)"; c.fillRect(0, root.walkY * H, W, 2 * s);
            // railing
            c.fillStyle = "#1b2152";
            c.fillRect(0, root.railTop * H, W, 5 * s);
            c.fillRect(0, (root.walkY - 0.012) * H, W, 4 * s);
            for (var x = 4 * s; x < W; x += 13 * s) c.fillRect(x, root.railTop * H, 2.6 * s, (root.walkY - root.railTop) * H);
            c.fillStyle = "rgba(255,160,215,0.5)"; c.fillRect(0, root.railTop * H, W, 1.5 * s);
            // overflowing bin
            var bx = root.binX * W, bb = (root.walkY + 0.006) * H, bh = 0.075 * H, bw = 0.046 * H;
            var trash = [["#3a2550", -0.2, 0.05, 0.55, 0.4], ["#2c2f6e", 0.25, 0.08, 0.5, 0.36], ["#46306a", 0.0, 0.22, 0.48, 0.38],
                         ["#ff6fb5", -0.32, 0.12, 0.14, 0.22], ["#6fe0ff", 0.34, 0.26, 0.12, 0.2], ["#d9c6ff", 0.12, 0.33, 0.3, 0.16]];
            for (var q = 0; q < trash.length; q++) {
                var tt = trash[q]; c.fillStyle = tt[0];
                c.beginPath(); c.ellipse(bx + tt[1] * bw - tt[3] * bw / 2, bb - bh - tt[2] * bh - tt[4] * bh / 2 + 0.1 * bh, tt[3] * bw, tt[4] * bh); c.fill();
            }
            var bg2 = c.createLinearGradient(bx - bw / 2, 0, bx + bw / 2, 0);
            bg2.addColorStop(0, "#1a2150"); bg2.addColorStop(0.7, "#2a3378"); bg2.addColorStop(1, "#ff8cc6");
            c.fillStyle = bg2;
            c.beginPath(); c.moveTo(bx - bw / 2, bb - bh); c.lineTo(bx + bw / 2, bb - bh); c.lineTo(bx + bw * 0.42, bb); c.lineTo(bx - bw * 0.42, bb); c.closePath(); c.fill();
            c.fillStyle = "rgba(10,12,40,0.45)";
            for (var rb = -2; rb <= 2; rb++) c.fillRect(bx + rb * bw * 0.17 - 1, bb - bh * 0.85, Math.max(1, 1.5 * s), bh * 0.75);
            c.fillStyle = "#151a44"; c.fillRect(bx - bw * 0.55, bb - bh - 0.08 * bh, bw * 1.1, 0.1 * bh);
            // litter on the ground
            c.fillStyle = "#d9c6ff"; c.globalAlpha = 0.8;
            c.beginPath(); c.ellipse(bx + bw * 0.7, bb - 0.02 * H * 0.3, bw * 0.25, bw * 0.16); c.fill();
            c.beginPath(); c.ellipse(bx - bw * 1.1, bb - 0.004 * H, bw * 0.2, bw * 0.13); c.fill();
            c.globalAlpha = 1; c.fillStyle = "#6fe0ff"; c.fillRect(bx + bw * 1.15, bb - bw * 0.12, bw * 0.24, bw * 0.12);
        }
    }

    // ---------------- cherry tree (wind)
    Tree { id: tree; anchors.fill: parent; baseX: 0.05; baseY: root.walkY; wind: root.wind }

    // ---------------- paper fluttering on top of the bin
    Rectangle {
        id: paper
        x: root.binX * root.width + 0.004 * root.height; y: (root.walkY - 0.08) * root.height
        width: 0.016 * root.height; height: 0.022 * root.height; radius: 2 * root.s
        color: "#f0e6ff"; opacity: 0.85
        transformOrigin: Item.Bottom
    }

    // ---------------- flag on the railing (shows the wind)
    Rectangle {   // pole
        x: 0.615 * root.width; y: (root.railTop - 0.1) * root.height
        width: 2.5 * root.s; height: 0.1 * root.height + 4 * root.s; color: "#2c3b8e"
        Rectangle { width: 7 * root.s; height: width; radius: width / 2; x: -2 * root.s; y: -4 * root.s; color: "#ffd2ea" }
    }
    Canvas {
        id: flag
        property real wave: 0
        property real wind: 0.3
        x: 0.615 * root.width + 3 * root.s; y: (root.railTop - 0.1) * root.height - 0.0183 * root.height
        width: 0.055 * root.height; height: 0.055 * root.height
        renderTarget: Canvas.Image
        onPaint: {
            var c = getContext("2d"); c.reset();
            var L = width * 0.8, fh = width * 0.36, y0 = height * 0.333;
            var droop = (1 - Math.min(1, wind * 1.3)) * 1.05, n = 8, top = [], bot = [];
            for (var i = 0; i <= n; i++) {
                var u = i / n, ang = droop * u;
                var px = Math.sin(Math.PI / 2 - ang) * L * u, py = y0 + Math.sin(ang) * L * u * 0.9;
                var wv = Math.sin(wave * 6 - u * 5) * fh * 0.22 * u;
                top.push([px, py + wv]);
                bot.push([px - Math.sin(ang) * fh * (1 - 0.3 * u), py + wv + Math.cos(ang) * fh * (1 - 0.3 * u)]);
            }
            var g = c.createLinearGradient(0, y0, 0, y0 + fh);
            g.addColorStop(0, "#ffffff"); g.addColorStop(1, "#eef0ff");
            c.fillStyle = g;
            c.beginPath(); c.moveTo(top[0][0], top[0][1]);
            for (var a = 1; a <= n; a++) c.lineTo(top[a][0], top[a][1]);
            for (var b = n; b >= 0; b--) c.lineTo(bot[b][0], bot[b][1]);
            c.closePath(); c.fill();
            // shading bands give the cloth folds
            c.fillStyle = "rgba(120,110,200,0.22)";
            for (var k = 0; k < n; k++) {
                if (Math.sin(wave * 6 - (k + 0.5) / n * 5) < 0) {
                    c.beginPath(); c.moveTo(top[k][0], top[k][1]); c.lineTo(top[k + 1][0], top[k + 1][1]);
                    c.lineTo(bot[k + 1][0], bot[k + 1][1]); c.lineTo(bot[k][0], bot[k][1]); c.closePath(); c.fill();
                }
            }
        }
    }

    // ---------------- lamps (flicker)
    Repeater {
        id: lamps
        model: root.lampXs.length
        Lamp {
            x: root.lampXs[index] * root.width; y: root.walkY * root.height
            sceneH: root.height; headY: 0.47; groundY: root.walkY; poolY: root.walkY + 0.03
        }
    }

    // ---------------- people + vending machine (sorted by lane via z)
    Item {
        id: actors
        anchors.fill: parent
        Image {
            id: vend
            readonly property real mh: 0.2 * root.height
            source: "../../images/vending.png"
            height: mh / (1245 / 1536); width: height * 1024 / 1536
            x: root.vendX * root.width - width / 2
            y: root.laneY(0) - 4 * root.s - height * (1390 / 1536)
            smooth: true; mipmap: true
            z: 0.5
            property real level: 1
            property real flash: 0
            Rectangle {          // display glow
                x: parent.width * 0.21; y: parent.height * 0.2; width: parent.width * 0.45; height: parent.height * 0.38
                radius: 4 * root.s; color: "#d8f4ff"; opacity: 0.12 + 0.25 * (1 - vend.level) + 0.5 * vend.flash
            }
        }
        Rectangle {               // light spill on the ground
            x: vend.x + vend.width * 0.1; y: root.laneY(0) - 6 * root.s
            width: vend.width * 0.8; height: 0.03 * root.height; radius: height / 2
            color: "#9fe6ff"; opacity: 0.08 * vend.level + 0.25 * vend.flash
            z: 0.4
        }
        Repeater {
            id: birds
            model: root.pigeons.birds.length
            Item {
                id: bird
                property real flap: 0
                property real peck: 0
                property bool flying: false
                property int face: 1
                readonly property real u: 0.011 * root.height
                z: 0.45
                width: 1; height: 1
                transform: Scale { xScale: bird.face; origin.x: 0 }
                Rectangle { x: -0.2 * bird.u; y: -0.5 * bird.u; width: 0.12 * bird.u; height: 0.5 * bird.u; color: "#ff8fb0"; visible: !bird.flying }
                Rectangle { x: 0.25 * bird.u; y: -0.5 * bird.u; width: 0.12 * bird.u; height: 0.5 * bird.u; color: "#ff8fb0"; visible: !bird.flying }
                Rectangle { x: -1.6 * bird.u; y: -1.25 * bird.u; width: 1.0 * bird.u; height: 0.5 * bird.u; radius: 0.2 * bird.u; color: "#2e3680"; rotation: -15 }  // tail
                Rectangle { x: -1.0 * bird.u; y: -1.6 * bird.u; width: 2.0 * bird.u; height: 1.2 * bird.u; radius: 0.6 * bird.u; color: "#3a4290" }       // body
                Rectangle { x: -0.6 * bird.u; y: -1.55 * bird.u; width: 1.3 * bird.u; height: 0.25 * bird.u; radius: 0.12 * bird.u; color: "#ff92cc"; opacity: 0.5 }
                Item {          // head + neck
                    x: 0.75 * bird.u; y: -1.4 * bird.u
                    rotation: 70 * bird.peck
                    Rectangle { x: -0.35 * bird.u; y: -0.95 * bird.u; width: 0.7 * bird.u; height: 0.9 * bird.u; radius: 0.35 * bird.u; color: "#3f4aa0" }
                    Rectangle { x: -0.3 * bird.u; y: -0.35 * bird.u; width: 0.6 * bird.u; height: 0.3 * bird.u; radius: 0.15 * bird.u; color: "#5ff4ff"; opacity: 0.55 }
                    Rectangle { x: 0.3 * bird.u; y: -0.7 * bird.u; width: 0.35 * bird.u; height: 0.15 * bird.u; color: "#ffb0d0" }
                }
                Repeater {      // wings (flapping in flight, folded otherwise)
                    model: 2
                    Rectangle {
                        x: -0.4 * bird.u; y: -1.4 * bird.u
                        width: 0.45 * bird.u; height: (bird.flying ? 1.9 : 0.9) * bird.u; radius: 0.2 * bird.u
                        color: index ? "#4651a8" : "#2a3170"
                        transformOrigin: Item.Top
                        rotation: bird.flying ? 180 + (index ? 1 : -1) * 10 + 70 * Math.sin(bird.flap) : 75
                        visible: bird.flying || index === 1
                    }
                }
            }
        }
        Repeater {
            id: folks
            model: root.people
            Person { visible: false }
        }
    }

    function tick(dt) {
        if (Sim.stepWind(windSim, dt)) gust();
        wind = windSim.value;
        tree.tick(dt);
        paperPh += dt * (1.5 + 3 * wind); paper.rotation = -15 + 20 * wind + 10 * Math.sin(paperPh);
        var ev = Sim.stepCrowd(crowd, dt);
        var TP = tree.perches, TS = [];
        for (var tp = 0; tp < TP.length; tp++) TS.push({ x: TP[tp].x, hy: walkY + 0.006 - TP[tp].y });
        pigeons.treeSpots = TS;
        Sim.stepPigeons(pigeons, dt, crowd.agents);
        var gy = (walkY + 0.006) * height, PB = pigeons.birds;
        for (var b = 0; b < PB.length; b++) {
            var bi = birds.itemAt(b), pb = PB[b];
            if (!bi) continue;
            bi.visible = pb.state !== "away";
            bi.x = pb.x * width; bi.y = gy - pb.hy * height;
            bi.face = pb.face; bi.peck = pb.peck; bi.flap = pb.flap;
            bi.flying = pb.state === "fly" || pb.state === "land";
            bi.z = pb.rail && !bi.flying ? 0.3 : 0.45;
            bi.scale = pb.tree ? 0.75 : 1;
        }
        for (var e = 0; e < ev.length; e++) if (ev[e].type === "vend") vend.flash = 1;
        vend.flash = Math.max(0, vend.flash - dt * 1.2);
        vend.level = Sim.stepFlicker(vendFlick, dt);
        flagT += dt * (0.3 + 0.7 * wind); flag.wave = flagT; flag.wind = wind; flag.requestPaint();
        for (var l = 0; l < lampXs.length; l++) {
            var it = lamps.itemAt(l);
            if (it) { it.level = Sim.stepFlicker(flick[l], dt); it.t = windSim.t; }
        }
        var A = crowd.agents;
        for (var i = 0; i < A.length; i++) {
            var p = folks.itemAt(i), a = A[i];
            if (!p) continue;
            p.visible = a.state !== "off";
            if (!p.visible) continue;
            p.x = a.x * width; p.y = laneY(a.lane);
            p.h = laneH(a.lane); p.z = 1 + a.lane;
            p.phase = a.phase; p.mode = a.state; p.face = a.face;
            p.drink = a.drink; p.cyclist = a.cyclist; p.tint = a.tint;
            p.pid = a.id; p.style = a.style; p.run = a.run; p.dog = a.dog; p.act = a.act; p.st = a.st; p.flash = a.flash;
            p.phone = (a.state === "walk" && a.tint === 2 && !a.drink) || a.state === "chat" && a.tint === 4;
        }
    }
}
