import QtQuick
import "data.js" as D
// Option 1: the city above, the mycelium below.
Frame {
    out: "/tmp/mapmock/m1-mycelium.png"
    title: "THE UNDERGROWTH · roots under the city"
    sub: "towers = the Concord's grip · roots = borders (you grow along them) · spores = your presence · ✿ = freed"
    Item {
        id: m
        anchors.fill: parent
        property real ground: 210
        property var order: D.regions.map(function (r, i) { return i }).sort(function (a, b) { return D.regions[a].x - D.regions[b].x })
        function cx(i) { return 70 + m.order.indexOf(i) * ((width - 140) / 7) }
        // soil
        Rectangle { x: 0; y: m.ground; width: parent.width; height: parent.height - m.ground; color: "#050806" }
        Canvas {
            anchors.fill: parent
            onPaint: {
                var ctx = getContext("2d"); ctx.reset()
                D.links.forEach(function (l) {
                    var a = D.regions[l[0]], b = D.regions[l[1]]
                    var both = a.mine > 0 && b.mine > 0, one = a.mine > 0 || b.mine > 0
                    var x1 = m.cx(l[0]), x2 = m.cx(l[1])
                    var depth = 50 + Math.abs(m.order.indexOf(l[0]) - m.order.indexOf(l[1])) * 45
                    ctx.strokeStyle = both ? "rgba(57,255,20,0.9)" : one ? "rgba(57,255,20,0.45)" : "rgba(57,255,20,0.14)"
                    ctx.lineWidth = both ? 3 : one ? 2 : 1.2
                    ctx.beginPath(); ctx.moveTo(x1, m.ground + 4)
                    ctx.bezierCurveTo(x1 + 10, m.ground + depth, x2 - 10, m.ground + depth, x2, m.ground + 4); ctx.stroke()
                })
                // root hairs under every district
                D.regions.forEach(function (r, i) {
                    var x = m.cx(i)
                    ctx.strokeStyle = r.mine > 0 ? "rgba(57,255,20,0.5)" : "rgba(57,255,20,0.12)"; ctx.lineWidth = 1
                    for (var k = 0; k < 5; k++) { ctx.beginPath(); ctx.moveTo(x, m.ground + 4); ctx.quadraticCurveTo(x + (k - 2) * 9, m.ground + 20, x + (k - 2) * 16, m.ground + 34 + (k % 2) * 8); ctx.stroke() }
                })
            }
        }
        Repeater {
            model: D.regions.length
            Item {
                id: col
                required property int index
                property var r: D.regions[index]
                property bool freed: r.grip < 350
                x: m.cx(index) - 60; width: 120; height: m.height
                // Concord towers: their height is the grip
                Row {
                    anchors.horizontalCenter: parent.horizontalCenter; anchors.bottom: parent.top; anchors.bottomMargin: -m.ground + 2
                    spacing: 4
                    Repeater {
                        model: 3
                        Rectangle {
                            required property int index
                            property real h: Math.max(6, col.r.grip / 1000 * 170 * [0.8, 1, 0.65][index]) * (col.freed ? 0.35 : 1)
                            width: 22; height: h; anchors.bottom: parent.bottom
                            color: "#120607"; border.color: col.freed ? D.C.faint : (col.r.grip > 550 ? D.C.red : D.C.amber); border.width: 1
                            Column { anchors.centerIn: parent; spacing: 5; Repeater { model: Math.floor(parent.parent.h / 12); Text { text: "▪ ▪"; color: col.freed ? D.C.faint : D.C.amber; font.pixelSize: 7; opacity: 0.7 } } }
                        }
                    }
                }
                // freed: it blooms through the pavement
                Text { visible: col.freed; anchors.horizontalCenter: parent.horizontalCenter; y: m.ground - 64; text: "✿"; color: D.C.green; font.pixelSize: 30 }
                Text { visible: col.freed; anchors.horizontalCenter: parent.horizontalCenter; y: m.ground - 30; text: "╲│╱"; color: D.C.green; font.family: "DejaVu Sans Mono"; font.pixelSize: 12 }
                // pavement + name
                Text {
                    anchors.horizontalCenter: parent.horizontalCenter; y: m.ground - 8
                    text: "══ " + col.r.name + (col.r.home ? " ⌂" : "") + " ══"
                    color: col.freed ? D.C.green : D.reach(col.index) ? D.C.text : D.C.dim
                    font.family: "DejaVu Sans Mono"; font.pixelSize: 11; font.bold: col.r.mine > 0
                }
                // crackdown: concrete pouring in
                Column {
                    visible: !!col.r.crackdown; anchors.horizontalCenter: parent.horizontalCenter; y: m.ground - 125
                    Text { anchors.horizontalCenter: parent.horizontalCenter; text: "⚡ CRACKDOWN"; color: D.C.red; font.family: "DejaVu Sans Mono"; font.pixelSize: 11; font.bold: true }
                    Text { anchors.horizontalCenter: parent.horizontalCenter; text: "▼ ▼ ▼"; color: D.C.red; font.pixelSize: 13 }
                }
                // your spores in the soil
                Repeater {
                    model: Math.round(col.r.mine / 8)
                    Rectangle {
                        required property int index
                        width: 6; height: 6; radius: 3; color: D.C.cyan
                        x: 60 + ((index * 37) % 70) - 35; y: m.ground + 46 + ((index * 53) % 60)
                        opacity: 0.55 + (index % 3) * 0.15
                    }
                }
                Text {
                    anchors.horizontalCenter: parent.horizontalCenter; y: m.ground + 120
                    text: col.r.mine > 0 ? "you " + col.r.mine : (D.reach(col.index) ? "within reach" : "")
                    color: col.r.mine > 0 ? D.C.cyan : D.C.dim; font.family: "DejaVu Sans Mono"; font.pixelSize: 10
                }
            }
        }
        Text { x: 0; y: parent.height - 18; text: "soil: the parallel society — roots light up where you (●) are; you can grow along any lit root"; color: D.C.dim; font.family: "DejaVu Sans Mono"; font.pixelSize: 11 }
    }
}
