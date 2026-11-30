import QtQuick
import "data.js" as D
// Option 3: the city as districts of hex blocks; districts that touch border each other.
Frame {
    out: "/tmp/mapmock/m3-districts.png"
    title: "THE CITY · districts"
    sub: "each district = a region · touching districts border each other · fill = the Concord's grip · green = freed · ● = you"
    Item {
        id: m
        anchors.fill: parent
        property real s: 17
        property var cells: build()
        function seedX(i) { return 40 + D.regions[i].x / 1000 * (width - 80) }
        function seedY(i) { return 20 + D.regions[i].y / 1000 * (height - 50) }
        function center(q, r) { return [m.s * Math.sqrt(3) * (q + r / 2), m.s * 1.5 * r] }
        function build() {
            var out = {}
            for (var r = -2; r < 30; r++) for (var q = -20; q < 45; q++) {
                var c = center(q, r)
                if (c[0] < 0 || c[0] > width || c[1] < 0 || c[1] > height) continue
                var best = -1, bd = 1e9
                for (var i = 0; i < D.regions.length; i++) { var dx = c[0] - seedX(i), dy = c[1] - seedY(i), d = dx * dx + dy * dy; if (d < bd) { bd = d; best = i } }
                if (bd < 125 * 125) out[q + "," + r] = { q: q, r: r, reg: best }
            }
            return out
        }
        Canvas {
            anchors.fill: parent
            onPaint: {
                var ctx = getContext("2d"); ctx.reset()
                var dirs = [[1, 0], [0, 1], [-1, 1], [-1, 0], [0, -1], [1, -1]]
                function vtx(cx, cy, a) { var t = a * Math.PI / 180; return [cx + m.s * Math.cos(t), cy + m.s * Math.sin(t)] }
                for (var k in m.cells) {
                    var cell = m.cells[k], reg = D.regions[cell.reg], c = m.center(cell.q, cell.r)
                    var freed = reg.grip < 350, heat = Math.min(1, reg.grip / 800)
                    ctx.beginPath()
                    for (var v = 0; v < 6; v++) { var p = vtx(c[0], c[1], 30 + 60 * v); if (v === 0) ctx.moveTo(p[0], p[1]); else ctx.lineTo(p[0], p[1]) }
                    ctx.closePath()
                    ctx.fillStyle = freed ? "rgba(57,255,20,0.16)" : "rgba(255," + Math.round(120 - 90 * heat) + ",40," + (0.10 + 0.30 * heat) + ")"
                    if (reg.crackdown) ctx.fillStyle = "rgba(255,51,85,0.22)"
                    ctx.fill()
                    ctx.strokeStyle = "rgba(36,48,42,0.9)"; ctx.lineWidth = 1; ctx.stroke()
                    // district outline: edges where the neighbour belongs to another district
                    for (var d = 0; d < 6; d++) {
                        var n = m.cells[(cell.q + dirs[d][0]) + "," + (cell.r + dirs[d][1])]
                        if (n && n.reg === cell.reg) continue
                        var a = vtx(c[0], c[1], d * 60 - 30), b = vtx(c[0], c[1], d * 60 + 30)
                        ctx.strokeStyle = n ? (freed ? "#39ff14" : "#6f8a78") : "#24302a"; ctx.lineWidth = n ? 2 : 1
                        ctx.beginPath(); ctx.moveTo(a[0], a[1]); ctx.lineTo(b[0], b[1]); ctx.stroke()
                    }
                    if (reg.mine > 0 && ((cell.q * 7 + cell.r * 13) % 5 + 5) % 5 < reg.mine / 20) {
                        ctx.fillStyle = "#00e5ff"; ctx.beginPath(); ctx.arc(c[0], c[1], 3, 0, 2 * Math.PI); ctx.fill()
                    }
                }
            }
        }
        Repeater {
            model: D.regions.length
            Column {
                required property int index
                property var r: D.regions[index]
                x: m.seedX(index) - width / 2; y: m.seedY(index) - 14
                Text { anchors.horizontalCenter: parent.horizontalCenter; text: (parent.r.crackdown ? "⚡ " : "") + parent.r.name + (parent.r.home ? " ⌂" : ""); color: parent.r.crackdown ? D.C.red : parent.r.grip < 350 ? D.C.green : parent.r.mine > 0 ? D.C.cyan : D.reach(parent.index) ? D.C.text : D.C.dim; font.family: "DejaVu Sans Mono"; font.pixelSize: 12; font.bold: true; style: Text.Outline; styleColor: "black" }
                Text { anchors.horizontalCenter: parent.horizontalCenter; text: parent.r.grip < 350 ? "free" : "grip " + parent.r.grip; color: D.C.dim; font.family: "DejaVu Sans Mono"; font.pixelSize: 10; style: Text.Outline; styleColor: "black" }
            }
        }
    }
}
