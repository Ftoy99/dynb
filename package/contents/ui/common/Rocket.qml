import QtQuick
import QtQuick.Particles

// Rocket launch from a pad behind the skyline every `period` seconds: pad glow,
// 4 s ignition, climb with a gravity turn to the upper left, flickering flame,
// stage separation, and an exhaust trail (thick low, thin high) that lingers and
// drifts with the wind, lit pink by the sunrise.
Item {
    id: root
    property real period: 300
    property real firstAt: 40
    property real wind: 0.3
    property real padX: 0.62
    property real padY: 0.86
    property real flightT: 55     // seconds of climb after liftoff
    property real igniteT: 4      // seconds of pad glow + flame before liftoff
    property real sepT: 26        // stage separation (seconds of climb)
    readonly property real s: height / 1440
    property real clock: 0
    property real ft: -1          // time since ignition, -1 = idle
    property int launches: 0
    property real sepK: 0         // booster fall time
    property real bvx: 0
    property real bvy: 0
    property real bx: 0
    property real by: 0

    function pos(t) {
        var u = Math.max(0, t - igniteT) / flightT;
        return { x: padX - 0.34 * Math.pow(u, 2.4), y: padY - 1.0 * Math.pow(u, 1.25) };
    }

    ParticleSystem { id: ps; running: root.visible }
    ImageParticle {   // low, warm-pink exhaust
        system: ps; groups: ["smoke"]
        source: "../../images/puff_soft.svg"
        color: "#ff9fd2"; alpha: 0.26; colorVariation: 0.05
        entryEffect: ImageParticle.Fade
    }
    ImageParticle {   // high exhaust catches the sun: brighter, warmer
        system: ps; groups: ["hi"]
        source: "../../images/puff_soft.svg"
        color: "#ffd6ec"; alpha: 0.26; colorVariation: 0.04
        entryEffect: ImageParticle.Fade
    }
    ImageParticle {
        system: ps; groups: ["fire"]
        source: "../../images/glow.svg"
        color: "#ffb060"; alpha: 0.7; colorVariation: 0.12
    }
    Gravity { system: ps; groups: ["smoke", "hi"]; angle: 0; magnitude: (0.1 + 0.45 * root.wind) * root.s }
    Wander { system: ps; groups: ["smoke", "hi"]; xVariance: 2 * root.s; yVariance: 1 * root.s; pace: 1 }
    Emitter {   // exhaust trail
        id: smoke
        system: ps; group: "smoke"
        enabled: root.ft >= root.igniteT && root.ft < root.igniteT + root.flightT * 0.93
        width: 4 * root.s; height: 4 * root.s
        emitRate: 28; lifeSpan: 36000; lifeSpanVariation: 6000
        size: 26 * root.s; endSize: 80 * root.s; sizeVariation: 6 * root.s
        velocity: AngleDirection { angle: 90; angleVariation: 30; magnitude: 5 * root.s; magnitudeVariation: 3 * root.s }
    }
    Emitter {   // billow at the pad: the cloud that rises over the skyline
        id: padSmoke
        system: ps; group: "smoke"
        enabled: root.ft >= 1.5 && root.ft < root.igniteT + 14
        x: root.padX * root.width - width / 2; y: root.padY * root.height - 10 * root.s
        width: 50 * root.s; height: 8 * root.s
        emitRate: 14; lifeSpan: 28000; lifeSpanVariation: 6000
        size: 40 * root.s; endSize: 140 * root.s; sizeVariation: 10 * root.s
        velocity: AngleDirection { angle: 270; angleVariation: 180; magnitude: 14 * root.s; magnitudeVariation: 6 * root.s }
    }
    Emitter {
        id: fire
        system: ps; group: "fire"
        enabled: root.ft >= 0
        width: 3 * root.s; height: 3 * root.s
        emitRate: 55; lifeSpan: 300; lifeSpanVariation: 100
        size: 16 * root.s; endSize: 3 * root.s
        velocity: AngleDirection { angle: 90; angleVariation: 10; magnitude: 90 * root.s; magnitudeVariation: 25 * root.s }
    }
    Emitter {   // stage separation puff
        id: sepFire
        system: ps; group: "fire"; enabled: false
        width: 8 * root.s; height: 8 * root.s
        lifeSpan: 700; lifeSpanVariation: 200
        size: 30 * root.s; endSize: 6 * root.s
        velocity: AngleDirection { angle: 0; angleVariation: 180; magnitude: 35 * root.s; magnitudeVariation: 15 * root.s }
    }
    Emitter {
        id: sepSmoke
        system: ps; group: "hi"; enabled: false
        width: 8 * root.s; height: 8 * root.s
        lifeSpan: 14000; lifeSpanVariation: 3000
        size: 20 * root.s; endSize: 90 * root.s
        velocity: AngleDirection { angle: 0; angleVariation: 180; magnitude: 8 * root.s; magnitudeVariation: 4 * root.s }
    }
    Image {   // pad glow on the horizon
        id: padGlow
        property real k: 0
        source: "../../images/glow.svg"
        x: root.padX * root.width - width / 2; y: root.padY * root.height - height / 2 - 14 * root.s
        width: 0.22 * root.height; height: 0.12 * root.height
        opacity: k * 0.8; visible: k > 0.01
    }
    Item {   // booster after separation
        id: booster
        visible: root.sepK > 0
        x: root.bx - width / 2; y: root.by - height
        width: 9 * root.s; height: 34 * root.s
        transformOrigin: Item.Center
        Rectangle {
            anchors.fill: parent; radius: 1.5 * root.s
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0; color: "#aab0ee" }
                GradientStop { position: 0.6; color: "#f4f0ff" }
                GradientStop { position: 1; color: "#ffc6e6" }
            }
        }
    }
    Item {
        id: rocket
        visible: root.ft >= 0
        width: 9 * root.s; height: 66 * root.s
        transformOrigin: Item.Bottom
        Image {   // flame halo
            source: "../../images/glow.svg"
            anchors.horizontalCenter: parent.horizontalCenter
            y: parent.height - height * 0.3
            width: 48 * root.s * flame.f; height: width
            opacity: 0.9
        }
        Rectangle {   // flame
            id: flame
            property real f: 1
            property bool staged: false
            x: (parent.width - width) / 2; y: parent.height - 1 * root.s
            width: parent.width * 0.75; height: (staged ? 20 : 34) * root.s * f; radius: width / 2
            gradient: Gradient {
                GradientStop { position: 0; color: "#ffffff" }
                GradientStop { position: 0.3; color: flame.staged ? "#d8f0ff" : "#ffe08a" }
                GradientStop { position: 0.7; color: flame.staged ? "#9fd0ff" : "#ff9a50" }
                GradientStop { position: 1; color: "#00ff6a8a" }
            }
        }
        Rectangle {   // first stage
            id: stage1
            visible: !flame.staged
            width: parent.width; height: 34 * root.s; y: parent.height - height; radius: 1.5 * root.s
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0; color: "#aab0ee" }
                GradientStop { position: 0.6; color: "#f4f0ff" }
                GradientStop { position: 1; color: "#ffc6e6" }
            }
            Rectangle { width: parent.width; height: 3 * root.s; y: 8 * root.s; color: "#ff7fc0" }
        }
        Rectangle {   // upper stage
            id: stage2
            width: parent.width; height: 26 * root.s; y: parent.height - (flame.staged ? 0 : 34 * root.s) - height + (flame.staged ? 0 : 0); radius: 1.5 * root.s
            gradient: Gradient {
                orientation: Gradient.Horizontal
                GradientStop { position: 0; color: "#b8bef2" }
                GradientStop { position: 0.6; color: "#ffffff" }
                GradientStop { position: 1; color: "#ffcfe9" }
            }
        }
        Rectangle {   // nose
            width: parent.width; height: width * 1.6; radius: width / 2
            y: stage2.y - height * 0.55; color: "#ffe3f2"
        }
    }
    function tick(dt) {
        clock += dt;
        if (ft < 0) {
            var due = firstAt + launches * period;
            if (clock >= due) { ft = 0; launches++; flame.staged = false; sepK = 0; }
        }
        if (ft < 0) { if (padGlow.k > 0) padGlow.k = Math.max(0, padGlow.k - dt * 0.2); return; }
        ft += dt;
        var ct = ft - igniteT;     // climb time
        if (ct > flightT) { ft = -1; sepK = 0; return; }
        // pad glow: ramps with ignition, holds while close, fades as it climbs
        var gk = ft < igniteT ? ft / igniteT : Math.max(0, 1 - ct / 14);
        padGlow.k = Math.min(1, gk * (0.85 + 0.15 * Math.random()));
        var p = pos(ft), q = pos(ft + 0.3);
        var ang = Math.atan2((q.x - p.x) * width, -(q.y - p.y) * height) * 180 / Math.PI;
        rocket.x = p.x * width - rocket.width / 2; rocket.y = p.y * height - rocket.height;
        rocket.rotation = ang;
        flame.f = 0.7 + 0.6 * Math.random();
        var nx = p.x * width, ny = p.y * height;
        // stage separation
        if (ct >= sepT && !flame.staged) {
            flame.staged = true;
            var ay = (p.y * height) - 26 * s;   // booster top-of-stage joint
            bx = nx; by = ny; bvx = (ang < 0 ? 5 : -5) * s; bvy = 4 * s; sepK = 0.001;
            booster.rotation = ang;
            sepFire.x = nx - 4 * s; sepFire.y = ny - 34 * s; sepFire.burst(14);
            sepSmoke.x = sepFire.x; sepSmoke.y = sepFire.y; sepSmoke.burst(10);
        }
        if (sepK > 0) {
            sepK += dt;
            bvy += 9 * s * dt;
            bx += bvx * dt; by += bvy * dt;
            booster.rotation += (ang < 0 ? -1 : 1) * 14 * dt;
            if (sepK > 40 || by > height * 1.2) sepK = 0;
        }
        smoke.x = nx - smoke.width / 2; smoke.y = ny;
        fire.x = nx - fire.width / 2; fire.y = ny;
        fire.velocity.angle = 90 + ang;
        fire.emitRate = flame.staged ? 35 : 60;
        // trail: thick and billowing low, thin higher up, brighter once in the sun
        var alt = Math.max(0, Math.min(1, (padY - p.y) / 0.8));
        smoke.group = p.y < 0.5 ? "hi" : "smoke";
        smoke.emitRate = ft < igniteT ? 14 : 46 - 22 * alt;
        smoke.size = (26 - 10 * alt) * s;
        smoke.endSize = (90 - 35 * alt) * s;
        smoke.velocity.angle = 90 + ang;
    }
}
