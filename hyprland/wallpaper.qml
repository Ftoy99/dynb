import QtQuick
import QtQuick.Window
import org.kde.layershell as LayerShell

// Standalone wallpaper for wlroots-style compositors (Hyprland, Sway, ...):
// one background layer-shell surface per screen running a dynb preset.
// Run through ./run.sh, which sets the Qt layer-shell integration.
// Args after "--": [preset] [fps] [speed] [screen index]
// The surface lands on the compositor's focused output; run.sh starts one
// process per monitor and focuses each monitor first.
QtObject {
    id: app
    readonly property var args: Qt.application.arguments
    function arg(i, d) { var k = args.indexOf("--"); return (k >= 0 && args.length > k + i + 1) ? args[k + i + 1] : d; }
    readonly property string preset: arg(0, "morning_city")
    readonly property int fps: Math.max(30, parseInt(arg(1, "30")) || 30)
    readonly property real speed: parseFloat(arg(2, "1"))
    readonly property int screenIndex: parseInt(arg(3, "0"))
    readonly property var off: arg(4, "") ? arg(4, "").split(",") : []   // profiling: components to switch off

    property var screens: Instantiator {
        model: 1
        delegate: Window {
            id: win
            visible: false
            color: "black"
            flags: Qt.FramelessWindowHint | Qt.WindowTransparentForInput
            LayerShell.Window.scope: "dynb"
            LayerShell.Window.wantsToBeOnActiveScreen: true
            LayerShell.Window.layer: LayerShell.Window.LayerBackground
            LayerShell.Window.anchors: LayerShell.Window.AnchorTop | LayerShell.Window.AnchorBottom
                                       | LayerShell.Window.AnchorLeft | LayerShell.Window.AnchorRight
            LayerShell.Window.exclusionZone: -1
            LayerShell.Window.keyboardInteractivity: LayerShell.Window.KeyboardInteractivityNone
            property int frames: 0
            onFrameSwapped: frames++
            Timer {   // frame-rate log, only with arg 5 = "fpslog"
                interval: 5000; repeat: true; running: app.arg(5, "") === "fpslog"
                onTriggered: { console.log("FPS", (win.frames / 5).toFixed(1)); win.frames = 0; }
            }
            Component.onCompleted: {   // pick the output before the surface exists, then show
                var sc = Qt.application.screens[Math.min(app.screenIndex, Qt.application.screens.length - 1)];
                // no explicit output: the compositor uses its focused monitor
                width = sc.width; height = sc.height;
                visible = true;
            }
            Loader {
                anchors.fill: parent
                source: Qt.resolvedUrl("../package/contents/ui/presets/" + app.preset + "/Scene.qml")
                onLoaded: { item.speed = app.speed; item.fps = app.fps; item.off = app.off; item.running = true; }
            }
        }
    }
}
