import QtQuick
import QtQuick.Shapes

// Retro-futuristic street lamp: slim tapered post, capsule glass lantern with
// a pink glow layer, soft halo, light cone and ground pool. `level` (0..1)
// comes from a flicker sim; all glow parts only change opacity per tick.
// Dark glass when off, a spark during stutter, moths scatter in the dark.
Item {
    id: lamp
    property real level: 1
    property real t: 0
    property real sceneH: 1440                  // scene height
    property real headY: 0.47              // lantern centre, fraction of H
    property real groundY: 0.905           // pole base, fraction of H
    property real poolY: 0.935
    readonly property real s: sceneH / 1440
    readonly property real headOff: (headY - groundY) * sceneH       // negative: lantern above base
    width: 1; height: 1

    readonly property real lv: Math.max(0, Math.min(1, level))
    readonly property bool sparking: lv > 0.04 && lv < 0.5
    property real mothSpread: lv > 0.5 ? 1 : 2.6          // moths drift away in the dark
    Behavior on mothSpread { NumberAnimation { duration: 700 } }

    // ---- light cone (soft, behind the pole)
    Shape {
        opacity: 0.85 * lamp.lv
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            strokeColor: "transparent"
            fillGradient: LinearGradient {
                x1: 0; y1: lamp.headOff + 30 * lamp.s; x2: 0; y2: (lamp.poolY - lamp.groundY) * lamp.sceneH
                GradientStop { position: 0; color: "#40ffc2e6" }
                GradientStop { position: 0.6; color: "#14ffb0dc" }
                GradientStop { position: 1; color: "#00ffb0dc" }
            }
            startX: -12 * lamp.s; startY: lamp.headOff + 28 * lamp.s
            PathLine { x: 12 * lamp.s; y: lamp.headOff + 28 * lamp.s }
            PathLine { x: 0.15 * lamp.sceneH; y: (lamp.poolY - lamp.groundY) * lamp.sceneH }
            PathLine { x: -0.15 * lamp.sceneH; y: (lamp.poolY - lamp.groundY) * lamp.sceneH }
        }
    }
    Canvas {            // soft pool on the paving
        readonly property real rw: 0.22 * lamp.sceneH
        x: -rw; y: (lamp.poolY - lamp.groundY) * lamp.sceneH - rw * 0.17
        width: 2 * rw; height: rw * 0.34
        renderTarget: Canvas.Image
        opacity: lamp.lv
        onWidthChanged: requestPaint()
        onPaint: {
            var c = getContext("2d"); c.reset();
            c.save(); c.scale(1, height / width);
            var R = width / 2, g = c.createRadialGradient(R, R, 0, R, R, R);
            g.addColorStop(0, "rgba(255,200,232,0.42)"); g.addColorStop(0.35, "rgba(255,160,214,0.2)");
            g.addColorStop(0.7, "rgba(255,150,210,0.06)"); g.addColorStop(1, "rgba(255,150,210,0)");
            c.fillStyle = g; c.fillRect(0, 0, width, width);
            c.restore();
        }
    }

    // ---- post: slim tapered column, rim light on the right
    Shape {
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            strokeColor: "transparent"
            fillGradient: LinearGradient {
                x1: -5 * lamp.s; y1: 0; x2: 5 * lamp.s; y2: 0
                GradientStop { position: 0; color: "#101438" }
                GradientStop { position: 0.55; color: "#1c2258" }
                GradientStop { position: 0.85; color: "#3a3a86" }
                GradientStop { position: 1; color: "#ff9ad0" }
            }
            startX: -3.2 * lamp.s; startY: lamp.headOff + 34 * lamp.s
            PathLine { x: 3.2 * lamp.s; y: lamp.headOff + 34 * lamp.s }
            PathLine { x: 5 * lamp.s; y: -30 * lamp.s }
            PathLine { x: -5 * lamp.s; y: -30 * lamp.s }
        }
    }
    Repeater {          // collars: sleek double band under the lantern and a mid ring
        model: [0, 0.5]
        Rectangle {
            x: -6.5 * lamp.s; y: lamp.headOff + 34 * lamp.s + modelData * (-lamp.headOff - 64 * lamp.s)
            width: 13 * lamp.s; height: 3.5 * lamp.s; radius: 1.75 * lamp.s; color: "#1a1f52"
            Rectangle { x: parent.width - 3 * lamp.s; width: 3 * lamp.s; height: parent.height; radius: 1.5 * lamp.s; color: "#ff9ad0"; opacity: 0.55 }
        }
    }
    Shape {             // stepped, flared base
        preferredRendererType: Shape.CurveRenderer
        ShapePath {
            fillColor: "#141945"; strokeColor: "transparent"
            startX: -6 * lamp.s; startY: -40 * lamp.s
            PathLine { x: 6 * lamp.s; y: -40 * lamp.s }
            PathQuad { x: 14 * lamp.s; y: -6 * lamp.s; controlX: 6 * lamp.s; controlY: -12 * lamp.s }
            PathLine { x: 17 * lamp.s; y: -6 * lamp.s }
            PathLine { x: 17 * lamp.s; y: 0 }
            PathLine { x: -17 * lamp.s; y: 0 }
            PathLine { x: -17 * lamp.s; y: -6 * lamp.s }
            PathLine { x: -14 * lamp.s; y: -6 * lamp.s }
            PathQuad { x: -6 * lamp.s; y: -40 * lamp.s; controlX: -6 * lamp.s; controlY: -12 * lamp.s }
        }
    }
    Rectangle { x: 6 * lamp.s; y: -40 * lamp.s; width: 1.6 * lamp.s; height: 22 * lamp.s; color: "#ff9ad0"; opacity: 0.4 }

    // ---- halo (painted once, opacity follows level)
    Canvas {
        readonly property real rr: 0.16 * lamp.sceneH
        x: -rr; y: lamp.headOff - rr; width: 2 * rr; height: 2 * rr
        renderTarget: Canvas.Image
        opacity: lamp.lv
        onWidthChanged: requestPaint()
        onPaint: {
            var c = getContext("2d"); c.reset();
            var g = c.createRadialGradient(rr, rr, 0, rr, rr, rr);
            g.addColorStop(0, "rgba(255,230,244,0.8)");
            g.addColorStop(0.1, "rgba(255,186,224,0.5)");
            g.addColorStop(0.3, "rgba(255,150,208,0.2)");
            g.addColorStop(0.6, "rgba(255,140,200,0.06)");
            g.addColorStop(1, "rgba(255,140,200,0)");
            c.fillStyle = g; c.fillRect(0, 0, width, height);
        }
    }

    // ---- lantern: capsule glass, dark base + glow layer, cap, finial
    Item {
        y: lamp.headOff
        Rectangle { x: -9 * lamp.s; y: 24 * lamp.s; width: 18 * lamp.s; height: 6 * lamp.s; radius: 3 * lamp.s; color: "#181d4c" }
        Shape {   // glass shell, dark when off
            preferredRendererType: Shape.CurveRenderer
            ShapePath {
                strokeColor: "#171c4a"; strokeWidth: 2.2 * lamp.s
                fillGradient: LinearGradient {
                    x1: -12 * lamp.s; y1: 0; x2: 12 * lamp.s; y2: 0
                    GradientStop { position: 0; color: "#1b2155" }
                    GradientStop { position: 0.7; color: "#283073" }
                    GradientStop { position: 1; color: "#4a4896" }
                }
                startX: -11 * lamp.s; startY: -18 * lamp.s
                PathLine { x: 11 * lamp.s; y: -18 * lamp.s }
                PathQuad { x: 8 * lamp.s; y: 22 * lamp.s; controlX: 14 * lamp.s; controlY: 2 * lamp.s }
                PathLine { x: -8 * lamp.s; y: 22 * lamp.s }
                PathQuad { x: -11 * lamp.s; y: -18 * lamp.s; controlX: -14 * lamp.s; controlY: 2 * lamp.s }
            }
        }
        Shape {   // glow layer (same shape), opacity = level
            opacity: lamp.lv
            preferredRendererType: Shape.CurveRenderer
            ShapePath {
                strokeColor: "transparent"
                fillGradient: LinearGradient {
                    x1: 0; y1: -18 * lamp.s; x2: 0; y2: 22 * lamp.s
                    GradientStop { position: 0; color: "#fff4fa" }
                    GradientStop { position: 0.55; color: "#ffb8de" }
                    GradientStop { position: 1; color: "#f080c0" }
                }
                startX: -10.5 * lamp.s; startY: -17 * lamp.s
                PathLine { x: 10.5 * lamp.s; y: -17 * lamp.s }
                PathQuad { x: 7.4 * lamp.s; y: 21 * lamp.s; controlX: 13 * lamp.s; controlY: 2 * lamp.s }
                PathLine { x: -7.4 * lamp.s; y: 21 * lamp.s }
                PathQuad { x: -10.5 * lamp.s; y: -17 * lamp.s; controlX: -13 * lamp.s; controlY: 2 * lamp.s }
            }
        }
        Rectangle {   // hot filament core
            x: -3 * lamp.s; y: -10 * lamp.s; width: 6 * lamp.s; height: 20 * lamp.s; radius: 3 * lamp.s
            color: "#ffffff"; opacity: lamp.lv * 0.9
        }
        Rectangle {   // stutter spark: tiny filament glow while flickering
            x: -1.6 * lamp.s; y: -3 * lamp.s; width: 3.2 * lamp.s; height: 7 * lamp.s; radius: 1.6 * lamp.s
            color: "#ffd2ec"; opacity: lamp.sparking ? 0.85 : 0
        }
        Rectangle { x: -8 * lamp.s; y: -14 * lamp.s; width: 2.2 * lamp.s; height: 26 * lamp.s; radius: 1.1 * lamp.s; color: "#ffffff"; opacity: 0.16 + 0.22 * lamp.lv }  // glass sheen
        Shape {   // swept cap + finial
            preferredRendererType: Shape.CurveRenderer
            ShapePath {
                fillColor: "#151a48"; strokeColor: "transparent"
                startX: -17 * lamp.s; startY: -17 * lamp.s
                PathLine { x: 17 * lamp.s; y: -17 * lamp.s }
                PathQuad { x: 0; y: -34 * lamp.s; controlX: 10 * lamp.s; controlY: -28 * lamp.s }
                PathQuad { x: -17 * lamp.s; y: -17 * lamp.s; controlX: -10 * lamp.s; controlY: -28 * lamp.s }
            }
        }
        Rectangle { x: -1 * lamp.s; y: -44 * lamp.s; width: 2 * lamp.s; height: 11 * lamp.s; color: "#151a48" }
        Rectangle { x: -2.6 * lamp.s; y: -46 * lamp.s; width: 5.2 * lamp.s; height: width; radius: width / 2; color: "#ff9ad0"; opacity: 0.5 + 0.5 * lamp.lv }
        Rectangle { x: 6 * lamp.s; y: -28 * lamp.s; width: 9 * lamp.s; height: 2.2 * lamp.s; radius: 1.1 * lamp.s; color: "#ff9ad0"; opacity: 0.5; rotation: 28 }
    }

    // ---- moths: orbit the lantern, scatter away when it goes dark
    Repeater {
        model: 3
        Rectangle {
            readonly property real ph: index * 2.1
            x: Math.sin(lamp.t * (1.7 + index * 0.6) + ph) * (22 + 8 * index) * lamp.s * lamp.mothSpread
            y: lamp.headOff + Math.cos(lamp.t * (2.3 + index * 0.4) + ph * 1.3) * (16 + 6 * index) * lamp.s * lamp.mothSpread
            width: 2.6 * lamp.s; height: width; radius: width / 2
            color: "#fff4fb"; opacity: lamp.lv > 0.5 ? 0.85 : 0.18
        }
    }
}
