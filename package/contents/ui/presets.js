.pragma library
// Preset registry. Add a folder presets/<id>/Scene.qml and a line here.
var list = [
    { id: "morning_city", name: "Morning City" }
];
function path(id) {
    for (var i = 0; i < list.length; i++) if (list[i].id === id) return "presets/" + id + "/Scene.qml";
    return "presets/" + list[0].id + "/Scene.qml";
}
