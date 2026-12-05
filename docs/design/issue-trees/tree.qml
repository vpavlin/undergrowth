// PoC: the issue tree of one region (ADR-0042), in the game's terminal style.
// Render: QT_QPA_PLATFORM=offscreen qml tree.qml -- out.png
import QtQuick
import QtQuick.Window
import "treedata.js" as D

Window {
    id: win
    width: 1600; height: 940; visible: true; color: "#000000"
    readonly property var pal: ({ bg: "#000000", panel: "#06080a", panel2: "#0b0f12", text: "#e8ffe8", dim: "#6f8a78",
                                faint: "#24302a", green: "#39ff14", cyan: "#00e5ff", amber: "#ffb300", violet: "#a259ff", magenta: "#ff2bd6", red: "#ff3355" })
    readonly property string mono: "DejaVu Sans Mono"
    readonly property int nw: 236
    readonly property int nh: 92

    function status(n) {
        if (D.STATE.solved[n.key] !== undefined) return "solved"
        var reqOk = (n.requires || []).every(function (r) {
            return r.indexOf("@") > 0 ? false : D.STATE.solved[r] !== undefined })
        var gateOk = (n.needs_commons || []).every(function (g) { return D.STATE.commons[g] === "built" })
        return reqOk && gateOk && tierGate(n).length === 0 ? "open" : "locked"
    }
    // Common slots of the gated tiers not yet solved in this region (rules.tier_gates).
    function tierGate(n) {
        if (n.layer === "common") return []
        var need = D.GATES[String(n.tier)] || [], miss = []
        for (var i = 0; i < D.NODES.length; i++) {
            var c = D.NODES[i]
            if (c.layer === "common" && need.indexOf(c.tier) >= 0 && D.STATE.solved[c.key] === undefined) miss.push(c.title)
        }
        return miss
    }
    function needsText(n) {
        var parts = []
        var reqs = n.requires || []
        for (var i = 0; i < reqs.length; i++) {
            var r = reqs[i]
            if (D.STATE.solved[r] !== undefined) continue
            if (r.indexOf("@") > 0) parts.push("⇄ " + (D.STATE.neighbours[r] || r))
            else { var p = nodeOf(r); parts.push(p ? p.title : r) }
        }
        var gs = n.needs_commons || []
        for (var j = 0; j < gs.length; j++) if (D.STATE.commons[gs[j]] !== "built") parts.push("⌂ " + gs[j])
        var g = tierGate(n)
        if (g.length) parts.push("all common T" + (D.GATES[String(n.tier)] || []).join("+T") + " (left: " + g.join(", ") + ")")
        return "needs " + parts.join(" + ")
    }
    function nodeOf(key) { for (var i = 0; i < D.NODES.length; i++) if (D.NODES[i].key === key) return D.NODES[i]; return null }
    function perkText(p) {
        if (!p) return ""
        var out = []
        function f(o, who) {
            for (var k in o) {
                var v = o[k]
                var s = k === "raid_pct" ? "raids " + v + "%" : k === "recruit_pct" ? "recruiting +" + v + "%"
                      : k === "trade_pct" ? "trade +" + v + "%" : k === "grip_recovery_pct" ? "grip recovers " + v + "%"
                      : k === "campaign" ? "campaigns vs " + v.house + " +" + v.pct + "%"
                      : k === "produce_credit" ? "+" + v + " credit/produce" : k === "produce_supplies" ? "+" + v + " supplies/produce"
                      : k === "produce_knowledge" ? "+" + v + " knowledge/produce" : k === "alliance_presence" ? "allies share presence"
                      : k === "build_cost_pct" ? "commons " + v + "% cheaper" : k === "upkeep_pct" ? "upkeep " + v + "%" : k
                out.push(who + s)
            }
        }
        if (p.region) f(p.region, "")
        if (p.top) f(p.top, "you: ")
        return "★ " + out.join(" · ").replace(/campaigns (\+\d+%) · vs (\w+)/, "campaigns vs $2 $1")
    }

    Rectangle {
        anchors.fill: parent; color: pal.panel; border.color: pal.faint
        Text { x: 20; y: 14; text: "BRINEMOUTH  ·  the port  ·  ISSUE TREE"; color: pal.cyan; font.family: mono; font.pixelSize: 16; font.bold: true; font.letterSpacing: 2 }
        Text { x: 20; y: 38; text: "who needs what · solve the left to open the right · T3 waits for all common T1 · T4+ waits for all common T1 and T2"; color: pal.dim; font.family: mono; font.pixelSize: 12 }
        Row {
            x: 860; y: 16; spacing: 18
            Repeater {
                model: ["Mesh", "Ledger", "Vault"]
                Text {
                    required property string modelData
                    readonly property string s: D.STATE.commons[modelData]
                    text: "⌂ " + modelData + ": " + s
                    color: s === "built" ? pal.green : s === "—" ? pal.dim : pal.amber; font.family: mono; font.pixelSize: 13
                }
            }
        }

        Item {
            id: board
            x: 20; y: 64; width: parent.width - 40; height: parent.height - 110
            // bands: the common layer (same everywhere) and the port's own layer
            Rectangle { x: 0; y: 28; width: 3 * 262 - 10; height: D.COMMON_ROWS * 108 + 6; color: "#081008"; border.color: pal.faint }
            Text { x: 8; y: 6; text: "COMMON  ·  the same in every region  ·  drawn for this age (seed " + D.SEED + ")"; color: pal.green; font.family: mono; font.pixelSize: 12; font.letterSpacing: 1 }
            Rectangle { x: 2 * 262 - 6; y: 28 + D.COMMON_ROWS * 108 + 10; width: 4 * 262; height: 2 * 108 + 6; color: "#06101a"; border.color: pal.faint }
            Text { x: 2 * 262 + 2; y: 28 + (D.COMMON_ROWS + 2) * 108 + 22; text: "THE PORT  ·  this region's own layer   ·   KEYSTONES need a neighbour too"; color: pal.cyan; font.family: mono; font.pixelSize: 12; font.letterSpacing: 1 }

            Canvas {
                anchors.fill: parent
                onPaint: {
                    var ctx = getContext("2d"); ctx.lineWidth = 2
                    for (var i = 0; i < D.NODES.length; i++) {
                        var n = D.NODES[i]
                        var reqs = n.requires || []
                        for (var j = 0; j < reqs.length; j++) {
                            var r = reqs[j]
                            var x2 = n.x, y2 = n.y + 28 + nh / 2
                            if (r.indexOf("@") > 0) {
                                // from a neighbour: a stub coming in from below
                                ctx.strokeStyle = pal.magenta; ctx.setLineDash([4, 4])
                                ctx.beginPath(); ctx.moveTo(x2 - 30, y2 + 60); ctx.lineTo(x2 - 30, y2 + 8); ctx.lineTo(x2, y2 + 8); ctx.stroke()
                                ctx.setLineDash([])
                                continue
                            }
                            var p = nodeOf(r); if (!p) continue
                            var x1 = p.x + nw, y1 = p.y + 28 + nh / 2
                            ctx.strokeStyle = D.STATE.solved[r] !== undefined ? pal.green : pal.faint
                            var mx = x1 + (x2 - x1) / 2 + (j - (reqs.length - 1) / 2) * 6
                            ctx.beginPath(); ctx.moveTo(x1, y1); ctx.lineTo(mx, y1); ctx.lineTo(mx, y2 + (j - (reqs.length - 1) / 2) * 10); ctx.lineTo(x2, y2 + (j - (reqs.length - 1) / 2) * 10); ctx.stroke()
                        }
                    }
                }
            }

            Repeater {
                model: D.NODES
                Rectangle {
                    id: card
                    required property var modelData
                    readonly property string st: win.status(modelData)
                    readonly property var prog: D.STATE.progress[modelData.key]
                    x: modelData.x; y: modelData.y + 28; width: win.nw; height: win.nh
                    color: st === "solved" ? "#0a1a0a" : st === "open" ? "#061418" : pal.panel2
                    border.color: st === "solved" ? pal.green : st === "open" ? pal.cyan : pal.faint
                    border.width: modelData.capstone || modelData.layer === "key" ? 2 : 1
                    Column {
                        x: 8; y: 6; width: parent.width - 16; spacing: 3
                        Text {
                            width: parent.width; elide: Text.ElideRight
                            text: (card.st === "solved" ? "✓ " : card.st === "locked" ? "🔒 " : "") + modelData.title
                            color: card.st === "locked" ? pal.dim : pal.text; font.family: mono; font.pixelSize: 12; font.bold: true
                        }
                        Text {
                            text: "T" + modelData.tier + " · " + modelData.need.toUpperCase() + (modelData.capstone ? " · CAPSTONE" : "") + (modelData.layer === "key" ? " · KEYSTONE" : "") + (modelData.slotinfo ? "  ·  slot " + modelData.slotinfo : "")
                            color: modelData.capstone || modelData.layer === "key" ? pal.magenta : pal.dim; font.family: mono; font.pixelSize: 10
                        }
                        Text {
                            width: parent.width; elide: Text.ElideRight
                            visible: card.st === "solved"
                            readonly property var m: D.STATE.maintained[modelData.key]
                            text: "by " + (D.STATE.solved[modelData.key] || "") + (m === undefined ? "" : m >= 4 ? "  ⚠ needs upkeep" : "  · kept " + m + "d ago")
                            color: m !== undefined && m >= 4 ? pal.amber : pal.green; font.family: mono; font.pixelSize: 10
                        }
                        Row {
                            visible: card.st === "open"; spacing: 6
                            Rectangle {
                                width: 120; height: 8; color: pal.faint; anchors.verticalCenter: parent.verticalCenter
                                Rectangle { width: card.prog ? 120 * card.prog[0] / card.prog[1] : 0; height: 8; color: pal.amber }
                            }
                            Text { text: card.prog ? card.prog[0] + "/" + card.prog[1] : "open · nobody yet"; color: pal.amber; font.family: mono; font.pixelSize: 10 }
                        }
                        Text {
                            width: parent.width; elide: Text.ElideRight
                            visible: card.st === "open" && !!card.prog
                            text: card.prog ? "on it: " + card.prog[2] : ""
                            color: pal.cyan; font.family: mono; font.pixelSize: 10
                        }
                        Text {
                            width: parent.width; wrapMode: Text.WordWrap; maximumLineCount: 2; elide: Text.ElideRight
                            visible: card.st === "locked"
                            text: win.needsText(modelData)
                            color: pal.dim; font.family: mono; font.pixelSize: 10
                        }
                        Text {
                            width: parent.width; elide: Text.ElideRight
                            visible: !!modelData.perk
                            text: win.perkText(modelData.perk)
                            color: pal.amber; font.family: mono; font.pixelSize: 10
                        }
                    }
                    // commons gate badge
                    Row {
                        anchors.right: parent.right; anchors.rightMargin: 6; y: 6; spacing: 4
                        Repeater {
                            model: modelData.needs_commons || []
                            Text {
                                required property string modelData
                                text: "⌂" + modelData[0]
                                color: D.STATE.commons[modelData] === "built" ? pal.green : pal.violet; font.family: mono; font.pixelSize: 11; font.bold: true
                            }
                        }
                    }
                }
            }
        }
        Text {
            x: 20; y: parent.height - 34
            text: "✓ solved (⚠ = not maintained for 4 days: the perk lapses, the Concord can dismantle it)   ▬ open (progress · who's on it)   🔒 locked (what it waits for)   ⌂ commons gate   ★ perk (you: = top contributors)   ⇄ needs a neighbouring region   green line = prerequisite done"
            color: pal.dim; font.family: mono; font.pixelSize: 11
        }
    }
    Timer { interval: 800; running: true; onTriggered: win.contentItem.grabToImage(function (r) { r.saveToFile(Qt.application.arguments[Qt.application.arguments.length - 1]); Qt.quit() }) }
}
