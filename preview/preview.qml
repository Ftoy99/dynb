import QtQuick
import QtQuick.Window

// Dev preview: `qml preview/preview.qml -- [preset] [shot.png] [seconds] [w] [h] [speed]`
// With a shot path it renders for <seconds>, saves a PNG and prints PERF stats.
Window {
    id: win
    readonly property var args: Qt.application.arguments
    function arg(i, d) { var k = args.indexOf("--"); return (k >= 0 && args.length > k + i + 1) ? args[k + i + 1] : d; }
    readonly property string preset: arg(0, "morning_city")
    readonly property string shot: arg(1, "")
    readonly property real seconds: parseFloat(arg(2, "8"))
    width: parseInt(arg(3, "1280")); height: parseInt(arg(4, "720"))
    visible: true
    title: "dynb preview - " + preset
    color: "black"

    Loader {
        id: ld
        anchors.fill: parent
        source: Qt.resolvedUrl("../package/contents/ui/presets/" + win.preset + "/Scene.qml")
        onLoaded: item.speed = parseFloat(win.arg(5, "1"))
    }
    property int frames: 0
    FrameAnimation { running: true; onTriggered: win.frames++ }
    Timer {
        running: win.shot !== ""
        interval: win.seconds * 1000
        onTriggered: {
            console.warn("PERF fps=" + (win.frames / win.seconds).toFixed(1) +
                        " simMs=" + (ld.item ? ld.item.simMs.toFixed(3) : "na") +
                        " ticks=" + (ld.item ? ld.item.ticks : 0));
            ld.grabToImage(function (r) { r.saveToFile(win.shot); Qt.quit(); });
        }
    }
}
