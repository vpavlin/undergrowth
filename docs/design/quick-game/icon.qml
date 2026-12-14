import QtQuick
import QtQuick.Window
Window {
    id: win; width: 256; height: 256; visible: true; color: "#000000"
    Canvas {
        anchors.fill: parent
        onPaint: {
            var g = getContext("2d")
            g.fillStyle = "#000"; g.fillRect(0, 0, 256, 256)
            function hex(x, y, s, col, fill) {
                g.beginPath()
                for (var k = 0; k < 6; k++) { var a = Math.PI / 180 * (60 * k - 30); var px = x + s * Math.cos(a), py = y + s * Math.sin(a); if (k === 0) g.moveTo(px, py); else g.lineTo(px, py) }
                g.closePath()
                if (fill) { g.fillStyle = fill; g.fill() }
                g.save(); g.shadowColor = col; g.shadowBlur = 14; g.strokeStyle = col; g.lineWidth = 9; g.lineJoin = "round"; g.stroke(); g.restore()
            }
            var s = 58, w = s * Math.sqrt(3)
            hex(128 - w / 2, 96, s, "#ff2bd6", "rgba(255,43,214,0.12)")
            hex(128 + w / 2, 96, s, "#00e5ff", "rgba(0,229,255,0.12)")
            hex(128, 96 + 1.5 * s, s, "#39ff14", "rgba(57,255,20,0.22)")
            // the bolt: quick
            g.save(); g.shadowColor = "#ffb300"; g.shadowBlur = 16
            g.beginPath(); g.moveTo(140, 128); g.lineTo(108, 186); g.lineTo(130, 186); g.lineTo(116, 236); g.lineTo(156, 170); g.lineTo(134, 170); g.lineTo(150, 128); g.closePath()
            g.fillStyle = "#ffb300"; g.fill(); g.restore()
        }
    }
    Timer { interval: 600; running: true; onTriggered: win.contentItem.grabToImage(function (r) { r.saveToFile(Qt.application.arguments[Qt.application.arguments.length - 1]); Qt.quit() }) }
}
