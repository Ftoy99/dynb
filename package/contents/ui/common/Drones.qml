import QtQuick
import "sim.js" as Sim

// Delivery drones: fly in from a screen edge to a rooftop, hover, lower a parcel
// on a tether, then fly off. Quad rotors with blur discs, blinking nav lights.
Item {
    id: root
    property int seed: 41
    property int drones: 4
    property var roofs: []
    readonly property real s: height / 1440
    property var dsim: Sim.createDrones({ seed: seed, n: drones })
    onRoofsChanged: dsim.roofs = roofs

    // ---------------- drones
    Repeater {
        id: droneRep
        model: root.drones
        Item {
            id: dr
            property real ph: 0
            property real pkg: 0
            property bool hasPkg: true
            readonly property real u: root.s * 0.6
            readonly property real drop: pkg * 0.045 * root.height
            visible: false
            width: 56 * u; height: 20 * u
            transformOrigin: Item.Center
            Rectangle {   // soft shadow-glow under body
                width: 40 * dr.u; height: 8 * dr.u; radius: height / 2; x: 8 * dr.u; y: 14 * dr.u
                color: "#5ff4ff"; opacity: 0.10 + 0.05 * Math.sin(dr.ph * 3)
            }
            Rectangle { x: 6 * dr.u; y: 7 * dr.u; width: 44 * dr.u; height: 2 * dr.u; radius: dr.u; color: "#2c3376" }   // arms
            Repeater {
                model: 2   // rotor masts
                Rectangle { width: 2 * dr.u; height: 4 * dr.u; x: (index === 0 ? 8 : 46) * dr.u; y: 4 * dr.u; color: "#2c3376" }
            }
            Repeater {
                model: 2   // rotor blur discs (two layers flicker out of phase)
                Item {
                    x: (index === 0 ? 0 : 38) * dr.u; y: 0; width: 18 * dr.u; height: 6 * dr.u
                    Rectangle { anchors.fill: parent; radius: height / 2; color: "#cfe9ff"
                                opacity: 0.22 + 0.12 * Math.abs(Math.sin(dr.ph * 47 + index * 2)) }
                    Rectangle { width: parent.width * 0.8; height: 2 * dr.u; radius: dr.u; anchors.centerIn: parent
                                color: "#ffffff"; opacity: 0.35 + 0.35 * Math.abs(Math.sin(dr.ph * 61 + index)) }
                }
            }
            Rectangle {   // fuselage
                width: 24 * dr.u; height: 12 * dr.u; radius: 5 * dr.u
                x: (parent.width - width) / 2; y: 5 * dr.u
                gradient: Gradient {
                    GradientStop { position: 0; color: "#f2f5ff" }
                    GradientStop { position: 0.55; color: "#9aa7ee" }
                    GradientStop { position: 1; color: "#4c58b4" }
                }
                Rectangle {   // camera eye
                    width: 6 * dr.u; height: 6 * dr.u; radius: width / 2; x: (parent.width - width) / 2; y: 4 * dr.u
                    color: "#232a6e"
                    Rectangle { width: 3 * dr.u; height: 3 * dr.u; radius: width / 2; anchors.centerIn: parent
                                color: "#5ff4ff"; opacity: 0.65 + 0.35 * Math.sin(dr.ph * 6) }
                }
            }
            Rectangle { width: 4 * dr.u; height: 4 * dr.u; radius: width / 2; x: 2 * dr.u; y: 9 * dr.u   // port (pink) strobe
                        color: "#ff3d8a"; opacity: Math.sin(dr.ph * 4.4) > 0.2 ? 1 : 0.12 }
            Rectangle { width: 4 * dr.u; height: 4 * dr.u; radius: width / 2; x: parent.width - 6 * dr.u; y: 9 * dr.u   // starboard (cyan)
                        color: "#5ff4ff"; opacity: Math.sin(dr.ph * 4.4 + 3.1) > 0.2 ? 1 : 0.12 }
            Rectangle {   // tether
                visible: dr.hasPkg
                x: parent.width / 2 - 0.6 * dr.u; y: 17 * dr.u
                width: 1.2 * dr.u; height: 3 * dr.u + dr.drop; color: "#e6e9ff"
            }
            Rectangle {   // parcel
                visible: dr.hasPkg
                width: 14 * dr.u; height: 11 * dr.u; radius: 1.5 * dr.u
                x: (parent.width - width) / 2; y: 20 * dr.u + dr.drop
                color: "#ffc6e4"; border.color: "#c0558f"; border.width: 1 * dr.u
                Rectangle { width: 2.5 * dr.u; height: parent.height; x: (parent.width - width) / 2; color: "#c0558f" }
                Rectangle { width: parent.width; height: 2 * dr.u; y: 2 * dr.u; color: "#ffffff"; opacity: 0.45 }
            }
        }
    }

    function tick(dt) {
        Sim.stepDrones(dsim, dt);
        for (var j = 0; j < dsim.drones.length; j++) {
            var a = dsim.drones[j], d = droneRep.itemAt(j);
            if (!d) continue;
            d.visible = a.st !== "wait";
            if (!d.visible) continue;
            d.ph = a.ph; d.pkg = a.pkg; d.hasPkg = a.hasPkg;
            d.x = a.x * width - d.width / 2;
            d.y = (a.y + 0.002 * Math.sin(a.ph * 3)) * height;
            d.rotation = a.st === "fly" || a.st === "leave" ? 9 * (a.x1 > a.x0 ? 1 : -1) * Math.sin(Math.PI * a.p) : 0;
        }
    }
}
