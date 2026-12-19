import QtQuick
import org.kde.plasma.plasmoid
import "presets.js" as Presets

WallpaperItem {
    id: root

    // Hidden = window not visible (covered, screen off) or paused in settings.
    readonly property bool active: !root.configuration.Paused && root.visible
                                   && (root.Window.window ? root.Window.window.visible : false)

    Loader {
        id: loader
        anchors.fill: parent
        source: Qt.resolvedUrl(Presets.path(root.configuration.Preset))
        onLoaded: root.apply()
    }

    function apply() {
        var s = loader.item;
        if (!s) return;
        s.speed = root.configuration.Speed;
        s.fps = root.configuration.Fps;
        s.petals = root.configuration.Petals;
        s.running = root.active;
    }

    onActiveChanged: apply()
    Connections {
        target: root.configuration
        function onValueChanged(key, value) { root.apply(); }
    }
}
