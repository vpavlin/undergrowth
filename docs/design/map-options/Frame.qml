import QtQuick
import QtQuick.Window
import "data.js" as D
Window {
    id: win
    property string out: ""
    property string title: ""
    property string sub: ""
    default property alias body: area.data
    width: 1100; height: 560; visible: true; color: "black"
    Rectangle {
        id: root
        anchors.fill: parent; color: D.C.panel; border.color: D.C.faint; border.width: 1
        Text { x: 16; y: 12; text: win.title; color: D.C.green; font.family: "DejaVu Sans Mono"; font.pixelSize: 15; font.bold: true; font.letterSpacing: 2 }
        Text { x: 16; y: 34; text: win.sub; color: D.C.dim; font.family: "DejaVu Sans Mono"; font.pixelSize: 11 }
        Item { id: area; x: 16; y: 58; width: parent.width - 32; height: parent.height - 74 }
    }
    Timer { interval: 600; running: true; onTriggered: root.grabToImage(function (r) { r.saveToFile(win.out); Qt.quit() }) }
}
