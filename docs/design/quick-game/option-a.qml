// Mockup: quick game option A — pieces on the map (docs/design/quick-game/option-a-pieces.md).
// Render: ./run.sh option-a.qml -- MODE out.png   (MODE: plan | seal | resolve)
import QtQuick
import QtQuick.Window
import "option-a-data.js" as D
import "icons.js" as I

Window {
    id: win
    width: 1600; height: 940; visible: true; color: "#000000"
    readonly property var pal: ({ bg: "#000000", panel: "#06080a", panel2: "#0b0f12", text: "#e8ffe8", dim: "#93ad9b",
                                faint: "#24302a", green: "#39ff14", cyan: "#00e5ff", amber: "#ffb300", violet: "#a259ff",
                                magenta: "#ff2bd6", red: "#ff3355", ally: "#e8ffe8" })
    readonly property string mono: "DejaVu Sans Mono"
    readonly property var args: Qt.application.arguments
    readonly property string mode: args.length >= 2 ? args[args.length - 2] : "plan"
    readonly property real hs: 74
    readonly property real cx0: mode === "seal" ? 640 : 800
    readonly property real cy0: 486
    readonly property int selPiece: mode === "plan" ? 1 : -1

    function houseColor(h) { return h === "Creditor" ? pal.amber : h === "Watch" ? pal.cyan : h === "Patronage" ? pal.magenta : pal.violet }
    function rgba(c, a) { var q = Qt.color(c); return Qt.rgba(q.r, q.g, q.b, a) }
    function hex(n) { for (var i = 0; i < D.HEXES.length; i++) if (D.HEXES[i].name === n) return D.HEXES[i]; return null }
    function hx(h) { return cx0 + hs * Math.sqrt(3) * (h.q + h.r / 2) }
    function hy(h) { return cy0 + hs * 1.5 * h.r }
    function adjacent(a, b) { var dq = b.q - a.q, dr = b.r - a.r; return (Math.abs(dq) + Math.abs(dr) + Math.abs(dq + dr)) === 2 }
    function actionOf(a) { for (var i = 0; i < D.ACTIONS.length; i++) if (D.ACTIONS[i].a === a) return D.ACTIONS[i]; return null }

    // ---- per-screen state -------------------------------------------------------------
    // grip after the day (resolve) or as previewed (plan)
    function gripNow(h) {
        if (mode === "resolve") {
            if (h.name === "Cinder Lane") return 0
            if (h.name === "Elmstead") return 5
            if (h.name === "Tanners Row") return 2
        }
        return h.grip
    }
    function isFree(h) { return h.free || (mode === "resolve" && h.name === "Cinder Lane") }
    // where each piece stands on this screen
    function pieces() {
        var out = []
        for (var i = 0; i < D.PIECES.length; i++) {
            var p = D.PIECES[i], at = p.hex
            if (mode === "resolve") at = p.order.to
            out.push({ id: p.id, who: p.who, hex: at, from: p.hex, order: p.order, danger: p.danger && mode === "plan",
                       ordered: mode !== "plan" || p.id === 2 || p.id >= 5, hidden: mode === "resolve" && p.order.act === "hide",
                       arrested: mode === "resolve" && p.id === 6 })
        }
        if (mode === "resolve") out.push({ id: 7, who: "you", hex: "Foxglove Yard", order: null, isNew: true })
        return out
    }
    function piecesIn(name) { return pieces().filter(function (p) { return p.hex === name }) }

    // ---- background ---------------------------------------------------------------------
    Canvas {
        anchors.fill: parent
        onPaint: {
            var g = getContext("2d"); g.fillStyle = "#000"; g.fillRect(0, 0, width, height)
            g.fillStyle = "#0f1a13"
            for (var x = 10; x < width; x += 22) for (var y = 10; y < height; y += 22) g.fillRect(x, y, 2, 2)
        }
    }

    // ---- the board --------------------------------------------------------------------------
    Canvas {
        id: board
        anchors.fill: parent
        function hexPath(g, x, y, s) {
            g.beginPath()
            for (var k = 0; k < 6; k++) { var a = Math.PI / 180 * (60 * k - 30); if (k === 0) g.moveTo(x + s * Math.cos(a), y + s * Math.sin(a)); else g.lineTo(x + s * Math.cos(a), y + s * Math.sin(a)) }
            g.closePath()
        }
        function arrow(g, ax, ay, bx, by, col, dashed, w) {
            var dx = bx - ax, dy = by - ay, L = Math.sqrt(dx * dx + dy * dy), ux = dx / L, uy = dy / L
            var sx = ax + ux * 26, sy = ay + uy * 26, ex = bx - ux * 30, ey = by - uy * 30
            g.save(); g.strokeStyle = col; g.lineWidth = w || 3; g.shadowColor = col; g.shadowBlur = 10
            if (dashed) g.setLineDash([9, 7])
            g.beginPath(); g.moveTo(sx, sy); g.lineTo(ex, ey); g.stroke()
            g.setLineDash([])
            g.beginPath(); g.moveTo(ex + ux * 12, ey + uy * 12); g.lineTo(ex - uy * 9, ey + ux * 9); g.lineTo(ex + uy * 9, ey - ux * 9); g.closePath()
            g.fillStyle = col; g.fill(); g.restore()
        }
        // a figure: head + shoulders, filled dark, neon outline
        function figure(g, x, y, col, s, dimmed) {
            g.save(); g.globalAlpha = dimmed ? 0.45 : 1
            g.shadowColor = col; g.shadowBlur = 10
            g.fillStyle = "#020402"; g.strokeStyle = col; g.lineWidth = 2.5
            g.beginPath(); g.arc(x, y - s * 0.55, s * 0.32, 0, Math.PI * 2); g.fill(); g.stroke()
            g.beginPath(); g.moveTo(x - s * 0.55, y + s * 0.6); g.quadraticCurveTo(x - s * 0.55, y - s * 0.12, x, y - s * 0.12)
            g.quadraticCurveTo(x + s * 0.55, y - s * 0.12, x + s * 0.55, y + s * 0.6); g.closePath(); g.fill(); g.stroke()
            g.restore()
        }
        function patrol(g, x, y, col) {
            g.save(); g.shadowColor = col; g.shadowBlur = 14
            g.beginPath(); g.moveTo(x, y - 17); g.lineTo(x + 15, y); g.lineTo(x, y + 17); g.lineTo(x - 15, y); g.closePath()
            g.fillStyle = "#050505"; g.fill(); g.strokeStyle = col; g.lineWidth = 2.5; g.stroke(); g.restore()
            I.draw("eye", g, x, y, 8, col)
        }
        onPaint: {
            var g = getContext("2d"); g.clearRect(0, 0, width, height)
            var sel = selPiece > 0 ? D.PIECES[selPiece - 1] : null, selHex = sel ? hex(sel.hex) : null
            // hexes
            for (var i = 0; i < D.HEXES.length; i++) {
                var h = D.HEXES[i], x = hx(h), y = hy(h), fr = isFree(h), col = fr ? pal.green : houseColor(h.house)
                var gp = gripNow(h)
                hexPath(g, x, y, hs - 3)
                g.fillStyle = fr ? rgba(pal.green, 0.14) : rgba(col, 0.04 + gp * 0.028); g.fill()
                g.save(); hexPath(g, x, y, hs - 4); g.clip(); g.strokeStyle = rgba(col, 0.06); g.lineWidth = 1
                for (var yy = y - hs; yy < y + hs; yy += 5) { g.beginPath(); g.moveTo(x - hs, yy); g.lineTo(x + hs, yy); g.stroke() }
                g.restore()
                g.save(); g.shadowColor = col; g.shadowBlur = fr ? 20 : 4
                hexPath(g, x, y, hs - 3); g.strokeStyle = rgba(col, fr ? 0.95 : 0.45); g.lineWidth = fr ? 3 : 1.5; g.stroke(); g.restore()
                // grip squares
                if (!fr && !(mode === "plan" && h.name === "Cinder Lane")) {
                    var sq = 9, gap = 4, w0 = 5 * sq + 4 * gap, bx = x - w0 / 2, by = y + hs * 0.42
                    for (var k = 0; k < 5; k++) {
                        var filled = k < gp
                        var previewRemove = mode === "plan" && h.name === "Cinder Lane" && k === 0
                        g.save()
                        if (previewRemove) { g.shadowColor = pal.green; g.shadowBlur = 12; g.strokeStyle = pal.green; g.lineWidth = 2; g.strokeRect(bx + k * (sq + gap), by, sq, sq) }
                        else if (filled) { g.fillStyle = col; g.fillRect(bx + k * (sq + gap), by, sq, sq) }
                        else { g.strokeStyle = rgba(col, 0.25); g.lineWidth = 1; g.strokeRect(bx + k * (sq + gap), by, sq, sq) }
                        g.restore()
                    }
                }
                if (h.issue && !(mode === "resolve" && h.name === "Cinder Lane")) I.draw("issue", g, x - hs * 0.5, y - hs * 0.2, 7, pal.amber)
                var cm = h.commons || []
                for (var m = 0; m < cm.length; m++) I.draw(cm[m], g, x + hs * 0.5, y - hs * 0.2, 7, pal.cyan)
            }
            // plan: the selected organiser's reach
            if (selHex) {
                for (var j = 0; j < D.HEXES.length; j++) {
                    var o = D.HEXES[j]; if (o !== selHex && !adjacent(selHex, o)) continue
                    g.save(); g.setLineDash([6, 5]); hexPath(g, hx(o), hy(o), hs - 9); g.strokeStyle = rgba(pal.green, o === selHex ? 1 : 0.7); g.lineWidth = 2; g.stroke(); g.restore()
                }
                g.save(); g.shadowColor = pal.green; g.shadowBlur = 26; hexPath(g, hx(selHex), hy(selHex), hs - 2); g.strokeStyle = pal.green; g.lineWidth = 4; g.stroke(); g.restore()
            }
            // the Concord's announced moves (plan, seal) / where they went (resolve)
            for (var pi = 0; pi < D.PATROLS.length; pi++) {
                var p = D.PATROLS[pi], a = hex(p.from), b = hex(p.to), pc = houseColor(p.house)
                if (mode !== "resolve") { arrow(g, hx(a), hy(a), hx(b), hy(b), p.raid ? pal.red : pc, true, 3); patrol(g, hx(a), hy(a), pc) }
                else patrol(g, hx(b) + hs * 0.42, hy(b) - hs * 0.08, pc)
                if (p.raid) {
                    for (var rr = 0; rr < 3; rr++) { g.beginPath(); g.arc(hx(b), hy(b), 22 + rr * 12, 0, Math.PI * 2); g.strokeStyle = rgba(pal.red, 0.8 - rr * 0.22); g.lineWidth = 2; g.stroke() }
                    g.beginPath(); g.moveTo(hx(b) - 50, hy(b)); g.lineTo(hx(b) - 28, hy(b)); g.moveTo(hx(b) + 28, hy(b)); g.lineTo(hx(b) + 50, hy(b))
                    g.moveTo(hx(b), hy(b) - 50); g.lineTo(hx(b), hy(b) - 30); g.strokeStyle = pal.red; g.lineWidth = 2; g.stroke()
                }
            }
            for (var ci = 0; ci < D.CRACKDOWNS.length; ci++) {
                var c = D.CRACKDOWNS[ci], ch = hex(c.hex)
                g.save(); hexPath(g, hx(ch), hy(ch), hs - 8); g.clip(); g.strokeStyle = rgba(pal.violet, 0.35); g.lineWidth = 3
                for (var d = -2 * hs; d < 2 * hs; d += 14) { g.beginPath(); g.moveTo(hx(ch) + d, hy(ch) - hs); g.lineTo(hx(ch) + d + hs, hy(ch) + hs); g.stroke() }
                g.restore()
            }
            // orders: move arrows (seal), trails (resolve)
            var ps = pieces()
            for (var q = 0; q < D.PIECES.length; q++) {
                var pp = D.PIECES[q]; if (pp.order.to === pp.hex) continue
                if (mode === "plan" && pp.id !== 3) continue
                var fa = hex(pp.hex), fb = hex(pp.order.to)
                if (mode === "resolve") { g.save(); g.setLineDash([3, 6]); g.strokeStyle = rgba(pal.green, 0.5); g.lineWidth = 2; g.beginPath(); g.moveTo(hx(fa), hy(fa)); g.lineTo(hx(fb), hy(fb)); g.stroke(); g.restore() }
                else if (mode === "seal") arrow(g, hx(fa), hy(fa) + 8, hx(fb), hy(fb) + 8, pal.green, false, 3)
            }
            // the pieces
            var byHex = {}
            for (var z = 0; z < ps.length; z++) { (byHex[ps[z].hex] = byHex[ps[z].hex] || []).push(ps[z]) }
            for (var name in byHex) {
                var list = byHex[name], hh = hex(name)
                for (var u = 0; u < list.length; u++) {
                    var pc2 = list[u], px = hx(hh) + (u - (list.length - 1) / 2) * 30, py = hy(hh) + 6
                    var colp = pc2.who === "you" ? pal.green : pal.ally
                    figure(g, px, py, colp, 24, pc2.hidden || pc2.arrested)
                    if (pc2.id === selPiece) { g.save(); g.shadowColor = pal.green; g.shadowBlur = 16; g.beginPath(); g.arc(px, py + 4, 22, 0, Math.PI * 2); g.strokeStyle = pal.text; g.lineWidth = 2; g.stroke(); g.restore() }
                    if (pc2.arrested) { g.save(); g.strokeStyle = pal.red; g.lineWidth = 4; g.shadowColor = pal.red; g.shadowBlur = 10
                        g.beginPath(); g.moveTo(px - 13, py - 15); g.lineTo(px + 13, py + 15); g.moveTo(px + 13, py - 15); g.lineTo(px - 13, py + 15); g.stroke(); g.restore() }
                    // order badge
                    var act = pc2.order ? actionOf(pc2.order.act) : null
                    if (pc2.ordered && act && !pc2.arrested) {
                        g.beginPath(); g.arc(px + 13, py - 18, 9, 0, Math.PI * 2); g.fillStyle = "#000"; g.fill(); g.strokeStyle = colp; g.lineWidth = 1.5; g.stroke()
                        I.draw(act.icon, g, px + 13, py - 18, 5, colp)
                    }
                    if (pc2.danger) {
                        g.beginPath(); g.arc(px + 13, py - 18, 9, 0, Math.PI * 2); g.fillStyle = pal.red; g.fill()
                        g.fillStyle = "#000"; g.font = "bold 13px '" + mono + "'"; g.fillText("!", px + 9.5, py - 13.5)
                    }
                }
            }
            // plan: preview halo on Cinder Lane
            if (mode === "plan") {
                var cl = hex("Cinder Lane")
                g.save(); g.shadowColor = pal.green; g.shadowBlur = 30; hexPath(g, hx(cl), hy(cl), hs - 14); g.strokeStyle = rgba(pal.green, 0.35); g.lineWidth = 6; g.stroke(); g.restore()
            }
            if (mode === "resolve") {
                var cl2 = hex("Cinder Lane")
                for (var b2 = 0; b2 < 3; b2++) { g.beginPath(); g.arc(hx(cl2), hy(cl2), hs * 0.55 + b2 * 14, 0, Math.PI * 2); g.strokeStyle = rgba(pal.green, 0.6 - b2 * 0.18); g.lineWidth = 3; g.stroke() }
            }
        }
    }

    // hex names
    Repeater {
        model: D.HEXES
        Text {
            x: hx(modelData) - 70; width: 140; y: hy(modelData) - hs * 0.66; horizontalAlignment: Text.AlignHCenter
            text: modelData.name.toUpperCase(); color: isFree(modelData) ? pal.green : pal.text
            font.family: mono; font.pixelSize: 10; font.bold: true; font.letterSpacing: 1
            opacity: (mode === "plan" && !(modelData.name === "Cinder Lane" || adjacent(hex("Cinder Lane"), modelData))) ? 0.6 : 1
        }
    }

    // floating labels on the map
    component Tag: Rectangle {
        property string label: ""; property color c: "#39ff14"; property string icon: ""; property bool big: false
        height: big ? 34 : 26; width: tl.implicitWidth + (icon ? 40 : 20); radius: height / 2; color: "#000"; border.color: c; border.width: 2
        Canvas { visible: parent.icon !== ""; x: 6; y: (parent.height - 22) / 2; width: 22; height: 22; onPaint: { var g = getContext("2d"); I.draw(parent.icon, g, 11, 11, 7, parent.c) } }
        Text { id: tl; x: parent.icon ? 32 : 10; anchors.verticalCenter: parent.verticalCenter; text: parent.label; color: parent.c; font.family: mono; font.pixelSize: parent.big ? 13 : 11; font.bold: true }
    }
    Tag { visible: mode !== "resolve"; label: "RAID"; c: pal.red; icon: "raid"; x: hx(hex("Lowmarket")) - width / 2; y: hy(hex("Lowmarket")) - hs * 0.46 }
    Tag { visible: mode !== "resolve"; label: "+2 GRIP"; c: pal.violet; icon: "eye"; x: hx(hex("Elmstead")) - width / 2; y: hy(hex("Elmstead")) - 18 }
    Tag { visible: mode === "plan"; label: "FREE AT DAWN"; c: pal.green; icon: "free"; x: hx(hex("Cinder Lane")) - width / 2; y: hy(hex("Cinder Lane")) + hs * 0.33 }
    // resolve results
    Tag { visible: mode === "resolve"; big: true; label: "FREE!"; c: pal.green; icon: "free"; x: hx(hex("Cinder Lane")) - width / 2; y: hy(hex("Cinder Lane")) + hs * 0.3 }
    Tag { visible: mode === "resolve"; label: "raid: no one"; c: pal.red; icon: "raid"; x: hx(hex("Lowmarket")) - width / 2; y: hy(hex("Lowmarket")) - hs * 0.46 }
    Tag { visible: mode === "resolve"; label: "arrested 2d"; c: pal.red; icon: "eye"; x: hx(hex("Tanners Row")) - width / 2; y: hy(hex("Tanners Row")) - hs * 0.46 }
    Tag { visible: mode === "resolve"; label: "+1 organiser"; c: pal.green; icon: "grow"; x: hx(hex("Foxglove Yard")) - hs - width + 8; y: hy(hex("Foxglove Yard")) - 13 }
    Tag { visible: mode === "resolve"; label: "Mesh 1/2"; c: pal.cyan; icon: "mesh"; x: hx(hex("Millbank")) - width / 2; y: hy(hex("Millbank")) + hs * 0.33 }
    Tag { visible: mode === "resolve"; label: "+2 grip"; c: pal.violet; icon: "eye"; x: hx(hex("Elmstead")) - width / 2; y: hy(hex("Elmstead")) - 18 }

    // ---- top bar ------------------------------------------------------------------------------
    Rectangle {
        x: 0; y: 0; width: parent.width; height: 64; color: rgba("#000000", 0.88)
        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: pal.faint }
        Text { x: 24; y: 13; text: "UNDERGROWTH"; color: pal.green; font.family: mono; font.pixelSize: 18; font.bold: true; font.letterSpacing: 3 }
        Text { x: 24; y: 38; text: "QUICK GAME · OPTION A"; color: pal.dim; font.family: mono; font.pixelSize: 10; font.letterSpacing: 2 }
        Row {
            anchors.horizontalCenter: parent.horizontalCenter; y: 12; spacing: 4
            Repeater { model: D.ME.days
                Rectangle { width: 22; height: 8; radius: 1; color: index < D.ME.day - 1 ? rgba(pal.green, 0.55) : index === D.ME.day - 1 ? pal.green : "transparent"
                            border.color: index === D.ME.day - 1 ? pal.green : pal.faint; border.width: 1 } }
        }
        Text { anchors.horizontalCenter: parent.horizontalCenter; y: 28; text: "DAY " + D.ME.day + " / " + D.ME.days + (mode === "resolve" ? "  ·  NIGHT" : "")
               color: pal.text; font.family: mono; font.pixelSize: 18; font.bold: true; font.letterSpacing: 2 }
        Row {
            anchors.right: parent.right; anchors.rightMargin: 24; y: 14; spacing: 24
            Repeater {
                model: [{ i: "people", v: (mode === "resolve" ? 5 : 4) + "/" + D.ME.maxOrganisers, c: pal.green },
                        { i: "supplies", v: D.ME.supplies, c: pal.amber },
                        { i: "free", v: (mode === "resolve" ? 4 : D.ME.free) + "/" + D.ME.need, c: pal.green }]
                Row { spacing: 6
                    Canvas { width: 30; height: 36; onPaint: { var c = getContext("2d"); I.draw(modelData.i, c, 15, 18, 11, modelData.c) } }
                    Text { anchors.verticalCenter: parent.verticalCenter; text: modelData.v; color: pal.text; font.family: mono; font.pixelSize: 20; font.bold: true } }
            }
        }
    }

    // ---- the Concord tonight (plan, seal) ------------------------------------------------------
    Rectangle {
        visible: mode === "plan"
        x: 24; y: 84; width: 300; height: 170; radius: 8; color: rgba(pal.panel, 0.94); border.color: rgba(pal.red, 0.6)
        Column {
            x: 16; y: 14; spacing: 12
            Text { text: "THE CONCORD TONIGHT"; color: pal.red; font.family: mono; font.pixelSize: 12; font.bold: true; font.letterSpacing: 2 }
            Repeater {
                model: [{ i: "eye", c: pal.cyan, t: "Watch patrol → Tanners Row" }, { i: "raid", c: pal.red, t: "Creditor raid on Lowmarket" },
                        { i: "eye", c: pal.violet, t: "Ministry: Elmstead +2 grip" }]
                Row { spacing: 10
                    Canvas { width: 24; height: 24; onPaint: { var g = getContext("2d"); I.draw(modelData.i, g, 12, 12, 8, modelData.c) } }
                    Text { anchors.verticalCenter: parent.verticalCenter; text: modelData.t; color: pal.text; font.family: mono; font.pixelSize: 12 } }
            }
        }
    }

    // ---- plan: the selected organiser's actions + preview ---------------------------------------
    Rectangle {
        visible: mode === "plan"
        anchors.horizontalCenter: parent.horizontalCenter; y: parent.height - 168; width: 860; height: 150; radius: 10
        color: rgba(pal.panel, 0.96); border.color: pal.faint
        Row {
            x: 20; y: 16; spacing: 14
            Canvas { width: 46; height: 52; onPaint: { var g = getContext("2d"); board.figure(g, 23, 30, pal.green, 30, false) } }
            Column { spacing: 3; anchors.verticalCenter: parent.verticalCenter
                Text { text: "ORGANISER 1 · CINDER LANE"; color: pal.green; font.family: mono; font.pixelSize: 13; font.bold: true }
                Text { text: "move to a lit district, then pick what to do there"; color: pal.dim; font.family: mono; font.pixelSize: 10 } }
        }
        Row {
            x: 20; y: 76; spacing: 10
            Repeater {
                model: D.ACTIONS
                Rectangle {
                    readonly property bool on: modelData.a === "organise"
                    width: 152; height: 58; radius: 8; color: on ? rgba(pal.green, 0.2) : "#05080a"; border.color: on ? pal.green : rgba(pal.green, 0.35); border.width: on ? 2 : 1
                    Canvas { x: 8; y: 13; width: 32; height: 32; onPaint: { var g = getContext("2d"); I.draw(modelData.icon, g, 16, 16, 10, parent.on ? pal.green : pal.dim) } }
                    Text { x: 46; y: 11; text: modelData.t; color: parent.on ? pal.green : pal.text; font.family: mono; font.pixelSize: 12; font.bold: true }
                    Text { x: 46; y: 31; text: modelData.d; color: pal.dim; font.family: mono; font.pixelSize: 9 }
                }
            }
        }
        // preview
        Rectangle {
            x: 440; y: 14; width: 400; height: 52; radius: 6; color: rgba(pal.green, 0.08); border.color: rgba(pal.green, 0.6)
            Text { x: 12; y: 8; text: "grip 1 → 0  ·  Cinder Lane goes FREE at dawn"; color: pal.green; font.family: mono; font.pixelSize: 12; font.bold: true }
            Text { x: 12; y: 29; text: "✓ safe: no patrol or raid reaches it tonight"; color: pal.dim; font.family: mono; font.pixelSize: 10 }
        }
    }
    // plan: orders so far (left bottom)
    Column {
        visible: mode === "plan"
        x: 24; y: parent.height - 168; spacing: 8
        Text { text: "ORDERS  2 / 4"; color: pal.dim; font.family: mono; font.pixelSize: 11; font.letterSpacing: 2 }
        Repeater {
            model: [{ t: "1 · organise", c: "#39ff14", s: "planning…" }, { t: "2 · build Mesh", c: "#39ff14", s: "Millbank" },
                    { t: "3 · —", c: "#93ad9b", s: "no order yet" }, { t: "4 · —  !", c: "#ff3355", s: "raid tonight" }]
            Row { spacing: 8
                Rectangle { width: 8; height: 22; radius: 2; color: modelData.c }
                Column { Text { text: modelData.t; color: modelData.c; font.family: mono; font.pixelSize: 11; font.bold: true }
                         Text { text: modelData.s; color: pal.dim; font.family: mono; font.pixelSize: 9 } } }
        }
    }

    // ---- seal: confirmation ----------------------------------------------------------------------
    Rectangle {
        visible: mode === "seal"
        x: parent.width - 560; y: 120; width: 520; height: 640; radius: 12
        color: rgba(pal.panel, 0.97); border.color: pal.green; border.width: 2
        Column {
            x: 28; y: 24; width: parent.width - 56; spacing: 14
            Text { text: "SEAL DAY 6?"; color: pal.green; font.family: mono; font.pixelSize: 24; font.bold: true; font.letterSpacing: 3 }
            Text { text: "YOUR ORGANISERS"; color: pal.dim; font.family: mono; font.pixelSize: 11; font.letterSpacing: 2 }
            Repeater {
                model: [{ i: "people", t: "1  organise", w: "Cinder Lane", r: "→ FREE at dawn", c: "#39ff14" },
                        { i: "build", t: "2  build Mesh", w: "Millbank", r: "1 / 2", c: "#00e5ff" },
                        { i: "grow", t: "3  recruit", w: "Hopfield → Foxglove Yard", r: "+1 organiser · −6 supplies", c: "#39ff14" },
                        { i: "shield", t: "4  hide", w: "Lowmarket", r: "safe from the raid", c: "#39ff14" }]
                Rectangle {
                    width: parent.width; height: 50; radius: 6; color: pal.panel2; border.color: pal.faint
                    Canvas { x: 10; y: 9; width: 32; height: 32; onPaint: { var g = getContext("2d"); I.draw(modelData.i, g, 16, 16, 10, modelData.c) } }
                    Text { x: 52; y: 8; text: modelData.t; color: pal.text; font.family: mono; font.pixelSize: 13; font.bold: true }
                    Text { x: 52; y: 28; text: modelData.w; color: pal.dim; font.family: mono; font.pixelSize: 10 }
                    Text { anchors.right: parent.right; anchors.rightMargin: 12; anchors.verticalCenter: parent.verticalCenter; text: modelData.r; color: modelData.c; font.family: mono; font.pixelSize: 10; font.bold: true }
                }
            }
            Text { text: "THE CONCORD TONIGHT"; color: pal.red; font.family: mono; font.pixelSize: 11; font.letterSpacing: 2 }
            Text { width: parent.width; wrapMode: Text.WordWrap; color: pal.text; font.family: mono; font.pixelSize: 11
                   text: "Watch patrol → Tanners Row · Creditor raid on Lowmarket · Ministry crackdown Elmstead +2" }
            Row { spacing: 8
                Text { text: "✓"; color: pal.green; font.pixelSize: 15; font.bold: true }
                Text { text: "none of your organisers is at risk"; color: pal.green; font.family: mono; font.pixelSize: 12 } }
            Row { spacing: 8
                Text { text: "Nenad ✓ sealed"; color: pal.dim; font.family: mono; font.pixelSize: 11 }
                Text { text: "· the day opens when everyone has sealed"; color: pal.dim; font.family: mono; font.pixelSize: 11 } }
            Item { width: 1; height: 4 }
            Row {
                spacing: 16
                Rectangle { width: 200; height: 52; radius: 8; color: "transparent"; border.color: pal.dim
                    Text { anchors.centerIn: parent; text: "BACK"; color: pal.dim; font.family: mono; font.pixelSize: 16; font.bold: true; font.letterSpacing: 2 } }
                Rectangle { width: 248; height: 52; radius: 8; color: rgba(pal.green, 0.22); border.color: pal.green; border.width: 2
                    Text { anchors.centerIn: parent; text: "SEAL"; color: pal.green; font.family: mono; font.pixelSize: 18; font.bold: true; font.letterSpacing: 3 } }
            }
        }
    }

    // ---- resolve: the night, step by step --------------------------------------------------------
    Rectangle {
        visible: mode === "resolve"
        anchors.horizontalCenter: parent.horizontalCenter; y: parent.height - 120; width: 900; height: 100; radius: 10
        color: rgba(pal.panel, 0.96); border.color: pal.green; border.width: 2
        Row {
            anchors.horizontalCenter: parent.horizontalCenter; y: 14; spacing: 10
            Repeater {
                model: ["1 ORGANISERS MOVE", "2 THE CONCORD MOVES", "3 ACTIONS", "4 DISTRICTS FALL"]
                Row { spacing: 10
                    Rectangle { width: 196; height: 30; radius: 15; color: index === 3 ? rgba(pal.green, 0.25) : "transparent"; border.color: index === 3 ? pal.green : rgba(pal.green, 0.5)
                        Text { anchors.centerIn: parent; text: (index < 3 ? "✓ " : "▶ ") + modelData; color: index === 3 ? pal.green : pal.dim; font.family: mono; font.pixelSize: 10; font.bold: true } }
                }
            }
        }
        Text { anchors.horizontalCenter: parent.horizontalCenter; y: 58; text: "Cinder Lane is FREE · 4 of 8 · an ally organiser was arrested in Tanners Row"
               color: pal.text; font.family: mono; font.pixelSize: 13 }
    }

    Timer { interval: 900; running: true; onTriggered: { board.requestPaint(); shot.start() } }
    Timer { id: shot; interval: 900; onTriggered: win.contentItem.grabToImage(function (r) { r.saveToFile(args[args.length - 1]); Qt.quit() }) }
}
