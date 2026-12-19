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
    clip: true

    Sky { anchors.fill: parent }
    Stars { anchors.fill: parent; opacity: 0.55 }
    SatMesh { id: mesh; anchors.fill: parent; n: 34 }
    Satellites { id: sats; anchors.fill: parent; yMin: 0.2; yMax: 0.3 }
    Plane { id: plane; anchors.fill: parent }
    CloudLayer { anchors.fill: parent; seed: 7; period: 520; speedMul: scene.speed; yMin: 0.3; yMax: 0.46; clusters: 3; alphaMul: 0.45 }
    Flock { id: f1; anchors.fill: parent; seed: 51; n: 22; yMin: 0.18; yMax: 0.45 }
    Flock { id: f2; anchors.fill: parent; seed: 52; n: 12; yMin: 0.3; yMax: 0.58; speed: 0.055; birdSize: 7; startActive: false }
    CloudLayer { anchors.fill: parent; seed: 11; period: 300; speedMul: scene.speed; yMin: 0.46; yMax: 0.6; clusters: 3; alphaMul: 0.45; dabScale: 0.8 }
    Flock { id: f3; anchors.fill: parent; seed: 53; n: 8; yMin: 0.5; yMax: 0.66; speed: 0.07; birdSize: 11; startActive: false }
    Rocket { id: rocket; anchors.fill: parent; wind: prom.wind }
    Reactor { id: reactor; anchors.fill: parent; wind: prom.wind; speedMul: scene.speed }
    City { id: city; anchors.fill: parent; speedMul: scene.speed }
    Drones { id: drones; anchors.fill: parent
             roofs: city.near.map(function (b) { return { x: b.x + b.w / 2, y: b.top }; }).filter(function (r) { return r.x > 0.03 && r.x < 0.97; }) }
    Skyway { id: sky; anchors.fill: parent }
    Promenade { id: prom; anchors.fill: parent; speedMul: scene.speed }
    Wind { id: windFx; anchors.fill: parent; wind: prom.wind }
    Petals { id: petalsItem; anchors.fill: parent; visible: scene.petals; speedMul: scene.speed; wind: prom.wind }
    Connections { target: prom; function onGust() { if (scene.petals) petalsItem.burst(30); } }

    function tick(dt) {
        mesh.tick(dt); sats.tick(dt); plane.tick(dt);
        f1.tick(dt); f2.tick(dt); f3.tick(dt);
        rocket.tick(dt); city.tick(dt); drones.tick(dt); sky.tick(dt); prom.tick(dt); windFx.tick(dt);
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
