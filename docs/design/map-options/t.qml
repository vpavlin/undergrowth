import QtQuick
import QtQuick.Window
Window {
    width: 300; height: 100; visible: true; color: "black"
    Text { id: t; text: "hello ▓▒░ ━┃┓"; color: "#39ff14"; font.family: "DejaVu Sans Mono"; font.pixelSize: 20; anchors.centerIn: parent }
    Timer { interval: 300; running: true; onTriggered: contentItem.grabToImage(function (r) { r.saveToFile("/tmp/mapmock/t.png"); Qt.quit() }) }
}
