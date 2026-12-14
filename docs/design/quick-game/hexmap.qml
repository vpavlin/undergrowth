// Mockup: the quick game's map screen (ADR-0048). Not wired to the engine; mock state in data.js.
// Render: ./run.sh hexmap.qml -- MODE out.png   (MODE: map | orders | playback)
import QtQuick
import QtQuick.Window
import "data.js" as D
import "icons.js" as I

Window {
    id: win
    width: 1600; height: 940; visible: true; color: "#000000"
    readonly property var pal: ({ bg: "#000000", panel: "#06080a", panel2: "#0b0f12", text: "#e8ffe8", dim: "#93ad9b",
                                faint: "#24302a", green: "#39ff14", cyan: "#00e5ff", amber: "#ffb300", violet: "#a259ff",
                                magenta: "#ff2bd6", red: "#ff3355" })
    readonly property string mono: "DejaVu Sans Mono"
    readonly property var args: Qt.application.arguments
    readonly property string mode: args.length >= 2 ? args[args.length - 2] : "map"
    readonly property bool panelOpen: mode === "orders"
    readonly property real hs: 80                       // hex size (centre to corner)
    readonly property real cx0: panelOpen ? 610 : 800   // map centre
    readonly property real cy0: 490
    readonly property string selected: mode === "orders" ? "Cinder Lane" : ""

    function houseColor(h) { return h === "Creditor" ? pal.amber : h === "Watch" ? pal.cyan : h === "Patronage" ? pal.magenta : pal.violet }
    function playerColor(id) {
        if (id === "bot") return pal.dim
        for (var i = 0; i < D.PLAYERS.length; i++) if (D.PLAYERS[i].id === id) return D.PLAYERS[i].color
        return pal.dim
    }
    function hexX(h) { return cx0 + hs * Math.sqrt(3) * (h.q + h.r / 2) }
    function hexY(h) { return cy0 + hs * 1.5 * h.r }
    function isFree(h) { return h.free || (mode === "playback" && h.freeAfter === true) }
    function hexByName(n) { for (var i = 0; i < D.HEXES.length; i++) if (D.HEXES[i].name === n) return D.HEXES[i]; return null }
    function rgba(c, a) { var q = Qt.color(c); return Qt.rgba(q.r, q.g, q.b, a) }
    function hexPath(ctx, x, y, s) {
        ctx.beginPath()
        for (var k = 0; k < 6; k++) {
            var a = Math.PI / 180 * (60 * k - 30)
            var px = x + s * Math.cos(a), py = y + s * Math.sin(a)
            if (k === 0) ctx.moveTo(px, py); else ctx.lineTo(px, py)
        }
        ctx.closePath()
    }

    // Background: a faint dot grid, like soil seen through a screen.
    Canvas {
        anchors.fill: parent
        onPaint: {
            var ctx = getContext("2d")
            ctx.fillStyle = "#000"; ctx.fillRect(0, 0, width, height)
            ctx.fillStyle = "#0f1a13"
            for (var x = 10; x < width; x += 22) for (var y = 10; y < height; y += 22) ctx.fillRect(x, y, 2, 2)
        }
    }

    // The hexes.
    Canvas {
        id: map
        anchors.fill: parent
        onPaint: {
            var ctx = getContext("2d")
            for (var i = 0; i < D.HEXES.length; i++) {
                var h = D.HEXES[i], x = hexX(h), y = hexY(h)
                var hf = isFree(h)
                var col = hf ? pal.green : houseColor(h.house)
                var dimmed = mode === "playback" && !eventAt(h.name)
                // fill: darker the weaker the grip; freed hexes glow green
                hexPath(ctx, x, y, hs - 4)
                ctx.fillStyle = hf ? rgba(pal.green, 0.16) : rgba(col, 0.03 + h.grip / 100 * 0.13)
                ctx.fill()
                // scanlines inside the hex
                ctx.save(); hexPath(ctx, x, y, hs - 5); ctx.clip()
                ctx.strokeStyle = rgba(col, 0.07); ctx.lineWidth = 1
                for (var yy = y - hs; yy < y + hs; yy += 5) { ctx.beginPath(); ctx.moveTo(x - hs, yy); ctx.lineTo(x + hs, yy); ctx.stroke() }
                ctx.restore()
                // border with glow
                ctx.save()
                ctx.shadowColor = col; ctx.shadowBlur = hf ? 22 : 5
                hexPath(ctx, x, y, hs - 4)
                ctx.strokeStyle = rgba(col, hf ? 0.95 : 0.3 + h.grip / 100 * 0.35); ctx.lineWidth = hf ? 3 : 2
                ctx.stroke()
                ctx.restore()
                // grip: a ring of six ticks along the inner edge, lit by grip
                var lit = Math.round(h.grip / 100 * 6)
                for (var k = 0; k < 6; k++) {
                    var a = Math.PI / 180 * (60 * k + 90 + 30)
                    ctx.beginPath(); ctx.arc(x + (hs - 16) * Math.cos(a) * 0.92, y + (hs - 16) * Math.sin(a) * 0.92, 3, 0, Math.PI * 2)
                    ctx.fillStyle = k < lit ? col : rgba(col, 0.15); ctx.fill()
                }
                // commons along the bottom
                for (var m = 0; m < h.commons.length; m++)
                    I.draw(h.commons[m], ctx, x - (h.commons.length - 1) * 11 + m * 22, y + hs * 0.55, 7, pal.cyan)
                // open issues: a flag with a count, top right
                if (h.issues.length) {
                    I.draw("issue", ctx, x + 2, y - hs * 0.74, 7, pal.amber)
                }
                if (dimmed) { hexPath(ctx, x, y, hs - 4); ctx.fillStyle = "rgba(0,0,0,0.55)"; ctx.fill() }
            }
            // the selected hex
            if (selected) {
                var s = hexByName(selected)
                ctx.save(); ctx.shadowColor = pal.green; ctx.shadowBlur = 26
                hexPath(ctx, hexX(s), hexY(s), hs - 2); ctx.strokeStyle = pal.green; ctx.lineWidth = 4; ctx.stroke()
                ctx.restore()
                for (var j = 0; j < D.HEXES.length; j++) {    // dim the rest a little
                    var o = D.HEXES[j]; if (o.name === selected) continue
                    hexPath(ctx, hexX(o), hexY(o), hs - 4); ctx.fillStyle = "rgba(0,0,0,0.35)"; ctx.fill()
                }
            }
            // playback: rings where things happened
            if (mode === "playback") {
                for (var e = 0; e < D.EVENTS.length; e++) {
                    var ev = D.EVENTS[e], eh = hexByName(ev.hex)
                    for (var rr = 0; rr < 3; rr++) {
                        ctx.beginPath(); ctx.arc(hexX(eh), hexY(eh), 30 + rr * 16, 0, Math.PI * 2)
                        ctx.strokeStyle = rgba(ev.color, 0.55 - rr * 0.17); ctx.lineWidth = 2; ctx.stroke()
                    }
                }
            }
        }
    }
    function eventAt(n) { for (var i = 0; i < D.EVENTS.length; i++) if (D.EVENTS[i].hex === n) return D.EVENTS[i]; return null }

    // Hex labels and community tokens.
    Repeater {
        model: D.HEXES
        Item {
            readonly property var h: modelData
            x: hexX(h) - hs; y: hexY(h) - hs; width: hs * 2; height: hs * 2
            opacity: (mode === "playback" && !eventAt(h.name)) || (selected && h.name !== selected) ? 0.45 : 1
            Text {
                anchors.horizontalCenter: parent.horizontalCenter; y: hs * 0.42
                text: h.name.toUpperCase(); color: isFree(h) ? pal.green : pal.text
                font.family: mono; font.pixelSize: 11; font.bold: true; font.letterSpacing: 1
            }
            Text {
                anchors.horizontalCenter: parent.horizontalCenter; y: hs * 0.42 + 14
                text: isFree(h) ? "FREE" : h.house.toLowerCase() + " " + h.grip; color: isFree(h) ? pal.green : rgba(houseColor(h.house), 0.85)
                font.family: mono; font.pixelSize: 10
            }
            Row {
                anchors.horizontalCenter: parent.horizontalCenter; y: hs * 0.98
                spacing: -6
                Repeater {
                    model: h.here
                    Rectangle {
                        readonly property bool mine: modelData.who === "you"
                        width: 18 + Math.sqrt(modelData.n) * 3.2; height: width; radius: width / 2
                        color: "#000"; border.color: playerColor(modelData.who); border.width: mine ? 3 : 2
                        Rectangle { anchors.fill: parent; anchors.margins: 3; radius: width / 2; color: rgba(playerColor(modelData.who), mine ? 0.35 : 0.18) }
                        Text { anchors.centerIn: parent; text: modelData.n; color: playerColor(modelData.who); font.family: mono; font.pixelSize: 11; font.bold: true }
                    }
                }
            }
        }
    }

    // ── Top HUD ──────────────────────────────────────────────
    Rectangle {
        x: 0; y: 0; width: parent.width; height: 64; color: rgba("#000000", 0.85)
        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: pal.faint }
        Text { x: 24; y: 14; text: "UNDERGROWTH"; color: pal.green; font.family: mono; font.pixelSize: 18; font.bold: true; font.letterSpacing: 3 }
        Text { x: 24; y: 38; text: "QUICK GAME · 3 PLAYERS"; color: pal.dim; font.family: mono; font.pixelSize: 10; font.letterSpacing: 2 }
        // day track
        Row {
            anchors.horizontalCenter: parent.horizontalCenter; y: 12; spacing: 4
            Repeater {
                model: D.ME.days
                Rectangle {
                    width: 22; height: 8; radius: 1
                    color: index < D.ME.day - 1 ? rgba(pal.green, 0.55) : index === D.ME.day - 1 ? pal.green : "transparent"
                    border.color: index === D.ME.day - 1 ? pal.green : pal.faint; border.width: 1
                }
            }
        }
        Text { anchors.horizontalCenter: parent.horizontalCenter; y: 28; text: "DAY " + D.ME.day + " / " + D.ME.days
               color: pal.text; font.family: mono; font.pixelSize: 18; font.bold: true; font.letterSpacing: 2 }
        // resources
        Row {
            anchors.right: parent.right; anchors.rightMargin: 24; y: 14; spacing: 22
            Repeater {
                model: [{ i: "people", v: D.ME.people, c: pal.green }, { i: "supplies", v: D.ME.supplies, c: pal.amber },
                        { i: "credit", v: D.ME.credit, c: pal.amber }, { i: "knowledge", v: D.ME.knowledge, c: pal.cyan },
                        { i: "free", v: (D.ME.free + (mode === "playback" ? 1 : 0)) + "/" + D.ME.need, c: pal.green }]
                Row {
                    spacing: 6
                    Canvas { width: 30; height: 36; onPaint: { var c = getContext("2d"); I.draw(modelData.i, c, 15, 18, 11, modelData.c) } }
                    Text { anchors.verticalCenter: parent.verticalCenter; text: modelData.v; color: pal.text; font.family: mono; font.pixelSize: 20; font.bold: true }
                }
            }
        }
    }

    // ── Bottom bar: turns, queued orders, who has sealed, SEAL ─────────
    Rectangle {
        visible: mode !== "playback"
        x: 0; y: parent.height - 96; width: parent.width; height: 96; color: rgba("#000000", 0.88)
        Rectangle { width: parent.width; height: 1; color: pal.faint }
        Column {
            x: 24; y: 14; spacing: 8
            Text { text: "TURNS  " + (D.ME.turns - D.ME.used) + " LEFT"; color: pal.dim; font.family: mono; font.pixelSize: 11; font.letterSpacing: 2 }
            Row {
                spacing: 4
                Repeater {
                    model: D.ME.turns
                    Rectangle {
                        width: 14; height: 26; radius: 2
                        readonly property var o: index < 5 ? D.QUEUED[0] : index < 9 ? D.QUEUED[1] : index < 11 ? D.QUEUED[2] : null
                        color: o ? rgba(o.icon === "issue" ? pal.amber : o.icon === "grow" ? pal.green : pal.cyan, 0.7) : "transparent"
                        border.color: o ? "transparent" : pal.dim; border.width: 1
                    }
                }
            }
        }
        Row {
            x: 340; y: 22; spacing: 12
            Repeater {
                model: D.QUEUED
                Rectangle {
                    width: 168; height: 52; radius: 6; color: pal.panel2
                    readonly property color c: modelData.icon === "issue" ? pal.amber : modelData.icon === "grow" ? pal.green : pal.cyan
                    border.color: rgba(c, 0.6); border.width: 1
                    Canvas { x: 6; y: 8; width: 36; height: 36; onPaint: { var g = getContext("2d"); I.draw(modelData.icon, g, 18, 18, 11, parent.c) } }
                    Text { x: 46; y: 8; text: modelData.text; color: pal.text; font.family: mono; font.pixelSize: 12; font.bold: true }
                    Text { x: 46; y: 27; text: modelData.hex + " · " + modelData.turns + "t"; color: pal.dim; font.family: mono; font.pixelSize: 11 }
                }
            }
        }
        Row {
            anchors.right: sealBtn.left; anchors.rightMargin: 28; anchors.verticalCenter: parent.verticalCenter; spacing: 14
            Repeater {
                model: D.PLAYERS
                Column {
                    spacing: 4
                    Rectangle {
                        anchors.horizontalCenter: parent.horizontalCenter
                        width: 30; height: 30; radius: 15; color: modelData.sealed ? rgba(modelData.color, 0.3) : "transparent"
                        border.color: modelData.color; border.width: 2
                        Text { anchors.centerIn: parent; text: modelData.sealed ? "✓" : "…"; color: modelData.color; font.pixelSize: 15; font.bold: true }
                    }
                    Text { anchors.horizontalCenter: parent.horizontalCenter; text: modelData.id === "you" ? "you" : modelData.name
                           color: pal.dim; font.family: mono; font.pixelSize: 10 }
                }
            }
        }
        Rectangle {
            id: sealBtn
            anchors.right: parent.right; anchors.rightMargin: 24; anchors.verticalCenter: parent.verticalCenter
            width: 200; height: 58; radius: 8; color: rgba(pal.green, 0.16); border.color: pal.green; border.width: 2
            Text { anchors.centerIn: parent; text: "SEAL DAY " + D.ME.day; color: pal.green; font.family: mono; font.pixelSize: 18; font.bold: true; font.letterSpacing: 2 }
            Text { anchors.horizontalCenter: parent.horizontalCenter; anchors.top: parent.bottom; anchors.topMargin: 2
                   text: "2 of 3 sealed · day opens when all are in"; color: pal.dim; font.family: mono; font.pixelSize: 9 }
        }
    }

    // ── Orders: a radial menu on the selected hex ──────────────────
    Item {
        visible: mode === "orders"
        readonly property var h: hexByName("Cinder Lane")
        x: hexX(h); y: hexY(h)
        Repeater {
            model: [{ i: "issue", t: "ISSUE", n: 5, c: pal.amber }, { i: "grow", t: "GROW", n: 0, c: pal.green },
                    { i: "produce", t: "PRODUCE", n: 0, c: pal.cyan }, { i: "tend", t: "TEND", n: 0, c: pal.cyan },
                    { i: "shield", t: "DEFEND", n: 0, c: pal.magenta }, { i: "build", t: "BUILD", n: 0, c: pal.violet }]
            Item {
                readonly property real a: Math.PI / 180 * (-90 + index * 60)
                x: Math.cos(a) * 132 - 31; y: Math.sin(a) * 132 - 31; width: 62; height: 62
                Rectangle {
                    anchors.fill: parent; radius: 31; color: modelData.n ? rgba(modelData.c, 0.28) : "#05080a"
                    border.color: modelData.c; border.width: modelData.n ? 3 : 2
                }
                Canvas { anchors.fill: parent; onPaint: { var g = getContext("2d"); I.draw(modelData.i, g, 31, 27, 12, modelData.c) } }
                Text { anchors.horizontalCenter: parent.horizontalCenter; y: 44; text: modelData.t; color: modelData.c; font.family: mono; font.pixelSize: 8; font.bold: true }
                Rectangle {
                    visible: modelData.n > 0; x: 44; y: -4; width: 24; height: 24; radius: 12; color: modelData.c
                    Text { anchors.centerIn: parent; text: modelData.n; color: "#000"; font.family: mono; font.pixelSize: 12; font.bold: true }
                }
            }
        }
    }

    // ── Orders: the region card on the right ───────────────────────
    Rectangle {
        visible: panelOpen
        readonly property var h: hexByName("Cinder Lane")
        x: parent.width - 420; y: 84; width: 396; height: parent.height - 84 - 116; radius: 8
        color: rgba(pal.panel, 0.95); border.color: pal.faint; border.width: 1
        Column {
            x: 22; y: 18; width: parent.width - 44; spacing: 14
            Text { text: parent.parent.h.name.toUpperCase(); color: pal.green; font.family: mono; font.pixelSize: 22; font.bold: true; font.letterSpacing: 2 }
            Text { text: "a " + parent.parent.h.kind + " · your home"; color: pal.dim; font.family: mono; font.pixelSize: 12 }
            // grip bar
            Column {
                spacing: 5; width: parent.width
                Text { text: "PATRONAGE GRIP  41"; color: pal.magenta; font.family: mono; font.pixelSize: 11; font.letterSpacing: 2 }
                Rectangle {
                    width: parent.width; height: 10; radius: 2; color: "#14080f"
                    Rectangle { width: parent.width * 0.41; height: parent.height; radius: 2; color: pal.magenta }
                    Rectangle { x: parent.width * 0.25; width: 2; height: 16; y: -3; color: pal.green }
                }
                Text { text: "free below 25 · 2 more days of work"; color: pal.dim; font.family: mono; font.pixelSize: 10 }
            }
            // who's here
            Row {
                spacing: 10
                Repeater {
                    model: [{ who: "you", n: 26, t: "you" }, { who: "B", n: 0, t: "Nenad nearby" }]
                    Row {
                        spacing: 6
                        Rectangle { width: 24; height: 24; radius: 12; color: "#000"; border.color: playerColor(modelData.who); border.width: 2
                                    Text { anchors.centerIn: parent; text: modelData.n || "·"; color: playerColor(modelData.who); font.family: mono; font.pixelSize: 10; font.bold: true } }
                        Text { anchors.verticalCenter: parent.verticalCenter; text: modelData.t; color: pal.text; font.family: mono; font.pixelSize: 11 }
                    }
                }
            }
            Rectangle { width: parent.width; height: 1; color: pal.faint }
            Text { text: "ISSUES HERE"; color: pal.dim; font.family: mono; font.pixelSize: 11; font.letterSpacing: 2 }
            Repeater {
                model: [{ i: "supplies", t: "street kitchen", p: 55, e: "food −10% for everyone here", n: 5, sel: true },
                        { i: "shield", t: "know your rights", p: 10, e: "grip recovers 10% slower", n: 0, sel: false }]
                Rectangle {
                    width: parent.width; height: 88; radius: 6; color: modelData.sel ? rgba(pal.amber, 0.08) : pal.panel2
                    border.color: modelData.sel ? pal.amber : pal.faint; border.width: 1
                    Rectangle { x: 10; y: 12; width: 48; height: 48; radius: 24; color: "#000"; border.color: pal.amber; border.width: 2
                        Canvas { anchors.fill: parent; onPaint: { var g = getContext("2d"); I.draw(modelData.i, g, 24, 24, 12, pal.amber) } }
                        Canvas { anchors.fill: parent; onPaint: { var g = getContext("2d"); g.beginPath()
                                g.arc(24, 24, 23, -Math.PI / 2, -Math.PI / 2 + Math.PI * 2 * modelData.p / 100)
                                g.strokeStyle = pal.green; g.lineWidth = 4; g.stroke() } } }
                    Text { x: 70; y: 12; text: modelData.t; color: pal.text; font.family: mono; font.pixelSize: 14; font.bold: true }
                    Text { x: 70; y: 32; text: modelData.e; color: pal.dim; font.family: mono; font.pixelSize: 10 }
                    Text { x: 70; y: 50; text: modelData.p + "% done"; color: pal.green; font.family: mono; font.pixelSize: 10 }
                    Row {
                        visible: modelData.sel; x: parent.width - 118; y: 46; spacing: 6
                        Rectangle { width: 30; height: 30; radius: 4; color: "transparent"; border.color: pal.amber
                                    Text { anchors.centerIn: parent; text: "−"; color: pal.amber; font.pixelSize: 18; font.bold: true } }
                        Text { width: 34; horizontalAlignment: Text.AlignHCenter; anchors.verticalCenter: parent.verticalCenter
                               text: modelData.n + "t"; color: pal.amber; font.family: mono; font.pixelSize: 15; font.bold: true }
                        Rectangle { width: 30; height: 30; radius: 4; color: "transparent"; border.color: pal.amber
                                    Text { anchors.centerIn: parent; text: "+"; color: pal.amber; font.pixelSize: 18; font.bold: true } }
                    }
                }
            }
            Rectangle { width: parent.width; height: 1; color: pal.faint }
            Text { text: "BUILT HERE"; color: pal.dim; font.family: mono; font.pixelSize: 11; font.letterSpacing: 2 }
            Row {
                spacing: 14
                Repeater {
                    model: [{ i: "mesh", t: "Mesh", on: true }, { i: "ledger", t: "Ledger", on: false }, { i: "vault", t: "Vault", on: false }]
                    Column {
                        spacing: 4; opacity: modelData.on ? 1 : 0.35
                        Rectangle { width: 52; height: 52; radius: 6; color: "#000"; border.color: pal.cyan; border.width: modelData.on ? 2 : 1
                            Canvas { anchors.fill: parent; onPaint: { var g = getContext("2d"); I.draw(modelData.i, g, 26, 26, 13, pal.cyan) } } }
                        Text { anchors.horizontalCenter: parent.horizontalCenter; text: modelData.t; color: pal.cyan; font.family: mono; font.pixelSize: 10 }
                    }
                }
            }
        }
    }

    // ── Playback: what the day brought ─────────────────────────────
    Repeater {
        model: mode === "playback" ? D.EVENTS : []
        Rectangle {
            readonly property var h: hexByName(modelData.hex)
            x: modelData.side === "l" ? hexX(h) - 40 - width : hexX(h) + 40; y: hexY(h) + modelData.dy; height: 34; width: lbl.implicitWidth + 50; radius: 17
            color: "#000"; border.color: modelData.color; border.width: 2
            Canvas { x: 6; y: 3; width: 28; height: 28; onPaint: { var g = getContext("2d"); I.draw(modelData.icon, g, 14, 14, 9, modelData.color) } }
            Text { id: lbl; x: 38; anchors.verticalCenter: parent.verticalCenter; text: modelData.text; color: modelData.color
                   font.family: mono; font.pixelSize: 13; font.bold: true }
        }
    }
    Rectangle {
        visible: mode === "playback"
        anchors.horizontalCenter: parent.horizontalCenter; y: parent.height - 104; width: 520; height: 76; radius: 10
        color: rgba(pal.panel, 0.95); border.color: pal.green; border.width: 2
        Text { anchors.horizontalCenter: parent.horizontalCenter; y: 12; text: "DAY 6 OPENED"; color: pal.green
               font.family: mono; font.pixelSize: 20; font.bold: true; font.letterSpacing: 3 }
        Text { anchors.horizontalCenter: parent.horizontalCenter; y: 44; text: "Oxbow is free · 2 of 8 · the Watch moves on Cinder Lane"
               color: pal.dim; font.family: mono; font.pixelSize: 12 }
    }

    Timer { interval: 900; running: true; onTriggered: { map.requestPaint(); shot.start() } }
    Timer { id: shot; interval: 900; onTriggered: win.contentItem.grabToImage(function (r) { r.saveToFile(args[args.length - 1]); Qt.quit() }) }
}
