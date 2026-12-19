import QtQuick
import QtQuick.Particles

// Cherry petals drifting across the scene (GPU particles).
Item {
    id: root
    property real rate: 5
    property real speedMul: 1
    property real wind: 0.3
    readonly property real gx: Math.max(0, Math.min(1, (wind - 0.4) / 0.8))
    function burst(n) { treeEm.burst(n); }
    readonly property real s: height / 1440
    ParticleSystem { id: sys; running: root.visible }
    ImageParticle {
        system: sys
        source: "../../images/petal.svg"
        color: "#ffb6dc"; colorVariation: 0.12; alpha: 0.9
        rotationVariation: 180; rotationVelocity: 30; rotationVelocityVariation: 80
        entryEffect: ImageParticle.Fade
    }
    Emitter {          // from the tree
        id: treeEm
        system: sys
        x: 0; y: 0.45 * root.height; width: 0.18 * root.width; height: 0.3 * root.height
        emitRate: root.rate * (0.4 + root.wind * 1.4 + 1.2 * root.gx) * root.speedMul; lifeSpan: 22000; lifeSpanVariation: 6000
        size: 11 * root.s; sizeVariation: 5 * root.s
        velocity: AngleDirection { angle: 15; angleVariation: 25; magnitude: (25 + 70 * root.wind + 40 * root.gx) * root.s * root.speedMul; magnitudeVariation: 20 * root.s }
        acceleration: PointDirection { y: 3 * root.s; yVariation: 2 * root.s }
    }
    Emitter {          // a few from above, across the screen
        system: sys
        x: 0; y: -20; width: root.width; height: 10
        emitRate: root.rate * 0.4 * root.speedMul; lifeSpan: 30000
        size: 9 * root.s; sizeVariation: 4 * root.s
        velocity: AngleDirection { angle: 70; angleVariation: 25; magnitude: 35 * root.s * root.speedMul; magnitudeVariation: 15 * root.s }
    }
    Wander { system: sys; xVariance: 60 * root.s; pace: 80 * root.s }
    // wind pushes sideways; friction caps the speed so petals drift, not fly
    Gravity { system: sys; angle: 0; magnitude: (8 + 20 * root.wind + 55 * root.gx) * root.s * root.speedMul }
    Friction { system: sys; factor: 0.3; threshold: 5 * root.s }
    function tick(dt) { }   // TODO: drive motion from the scene tick
}
