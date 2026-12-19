import QtQuick
import QtQuick.Shapes
import "sim.js" as Sim

// Airliner with nav lights (red/green + white strobe) and a sunrise-pink
// double contrail. The plane pitches to match its climb and the contrail
// follows its real (sloped) path.
Item {
    id: root
    property int seed: 41
    readonly property real s: height / 1440
    property var sim: Sim.createPlane({ seed: seed })
    property real blink: 0

    // contrail: origin at the plane's tail, extends backwards along the path
    Item {
        id: trail
        height: 1
        transformOrigin: Item.Right
        Repeater {
            model: 2
            Rectangle {
                y: (index ? 1.2 : -2.6) * root.s
                width: trail.width; height: 2.2 * root.s; radius: height / 2
                gradient: Gradient {
                    orientation: Gradient.Horizontal
                    GradientStop { position: 0.0; color: "#00ff8fc8" }
                    GradientStop { position: 0.65; color: "#a0ffa6d6" }
                    GradientStop { position: 0.97; color: "#f0fff0fa" }
                    GradientStop { position: 1.0; color: "#00fff0fa" }
                }
            }
        }
        Rectangle {      // soft spread around the two lines
            y: -6 * root.s; width: trail.width * 0.8; height: 12 * root.s; radius: height / 2
            color: "#ffb3dc"; opacity: 0.12
        }
    }
    Item {
        id: plane
        width: 1; height: 1
        transform: Scale { xScale: root.sim.dir; origin.x: 0 }
        Shape {
            preferredRendererType: Shape.CurveRenderer
            scale: root.s; transformOrigin: Item.TopLeft
            ShapePath {       // far wing + stabilizer (darker)
                fillColor: "#1d2250"; strokeColor: "transparent"
                startX: 2; startY: -0.5
                PathLine { x: -5; y: -5 } PathLine { x: -2.5; y: -5 } PathLine { x: 6; y: -0.5 }
                PathMove { x: -13; y: -0.8 }
                PathLine { x: -17; y: -3 } PathLine { x: -15.5; y: -3 } PathLine { x: -10; y: -0.8 }
            }
            ShapePath {       // fuselage + fin
                fillColor: "#2a2f66"; strokeColor: "transparent"
                startX: 14; startY: 0
                PathQuad { x: 10; y: -2; controlX: 13.5; controlY: -2 }
                PathLine { x: -12; y: -2 }
                PathLine { x: -16.5; y: -8.5 } PathLine { x: -18.5; y: -8.5 } PathLine { x: -17; y: -1 }
                PathLine { x: -16; y: 1.4 }
                PathLine { x: 10; y: 1.6 }
                PathQuad { x: 14; y: 0; controlX: 13.5; controlY: 1.6 }
            }
            ShapePath {       // near wing + engine + stabilizer
                fillColor: "#343a7a"; strokeColor: "transparent"
                startX: 3; startY: 0.8
                PathLine { x: -6; y: 7.5 } PathLine { x: -3; y: 7.5 } PathLine { x: 7; y: 0.8 }
                PathMove { x: 1; y: 2.6 }
                PathLine { x: 5; y: 2.6 } PathLine { x: 5; y: 4.4 } PathLine { x: 1; y: 4.4 }
                PathMove { x: -13; y: 0.6 }
                PathLine { x: -17.5; y: 3.5 } PathLine { x: -15.5; y: 3.5 } PathLine { x: -10; y: 0.6 }
            }
            ShapePath {       // sunrise rim on the belly
                fillColor: "#ff8cc6"; strokeColor: "transparent"
                startX: 10; startY: 1.0
                PathLine { x: -14; y: 1.0 } PathLine { x: -14; y: 1.6 } PathLine { x: 10; y: 1.6 }
            }
        }
        Rectangle { x: -6 * root.s; y: 6.5 * root.s; width: 2.2 * root.s; height: width; radius: width / 2
                    color: "#ff3b5c"; opacity: root.blink < 0.5 ? 1 : 0.25 }
        Rectangle { x: -4 * root.s; y: -6 * root.s; width: 2.2 * root.s; height: width; radius: width / 2
                    color: "#4dff9a"; opacity: root.blink < 0.5 ? 0.25 : 1 }
        Rectangle { x: -19 * root.s; y: -10 * root.s; width: 3 * root.s; height: width; radius: width / 2
                    color: "#ffffff"; opacity: (root.blink % 1) < 0.08 ? 1 : 0 }
        Rectangle { x: -19 * root.s; y: -10 * root.s; width: 3 * root.s; height: width; radius: width / 2
                    scale: 4; color: "#ffffff"; opacity: (root.blink % 1) < 0.08 ? 0.25 : 0 }
    }

    function tick(dt) {
        Sim.stepPlane(sim, dt);
        var W = width, H = height;
        blink = (sim.t * 1.1) % 1;
        var vx = sim.dir * sim.speed * W, vy = sim.climb * H;
        var ang = Math.atan2(vy, vx) * 180 / Math.PI;          // direction of travel on screen
        plane.visible = sim.active;
        if (sim.active) {
            plane.x = sim.x * W; plane.y = sim.y * H;
            plane.rotation = sim.dir * Math.atan2(vy, sim.speed * W) * 180 / Math.PI;
        }
        // contrail: from the start of the path to the tail, capped at 55% of the width
        var px = sim.x * W, py = sim.y * H, sx = sim.x0 * W, sy = (sim.y0 === undefined ? sim.y : sim.y0) * H;
        var full = Math.sqrt((px - sx) * (px - sx) + (py - sy) * (py - sy));
        var tail = 17 * s, len = Math.max(0, Math.min(full - tail, 0.55 * W));
        var ux = vx / Math.sqrt(vx * vx + vy * vy), uy = vy / Math.sqrt(vx * vx + vy * vy);
        trail.width = len;
        trail.x = px - ux * tail - len; trail.y = py - uy * tail;
        trail.rotation = ang;
        trail.opacity = sim.active ? 0.9 : 0.9 * sim.trailFade;
        trail.visible = trail.opacity > 0.01 && len > 0;
    }
}
