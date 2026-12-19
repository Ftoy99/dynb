import QtQuick
import QtQuick.Controls as QQC2
import QtQuick.Layouts
import org.kde.kirigami as Kirigami
import "presets.js" as Presets

Kirigami.FormLayout {
    id: page
    twinFormLayouts: parentLayout

    property string cfg_Preset
    property string cfg_PresetDefault
    property real cfg_Speed
    property real cfg_SpeedDefault
    property int cfg_Fps
    property int cfg_FpsDefault
    property bool cfg_Petals
    property bool cfg_PetalsDefault
    property bool cfg_Paused
    property bool cfg_PausedDefault

    QQC2.ComboBox {
        id: presetBox
        Kirigami.FormData.label: "Preset:"
        textRole: "name"
        valueRole: "id"
        model: Presets.list
        Component.onCompleted: currentIndex = Math.max(0, indexOfValue(page.cfg_Preset))
        onActivated: page.cfg_Preset = currentValue
    }
    RowLayout {
        Kirigami.FormData.label: "Speed:"
        QQC2.Slider {
            from: 0.1; to: 3.0; stepSize: 0.1
            value: page.cfg_Speed
            onMoved: page.cfg_Speed = value
        }
        QQC2.Label { text: page.cfg_Speed.toFixed(1) + "x" }
    }
    QQC2.ComboBox {
        Kirigami.FormData.label: "FPS cap:"
        model: [30, 60, 120]
        currentIndex: Math.max(0, model.indexOf(page.cfg_Fps))
        onActivated: page.cfg_Fps = model[currentIndex]
    }
    QQC2.CheckBox {
        Kirigami.FormData.label: "Scene:"
        text: "Cherry petals"
        checked: page.cfg_Petals
        onToggled: page.cfg_Petals = checked
    }
    QQC2.CheckBox {
        text: "Pause animation"
        checked: page.cfg_Paused
        onToggled: page.cfg_Paused = checked
    }
}
