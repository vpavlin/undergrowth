// Undergrowth — Basecamp view.
//
// Pure QML, no backend: every call goes through callVia() -> logos.callModuleAsync
// to undergrowth_core, which returns the full snapshot JSON. Terminal look by the
// owner's request (black, neon dividers, monospace) — see ADR-0021.
// Every Text shows plain text only (peer-supplied names must never render as markup).

import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Rectangle {
    id: root
    color: pal.bg
    focus: true

    // ------------------------------------------------------------------ theme
    QtObject {
        id: pal
        readonly property color bg: "#000000"
        readonly property color panel: "#06080a"
        readonly property color panel2: "#0b0f12"
        readonly property color text: "#e8ffe8"
        readonly property color dim: "#6f8a78"
        readonly property color faint: "#24302a"
        readonly property color green: "#39ff14"
        readonly property color cyan: "#00e5ff"
        readonly property color magenta: "#ff2bd6"
        readonly property color amber: "#ffb300"
        readonly property color red: "#ff3355"
        readonly property color violet: "#a259ff"
        readonly property string mono: "DejaVu Sans Mono"
    }
    function houseColor(h) {
        return h === "Creditor" ? pal.amber : h === "Watch" ? pal.cyan : h === "Patronage" ? pal.magenta : pal.violet
    }
    readonly property var houses: ["Creditor", "Watch", "Patronage", "Ministry"]
    readonly property var focuses: ["Weavers", "Archivists", "Growers", "Makers", "Mutualists", "Organisers", "Wardens", "Envoys"]

    // Any click anywhere gives the game keyboard focus (shortcuts work right away).
    MouseArea { anchors.fill: parent; z: -1; onPressed: function (m) { root.forceActiveFocus(); m.accepted = false } }
    onVisibleChanged: if (visible) root.forceActiveFocus()

    // ------------------------------------------------------------- core bridge
    property string coreName: "undergrowth_core"
    property var snap: ({})
    property var v: snap && snap.view ? snap.view : null
    property var pending: snap && snap.pending ? snap.pending : []
    property bool isNet: snap.mode === "net"
    property var net: isNet ? snap.net : null
    function clock(secs) { var m = Math.floor(secs / 60), s2 = secs % 60; return (m > 0 ? m + "m " : "") + s2 + "s" }
    function sealOrders() { act("seal_orders", [], "") }
    property bool busy: false
    property bool pollBusy: false
    property bool pollAgain: false
    property int misses: 0
    property string toast: ""
    property color toastColor: pal.green

    function callVia(method, args, cb) {
        var done = function (raw) { if (cb) { try { cb(raw === undefined || raw === null ? "" : raw) } catch (e) { console.warn("undergrowth:", e) } } }
        if (typeof logos === "undefined" || logos === null) { Qt.callLater(function () { done("") }); return }
        if (typeof logos.callModuleAsync === "function") {
            try { logos.callModuleAsync(root.coreName, method, args || [], done, 20000) } catch (e) { Qt.callLater(function () { done("") }) }
            return
        }
        Qt.callLater(function () { var r = ""; try { r = logos.callModule(root.coreName, method, args || []) } catch (e) {} done(r) })
    }
    function parse(raw) {
        var s = String(raw === undefined || raw === null ? "" : raw).trim()
        for (var i = 0; i < 3 && s.charAt(0) === '"'; i++) { try { s = String(JSON.parse(s)).trim() } catch (e) { return null } }
        if (s.charAt(0) !== "{") return null
        try { return JSON.parse(s) } catch (e) { return null }
    }
    function say(msg, color) { root.toast = msg; root.toastColor = color || pal.green; toastTimer.restart() }
    function refresh() {
        if (root.pollBusy) { root.pollAgain = true; return }
        root.pollBusy = true
        callVia("snapshot", [], function (raw) {
            var o = parse(raw)
            if (o && o.ok !== false) { root.snap = o; root.misses = 0 } else { root.misses++ }
            root.pollBusy = false
            if (root.pollAgain) { root.pollAgain = false; root.refresh() }
        })
    }
    // Every action: one in flight, both outcomes visible.
    function act(method, args, okMsg) {
        if (root.busy) { say("Still working on the last action…", pal.amber); return }
        root.busy = true
        callVia(method, args, function (raw) {
            root.busy = false
            var o = parse(raw)
            if (!o) { say("No answer from the game core — is undergrowth_core loaded?", pal.red); return }
            if (o.ok === false) { say(o.error || "That didn't work.", pal.red); return }
            root.snap = o
            if (o.notice) say(o.notice, pal.green)
            else if (okMsg) say(okMsg, pal.green)
        })
    }
    Timer { interval: root.isNet ? 1000 : 2500; running: true; repeat: true; onTriggered: root.refresh() }
    Timer { id: toastTimer; interval: 6000; onTriggered: root.toast = "" }
    Component.onCompleted: { root.refresh(); root.forceActiveFocus() }

    // ----------------------------------------------------------- order helpers
    function orderKind(o) { for (var k in o) return k; return "" }
    function orderBody(o) { return o[orderKind(o)] }
    function orderCost(o) {
        var k = orderKind(o), b = orderBody(o)
        if (k === "BuildCommons") return v ? v.costs.build_turns : 3
        if (k === "Trade" || k === "Aid" || k === "ProposePact" || k === "AcceptPact" || k === "BreakPact" || k === "Inform") return 1
        return b.turns || 0
    }
    function sameTarget(a, b) {
        var ka = orderKind(a), kb = orderKind(b)
        if (ka !== kb) return false
        var x = orderBody(a), y = orderBody(b)
        for (var f in x) { if (f === "turns" || f === "credit" || f === "knowledge" || f === "supplies") continue; if (JSON.stringify(x[f]) !== JSON.stringify(y[f])) return false }
        return true
    }
    function turnsLeft() { return v ? v.me.turns - (snap.pending_turns || 0) : 0 }
    function pushOrders(list, msg) { act("set_orders", [JSON.stringify(list)], msg) }
    // Add turns to an order (merging with an existing one of the same kind/target).
    function addOrder(o, msg) {
        if (!v) return
        var list = JSON.parse(JSON.stringify(root.pending)), merged = false
        for (var i = 0; i < list.length; i++) {
            if (sameTarget(list[i], o)) {
                var b = orderBody(list[i]), n = orderBody(o)
                if (n.turns !== undefined) b.turns += n.turns
                else if (n.credit !== undefined && orderKind(o) === "Trade") b.credit += n.credit
                else { say("Already in today's orders.", pal.amber); return }
                merged = true; break
            }
        }
        if (!merged) list.push(o)
        pushOrders(list, msg)
    }
    function adjustOrder(i, delta) {
        var list = JSON.parse(JSON.stringify(root.pending)); if (i < 0 || i >= list.length) return
        var b = orderBody(list[i])
        if (b.turns !== undefined) { b.turns += delta; if (b.turns <= 0) list.splice(i, 1) }
        else if (orderKind(list[i]) === "Trade") { b.credit += delta * 10; if (b.credit <= 0) list.splice(i, 1) }
        else if (delta < 0) list.splice(i, 1)
        pushOrders(list, "")
    }
    function removeOrder(i) { var list = JSON.parse(JSON.stringify(root.pending)); list.splice(i, 1); pushOrders(list, "Order removed.") }
    function regionName(id) { if (!v) return "?"; for (var i = 0; i < v.regions.length; i++) if (v.regions[i].id === id) return v.regions[i].name; return "?" }
    function commName(id) { if (!v) return "?"; for (var i = 0; i < v.communities.length; i++) if (v.communities[i].id === id) return v.communities[i].name; return "?" }
    function describe(o) {
        var k = orderKind(o), b = orderBody(o)
        switch (k) {
        case "Produce": return "PRODUCE"
        case "Recruit": return "RECRUIT in " + regionName(b.region)
        case "TackleIssue": return "TACKLE issue #" + b.issue + " in " + regionName(b.region) + (b.knowledge ? " (+" + b.knowledge + " knowledge)" : "")
        case "BuildCommons": return "BUILD " + b.kind.toUpperCase() + " in " + regionName(b.region)
        case "Maintain": return "MAINTAIN " + b.kind.toUpperCase() + " in " + regionName(b.region)
        case "Campaign": return "CAMPAIGN vs " + b.house.toUpperCase() + " in " + regionName(b.region)
        case "Contest": return "CONTEST " + commName(b.target) + " in " + regionName(b.region)
        case "Poach": return "POACH from " + commName(b.target)
        case "LieLow": return "LIE LOW"
        case "Trade": return "TRADE " + b.credit + " credit → supplies"
        case "Aid": return "AID " + commName(b.target) + " (" + (b.supplies || 0) + "s " + (b.credit || 0) + "c " + (b.knowledge || 0) + "k)"
        case "Gather": return "GATHER"
        case "ProposePact": return "OFFER " + b.kind.toUpperCase() + " to " + commName(b.target) + " (bond " + b.bond + ", " + b.days + "d)"
        case "AcceptPact": return "ACCEPT pact #" + b.pact
        case "BreakPact": return "BREAK pact #" + b.pact
        case "Scout": return "SCOUT " + commName(b.target)
        case "Inform": return "INFORM on " + commName(b.target) + " (secret)"
        }
        return k
    }

    // ---------------------------------------------------------------- navigation
    property int page: 1         // 1 overview … 6 codex, 7 talk
    // Opening TALK puts the cursor in the input, so typing never hits the shortcuts.
    onPageChanged: if (page === 7 && isNet) Qt.callLater(function () { talkInput.forceActiveFocus() })
    property int regionSel: 0
    property int issueSel: 0
    property int orderSel: 0
    property int commSel: 0
    property bool confirmEnd: false
    readonly property var pages: [
        { n: 1, label: "OVERVIEW", c: pal.green },
        { n: 2, label: "REGIONS", c: pal.cyan },
        { n: 3, label: "ORDERS", c: pal.amber },
        { n: 4, label: "DIPLOMACY", c: pal.magenta },
        { n: 5, label: "CHRONICLE", c: pal.violet },
        { n: 6, label: "CODEX", c: pal.dim },
        { n: 7, label: "TALK", c: pal.amber }
    ]
    function selRegion() { return v && v.regions.length ? v.regions[Math.min(root.regionSel, v.regions.length - 1)] : null }
    function selIssue() { var r = selRegion(); return r && r.issues.length ? r.issues[Math.min(root.issueSel, r.issues.length - 1)] : null }
    function others() { if (!v) return []; var a = []; for (var i = 0; i < v.communities.length; i++) if (!v.communities[i].me) a.push(v.communities[i]); return a }
    function offersToMe() { if (!v) return []; return v.pacts.filter(function (p) { return p.to_me }) }
    function latestPrivate() { var c = snap.chronicle || []; return c.length ? c[0].private : [] }
    function houseAvg(i) { if (!v || !v.regions.length) return 0; var t = 0; for (var r = 0; r < v.regions.length; r++) t += v.regions[r].grip[i]; return Math.round(t / v.regions.length) }
    readonly property var sigils: [
        "┌─────┐\n│ ¤ ¤ │\n│  ¤  │\n└──┬──┘",
        " ▄▄▄▄▄ \n▄█ ◉ █▄\n ▀▀▀▀▀ \n   ┊   ",
        " ╭─♛─╮ \n │ ♦ │ \n ╰─┬─╯ \n   ┴   ",
        " ▐▀▀▀▌ \n ▐ ▤ ▌ \n ▐▄▄▄▌ \n ▀▀▀▀▀ "
    ]
    function growthStage() { if (!v) return 0; if (v.outcome && v.outcome.Accord) return 4; var f = v.accord.freed / Math.max(1, v.accord.need); return f >= 1 ? 3 : f >= 0.5 ? 2 : f > 0 ? 1 : 0 }
    function growthLabel() { return ["spores in the dark", "first threads", "a network spreads", "fruiting bodies", "the grove stands"][growthStage()] }
    function growthArt() {
        var art = [
            ["", "", "", "", "      ·        ·    ·", "   ·      ·            ·", "~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~", "     ·   ·      ·  ·     ·"],
            ["", "", "", "", "      ·        ·    ·", "~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~", "  ╰─┬───╮    ╭──┴─╮       ╭──╯", "    ╰   ╰────╯    ╰───────╯"],
            ["", "", "", "         ▄▄▄", "        ▀▀█▀▀            ▄", "~~~~~~~~~~█~~~~~~~~~~~~~~~█~~~~~~~~~~~", "  ╭─┬─────┴──╮   ╭────────┴──┬──╮", "  ╰ ╰──┬─────┴───╯     ╭─────╯  ╰─"],
            ["", "      ▄▄█▄▄            ▄▄▄", "     ▀▀▀█▀▀▀    ▄▄▄    ▀▀█▀▀", "        █      ▀▀█▀▀     █      ▄▄", "        █        █       █     ▀█▀", "~~~~~~~~█~~~~~~~~█~~~~~~~█~~~~~~█~~~~~", "  ╭─────┴──┬─────┴───┬───┴────┬─┴─╮", "  ╰──┬─────┴──╮   ╭──┴───╮  ╭─╯   ╰─"],
            ["   ✶      ▄▄███▄▄      ✶      ▄▄█▄▄", "  ▄▄█▄▄  ▀▀▀▀█▀▀▀▀  ▄▄▄▄▄   ▀▀▀█▀▀▀", " ▀▀▀█▀▀▀      █     ▀▀█▀▀      █", "    █         █       █   ▄▄   █", "    █    ▄▄   █       █  ▀█▀   █", "~~~~█~~~~█~~~~█~~~~~~~█~~~█~~~~█~~~~~~", "  ╭─┴────┴──┬─┴───┬───┴───┴──┬─┴──╮", "  ╰──┬──────┴──╮  ╰──┬───────┴─╮  ╰─"]
        ]
        return art[growthStage()].join("\n")
    }
    function selComm() { var o = others(); return o.length ? o[Math.min(root.commSel, o.length - 1)] : null }
    function endDay() {
        if (!v || v.outcome) return
        if (root.isNet) { root.sealOrders(); return }
        if (!root.confirmEnd) { root.confirmEnd = true; say("Press E again (or click END DAY again) to resolve day " + v.day + ".", pal.amber); confirmTimer.restart(); return }
        root.confirmEnd = false
        act("end_day", [], "Day " + v.day + " resolved. Read the Chronicle [5].")
        root.page = 5
    }
    Timer { id: confirmTimer; interval: 5000; onTriggered: root.confirmEnd = false }
    property bool confirmLeave: false
    Timer { id: leaveTimer; interval: 5000; onTriggered: root.confirmLeave = false }

    Keys.onPressed: function (e) {
        if (newWorldName.activeFocus || worldAddr.activeFocus || joinName.activeFocus || talkInput.activeFocus) return
        var k = e.key
        if (k >= Qt.Key_1 && k <= Qt.Key_7) { root.page = k - Qt.Key_0; e.accepted = true; return }
        if (k === Qt.Key_Question || k === Qt.Key_F1) { root.page = 6; e.accepted = true; return }
        if (!v) { if (k === Qt.Key_Return || k === Qt.Key_Enter) { startWorld(); e.accepted = true } return }
        var up = k === Qt.Key_Up || k === Qt.Key_K, down = k === Qt.Key_Down || k === Qt.Key_J
        if (k === Qt.Key_E) { endDay(); e.accepted = true; return }
        if (k === Qt.Key_S && root.isNet) { root.sealOrders(); e.accepted = true; return }
        if (k === Qt.Key_P) { addOrder({ Produce: { turns: 2 } }, "+2 Produce"); e.accepted = true; return }
        if (k === Qt.Key_G) { addOrder({ Gather: { turns: 1 } }, "+1 Gather"); e.accepted = true; return }
        if (k === Qt.Key_L) { addOrder({ LieLow: { turns: 2 } }, "+2 Lie low"); e.accepted = true; return }
        if (k === Qt.Key_X) { addOrder({ Trade: { credit: 10 } }, "+10 credit to trade"); e.accepted = true; return }
        if (root.page === 2) {
            var r = selRegion()
            if (up) { root.regionSel = Math.max(0, root.regionSel - 1); root.issueSel = 0 }
            else if (down) { root.regionSel = Math.min(v.regions.length - 1, root.regionSel + 1); root.issueSel = 0 }
            else if (k === Qt.Key_Left || k === Qt.Key_H) root.issueSel = Math.max(0, root.issueSel - 1)
            else if (k === Qt.Key_Right) root.issueSel = Math.min((r ? r.issues.length : 1) - 1, root.issueSel + 1)
            else if (k === Qt.Key_T && selIssue()) addOrder({ TackleIssue: { region: r.id, issue: selIssue().id, turns: 2, knowledge: 0 } }, "+2 Tackle #" + selIssue().id)
            else if (k === Qt.Key_R && r) addOrder({ Recruit: { region: r.id, turns: 2 } }, "+2 Recruit in " + r.name)
            else if (k === Qt.Key_C && r) { var best = 0; for (var h = 1; h < 4; h++) if (r.grip[h] > r.grip[best]) best = h; addOrder({ Campaign: { region: r.id, house: root.houses[best], turns: 2 } }, "+2 Campaign vs " + root.houses[best]) }
            else return
            e.accepted = true; return
        }
        if (root.page === 3) {
            if (up) root.orderSel = Math.max(0, root.orderSel - 1)
            else if (down) root.orderSel = Math.min(root.pending.length - 1, root.orderSel + 1)
            else if (k === Qt.Key_Plus || k === Qt.Key_Equal || k === Qt.Key_Right) adjustOrder(root.orderSel, 1)
            else if (k === Qt.Key_Minus || k === Qt.Key_Left) adjustOrder(root.orderSel, -1)
            else if (k === Qt.Key_Delete || k === Qt.Key_Backspace) removeOrder(root.orderSel)
            else return
            e.accepted = true; return
        }
        if (root.page === 4) {
            if (up) root.commSel = Math.max(0, root.commSel - 1)
            else if (down) root.commSel = Math.min(others().length - 1, root.commSel + 1)
            else return
            e.accepted = true; return
        }
    }

    // ------------------------------------------------------------- components
    component T: Text {
        color: pal.text
        font.family: pal.mono
        font.pixelSize: 14
        textFormat: Text.PlainText
        wrapMode: Text.NoWrap
    }
    component Rule: Rectangle {
        property color c: pal.magenta
        height: 2
        gradient: Gradient {
            orientation: Gradient.Horizontal
            GradientStop { position: 0.0; color: c }
            GradientStop { position: 0.6; color: Qt.rgba(c.r, c.g, c.b, 0.35) }
            GradientStop { position: 1.0; color: "transparent" }
        }
    }
    component Btn: Rectangle {
        id: b
        property string label: ""
        property string hint: ""
        property color c: pal.green
        property bool danger: false
        property bool enabledBtn: true
        signal hit()
        implicitWidth: lbl.implicitWidth + 22
        implicitHeight: 28
        radius: 2
        color: ma.containsMouse && b.enabledBtn ? Qt.rgba(c.r, c.g, c.b, 0.18) : "transparent"
        border.color: b.enabledBtn ? c : pal.faint
        border.width: 1
        T {
            id: lbl
            anchors.centerIn: parent
            text: (b.hint ? "[" + b.hint + "] " : "") + b.label
            color: b.enabledBtn ? b.c : pal.dim
            font.pixelSize: 13
            font.bold: true
        }
        MouseArea { id: ma; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: { if (b.enabledBtn) b.hit(); root.forceActiveFocus() } }
    }
    // A horizontal meter made of block characters.
    component Meter: T {
        property real value: 0
        property real max: 1000
        property int cells: 20
        property color c: pal.green
        color: c
        text: {
            var n = Math.max(0, Math.min(cells, Math.round(cells * value / Math.max(1, max))))
            return "▕" + "█".repeat(n) + "░".repeat(cells - n) + "▏"
        }
    }
    component Panel: Rectangle {
        property string title: ""
        property color accent: pal.green
        default property alias content: inner.data
        color: pal.panel
        border.color: Qt.rgba(accent.r, accent.g, accent.b, 0.45)
        border.width: 1
        radius: 2
        T { id: ttl; x: 12; y: 8; text: title; color: accent; font.bold: true; font.pixelSize: 13; font.letterSpacing: 2; visible: title !== "" }
        Item { id: inner; anchors.fill: parent; anchors.margins: 12; anchors.topMargin: title !== "" ? 32 : 12 }
    }

    // ----------------------------------------------------------------- layout
    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        // Header
        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 64
            color: pal.bg
            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 18
                anchors.rightMargin: 18
                spacing: 24
                Column {
                    T { text: "░▒▓ UNDERGROWTH ▓▒░"; color: pal.green; font.pixelSize: 20; font.bold: true; font.letterSpacing: 3 }
                    T { text: "build the parallel · break the concord"; color: pal.dim; font.pixelSize: 11; font.letterSpacing: 1 }
                }
                Item { Layout.fillWidth: true }
                Column {
                    visible: !!v
                    T { text: v ? "DAY " + String(v.day).padStart(2, "0") + " / " + v.max_days : ""; color: pal.cyan; font.pixelSize: 22; font.bold: true }
                    T { text: v ? (v.outcome ? "THE AGE IS OVER" : "turns " + turnsLeft() + " left of " + v.me.turns) : ""; color: v && v.outcome ? pal.magenta : pal.dim; font.pixelSize: 11 }
                    T {
                        visible: root.isNet && !!v && !v.outcome
                        text: !root.net ? "" : root.net.phase === "orders" ? "ORDER WINDOW · " + root.clock(root.net.seconds_to_next_phase) + " left" + (root.net.sealed_today ? " · SEALED ✓" : " · not sealed")
                              : root.net.phase === "reveal" ? (root.net.phase_day <= 1 ? "ORDERS OPEN IN " + root.clock(root.net.seconds_to_next_phase) : "REVEALING day " + (root.net.phase_day - 1) + " · " + root.clock(root.net.seconds_to_next_phase)) : "starts in " + root.clock(root.net.seconds_to_next_phase)
                        color: !root.net ? pal.dim : root.net.phase === "orders" ? (root.net.sealed_today ? pal.green : pal.amber) : pal.violet
                        font.pixelSize: 11; font.bold: true
                    }
                }
                Column {
                    visible: !!v
                    T { text: "ACCORD  " + (v ? v.accord.freed + "/" + v.accord.total + " freed · need " + v.accord.need + (v.accord.held > 0 ? " · held " + v.accord.held + "/" + v.accord.hold_days : "") : ""); color: v && v.accord.held > 0 ? pal.magenta : pal.green; font.pixelSize: 12 }
                    Row {
                        spacing: 6
                        T { text: "CONCORD"; color: pal.dim; font.pixelSize: 12 }
                        Meter { value: v ? v.legitimacy : 0; cells: 16; c: pal.red; font.pixelSize: 12 }
                    }
                }
            }
        }
        Rule { Layout.fillWidth: true; c: pal.magenta }

        RowLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            spacing: 0

            // Sidebar
            Rectangle {
                Layout.preferredWidth: 210
                Layout.fillHeight: true
                color: pal.bg
                Column {
                    anchors.fill: parent
                    anchors.margins: 14
                    spacing: 6
                    Repeater {
                        model: root.pages
                        delegate: Rectangle {
                            required property var modelData
                            width: 182; height: 34
                            color: root.page === modelData.n ? Qt.rgba(modelData.c.r, modelData.c.g, modelData.c.b, 0.14) : (nav.containsMouse ? pal.panel2 : "transparent")
                            Rectangle { width: 3; height: parent.height; color: modelData.c; visible: root.page === modelData.n }
                            T {
                                x: 12; anchors.verticalCenter: parent.verticalCenter
                                text: "[" + modelData.n + "] " + modelData.label + (modelData.n === 3 && root.pending.length ? "  ·" + root.pending.length : "")
                                color: root.page === modelData.n ? modelData.c : pal.text
                                font.bold: root.page === modelData.n
                                font.letterSpacing: 1
                            }
                            MouseArea { id: nav; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: { root.page = modelData.n; root.forceActiveFocus() } }
                        }
                    }
                    Item { width: 1; height: 18 }
                    Rule { width: 182; c: pal.cyan }
                    Item { width: 1; height: 6 }
                    T { visible: !!v; text: v ? v.me.name : ""; color: pal.cyan; font.bold: true; width: 182; elide: Text.ElideRight }
                    T { visible: !!v; text: v ? v.me.focus.join(" · ") : ""; color: pal.dim; font.pixelSize: 12 }
                    T { visible: !!v; text: v ? "home: " + v.me.home_name : ""; color: pal.green; font.pixelSize: 12 }
                    T { visible: !!v; text: v ? "score " + v.me.score : ""; color: pal.amber; font.pixelSize: 12 }
                    T { visible: !!v && v.me.protected; text: v ? "protected until day " + v.me.protected_until : ""; color: pal.green; font.pixelSize: 11 }
                    T { visible: root.isNet; text: root.net ? "world " + root.net.world_id.substring(0, 8) + " · " + root.net.players.length + " players" : ""; color: pal.dim; font.pixelSize: 11 }
                    T { visible: root.isNet; text: root.snap.identity ? "you: " + root.snap.identity.fingerprint : ""; color: pal.amber; font.pixelSize: 11 }
                    Item { width: 1; height: 8 }
                    Btn {
                        visible: !!v
                        label: root.confirmLeave ? "REALLY LEAVE?" : (root.isNet ? "LEAVE WORLD" : "ABANDON PRACTICE")
                        c: root.confirmLeave ? pal.red : pal.dim
                        onHit: { if (!root.confirmLeave) { root.confirmLeave = true; leaveTimer.restart(); return } root.confirmLeave = false; root.act("abandon", [], root.isNet ? "You left the world (the log stays where it is)." : "Practice world cleared.") }
                    }
                }
            }
            Rectangle { Layout.preferredWidth: 1; Layout.fillHeight: true; color: pal.faint }

            // Main area
            Item {
                Layout.fillWidth: true
                Layout.fillHeight: true

                // ---------- No world: start screen
                Item {
                    anchors.fill: parent
                    anchors.margins: 24
                    visible: root.snap.mode !== "practice" && root.snap.mode !== "net"
                    Column {
                        spacing: 18
                        T {
                            color: pal.green
                            font.pixelSize: 13
                            text: [
                                "            .  ·  .      ·        .   ·     .",
                                "     ▄▄████▄▄        the concord holds the city      ▄▄██▄▄",
                                "   ▄██▀▀▀▀▀▀██▄            for now.               ▄██▀▀▀▀██▄",
                                "   ▀▀▀▀▀██▀▀▀▀▀                                     ▀▀▀██▀▀▀",
                                "        ██           ╭──╮        ╭──╮                  ██",
                                "  ──────██───────────┤  ├────────┤  ├──────────────────██──────",
                                "        ╰─┬───╮      ╰┬─╯   ╭────╯  │       ╭──────────╯",
                                "          │   ╰──╮    ╰─────┤       ╰───┬───╯   under the streets,",
                                "     ╭────╯      ╰──╮       │           │       something is growing.",
                                "     ┊             ┊        ┊           ┊"
                            ].join("\n")
                        }
                        Rule { width: 640; c: pal.cyan }
                        T { text: "START A PRACTICE WORLD"; color: pal.cyan; font.bold: true; font.letterSpacing: 2 }
                        T { text: "You found one community among bot neighbours. Free the regions together; write the Accord."; color: pal.dim; font.pixelSize: 12 }
                        Row {
                            spacing: 10
                            T { text: "name ›"; color: pal.dim; anchors.verticalCenter: parent.verticalCenter }
                            TextField {
                                id: newWorldName
                                width: 320
                                text: "The Lantern Co-op"
                                color: pal.text
                                font.family: pal.mono
                                font.pixelSize: 14
                                selectByMouse: true
                                background: Rectangle { color: pal.panel2; border.color: newWorldName.activeFocus ? pal.cyan : pal.faint; border.width: 1 }
                                Keys.onReturnPressed: root.startWorld()
                                Keys.onEscapePressed: root.forceActiveFocus()
                            }
                        }
                        T { text: "focus (pick up to two) ›"; color: pal.dim }
                        Flow {
                            width: 760
                            spacing: 8
                            Repeater {
                                model: root.focuses
                                delegate: Btn {
                                    required property string modelData
                                    label: modelData.toUpperCase()
                                    c: root.pickedFocus.indexOf(modelData) >= 0 ? pal.magenta : pal.dim
                                    onHit: root.toggleFocus(modelData)
                                }
                            }
                        }
                        Btn { label: "BEGIN THE AGE"; hint: "ENTER"; c: pal.green; onHit: root.startWorld() }
                        Item { width: 1; height: 8 }
                        Rule { width: 640; c: pal.magenta }
                        T { text: "OR PLAY THE TEST FLIGHT · one shared world, everyone folds the same log"; color: pal.magenta; font.bold: true; font.letterSpacing: 2 }
                        T { text: "world address (test flight server; later: the chain) ›"; color: pal.dim; font.pixelSize: 12 }
                        Row {
                            spacing: 10
                            TextField {
                                id: worldAddr
                                width: 560; text: "http://files.pi5.office.mesh/undergrowth-tf/age-1"
                                color: pal.text; font.family: pal.mono; font.pixelSize: 13; selectByMouse: true
                                background: Rectangle { color: pal.panel2; border.color: worldAddr.activeFocus ? pal.magenta : pal.faint; border.width: 1 }
                                Keys.onReturnPressed: root.act("net_open", [worldAddr.text], "World opened.")
                                Keys.onEscapePressed: root.forceActiveFocus()
                            }
                            Btn { label: "OPEN"; c: pal.magenta; onHit: root.act("net_open", [worldAddr.text], "World opened.") }
                        }
                        T { text: root.snap.identity ? "you are key " + root.snap.identity.fingerprint + " on this machine" : ""; color: pal.amber; font.pixelSize: 12 }
                    }
                }

                // ---------- Lobby: in a networked world but not (yet) playing
                Item {
                    anchors.fill: parent
                    anchors.margins: 24
                    visible: root.isNet && !v
                    Column {
                        spacing: 14
                        T { text: root.net ? "▓▒░ " + root.net.age + " ░▒▓" : ""; color: pal.magenta; font.pixelSize: 22; font.bold: true; font.letterSpacing: 2 }
                        T { text: root.net && root.net.error ? "⚠ " + root.net.error : ""; visible: !!root.net && !!root.net.error; color: pal.red }
                        T {
                            text: !root.net ? "" : root.net.phase === "waiting" ? "The age begins in " + root.clock(root.net.starts_in) + ". Join now to be there from day 1."
                                  : "Day " + root.net.day + " of " + root.net.max_days + " · " + (root.net.phase === "orders" ? "order window" : "reveal window") + " · " + root.clock(root.net.seconds_to_next_phase) + " left"
                            color: pal.cyan; font.pixelSize: 15
                        }
                        T { text: root.net ? "days last " + root.clock(root.net.day_slots) + " (orders, then a " + root.clock(root.net.reveal_slots) + " reveal window) · " + root.net.players.length + "/" + root.net.max_players + " players" + (root.net.joining ? " · " + root.net.joining + " joining" : "") : ""; color: pal.dim; font.pixelSize: 12 }
                        Rule { width: 640; c: pal.cyan }
                        // joining
                        T { visible: !!root.net && root.net.status === "joining"; text: "✓ You have joined. Your community enters the world at the next day boundary (" + (root.net ? root.clock(root.net.phase === "waiting" ? root.net.starts_in : root.net.seconds_to_next_phase) : "") + " or so)."; color: pal.green; font.pixelSize: 14 }
                        // visitor: join form
                        Column {
                            spacing: 10
                            visible: !!root.net && root.net.status === "visitor"
                            T { text: "FOUND YOUR COMMUNITY"; color: pal.green; font.bold: true; font.letterSpacing: 2 }
                            Row {
                                spacing: 10
                                T { text: "name ›"; color: pal.dim; anchors.verticalCenter: parent.verticalCenter }
                                TextField {
                                    id: joinName
                                    width: 320; text: "The Lantern Co-op"
                                    color: pal.text; font.family: pal.mono; font.pixelSize: 14; selectByMouse: true
                                    background: Rectangle { color: pal.panel2; border.color: joinName.activeFocus ? pal.green : pal.faint; border.width: 1 }
                                    Keys.onReturnPressed: root.joinWorld()
                                    Keys.onEscapePressed: root.forceActiveFocus()
                                }
                            }
                            Flow {
                                width: 760; spacing: 8
                                Repeater {
                                    model: root.focuses
                                    delegate: Btn { required property string modelData; label: modelData.toUpperCase(); c: root.pickedFocus.indexOf(modelData) >= 0 ? pal.magenta : pal.dim; onHit: root.toggleFocus(modelData) }
                                }
                            }
                            Btn { label: "JOIN THE AGE"; c: pal.green; onHit: root.joinWorld() }
                        }
                        Rule { width: 640; c: pal.amber }
                        T { text: "AT THE TABLE"; color: pal.amber; font.bold: true; font.letterSpacing: 2 }
                        Flow {
                            width: 760; spacing: 16
                            Repeater {
                                model: root.net ? root.net.players : []
                                delegate: T { required property var modelData; text: "● " + modelData.name + "  " + modelData.fingerprint; color: modelData.me ? pal.cyan : pal.text; font.pixelSize: 12 }
                            }
                        }
                        T { visible: !!root.net && root.net.players.length === 0; text: "Nobody yet. Be the first."; color: pal.dim; font.pixelSize: 12 }
                        Btn { label: "BACK"; c: pal.dim; onHit: root.act("abandon", [], "") }
                    }
                }

                // ---------- Overview
                Item {
                    anchors.fill: parent
                    anchors.margins: 20
                    visible: !!v && root.page === 1
                    ColumnLayout {
                        anchors.fill: parent
                        spacing: 14
                        // outcome banner
                        Rectangle {
                            Layout.fillWidth: true
                            Layout.preferredHeight: 64
                            visible: !!v && (!!v.outcome || v.me.shattered)
                            color: "transparent"
                            border.color: pal.magenta
                            T {
                                anchors.centerIn: parent
                                color: pal.magenta
                                font.pixelSize: 18
                                font.bold: true
                                text: !v ? "" : v.me.shattered && !v.outcome ? "YOUR COMMUNITY HAS BEEN SHATTERED. Its members scatter — watch the age end." : !v.outcome ? "" : (v.me.shattered ? "SHATTERED · " : "") + (v.outcome.Accord ? "✶ THE ACCORD IS RATIFIED ✶  authors: " + v.authors.map(function (a) { return a.name }).join(", ") : "THE CONCORD STILL STANDS. The age is over.")
                            }
                        }
                        // resources
                        RowLayout {
                            Layout.fillWidth: true
                            spacing: 12
                            Repeater {
                                model: v ? [
                                    { k: "PEOPLE", val: v.me.res.people, d: v.me.res.people - v.me.yesterday.people, c: pal.green },
                                    { k: "TRUST", val: v.me.res.trust, d: 0, c: pal.cyan },
                                    { k: "SUPPLIES", val: v.me.res.supplies, d: v.me.res.supplies - v.me.yesterday.supplies, c: pal.amber },
                                    { k: "CREDIT", val: v.me.res.credit, d: 0, c: pal.magenta },
                                    { k: "KNOWLEDGE", val: v.me.res.knowledge, d: 0, c: pal.violet }
                                ] : []
                                delegate: Panel {
                                    required property var modelData
                                    Layout.fillWidth: true
                                    Layout.preferredHeight: 92
                                    title: modelData.k
                                    accent: modelData.c
                                    Row {
                                        spacing: 10
                                        T { text: String(modelData.val); color: modelData.c; font.pixelSize: 30; font.bold: true }
                                        T { visible: modelData.d !== 0 && v.day > 1; text: (modelData.d > 0 ? "▲" : "▼") + Math.abs(modelData.d); color: modelData.d > 0 ? pal.green : pal.red; anchors.bottom: parent.bottom; anchors.bottomMargin: 6 }
                                    }
                                }
                            }
                        }
                        RowLayout {
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            spacing: 12
                            Panel {
                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                title: "STATUS"
                                accent: pal.green
                                Column {
                                    spacing: 10
                                    Row { spacing: 10; T { text: "MORALE   "; color: pal.dim } Meter { value: v ? v.me.morale : 0; c: v && v.me.morale < 300 ? pal.red : pal.green } T { text: v ? String(v.me.morale) : "" } }
                                    Row { spacing: 10; T { text: "EXPOSURE "; color: pal.dim } Meter { value: v ? v.me.exposure : 0; c: v && v.me.exposure > 600 ? pal.red : pal.amber } T { text: v ? String(v.me.exposure) : "" } }
                                    T { text: v ? "FOOD     " + v.me.days_food + " day(s) in store · members eat " + v.me.upkeep + "/day" : ""; color: v && v.me.days_food < 2 ? pal.red : pal.text }
                                    T { text: v ? "RAIDS    " + (v.me.protected ? "protected" : v.me.raid.houses.length + "/4 houses eyeing you · ~" + v.me.raid.chance_pct + "% each") : ""; color: v && v.me.raid.houses.length > 1 ? pal.red : pal.text }
                                    T { text: v ? "YIELD    produce → " + v.me.yield.supplies + "s " + v.me.yield.credit + "c " + v.me.yield.knowledge + "k per turn" : ""; color: pal.dim }
                                    Repeater {
                                        model: v ? v.me.warnings : []
                                        delegate: T { required property string modelData; text: "⚠ " + modelData; color: pal.red; width: 560; wrapMode: Text.WordWrap }
                                    }
                                    Item { width: 1; height: 6 }
                                    Rule { width: 520; c: pal.amber }
                                    T { visible: root.isNet; text: "THE TABLE · sealed orders today"; color: pal.cyan; font.bold: true; font.letterSpacing: 2; font.pixelSize: 13 }
                                    Flow {
                                        visible: root.isNet
                                        width: 560; spacing: 14
                                        Repeater {
                                            model: root.net ? root.net.players : []
                                            delegate: T { required property var modelData; text: (modelData.sealed ? "■ " : "□ ") + modelData.name + (modelData.me ? " (you)" : ""); color: modelData.sealed ? pal.green : pal.dim; font.pixelSize: 12 }
                                        }
                                    }
                                    Item { visible: root.isNet; width: 1; height: 6 }
                                    T { text: "INBOX"; color: pal.amber; font.bold: true; font.letterSpacing: 2; font.pixelSize: 13 }
                                    T { visible: root.offersToMe().length === 0 && root.latestPrivate().length === 0; text: "Nothing for your eyes today."; color: pal.dim; font.pixelSize: 12 }
                                    Repeater {
                                        model: root.offersToMe()
                                        delegate: Row {
                                            required property var modelData
                                            spacing: 10
                                            T { anchors.verticalCenter: parent.verticalCenter; text: "✉ " + modelData.a_name + " offers a " + modelData.days + "-day " + modelData.kind.toUpperCase() + " (bond " + modelData.bond + ")"; color: pal.amber; font.pixelSize: 13 }
                                            Btn { label: "ACCEPT"; c: pal.green; onHit: root.addOrder({ AcceptPact: { pact: modelData.id } }, "Accepting pact #" + modelData.id + " today.") }
                                        }
                                    }
                                    Repeater {
                                        model: root.latestPrivate()
                                        delegate: T { required property string modelData; text: "⌁ " + modelData; color: pal.cyan; font.pixelSize: 12; width: 560; wrapMode: Text.WordWrap }
                                    }
                                    Item { width: 1; height: 6 }
                                    Rule { width: 520; c: pal.red }
                                    T { text: "THE CONCORD · four houses, one grip"; color: pal.red; font.bold: true; font.letterSpacing: 2; font.pixelSize: 13 }
                                    Row {
                                        spacing: 22
                                        Repeater {
                                            model: root.houses
                                            delegate: Column {
                                                required property string modelData
                                                required property int index
                                                spacing: 2
                                                T { text: root.sigils[index]; color: root.houseColor(modelData); font.pixelSize: 22; lineHeight: 0.95 }
                                                T { text: modelData.toUpperCase(); color: root.houseColor(modelData); font.pixelSize: 11; font.bold: true }
                                                T { text: "grip " + root.houseAvg(index); color: pal.dim; font.pixelSize: 11 }
                                            }
                                        }
                                    }
                                }
                            }
                            Panel {
                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                title: "THE MAP"
                                accent: pal.cyan
                                Column {
                                    spacing: 8
                                    Repeater {
                                        model: v ? v.regions : []
                                        delegate: Column {
                                            required property var modelData
                                            spacing: 2
                                            Row {
                                                spacing: 8
                                                T { text: (modelData.freed ? "◆ " : "◇ ") + (v && modelData.id === v.me.home ? modelData.name + " ⌂" : modelData.name).padEnd(12, " "); color: modelData.freed ? pal.green : pal.text; font.bold: modelData.freed }
                                                Meter { value: modelData.avg_grip; cells: 18; c: modelData.freed ? pal.green : pal.red }
                                                T { text: modelData.freed ? "FREED" : "-" + modelData.to_free; color: modelData.freed ? pal.green : pal.dim; font.pixelSize: 12 }
                                                T { text: modelData.my_influence > 0 ? "● you " + modelData.my_influence : ""; color: pal.cyan; font.pixelSize: 12 }
                                            }
                                        }
                                    }
                                    T { text: "grip bar = the Concord's hold. below " + (v ? v.accord.threshold : 350) + " a region is free."; color: pal.dim; font.pixelSize: 11 }
                                    Item { width: 1; height: 14 }
                                    Rule { width: 520; c: pal.green }
                                    T { text: "THE UNDERGROWTH · " + root.growthLabel(); color: pal.green; font.bold: true; font.letterSpacing: 2; font.pixelSize: 13 }
                                    T { text: root.growthArt(); color: pal.green; font.pixelSize: 14; lineHeight: 0.95 }
                                }
                            }
                        }
                    }
                }

                // ---------- Regions
                RowLayout {
                    anchors.fill: parent
                    anchors.margins: 20
                    spacing: 14
                    visible: !!v && root.page === 2
                    Panel {
                        Layout.preferredWidth: 260
                        Layout.fillHeight: true
                        title: "REGIONS ↑↓"
                        accent: pal.cyan
                        Column {
                            spacing: 4
                            Repeater {
                                model: v ? v.regions : []
                                delegate: Rectangle {
                                    required property var modelData
                                    required property int index
                                    width: 234; height: 30
                                    color: root.regionSel === index ? Qt.rgba(0, 0.9, 1, 0.14) : "transparent"
                                    T { x: 8; anchors.verticalCenter: parent.verticalCenter; text: (modelData.freed ? "◆ " : "◇ ") + modelData.name; color: root.regionSel === index ? pal.cyan : (modelData.freed ? pal.green : pal.text) }
                                    T { anchors.right: parent.right; anchors.rightMargin: 8; anchors.verticalCenter: parent.verticalCenter; text: String(modelData.avg_grip); color: modelData.freed ? pal.green : pal.red; font.pixelSize: 12 }
                                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: { root.regionSel = index; root.issueSel = 0; root.forceActiveFocus() } }
                                }
                            }
                        }
                    }
                    Panel {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        title: selRegion() ? selRegion().name.toUpperCase() + (selRegion().freed ? "  ◆ FREED" : "  ◇ needs −" + selRegion().to_free + " avg grip") : ""
                        accent: selRegion() && selRegion().freed ? pal.green : pal.cyan
                        Flickable {
                            anchors.fill: parent
                            contentHeight: regionCol.height
                            clip: true
                            Column {
                                id: regionCol
                                width: parent.width
                                spacing: 10
                                T { visible: !!selRegion() && !!selRegion().blurb; text: selRegion() ? selRegion().blurb : ""; color: pal.cyan; font.pixelSize: 13; font.italic: true; width: parent.width; wrapMode: Text.WordWrap }
                                T { text: "THE CONCORD'S GRIP"; color: pal.dim; font.pixelSize: 12; font.letterSpacing: 2 }
                                Repeater {
                                    model: root.houses
                                    delegate: Row {
                                        required property string modelData
                                        required property int index
                                        spacing: 10
                                        T { text: modelData.toUpperCase().padEnd(10, " "); color: root.houseColor(modelData) }
                                        Meter { value: selRegion() ? selRegion().grip[index] : 0; cells: 24; c: root.houseColor(modelData) }
                                        T { text: selRegion() ? String(selRegion().grip[index]) : ""; width: 40 }
                                        T { visible: !!selRegion() && selRegion().respite.indexOf(modelData) >= 0; text: "respite"; color: pal.green; font.pixelSize: 12 }
                                        Btn {
                                            label: "CAMPAIGN +2"
                                            c: root.houseColor(modelData)
                                            enabledBtn: !!v && !v.outcome
                                            onHit: root.addOrder({ Campaign: { region: selRegion().id, house: modelData, turns: 2 } }, "+2 Campaign vs " + modelData)
                                        }
                                        T { text: v ? "−" + v.me.campaign_per_turn[index].grip + "/turn" : ""; color: pal.dim; font.pixelSize: 12; anchors.verticalCenter: parent.verticalCenter }
                                    }
                                }
                                T { text: selRegion() ? "compliance " + selRegion().compliance + "   ·   influence: " + selRegion().influence.map(function (i) { return (i.me ? "YOU" : i.name) + " " + i.value }).join(", ") : ""; color: pal.dim; font.pixelSize: 12; width: parent.width; wrapMode: Text.WordWrap }
                                Row {
                                    spacing: 8
                                    Btn { label: "RECRUIT +2"; hint: "R"; c: pal.green; enabledBtn: !!v && !v.outcome; onHit: root.addOrder({ Recruit: { region: selRegion().id, turns: 2 } }, "+2 Recruit in " + selRegion().name) }
                                    Repeater {
                                        model: ["Mesh", "Vault", "Ledger"]
                                        delegate: Btn {
                                            required property string modelData
                                            property var cm: { var r = selRegion(); if (!r) return null; for (var i = 0; i < r.commons.length; i++) if (r.commons[i].kind === modelData) return r.commons[i]; return null }
                                            label: (cm && cm.built ? "MAINTAIN " : "BUILD ") + modelData.toUpperCase() + (cm ? (cm.built ? " ♥" + cm.health : " " + cm.pledges + "/" + cm.needed) : "")
                                            c: cm && cm.built ? pal.green : pal.violet
                                            enabledBtn: !!v && !v.outcome && !!selRegion() && selRegion().present
                                            onHit: cm && cm.built ? root.addOrder({ Maintain: { region: selRegion().id, kind: modelData, turns: 2 } }, "+2 Maintain " + modelData) : root.addOrder({ BuildCommons: { region: selRegion().id, kind: modelData } }, "Pledge to a " + modelData)
                                        }
                                    }
                                }
                                Rule { width: parent.width; c: pal.amber }
                                T { text: "LOCAL ISSUES  ←→ select · [T] +2 turns"; color: pal.dim; font.pixelSize: 12; font.letterSpacing: 2 }
                                Repeater {
                                    model: selRegion() ? selRegion().issues : []
                                    delegate: Rectangle {
                                        required property var modelData
                                        required property int index
                                        width: regionCol.width; height: 92
                                        color: root.issueSel === index ? Qt.rgba(1, 0.7, 0, 0.10) : "transparent"
                                        border.color: root.issueSel === index ? pal.amber : pal.faint
                                        MouseArea { anchors.fill: parent; onClicked: { root.issueSel = index; root.forceActiveFocus() } }
                                        Column {
                                            x: 10; y: 6; spacing: 4
                                            T { text: (modelData.title || ("Issue #" + modelData.id)) + (modelData.chain ? "   · " + modelData.chain + " " + modelData.step + "/" + modelData.steps : ""); color: modelData.my_focus ? pal.amber : pal.text; font.pixelSize: 14; font.bold: true; width: regionCol.width - 150; elide: Text.ElideRight }
                                            T { text: modelData.story || ""; color: pal.dim; font.pixelSize: 12; width: regionCol.width - 150; elide: Text.ElideRight }
                                            T { text: "#" + modelData.id + " · needs " + modelData.need.toUpperCase() + (modelData.my_focus ? "  ★ your focus ×2" : "") + "  · solving cuts all grip by " + modelData.grip_cut; color: modelData.my_focus ? pal.amber : pal.dim; font.pixelSize: 12 }
                                            Row { spacing: 10; Meter { value: modelData.progress; max: modelData.required; cells: 30; c: pal.amber } T { text: modelData.progress + "/" + modelData.required + "  (" + modelData.remaining + " to go)"; color: pal.dim; font.pixelSize: 12 } }
                                        }
                                        Btn {
                                            anchors.right: parent.right; anchors.rightMargin: 10; anchors.verticalCenter: parent.verticalCenter
                                            label: "TACKLE +2"; c: pal.amber
                                            enabledBtn: !!v && !v.outcome && !!selRegion() && selRegion().present
                                            onHit: root.addOrder({ TackleIssue: { region: selRegion().id, issue: modelData.id, turns: 2, knowledge: 0 } }, "+2 Tackle #" + modelData.id)
                                        }
                                    }
                                }
                                T { visible: !!selRegion() && !selRegion().present; text: "You have no presence here yet — RECRUIT first (it counts the same day)."; color: pal.amber; font.pixelSize: 12 }
                            }
                        }
                    }
                }

                // ---------- Orders
                RowLayout {
                    anchors.fill: parent
                    anchors.margins: 20
                    spacing: 14
                    visible: !!v && root.page === 3
                    Panel {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        title: "TODAY'S ORDERS  ↑↓ select · +/− turns · DEL remove"
                        accent: pal.amber
                        Column {
                            width: parent.width
                            spacing: 6
                            Row {
                                spacing: 10
                                T { text: "TURNS"; color: pal.dim }
                                Meter { value: v ? snap.pending_turns : 0; max: v ? v.me.turns : 1; cells: 30; c: turnsLeft() < 0 ? pal.red : pal.amber }
                                T { text: v ? snap.pending_turns + " / " + v.me.turns + " (bank cap " + v.me.bank_cap + ")" : "" }
                            }
                            Item { width: 1; height: 6 }
                            T { visible: root.pending.length === 0; text: "No orders yet. Unspent turns are banked.\nAdd orders in REGIONS [2] and DIPLOMACY [4], or use the quick orders on the right."; color: pal.dim; lineHeight: 1.3 }
                            Repeater {
                                model: root.pending
                                delegate: Rectangle {
                                    required property var modelData
                                    required property int index
                                    width: parent.width; height: 34
                                    color: root.orderSel === index ? Qt.rgba(1, 0.7, 0, 0.12) : "transparent"
                                    border.color: root.orderSel === index ? pal.amber : pal.faint
                                    MouseArea { anchors.fill: parent; onClicked: { root.orderSel = index; root.forceActiveFocus() } }
                                    T { x: 10; anchors.verticalCenter: parent.verticalCenter; text: String(index + 1).padStart(2, " ") + "  " + root.describe(modelData); color: root.orderKind(modelData) === "Inform" ? pal.red : pal.text }
                                    Row {
                                        anchors.right: parent.right; anchors.rightMargin: 8; anchors.verticalCenter: parent.verticalCenter
                                        spacing: 6
                                        T { text: root.orderCost(modelData) + "t"; color: pal.amber; anchors.verticalCenter: parent.verticalCenter; width: 40; horizontalAlignment: Text.AlignRight }
                                        Btn { label: "−"; c: pal.dim; onHit: root.adjustOrder(index, -1) }
                                        Btn { label: "+"; c: pal.green; onHit: root.adjustOrder(index, 1) }
                                        Btn { label: "✕"; c: pal.red; onHit: root.removeOrder(index) }
                                    }
                                }
                            }
                            Item { width: 1; height: 8 }
                            Repeater {
                                model: snap.check || []
                                delegate: T { required property string modelData; text: "⚠ " + modelData; color: pal.red; width: parent.width; wrapMode: Text.WordWrap; font.pixelSize: 12 }
                            }

                        }
                    }
                    Panel {
                        Layout.preferredWidth: 300
                        Layout.fillHeight: true
                        title: "QUICK ORDERS"
                        accent: pal.green
                        Column {
                            spacing: 10
                            Btn { width: 270; label: "PRODUCE +2"; hint: "P"; c: pal.green; onHit: root.addOrder({ Produce: { turns: 2 } }, "+2 Produce") }
                            T { text: v ? "  → " + v.me.yield.supplies + "s " + v.me.yield.credit + "c " + v.me.yield.knowledge + "k per turn" : ""; color: pal.dim; font.pixelSize: 12 }
                            Btn { width: 270; label: "GATHER +1"; hint: "G"; c: pal.cyan; onHit: root.addOrder({ Gather: { turns: 1 } }, "+1 Gather") }
                            T { text: v ? "  → +" + v.costs.gather_morale + " morale for " + v.costs.gather_supplies + " supplies" : ""; color: pal.dim; font.pixelSize: 12 }
                            Btn { width: 270; label: "LIE LOW +2"; hint: "L"; c: pal.violet; onHit: root.addOrder({ LieLow: { turns: 2 } }, "+2 Lie low") }
                            T { text: "  → −15 exposure per turn"; color: pal.dim; font.pixelSize: 12 }
                            Btn { width: 270; label: "TRADE 10 CREDIT"; hint: "X"; c: pal.magenta; onHit: root.addOrder({ Trade: { credit: 10 } }, "+10 credit to trade") }
                            T { text: v ? "  → " + (v.costs.trade_rate_pct / 10) + " supplies per 10 credit" : ""; color: pal.dim; font.pixelSize: 12 }
                            Item { width: 1; height: 16 }
                            Rule { width: 270; c: pal.red }
                            Btn {
                                width: 270; height: 44
                                label: root.isNet ? (root.net && root.net.sealed_today ? "RE-SEAL ORDERS" : "SEAL ORDERS") : (root.confirmEnd ? "CONFIRM: END DAY" : "END DAY"); hint: root.isNet ? "S" : "E"
                                c: root.confirmEnd ? pal.magenta : pal.red
                                enabledBtn: !!v && !v.outcome
                                onHit: root.endDay()
                            }
                        }
                    }
                }

                // ---------- Diplomacy
                RowLayout {
                    anchors.fill: parent
                    anchors.margins: 20
                    spacing: 14
                    visible: !!v && root.page === 4
                    Panel {
                        Layout.fillWidth: true
                        Layout.fillHeight: true
                        title: "COMMUNITIES  ↑↓  (≈ rough figures — ally or scout for exact)"
                        accent: pal.magenta
                        Column {
                            width: parent.width
                            spacing: 3
                            T { text: "  #  NAME                  FOCUS                     SCORE  PEOPLE  MORALE     PACT"; color: pal.dim; font.pixelSize: 12 }
                            Repeater {
                                model: v ? v.communities : []
                                delegate: Rectangle {
                                    required property var modelData
                                    property bool sel: { var s = root.selComm(); return !!s && s.id === modelData.id }
                                    width: parent.width; height: 28
                                    color: sel ? Qt.rgba(1, 0.17, 0.84, 0.14) : "transparent"
                                    T {
                                        x: 6; anchors.verticalCenter: parent.verticalCenter
                                        font.pixelSize: 13
                                        color: modelData.me ? pal.cyan : (modelData.shattered ? pal.dim : (modelData.betrayals > 0 ? pal.red : pal.text))
                                        text: String(modelData.rank).padStart(3, " ") + "  " + modelData.name.substring(0, 20).padEnd(22, " ")
                                              + modelData.focus.join("/").substring(0, 24).padEnd(26, " ")
                                              + String(modelData.score).padStart(5, " ") + "  " + ((modelData.exact ? "" : "≈") + modelData.people).padStart(6, " ")
                                              + "  " + modelData.morale_word.padEnd(10, " ") + " " + (modelData.pact ? modelData.pact : "") + (modelData.betrayals > 0 ? "  ✖ betrayed " + modelData.betrayals : "") + (modelData.shattered ? "  SHATTERED" : "") + (modelData.me ? "  ← you" : "")
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        enabled: !modelData.me
                                        onClicked: { var o = root.others(); for (var i = 0; i < o.length; i++) if (o[i].id === modelData.id) root.commSel = i; root.forceActiveFocus() }
                                    }
                                }
                            }
                            Item { width: 1; height: 10 }
                            Rule { width: parent.width; c: pal.cyan }
                            T { text: "PACTS"; color: pal.cyan; font.bold: true; font.letterSpacing: 2 }
                            T { visible: !v || v.pacts.length === 0; text: "No pacts yet."; color: pal.dim; font.pixelSize: 12 }
                            Repeater {
                                model: v ? v.pacts : []
                                delegate: Row {
                                    required property var modelData
                                    spacing: 10
                                    T {
                                        anchors.verticalCenter: parent.verticalCenter
                                        font.pixelSize: 13
                                        color: modelData.to_me ? pal.amber : (modelData.mine ? pal.cyan : pal.dim)
                                        text: "#" + modelData.id + " " + modelData.kind.toUpperCase() + "  " + modelData.a_name + " ↔ " + modelData.b_name + "  bond " + modelData.bond + (modelData.status === "active" ? "  until day " + modelData.until_day : "  OFFER")
                                    }
                                    Btn { visible: modelData.to_me; label: "ACCEPT"; c: pal.green; onHit: root.addOrder({ AcceptPact: { pact: modelData.id } }, "Accept pact #" + modelData.id) }
                                    Btn { visible: modelData.mine && modelData.status === "active"; label: "BREAK"; c: pal.red; onHit: root.addOrder({ BreakPact: { pact: modelData.id } }, "Break pact #" + modelData.id + " — everyone will know.") }
                                }
                            }
                        }
                    }
                    Panel {
                        Layout.preferredWidth: 330
                        Layout.fillHeight: true
                        title: selComm() ? selComm().name.toUpperCase() : "—"
                        accent: pal.magenta
                        Column {
                            spacing: 9
                            visible: !!selComm()
                            T { text: selComm() ? selComm().focus.join(" · ") + (selComm().exact ? "" : "  (rough view)") : ""; color: pal.dim; font.pixelSize: 12 }
                            T { text: selComm() && selComm().exact ? "trust " + selComm().trust + " · morale " + selComm().morale + " · exposure " + selComm().exposure : (selComm() ? "≈" + selComm().people + " people · ≈" + selComm().trust + " trust · morale " + selComm().morale_word : ""); font.pixelSize: 12 }
                            Rule { width: 300; c: pal.cyan }
                            T { text: "FRIENDSHIP"; color: pal.cyan; font.pixelSize: 12; font.letterSpacing: 2 }
                            Btn { width: 300; label: "OFFER TRUCE (bond 10, 10 days)"; c: pal.cyan; onHit: root.addOrder({ ProposePact: { target: selComm().id, kind: "Truce", bond: 10, days: 10 } }, "Truce offered — they decide tomorrow.") }
                            Btn { width: 300; label: "OFFER ALLIANCE (bond 15, 15 days)"; c: pal.green; onHit: root.addOrder({ ProposePact: { target: selComm().id, kind: "Alliance", bond: 15, days: 15 } }, "Alliance offered.") }
                            Btn { width: 300; label: "AID: 20 SUPPLIES"; c: pal.amber; onHit: root.addOrder({ Aid: { target: selComm().id, supplies: 20, credit: 0, knowledge: 0 } }, "Aid prepared (private).") }
                            Rule { width: 300; c: pal.violet }
                            T { text: "SHADOWS"; color: pal.violet; font.pixelSize: 12; font.letterSpacing: 2 }
                            Btn { width: 300; label: "SCOUT +3 turns"; c: pal.violet; onHit: root.addOrder({ Scout: { target: selComm().id, turns: 3 } }, "A scout sets out.") }
                            Btn { width: 300; label: "INFORM TO THE CONCORD"; c: pal.red; onHit: root.addOrder({ Inform: { target: selComm().id } }, "Secret. Until the archive opens.") }
                            Rule { width: 300; c: pal.red }
                            T { text: "CONFLICT · feeds the Concord"; color: pal.red; font.pixelSize: 12; font.letterSpacing: 2 }
                            Btn { width: 300; label: "POACH +3 turns"; c: pal.red; onHit: root.addOrder({ Poach: { target: selComm().id, turns: 3 } }, "+3 Poach") }
                            Btn {
                                width: 300; label: "CONTEST in " + (selRegion() ? selRegion().name : "?") + " +3"
                                c: pal.red
                                onHit: root.addOrder({ Contest: { region: selRegion().id, target: selComm().id, turns: 3 } }, "+3 Contest")
                            }
                            T { text: "(contest uses the region selected in REGIONS)"; color: pal.dim; font.pixelSize: 11 }
                        }
                    }
                }

                // ---------- Chronicle
                Panel {
                    anchors.fill: parent
                    anchors.margins: 20
                    visible: !!v && root.page === 5
                    accent: pal.violet
                    Flickable {
                        anchors.fill: parent
                        contentHeight: chron.height
                        clip: true
                        Column {
                            id: chron
                            width: parent.width
                            spacing: 6
                            T {
                                color: pal.violet
                                font.pixelSize: 13
                                text: "╔═══════════════════════════════════════════════════════════════╗\n║   T H E   D A I L Y   C H R O N I C L E     · · ·  free press ║\n╚═══════════════════════════════════════════════════════════════╝"
                            }
                            T { visible: !snap.chronicle || snap.chronicle.length === 0; text: "Nothing has happened yet. End your first day."; color: pal.dim }
                            Repeater {
                                model: snap.chronicle || []
                                delegate: Column {
                                    required property var modelData
                                    width: chron.width
                                    spacing: 3
                                    Item { width: 1; height: 8 }
                                    T { text: "── DAY " + modelData.day + " ───────────────  root " + modelData.root.substring(0, 12); color: pal.violet; font.bold: true }
                                    Repeater {
                                        model: modelData.events
                                        delegate: T {
                                            required property string modelData
                                            width: chron.width
                                            wrapMode: Text.WordWrap
                                            font.pixelSize: 13
                                            text: "• " + modelData
                                            color: /raided|shattered|ran out|collapsing|caught/.test(modelData) ? pal.red
                                                 : /solved|ratified|now runs|freed|slipped/.test(modelData) ? pal.green
                                                 : /sealed|kept by both/.test(modelData) ? pal.cyan
                                                 : /broke its|betray/.test(modelData) ? pal.magenta
                                                 : /campaigned/.test(modelData) ? pal.amber : pal.text
                                        }
                                    }
                                    Repeater {
                                        model: modelData.private
                                        delegate: T { required property string modelData; width: chron.width; wrapMode: Text.WordWrap; font.pixelSize: 13; text: "  ⌁ for your eyes only: " + modelData; color: pal.cyan }
                                    }
                                }
                            }
                        }
                    }
                }

                // ---------- Talk
                Panel {
                    anchors.fill: parent
                    anchors.margins: 20
                    visible: !!v && root.page === 7
                    title: root.isNet ? "TABLE TALK · public in the test flight" : "TABLE TALK · only in shared worlds"
                    accent: pal.amber
                    ColumnLayout {
                        anchors.fill: parent
                        spacing: 10
                        RowLayout {
                            Layout.fillWidth: true
                            visible: root.isNet
                            spacing: 10
                            TextField {
                                id: talkInput
                                Layout.fillWidth: true
                                placeholderText: "say something to the table…"
                                color: pal.text; font.family: pal.mono; font.pixelSize: 13; selectByMouse: true
                                background: Rectangle { color: pal.panel2; border.color: talkInput.activeFocus ? pal.amber : pal.faint; border.width: 1 }
                                Keys.onReturnPressed: root.sayIt()
                                Keys.onEscapePressed: root.forceActiveFocus()
                            }
                            Btn { label: "SAY"; c: pal.amber; onHit: root.sayIt() }
                        }
                        Flickable {
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            contentHeight: talkCol.height
                            clip: true
                            Column {
                                id: talkCol
                                width: parent.width
                                spacing: 6
                                T { visible: !snap.said || snap.said.length === 0; text: "Silence at the table."; color: pal.dim }
                                Repeater {
                                    model: snap.said || []
                                    delegate: T {
                                        required property var modelData
                                        width: talkCol.width; wrapMode: Text.WordWrap; font.pixelSize: 13
                                        text: modelData.from + (modelData.to ? " → " + modelData.to : "") + ":  " + modelData.text
                                        color: modelData.mine ? pal.cyan : pal.text
                                    }
                                }
                            }
                        }
                    }
                }

                // ---------- Codex
                Panel {
                    anchors.fill: parent
                    anchors.margins: 20
                    visible: root.page === 6
                    title: "CODEX"
                    accent: pal.dim
                    Flickable {
                        anchors.fill: parent
                        contentHeight: codex.height
                        clip: true
                        T {
                            id: codex
                            width: parent.width
                            wrapMode: Text.WordWrap
                            lineHeight: 1.25
                            text: [
                                "KEYS   1–7 screens (7 = table talk) · ? codex · E end day (twice) · P produce · G gather · L lie low · X trade",
                                "       REGIONS: ↑↓ region · ←→ issue · T tackle · R recruit · C campaign the strongest house",
                                "       ORDERS: ↑↓ select · + / − turns · DEL remove      DIPLOMACY: ↑↓ community",
                                "",
                                "GOAL   Free enough regions (average grip below the threshold) and hold them for a few days:",
                                "       the Accord is ratified and everyone wins. The top contributors write it.",
                                "",
                                "DAY    Spend turns on orders, then end the day. Everyone's orders resolve at once.",
                                "       Unspent turns are banked (up to 3 days' worth).",
                                "",
                                "ISSUES Local problems. Solving one cuts every house's grip in the region. Your focus doubles progress.",
                                "CAMPAIGN  Cuts one house's grip; that house can't recover there for 3 days. Raises exposure.",
                                "EXPOSURE  The Concord raids the visible. Lie low. A Mesh hides you. Fear erodes morale.",
                                "FOOD   Members eat every day. Produce, or trade credit for supplies.",
                                "PACTS  Truce: no attacks. Alliance: act in each other's regions, defend together. Bonds are",
                                "       returned if kept; breaking one is public and permanent.",
                                "SHADOWS  Scout a rival; inform on one to the Concord. Secret — until the age ends and the",
                                "       archive opens. You can hide during the age, not from history.",
                                "",
                                "SCORE  Grip removed (issues, campaigns), commons pledged, aid given."
                            ].join("\n")
                        }
                    }
                }
            }
        }

        Rule { Layout.fillWidth: true; c: pal.cyan }
        // Footer: status line
        Rectangle {
            Layout.fillWidth: true
            Layout.preferredHeight: 34
            color: pal.bg
            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 18
                anchors.rightMargin: 12
                spacing: 16
                T { text: root.misses > 3 ? "⚠ can't reach undergrowth_core" : (root.busy ? "… working" : "●"); color: root.misses > 3 ? pal.red : (root.busy ? pal.amber : pal.green); font.pixelSize: 12 }
                T { Layout.fillWidth: true; text: root.toast !== "" ? root.toast : "1–7 screens · ? help · E end day · P produce · G gather · L lie low · X trade"; color: root.toast !== "" ? root.toastColor : pal.dim; elide: Text.ElideRight; font.pixelSize: 12 }
                Btn { visible: !!v && !v.outcome && !root.isNet; label: root.confirmEnd ? "CONFIRM END DAY" : "END DAY"; hint: "E"; c: root.confirmEnd ? pal.magenta : pal.red; onHit: root.endDay() }
                Btn { visible: !!v && !v.outcome && root.isNet; label: root.net && root.net.sealed_today ? "RE-SEAL ORDERS" : "SEAL ORDERS"; hint: "S"; c: root.net && root.net.sealed_today ? pal.green : pal.amber; enabledBtn: !!root.net && root.net.phase === "orders"; onHit: root.sealOrders() }
                Btn { visible: !!v && !!v.outcome; label: root.isNet ? "LEAVE WORLD" : "NEW AGE"; c: pal.green; onHit: root.act("abandon", [], "The world is cleared.") }
                T { text: snap.engine ? "engine " + snap.engine : ""; color: pal.faint; font.pixelSize: 11 }
            }
        }
    }

    // ------------------------------------------------------------- start world
    property var pickedFocus: ["Weavers", "Archivists"]
    function toggleFocus(f) {
        var a = root.pickedFocus.slice(), i = a.indexOf(f)
        if (i >= 0) a.splice(i, 1)
        else { if (a.length >= 2) a.shift(); a.push(f) }
        root.pickedFocus = a
    }
    function joinWorld() {
        if (root.pickedFocus.length === 0) { say("Pick one or two focuses.", pal.red); return }
        act("net_join", [JSON.stringify({ name: joinName.text, focus: root.pickedFocus })], "Joined! You enter the world at the next day boundary.")
    }
    function sayIt() {
        var t = talkInput.text.trim(); if (!t) return
        act("net_say", [JSON.stringify({ to: null, text: t })], "Said.")
        talkInput.text = ""
    }
    function startWorld() {
        var spec = { name: newWorldName.text, focus: root.pickedFocus.length ? root.pickedFocus : ["Weavers"], days: 40, regions: 5, communities: 8 }
        root.page = 1
        act("new_practice", [JSON.stringify(spec)], "A new age begins. Look around [2], plan [3], then END DAY [E].")
    }

    // ------------------------------------------------------------ SPORE
    // The advisor lives in the bottom-right corner, like an old office
    // assistant: a mushroom and a speech bubble. Click the bubble for the next
    // tip; × hides it until new advice appears.
    property int sporeIdx: 0
    property bool sporeHidden: false
    property string sporeSeen: ""
    property var sporeItems: snap.advice || []
    // Advice counts as new only if its words change — countdowns and other
    // numbers tick every poll and must not make SPORE react.
    onSporeItemsChanged: {
        var key = JSON.stringify(sporeItems.map(function (a) { return a.level + ":" + String(a.text).replace(/[0-9]+/g, "#") }))
        if (key !== sporeSeen) {
            var first = sporeSeen === ""
            sporeSeen = key; sporeIdx = 0; sporeHidden = false
            if (!first) sporeJump.jump(1)   // genuinely new advice: one hop, then sit still
        }
    }
    readonly property bool sporeWarns: sporeItems.some(function (a) { return a.level === "warn" })
    // Stay alive without nagging: a small side-to-side sway every 2-4 minutes.
    Timer {
        id: sporeTimer
        running: !!v && root.sporeItems.length > 0
        repeat: true
        interval: 150000
        onTriggered: {
            sporeSway.restart()
            interval = 120000 + Math.random() * 120000
        }
    }
    Item {
        id: spore
        z: 50
        property real hop: 0
        property real sway: 0
        transform: [
            Translate { y: -spore.hop },
            Rotation { origin.x: spore.width - 40; origin.y: spore.height; angle: spore.sway }
        ]
        SequentialAnimation {
            id: sporeSway
            NumberAnimation { target: spore; property: "sway"; to: -2.5; duration: 260; easing.type: Easing.InOutSine }
            NumberAnimation { target: spore; property: "sway"; to: 2.5; duration: 420; easing.type: Easing.InOutSine }
            NumberAnimation { target: spore; property: "sway"; to: 0; duration: 260; easing.type: Easing.InOutSine }
        }
        // jump(n): n quick hops, squash on landing.
        SequentialAnimation {
            id: sporeJump
            property int left: 0
            function jump(n) { left = n - 1; restart() }
            NumberAnimation { target: spore; property: "hop"; from: 0; to: 18; duration: 170; easing.type: Easing.OutQuad }
            NumberAnimation { target: spore; property: "hop"; to: 0; duration: 420; easing.type: Easing.OutBounce }
            onFinished: if (left > 0) { left--; restart() }
        }
        visible: !!v && root.sporeItems.length > 0
        width: 470
        height: bubble.height + 96
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.rightMargin: 20
        anchors.bottomMargin: 58
        Rectangle {
            id: bubble
            visible: !root.sporeHidden
            width: parent.width - 20
            height: bubbleText.implicitHeight + 40
            anchors.right: parent.right
            color: "#0d0410"
            border.color: pal.magenta
            border.width: 2
            radius: 6
            property var item: root.sporeItems.length ? root.sporeItems[Math.min(root.sporeIdx, root.sporeItems.length - 1)] : null
            T {
                id: bubbleText
                x: 14; y: 12
                width: bubble.width - 40
                wrapMode: Text.WordWrap
                font.pixelSize: 13
                text: bubble.item ? (bubble.item.level === "warn" ? "⚠ " : bubble.item.level === "good" ? "✓ " : "") + bubble.item.text : ""
                color: bubble.item && bubble.item.level === "warn" ? pal.amber : bubble.item && bubble.item.level === "good" ? pal.green : pal.text
            }
            T { anchors.right: parent.right; anchors.bottom: parent.bottom; anchors.margins: 6; text: (root.sporeIdx + 1) + "/" + root.sporeItems.length + (root.sporeItems.length > 1 ? "  click for next ›" : ""); color: pal.dim; font.pixelSize: 11 }
            T { anchors.right: parent.right; anchors.top: parent.top; anchors.margins: 6; text: "×"; color: pal.dim; font.pixelSize: 16
                MouseArea { anchors.fill: parent; anchors.margins: -6; cursorShape: Qt.PointingHandCursor; onClicked: { root.sporeHidden = true; root.forceActiveFocus() } } }
            MouseArea { anchors.fill: parent; anchors.rightMargin: 26; z: -1; cursorShape: Qt.PointingHandCursor; onClicked: { root.sporeIdx = (root.sporeIdx + 1) % Math.max(1, root.sporeItems.length); root.forceActiveFocus() } }
            // the bubble's tail, pointing at the mushroom
            T { x: bubble.width - 70; y: bubble.height - 4; text: "◥"; color: pal.magenta; font.pixelSize: 18 }
        }
        T {
            id: sporeArt
            anchors.right: parent.right
            anchors.bottom: parent.bottom
            color: pal.magenta
            font.pixelSize: 14
            lineHeight: 0.85
            text: "  .-~~~-.\n ( o   o )\n  '-.^.-'\n    | |\n   SPORE" + (root.sporeHidden ? " (" + root.sporeItems.length + ")" : "")
            MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: { root.sporeHidden = !root.sporeHidden; root.forceActiveFocus() } }
        }
    }
}
