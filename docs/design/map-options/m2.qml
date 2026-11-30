import QtQuick
import "data.js" as D
// Option 2: an underground line map, in terminal characters.
Frame {
    out: "/tmp/mapmock/m2-transit.png"
    title: "THE UNDERGROUND · the lines we run"
    sub: "stations = regions · tunnels = borders · ▓▒░ = the Concord's grip · ● = you"
    Item {
        id: m
        anchors.fill: parent
        function px(i) { return 70 + D.regions[i].x / 1000 * (width - 200) }
        function py(i) { return 20 + D.regions[i].y / 1000 * (height - 80) }
        Canvas {
            anchors.fill: parent
            onPaint: {
                var ctx = getContext("2d"); ctx.reset()
                D.links.forEach(function (l) {
                    var a = D.regions[l[0]], b = D.regions[l[1]]
                    var mine = a.mine > 0 && b.mine > 0, near = a.mine > 0 || b.mine > 0
                    var x1 = m.px(l[0]) + 60, y1 = m.py(l[0]) + 14, x2 = m.px(l[1]) + 60, y2 = m.py(l[1]) + 14
                    ctx.strokeStyle = mine ? "#00e5ff" : near ? "rgba(0,229,255,0.55)" : "rgba(111,138,120,0.45)"
                    ctx.lineWidth = mine ? 5 : near ? 4 : 3
                    // horizontal, then a 45° bend, then horizontal — like a transit diagram
                    var dx = x2 - x1, dy = y2 - y1, d = Math.min(Math.abs(dx), Math.abs(dy))
                    var mid = x1 + (dx - Math.sign(dx) * d) / 2
                    ctx.beginPath(); ctx.moveTo(x1, y1); ctx.lineTo(mid, y1)
                    ctx.lineTo(mid + Math.sign(dx) * d, y2); ctx.lineTo(x2, y2); ctx.stroke()
                })
            }
        }
        Repeater {
            model: D.regions.length
            Rectangle {
                id: st
                required property int index
                property var r: D.regions[index]
                property bool freed: r.grip < 350
                x: m.px(index); y: m.py(index); width: 120; height: 46
                color: "#06080a"
                border.color: r.crackdown ? D.C.red : freed ? D.C.green : r.mine > 0 ? D.C.cyan : D.reach(index) ? D.C.dim : D.C.faint
                border.width: r.mine > 0 || r.crackdown ? 2 : 1
                Column {
                    x: 6; y: 4; spacing: 2
                    Text { text: (st.r.mine > 0 ? "● " : "  ") + st.r.name + (st.r.home ? " ⌂" : ""); color: st.freed ? D.C.green : st.r.mine > 0 ? D.C.cyan : D.reach(st.index) ? D.C.text : D.C.dim; font.family: "DejaVu Sans Mono"; font.pixelSize: 11; font.bold: st.r.mine > 0 }
                    Text {
                        text: { var n = Math.round(st.r.grip / 100), s = ""; for (var i = 0; i < 10; i++) s += i < n ? (i < 3 ? "░" : i < 6 ? "▒" : "▓") : "·"; return s + (st.freed ? " free" : "") }
                        color: st.freed ? D.C.green : st.r.grip > 550 ? D.C.red : D.C.amber; font.family: "DejaVu Sans Mono"; font.pixelSize: 11
                    }
                }
                Text { visible: !!st.r.crackdown; anchors.left: parent.right; anchors.leftMargin: 6; anchors.verticalCenter: parent.verticalCenter; text: "⚡ crackdown\n   tomorrow"; color: D.C.red; font.family: "DejaVu Sans Mono"; font.pixelSize: 10; font.bold: true }
            }
        }
    }
}
