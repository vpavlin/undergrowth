// Renders modules/undergrowth_quick/Main.qml against real engine snapshots (ug-sim quick-dump),
// with a stand-in for Basecamp's `logos` bridge. Scenes drive the UI like a player would.
// QML_XHR_ALLOW_FILE_READ=1 ./run.sh harness.qml -- DUMPDIR DAY SCENE out.png
import QtQuick
import QtQuick.Window

Window {
    id: win
    width: 1600; height: 940; visible: true; color: "#000"
    readonly property var args: Qt.application.arguments
    readonly property string dir: args[args.length - 4]
    property int day: parseInt(args[args.length - 3])
    readonly property string scene: args[args.length - 2]

    function read(d) {
        var x = new XMLHttpRequest()
        x.open("GET", "file://" + dir + "/snap-" + (d < 10 ? "0" : "") + d + ".json", false)
        x.send()
        return x.responseText
    }
    QtObject {
        id: logos
        function callModule(mod, method, a) {
            if (scene === "start" && method === "quick_snapshot") return JSON.stringify({ ok: true, mode: "none" })
            if (scene === "oldcore") return ""
            if (method === "quick_end") win.day++
            var s = JSON.parse(read(win.day))
            if (method === "quick_orders") s.pending = JSON.parse(a[0])
            return JSON.stringify(s)
        }
    }
    Loader { id: ld; anchors.fill: parent; source: "../../../modules/undergrowth_quick/Main.qml" }

    Timer {
        interval: 700; running: true
        onTriggered: {
            console.warn("args", JSON.stringify(args), ld.status); var g = ld.item
            if (!g) { console.log("no item"); Qt.quit(); return }
            var home = g.me ? g.me.home : 0
            if (scene === "district") { g.openDistrict(home) }
            else if (scene === "border") { var bi = -1, bs = g.view.regions[home].borders; for (var q = 0; q < bs.length; q++) if (!g.view.regions[bs[q]].present) { bi = bs[q]; break } g.openDistrict(bi >= 0 ? bi : bs[0]) }
            else if (scene === "far") { var far = -1; for (var i = 0; i < g.view.regions.length; i++) if (!g.view.regions[i].can_recruit) { far = i; break } g.openDistrict(far) }
            else if (scene === "issuecard") { g.sel = home; var t = g.view.regions[home].tree; for (var j = 0; j < t.nodes.length; j++) if (t.nodes[j].status === "open") { g.issueKey = t.nodes[j].key; break } }
            else if (scene === "tree") { g.sel = home; g.cardTab = "tree" }
            else if (scene === "profile" || scene === "chronicle" || scene === "communities") { g.drawer = scene }
            else if (scene === "sealarmed") { g.seal() }
            else if (scene === "playback") { g.seal(); g.seal() }
            else if (scene === "legend") { g.legend = true }
            else if (scene === "commons") { g.openDistrict(home); g.commonsKind = "Mesh" }
            else if (scene === "push") { g.openDistrict(home); g.cardTab = "push" }
            shot.start()
        }
    }
    Timer { id: shot; interval: win.scene === "playback" ? 4800 : win.scene === "oldcore" ? 9000 : 2600
            onTriggered: { console.warn("grab", args[args.length - 1]); var ok = win.contentItem.grabToImage(function (r) { console.warn("saved", r.saveToFile(args[args.length - 1])); Qt.quit() }); console.warn("grab ok", ok) } }
}
