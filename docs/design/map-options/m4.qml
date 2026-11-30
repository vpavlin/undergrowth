import QtQuick
import "data.js" as D
// Option 4: no picture — each region lists its borders; you walk the city region by region.
Frame {
    out: "/tmp/mapmock/m4-text.png"
    title: "[2] REGIONS · ← → walk the borders"
    sub: "no map: each region card names its borders · you can RECRUIT where you are or next door"
    Grid {
        anchors.fill: parent; columns: 4; columnSpacing: 10; rowSpacing: 10
        Repeater {
            model: D.regions.length
            Rectangle {
                id: card
                required property int index
                property var r: D.regions[index]
                property bool freed: r.grip < 350
                width: 258; height: 220; color: D.C.panel2
                border.color: r.crackdown ? D.C.red : freed ? D.C.green : r.mine > 0 ? D.C.cyan : D.C.faint; border.width: r.mine > 0 || r.crackdown ? 2 : 1
                Column {
                    x: 10; y: 8; width: parent.width - 20; spacing: 5
                    Text { text: card.r.name.toUpperCase() + (card.r.home ? "  ⌂ home" : ""); color: card.freed ? D.C.green : D.C.cyan; font.family: "DejaVu Sans Mono"; font.pixelSize: 13; font.bold: true }
                    Text { text: { var n = Math.round(card.r.grip / 100), s = ""; for (var i = 0; i < 10; i++) s += i < n ? "█" : "░"; return "grip " + s + " " + card.r.grip } color: card.freed ? D.C.green : card.r.grip > 550 ? D.C.red : D.C.amber; font.family: "DejaVu Sans Mono"; font.pixelSize: 11 }
                    Text { text: card.r.mine > 0 ? "you " + card.r.mine + " influence" : D.reach(card.index) ? "you: not here — within reach" : "you: out of reach"; color: card.r.mine > 0 ? D.C.cyan : D.reach(card.index) ? D.C.text : D.C.dim; font.family: "DejaVu Sans Mono"; font.pixelSize: 11 }
                    Text { visible: !!card.r.crackdown; text: "⚡ CRACKDOWN TOMORROW"; color: D.C.red; font.family: "DejaVu Sans Mono"; font.pixelSize: 11; font.bold: true }
                    Text { text: "BORDERS"; color: D.C.dim; font.family: "DejaVu Sans Mono"; font.pixelSize: 10; font.letterSpacing: 2; topPadding: 6 }
                    Repeater {
                        model: D.links.filter(function (l) { return l[0] === card.index || l[1] === card.index }).map(function (l) { return l[0] === card.index ? l[1] : l[0] })
                        Text {
                            required property var modelData
                            property var o: D.regions[modelData]
                            text: (o.mine > 0 ? "● " : "  ") + "→ " + o.name + (o.grip < 350 ? "  free" : "")
                            color: o.mine > 0 ? D.C.cyan : o.grip < 350 ? D.C.green : D.C.text; font.family: "DejaVu Sans Mono"; font.pixelSize: 11
                        }
                    }
                }
            }
        }
    }
}
