import QtQuick
import "../../common"

// Preset "Morning City": early morning, commuters on the promenade, a train on
// the viaduct, a plane with a pink contrail, a Starlink-style laser mesh along the top
// edge, a satellite train, bird flocks, steam, flickering lamps and cherry petals.
Item {
    id: scene
    property real speed: 1.0        // simulation speed multiplier
    property int fps: 30            // simulation tick rate (animations stay smooth)
    property bool running: true
    property bool petals: true
    property real simMs: 0          // average tick cost in ms (perf tests read this)
    property int ticks: 0
    property var off: []            // component names to switch off (profiling knockouts)
    function on(n) { return off.indexOf(n) < 0; }
    clip: true

    Sky { id: skyBg; anchors.fill: parent; visible: scene.on("sky") }
    Stars { id: starsItem; anchors.fill: parent; opacity: 0.55; visible: scene.on("stars") }
    SatMesh { id: mesh; anchors.fill: parent; n: 34; visible: scene.on("mesh") }
    Satellites { id: sats; anchors.fill: parent; visible: false && scene.on("sats");   // train removed (user)
    yMin: 0.2; yMax: 0.3 }
    Plane { id: plane; anchors.fill: parent; visible: scene.on("plane") }
    CloudLayer { id: cl1; anchors.fill: parent; visible: scene.on("clouds"); seed: 7; period: 520; speedMul: scene.speed; yMin: 0.3; yMax: 0.46; clusters: 3; alphaMul: 0.45 }
    Flock { id: f1; anchors.fill: parent; visible: scene.on("flocks"); seed: 51; n: 22; yMin: 0.18; yMax: 0.45 }
    Flock { id: f2; anchors.fill: parent; visible: scene.on("flocks"); seed: 52; n: 12; yMin: 0.3; yMax: 0.58; speed: 0.055; birdSize: 7; startActive: false }
    CloudLayer { id: cl2; anchors.fill: parent; visible: scene.on("clouds"); seed: 11; period: 300; speedMul: scene.speed; yMin: 0.46; yMax: 0.6; clusters: 3; alphaMul: 0.45; dabScale: 0.8 }
    Flock { id: f3; anchors.fill: parent; visible: scene.on("flocks"); seed: 53; n: 8; yMin: 0.5; yMax: 0.66; speed: 0.07; birdSize: 11; startActive: false }
    Rocket { id: rocket; anchors.fill: parent; visible: scene.on("rocket"); wind: prom.wind }
    Reactor { id: reactor; anchors.fill: parent; visible: scene.on("reactor"); wind: prom.wind; speedMul: scene.speed }
    City { id: city; anchors.fill: parent; visible: scene.on("city"); speedMul: scene.speed }
    Drones { id: drones; anchors.fill: parent; visible: scene.on("drones")
             roofs: city.near.map(function (b) { return { x: b.x + b.w / 2, y: b.top }; }).filter(function (r) { return r.x > 0.03 && r.x < 0.97; }) }
    Skyway { id: sky; anchors.fill: parent; visible: scene.on("skyway") }
    Promenade { id: prom; anchors.fill: parent; visible: scene.on("prom"); speedMul: scene.speed }
    Wind { id: windFx; anchors.fill: parent; visible: scene.on("wind"); wind: prom.wind }
    Petals { id: petalsItem; anchors.fill: parent; visible: scene.petals && scene.on("petals"); speedMul: scene.speed; wind: prom.wind }
    Connections { target: prom; function onGust() { if (scene.petals) petalsItem.burst(30); } }

    // Everything that moves is driven from here (30 Hz): no QML animations or
    // QtQuick.Particles, so Qt only redraws when the tick changes something.
    function tick(dt) {
        if (skyBg.visible) skyBg.tick(dt);
        if (starsItem.visible) starsItem.tick(dt);
        if (cl1.visible) { cl1.tick(dt); cl2.tick(dt); }
        if (reactor.visible) reactor.tick(dt);
        if (petalsItem.visible) petalsItem.tick(dt);
        if (mesh.visible) mesh.tick(dt);
        if (sats.visible) sats.tick(dt);
        if (plane.visible) plane.tick(dt);
        if (f1.visible) { f1.tick(dt); f2.tick(dt); f3.tick(dt); }
        if (rocket.visible) rocket.tick(dt);
        if (city.visible) city.tick(dt);
        if (drones.visible) drones.tick(dt);
        if (sky.visible) sky.tick(dt);
        prom.tick(dt);   // always: it also drives the wind
        if (windFx.visible) windFx.tick(dt);
    }
    Timer {
        id: clock
        interval: Math.max(8, Math.round(1000 / scene.fps))
        repeat: true
        running: scene.running && scene.visible && scene.width > 0
        property double last: 0
        onRunningChanged: last = 0
        onTriggered: {
            var now = Date.now();
            var dt = last > 0 ? Math.min(0.1, (now - last) / 1000) : interval / 1000;
            last = now;
            var t0 = Date.now();
            scene.tick(dt * scene.speed);
            var cost = Date.now() - t0;
            scene.simMs = scene.ticks === 0 ? cost : scene.simMs * 0.95 + cost * 0.05;
            scene.ticks++;
        }
    }
}
