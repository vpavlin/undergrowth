// Undergrowth Quick — Basecamp view (ADR-0048): a short solo game on a hex map.
//
// Pure QML, no backend: every call goes to undergrowth_core (quick_* methods), which returns
// the quick game's snapshot. The map is the screen: click a hex, pick an action in the ring,
// set turns on the card, SEAL; the day opens and plays back on the map.
// Every Text shows plain text only (names must never render as markup).

import QtQuick

Rectangle {
    id: root
    color: "#000000"
    focus: true

    readonly property var pal: ({ bg: "#000000", panel: "#06080a", panel2: "#0b0f12", text: "#e8ffe8", dim: "#93ad9b",
                                faint: "#24302a", green: "#39ff14", cyan: "#00e5ff", amber: "#ffb300", violet: "#a259ff",
                                magenta: "#ff2bd6", red: "#ff3355" })
    readonly property string mono: "DejaVu Sans Mono"
    readonly property var houses: ["Creditor", "Watch", "Patronage", "Ministry"]
    readonly property var houseCols: ["#ffb300", "#00e5ff", "#ff2bd6", "#a259ff"]
    readonly property var otherCols: ["#e8ffe8", "#ffd27a", "#7fb2ff", "#ff9e7a", "#c8a2ff", "#9effd9", "#ffb3e6", "#d0d0a0"]
    property string coreName: "undergrowth_core"

    // ---------------------------------------------------------------- state
    property var snap: ({ mode: "loading" })
    readonly property var view: snap.view || null
    readonly property var me: view ? view.me : null
    readonly property bool playing: snap.mode === "practice" && view && !view.outcome
    property int sel: -1               // selected region id
    property string action: ""         // ring action on the selected hex: issue | grow | produce | push | build
    property var plan: []              // pending orders (mirrors snap.pending)
    property bool busy: false
    property string toast: ""
    // playback of the day that just opened
    property bool replay: false
    property var replayEvents: []
    property int replayStep: -1

    function callVia(method, args, cb) {
        var done = function (raw) { if (cb) cb(raw === undefined || raw === null ? "" : raw) }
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
    function apply(o) {
        root.snap = o
        root.plan = (o.pending || []).slice()
    }
    function act(method, args, after) {
        if (root.busy) return
        root.busy = true
        callVia(method, args, function (raw) {
            root.busy = false
            var o = parse(raw)
            if (!o) { root.say("No answer from the game core — is undergrowth_core loaded?"); return }
            if (o.ok === false) { root.say(o.error || "That didn't work."); return }
            root.apply(o)
            if (after) after(o)
        })
    }
    function say(t) { root.toast = t; toastTimer.restart() }
    Timer { id: toastTimer; interval: 5000; onTriggered: root.toast = "" }
    // The quick game needs core 0.9.16+ (quick_* calls). Until it answers, keep asking; after a few
    // tries say what to do (an older core answers nothing, which left a blank screen in 0.1.0).
    property int coreMisses: 0
    function poll() {
        callVia("quick_snapshot", [], function (raw) {
            var o = parse(raw)
            if (o && o.ok !== false) { root.coreMisses = 0; if (root.snap.mode === "loading" || root.snap.mode === "oldcore") root.apply(o); return }
            root.coreMisses++
            if (root.coreMisses >= 3 && (root.snap.mode === "loading" || root.snap.mode === "oldcore")) root.snap = { mode: "oldcore" }
        })
    }
    Timer { interval: 3000; repeat: true; running: root.snap.mode === "loading" || root.snap.mode === "oldcore"; onTriggered: root.poll() }
    Component.onCompleted: { poll(); forceActiveFocus() }

    function newGame() { act("quick_new", [JSON.stringify({ hex: 2, days: 14, communities: 7 })], function () { root.sel = -1; root.action = "" }) }
    function seal() {
        if (!playing) return
        if (root.planDirty || planTimer.running) { planTimer.stop(); var p = root.plan; root.busy = true
            callVia("quick_orders", [JSON.stringify(p)], function () { root.busy = false; root.planDirty = false; seal() }); return }
        var day = view.day
        act("quick_end", [], function (o) {
            var c = (o.chronicle || [])[0]
            root.sel = -1; root.action = ""
            if (c && c.day === day) startReplay(c)
        })
    }

    // ---------------------------------------------------------------- orders
    function kindOf(o) { for (var k in o) return k; return "" }
    function cost(o) { var k = kindOf(o), b = o[k]; return k === "BuildCommons" ? 2 : k === "Trade" ? 1 : (b.turns || 0) }
    function usedTurns() { var t = 0; for (var i = 0; i < plan.length; i++) t += cost(plan[i]); return t }
    function turnsLeft() { return me ? me.turns - usedTurns() : 0 }
    // Find the planned order matching kind + fields.
    function findOrder(kind, match) {
        for (var i = 0; i < plan.length; i++) {
            var k = kindOf(plan[i]); if (k !== kind) continue
            var b = plan[i][k], ok = true
            for (var f in match) if (b[f] !== match[f]) ok = false
            if (ok) return i
        }
        return -1
    }
    function turnsOf(kind, match) { var i = findOrder(kind, match); return i < 0 ? 0 : plan[i][kind].turns || 0 }
    // Set an order's turns (0 removes it); body = the order's fields without turns.
    function setTurns(kind, body, turns) {
        var p = plan.slice(), i = findOrder(kind, body)
        var have = i < 0 ? 0 : p[i][kind].turns
        turns = Math.max(0, Math.min(turns, have + turnsLeft()))
        if (i >= 0) p.splice(i, 1)
        if (turns > 0) {
            var b = {}; for (var f in body) b[f] = body[f]; b.turns = turns
            if (kind === "TackleIssue") b.knowledge = 0
            var o = {}; o[kind] = b
            p.splice(i < 0 ? p.length : i, 0, o)
        }
        sendPlan(p)
    }
    function toggleBuild(region, kind) {
        var p = plan.slice(), i = findOrder("BuildCommons", { region: region, kind: kind })
        if (i >= 0) p.splice(i, 1)
        else if (turnsLeft() >= 2) p.push({ BuildCommons: { region: region, kind: kind } })
        else { say("Building takes 2 turns."); return }
        sendPlan(p)
    }
    function removeOrder(i) { var p = plan.slice(); p.splice(i, 1); sendPlan(p) }
    // Edits change the plan at once; the core gets the latest plan shortly after (fast clicks never get lost).
    property bool planDirty: false
    function sendPlan(p) { root.plan = p; root.planDirty = true; planTimer.restart() }
    Timer {
        id: planTimer; interval: 250
        onTriggered: {
            if (root.busy) { restart(); return }
            var sent = JSON.stringify(root.plan)
            root.busy = true
            callVia("quick_orders", [sent], function (raw) {
                root.busy = false
                var o = parse(raw)
                if (!o) { root.say("No answer from the game core — is undergrowth_core loaded?"); return }
                if (o.ok === false) { root.say(o.error || "That didn't work."); root.planDirty = false; act("quick_snapshot", []); return }
                // keep newer local edits if the player clicked again meanwhile
                if (JSON.stringify(root.plan) === sent) { root.planDirty = false; root.apply(o) } else { var keep = root.plan; root.snap = o; root.plan = keep }
            })
        }
    }
    function orderIcon(o) {
        var k = kindOf(o)
        return k === "Keep" ? "tend" : k === "TackleIssue" ? "issue" : k === "Recruit" ? "grow" : k === "Produce" ? "produce" : k === "Campaign" ? "shield" : k === "BuildCommons" ? "build" : "turns"
    }
    function orderColor(o) {
        var k = kindOf(o)
        return k === "Keep" ? pal.cyan : k === "TackleIssue" ? pal.amber : k === "Recruit" ? pal.green : k === "Produce" ? pal.cyan : k === "Campaign" ? pal.magenta : pal.violet
    }
    function orderTitle(o) {
        var k = kindOf(o), b = o[k]
        if (k === "TackleIssue") { var is = issueOf(b.region, b.issue); return is ? shortTitle(is.title) : "issue" }
        return k === "Keep" ? "tend" : k === "Recruit" ? "grow" : k === "Produce" ? "produce" : k === "Campaign" ? "push back " + b.house : k === "BuildCommons" ? "build " + b.kind : k
    }
    function orderWhere(o) {
        var k = kindOf(o), b = o[k]
        return (b.region !== undefined ? region(b.region).name : "home") + (k === "BuildCommons" ? " · 2t" : " · " + cost(o) + "t")
    }
    function shortTitle(t) { return t.length > 22 ? t.slice(0, 21) + "…" : t }

    // ---------------------------------------------------------------- world helpers
    function region(id) { return view ? view.regions[id] : null }
    function issueOf(rid, iid) { var r = region(rid); if (!r) return null; for (var i = 0; i < r.issues.length; i++) if (r.issues[i].id === iid) return r.issues[i]; return null }
    function topHouse(r) { var b = 0; for (var i = 1; i < 4; i++) if (r.grip[i] > r.grip[b]) b = i; return b }
    function hexColor(r) { return r.freed ? pal.green : houseCols[topHouse(r)] }
    function threshold() { return view && view.accord ? view.accord.threshold : 350 }
    // 0..1: how hard the Concord holds it (threshold → 0, 900 → 1)
    function hold(r) { return Math.max(0, Math.min(1, (r.avg_grip - threshold()) / (900 - threshold()))) }
    function commColor(c) {
        if (c.me) return pal.green
        return otherCols[c.id % otherCols.length]
    }
    function rgba(c, a) { var q = Qt.color(c); return Qt.rgba(q.r, q.g, q.b, a) }
    function crackdownAt(rid) {
        if (!view) return null
        var cs = view.crackdowns || []
        for (var i = 0; i < cs.length; i++) if (cs[i].region === rid) return cs[i]
        if (view.crackdown && view.crackdown.region === rid) return view.crackdown
        return null
    }

    // Map geometry: region positions (0..1000) to the map area; hex size from neighbour distance.
    readonly property real cardW: 500
    readonly property real mapW: width - (sel >= 0 && !replay ? cardW + 40 : 40)
    readonly property real mapH: height - 64 - 104
    readonly property var bounds: {
        if (!view) return { x0: 0, y0: 0, x1: 1000, y1: 1000, d: 180 }
        var x0 = 1e9, y0 = 1e9, x1 = -1e9, y1 = -1e9, d = 1e9
        var rs = view.regions
        for (var i = 0; i < rs.length; i++) {
            var p = rs[i].pos; x0 = Math.min(x0, p[0]); x1 = Math.max(x1, p[0]); y0 = Math.min(y0, p[1]); y1 = Math.max(y1, p[1])
            var bs = rs[i].borders || []
            for (var j = 0; j < bs.length; j++) { var q = rs[bs[j]].pos; d = Math.min(d, Math.sqrt((p[0] - q[0]) * (p[0] - q[0]) + (p[1] - q[1]) * (p[1] - q[1]))) }
        }
        return { x0: x0, y0: y0, x1: x1, y1: y1, d: d < 1e9 ? d : 180 }
    }
    // scale so the board (plus one hex of margin) fits
    readonly property real k: {
        var b = bounds, w = b.x1 - b.x0 + b.d * 1.3, h = b.y1 - b.y0 + b.d * 1.4
        return Math.min(mapW / w, mapH / h)
    }
    readonly property real hs: bounds.d * k / Math.sqrt(3)
    function hx(r) { return 20 + mapW / 2 + (r.pos[0] - (bounds.x0 + bounds.x1) / 2) * k }
    function hy(r) { return 64 + mapH / 2 + (r.pos[1] - (bounds.y0 + bounds.y1) / 2) * k }
    function hexPath(ctx, x, y, s) {
        ctx.beginPath()
        for (var q = 0; q < 6; q++) {
            var a = Math.PI / 180 * (60 * q - 30)
            if (q === 0) ctx.moveTo(x + s * Math.cos(a), y + s * Math.sin(a)); else ctx.lineTo(x + s * Math.cos(a), y + s * Math.sin(a))
        }
        ctx.closePath()
    }
    function hexAt(px, py) {
        if (!view) return -1
        var best = -1, bd = 1e9
        for (var i = 0; i < view.regions.length; i++) {
            var r = view.regions[i], dx = px - hx(r), dy = py - hy(r), d = dx * dx + dy * dy
            if (d < bd) { bd = d; best = i }
        }
        return bd < hs * hs ? best : -1
    }

    // ---------------------------------------------------------------- playback
    // The day's events as map events: which region, what kind, a short label.
    function eventOf(text) {
        if (!view) return null
        var rid = -1
        for (var i = 0; i < view.regions.length; i++) if (text.indexOf(view.regions[i].name) >= 0) { rid = i; break }
        var t = text.toLowerCase(), kind = "issue", col = pal.amber, label = text
        var mine = me && text.indexOf(me.name) >= 0
        if (t.indexOf("raid") >= 0) { kind = "raid"; col = pal.red; label = "raid" }
        else if (t.indexOf("free") >= 0 && t.indexOf("grip") < 0) { kind = "free"; col = pal.green; label = "FREE!" }
        else if (t.indexOf("crackdown") >= 0) { kind = "eye"; col = pal.violet; label = "crackdown" }
        else if (t.indexOf("solved") >= 0) { kind = "issue"; col = pal.amber; label = "issue solved" }
        else if (t.indexOf("campaigned") >= 0) { kind = "shield"; col = pal.magenta; var m = text.match(/grip (\d+) → (\d+)/); label = m ? "grip −" + Math.round((m[1] - m[2]) / 10) : "pushed back" }
        else if (t.indexOf("built") >= 0 || t.indexOf("commons") >= 0) { kind = "build"; col = pal.cyan; label = "built" }
        else if (t.indexOf("joined") >= 0 || t.indexOf("grew") >= 0 || t.indexOf("recruit") >= 0) { kind = "grow"; col = pal.green; label = "grew" }
        if (rid < 0) return null
        return { region: rid, icon: kind, color: col, label: mine && kind === "issue" ? "you solved it" : (mine ? "you: " : "") + label, text: text, mine: mine }
    }
    function startReplay(c) {
        var evs = [], seen = {}
        var all = (c.private || []).concat(c.events || [])
        for (var i = 0; i < all.length; i++) {
            var e = eventOf(all[i]); if (!e) continue
            var key = e.region + ":" + e.icon
            if (seen[key]) continue
            seen[key] = true
            evs.push(e)
        }
        // your own events first, then the rest; at most 8
        evs.sort(function (a, b) { return (b.mine ? 1 : 0) - (a.mine ? 1 : 0) })
        root.replayEvents = evs.slice(0, 8)
        root.replayStep = -1
        root.replay = true
        replayTimer.restart()
    }
    Timer {
        id: replayTimer; interval: 1100; repeat: true
        onTriggered: { if (root.replayStep < root.replayEvents.length - 1) root.replayStep++; else stop() }
    }
    function endReplay() { replayTimer.stop(); root.replay = false; root.replayStep = -1 }
    function replayShown(i) { return root.replay && i <= root.replayStep }
    function eventAtRegion(rid) {
        for (var i = 0; i <= replayStep && i < replayEvents.length; i++) if (replayEvents[i].region === rid) return replayEvents[i]
        return null
    }

    Keys.onPressed: function (ev) {
        if (ev.key === Qt.Key_Question || ev.key === Qt.Key_H) { legend = !legend; ev.accepted = true }
        else if (ev.key === Qt.Key_Escape) { if (legend) legend = false; else if (replay) endReplay(); else { sel = -1; action = "" } ev.accepted = true }
        else if (ev.key === Qt.Key_Space || ev.key === Qt.Key_Return) { if (replay) endReplay(); else seal(); ev.accepted = true }
    }

    // ================================================================ background
    Canvas {
        anchors.fill: parent
        onWidthChanged: requestPaint(); onHeightChanged: requestPaint()
        onPaint: {
            var ctx = getContext("2d")
            ctx.fillStyle = "#000"; ctx.fillRect(0, 0, width, height)
            ctx.fillStyle = "#0f1a13"
            for (var x = 10; x < width; x += 22) for (var y = 10; y < height; y += 22) ctx.fillRect(x, y, 2, 2)
        }
    }

    // ================================================================ the map
    Canvas {
        id: map
        anchors.fill: parent
        visible: !!view
        property var deps: [root.snap, root.sel, root.replayStep, root.replay, root.width, root.height, root.mapW, root.k]
        onDepsChanged: requestPaint()
        onPaint: {
            var ctx = getContext("2d")
            ctx.clearRect(0, 0, width, height)
            if (!view) return
            var rs = view.regions
            for (var i = 0; i < rs.length; i++) {
                var r = rs[i], x = hx(r), y = hy(r), col = hexColor(r), h = hold(r)
                var quiet = (replay && !eventAtRegion(i)) || (sel >= 0 && !replay && i !== sel)
                hexPath(ctx, x, y, hs - 3)
                ctx.fillStyle = r.freed ? rgba(pal.green, 0.16) : rgba(col, 0.03 + h * 0.15)
                ctx.fill()
                ctx.save(); hexPath(ctx, x, y, hs - 4); ctx.clip()
                ctx.strokeStyle = rgba(col, 0.07); ctx.lineWidth = 1
                for (var yy = y - hs; yy < y + hs; yy += 5) { ctx.beginPath(); ctx.moveTo(x - hs, yy); ctx.lineTo(x + hs, yy); ctx.stroke() }
                ctx.restore()
                ctx.save()
                ctx.shadowColor = col; ctx.shadowBlur = r.freed ? 22 : 5
                hexPath(ctx, x, y, hs - 3)
                ctx.strokeStyle = rgba(col, r.freed ? 0.95 : 0.3 + h * 0.4); ctx.lineWidth = r.freed ? 3 : 2
                ctx.stroke(); ctx.restore()
                // grip bar along the bottom edge: how far from free
                if (!r.freed) {
                    var bw = hs * 0.9, bx = x - bw / 2, by = y + hs * 0.66
                    ctx.fillStyle = rgba(col, 0.15); ctx.fillRect(bx, by, bw, 4)
                    ctx.fillStyle = col; ctx.fillRect(bx, by, bw * h, 4)
                }
                // commons (bright when built, dim while pledged)
                var cm = r.commons || []
                for (var m = 0; m < cm.length; m++)
                    ic.draw(cm[m].kind.toLowerCase(), ctx, x - (cm.length - 1) * 11 + m * 22, y + hs * 0.47, 7, cm[m].built ? pal.cyan : rgba(pal.cyan, 0.35))
                // open issues: flag + count
                if (r.issues.length) {
                    ic.draw("issue", ctx, x - 6, y - hs * 0.72, 7, pal.amber)
                    ctx.fillStyle = pal.amber; ctx.font = "bold 11px '" + mono + "'"; ctx.fillText(String(r.issues.length), x + 4, y - hs * 0.65)
                }
                // a crackdown here
                var cd = crackdownAt(i)
                if (cd) {
                    ctx.save(); ctx.shadowColor = pal.red; ctx.shadowBlur = 12
                    ic.draw("eye", ctx, x + hs * 0.5, y - hs * 0.3, 9, pal.red); ctx.restore()
                }
                if (quiet) { hexPath(ctx, x, y, hs - 3); ctx.fillStyle = "rgba(0,0,0,0.45)"; ctx.fill() }
            }
            if (sel >= 0 && !replay) {
                var s = rs[sel]
                ctx.save(); ctx.shadowColor = pal.green; ctx.shadowBlur = 26
                hexPath(ctx, hx(s), hy(s), hs - 1); ctx.strokeStyle = pal.green; ctx.lineWidth = 4; ctx.stroke(); ctx.restore()
            }
            if (replay) {
                for (var e = 0; e <= replayStep && e < replayEvents.length; e++) {
                    var ev = replayEvents[e], er = rs[ev.region]
                    for (var rr = 0; rr < 3; rr++) {
                        ctx.beginPath(); ctx.arc(hx(er), hy(er), hs * 0.35 + rr * hs * 0.2, 0, Math.PI * 2)
                        ctx.strokeStyle = rgba(ev.color, (e === replayStep ? 0.7 : 0.35) - rr * 0.15); ctx.lineWidth = 2; ctx.stroke()
                    }
                }
            }
        }
    }

    // labels and community tokens
    Repeater {
        model: view ? view.regions : []
        Item {
            readonly property var r: modelData
            x: hx(r) - hs; y: hy(r) - hs; width: hs * 2; height: hs * 2
            opacity: (replay && !eventAtRegion(index)) || (sel >= 0 && !replay && index !== sel) ? 0.5 : 1
            Text {
                anchors.horizontalCenter: parent.horizontalCenter; y: hs * 0.45
                width: hs * 1.6; horizontalAlignment: Text.AlignHCenter; elide: Text.ElideRight; textFormat: Text.PlainText
                text: r.name.toUpperCase(); color: r.freed ? pal.green : pal.text
                font.family: mono; font.pixelSize: Math.max(9, hs * 0.14); font.bold: true; font.letterSpacing: 1
            }
            Text {
                anchors.horizontalCenter: parent.horizontalCenter; y: hs * 0.45 + Math.max(11, hs * 0.18)
                textFormat: Text.PlainText
                text: r.freed ? "FREE" : houses[topHouse(r)].toLowerCase() + " " + Math.round(r.avg_grip / 10)
                color: r.freed ? pal.green : rgba(hexColor(r), 0.85)
                font.family: mono; font.pixelSize: Math.max(8, hs * 0.12)
            }
            Row {
                anchors.horizontalCenter: parent.horizontalCenter; y: hs * 0.95
                spacing: -5
                Repeater {
                    model: r.influence.slice(0, 4)
                    Rectangle {
                        readonly property color c: commColor(modelData)
                        width: Math.min(hs * 0.5, 16 + Math.sqrt(modelData.value) * 1.3); height: width; radius: width / 2
                        color: "#000"; border.color: c; border.width: modelData.me ? 3 : 2
                        Rectangle { anchors.fill: parent; anchors.margins: 3; radius: width / 2; color: rgba(parent.c, modelData.me ? 0.35 : 0.15) }
                        Text { anchors.centerIn: parent; text: modelData.me ? "◆" : modelData.name.charAt(0); color: parent.c
                               font.family: mono; font.pixelSize: 11; font.bold: true; textFormat: Text.PlainText }
                    }
                }
            }
        }
    }
    MouseArea {
        anchors.fill: parent
        enabled: !!view && !replay
        z: -1
        onClicked: function (m) { var i = hexAt(m.x, m.y); root.sel = i; root.action = i >= 0 ? "issue" : ""; root.forceActiveFocus() }
    }

    // ================================================================ the ring
    Item {
        visible: playing && sel >= 0 && !replay
        z: 7
        readonly property var r: sel >= 0 && view ? region(sel) : null
        x: r ? hx(r) : 0; y: r ? hy(r) : 0
        Repeater {
            model: [{ a: "issue", i: "issue", t: "ISSUE", c: pal.amber }, { a: "grow", i: "grow", t: "GROW", c: pal.green },
                    { a: "push", i: "shield", t: "PUSH", c: pal.magenta }, { a: "build", i: "build", t: "BUILD", c: pal.violet },
                    { a: "produce", i: "produce", t: "PRODUCE", c: pal.cyan }]
            Item {
                // fan out toward the middle of the map so edge hexes keep their buttons on screen
                readonly property real ang: ringBase() + Math.PI / 180 * (index - 2) * 50
                readonly property int n: ringTurns(modelData.a)
                x: Math.cos(ang) * (hs + 40) - 29; y: Math.sin(ang) * (hs + 40) - 29; width: 58; height: 58
                Rectangle { anchors.fill: parent; radius: 29; color: action === modelData.a ? rgba(modelData.c, 0.3) : "#05080a"
                            border.color: modelData.c; border.width: action === modelData.a ? 3 : 2 }
                Canvas { anchors.fill: parent; onPaint: { var g = getContext("2d"); ic.draw(modelData.i, g, 29, 25, 11, modelData.c) } }
                Text { anchors.horizontalCenter: parent.horizontalCenter; y: 41; text: modelData.t; color: modelData.c
                       font.family: mono; font.pixelSize: 8; font.bold: true }
                Rectangle {
                    visible: parent.n > 0; x: 40; y: -4; width: 22; height: 22; radius: 11; color: modelData.c
                    Text { anchors.centerIn: parent; text: parent.parent.n; color: "#000"; font.family: mono; font.pixelSize: 11; font.bold: true }
                }
                MouseArea { anchors.fill: parent; onClicked: root.action = modelData.a }
            }
        }
    }
    function ringBase() {
        var r = sel >= 0 ? region(sel) : null
        if (!r) return -Math.PI / 2
        var dx = 20 + mapW / 2 - hx(r), dy = 64 + mapH / 2 - hy(r)
        return Math.abs(dx) + Math.abs(dy) < hs * 0.5 ? -Math.PI / 2 : Math.atan2(dy, dx)
    }
    function ringTurns(a) {
        if (sel < 0) return 0
        var t = 0
        for (var i = 0; i < plan.length; i++) {
            var k = kindOf(plan[i]), b = plan[i][k]
            if (a === "produce" && k === "Produce" && region(sel) && me && sel === me.home) t += b.turns
            if (b.region !== sel) continue
            if ((a === "issue" && (k === "TackleIssue" || k === "Keep")) || (a === "grow" && k === "Recruit") || (a === "push" && k === "Campaign")) t += b.turns
            if (a === "build" && k === "BuildCommons") t += 2
        }
        return t
    }

    // ================================================================ top bar
    Rectangle {
        x: 0; y: 0; width: parent.width; height: 64; color: rgba("#000000", 0.88); z: 6
        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: pal.faint }
        Text { x: 24; y: 13; text: "UNDERGROWTH"; color: pal.green; font.family: mono; font.pixelSize: 18; font.bold: true; font.letterSpacing: 3 }
        Text { x: 24; y: 38; text: "QUICK GAME · SOLO"; color: pal.dim; font.family: mono; font.pixelSize: 10; font.letterSpacing: 2 }
        Rectangle {
            x: 214; y: 14; width: 36; height: 36; radius: 18; color: legend ? rgba(pal.cyan, 0.25) : "transparent"; border.color: pal.cyan; border.width: 2
            Text { anchors.centerIn: parent; text: "?"; color: pal.cyan; font.family: mono; font.pixelSize: 18; font.bold: true }
            MouseArea { anchors.fill: parent; onClicked: legend = !legend }
        }
        Row {
            visible: !!view
            anchors.horizontalCenter: parent.horizontalCenter; y: 12; spacing: 4
            Repeater {
                model: view ? view.max_days : 0
                Rectangle {
                    width: Math.min(22, 300 / Math.max(1, view.max_days)); height: 8; radius: 1
                    color: index < view.day - 1 ? rgba(pal.green, 0.55) : index === view.day - 1 ? pal.green : "transparent"
                    border.color: index === view.day - 1 ? pal.green : pal.faint; border.width: 1
                }
            }
        }
        Text { visible: !!view; anchors.horizontalCenter: parent.horizontalCenter; y: 28
               text: view ? "DAY " + Math.min(view.day, view.max_days) + " / " + view.max_days : ""
               color: pal.text; font.family: mono; font.pixelSize: 18; font.bold: true; font.letterSpacing: 2 }
        Row {
            visible: !!me
            anchors.right: parent.right; anchors.rightMargin: 24; y: 14; spacing: 20
            Repeater {
                model: me ? [{ i: "people", v: me.res.people, c: pal.green, t: "people" },
                             { i: "supplies", v: me.res.supplies, c: pal.amber, t: "supplies (food: " + me.upkeep + " a day)" },
                             { i: "credit", v: me.res.credit, c: pal.amber, t: "credit" },
                             { i: "knowledge", v: me.res.knowledge, c: pal.cyan, t: "knowledge" },
                             { i: "free", v: view.accord.freed + "/" + view.accord.need, c: pal.green, t: "regions free / needed for the Accord" }] : []
                Row {
                    spacing: 6
                    Canvas { width: 30; height: 36; onPaint: { var c = getContext("2d"); ic.draw(modelData.i, c, 15, 18, 11, modelData.c) } }
                    Text { anchors.verticalCenter: parent.verticalCenter; text: modelData.v; color: pal.text; font.family: mono; font.pixelSize: 20; font.bold: true }
                }
            }
        }
    }

    // ================================================================ bottom bar
    Rectangle {
        visible: playing && !replay
        z: 6
        x: 0; y: parent.height - 96; width: parent.width; height: 96; color: rgba("#000000", 0.9)
        Rectangle { width: parent.width; height: 1; color: pal.faint }
        Column {
            x: 24; y: 14; spacing: 8
            Text { text: "TURNS  " + turnsLeft() + " LEFT"; color: turnsLeft() > 0 ? pal.dim : pal.green; font.family: mono; font.pixelSize: 11; font.letterSpacing: 2 }
            Row {
                spacing: 3
                Repeater {
                    model: me ? me.turns : 0
                    Rectangle {
                        readonly property var o: orderAtTurn(index)
                        width: Math.min(14, 300 / Math.max(1, me.turns) - 3); height: 26; radius: 2
                        color: o ? rgba(orderColor(o), 0.75) : "transparent"
                        border.color: o ? "transparent" : pal.dim; border.width: 1
                    }
                }
            }
        }
        Flickable {
            x: 340; y: 0; height: 96; width: parent.width - 340 - 290; clip: true
            contentWidth: chips.width; flickableDirection: Flickable.HorizontalFlick
            Row {
                id: chips
                y: 22; spacing: 10
                Repeater {
                    model: plan
                    Rectangle {
                        width: 176; height: 52; radius: 6; color: pal.panel2
                        border.color: rgba(orderColor(modelData), 0.6); border.width: 1
                        Canvas { x: 6; y: 8; width: 36; height: 36; onPaint: { var g = getContext("2d"); ic.draw(orderIcon(modelData), g, 18, 18, 11, orderColor(modelData)) } }
                        Text { x: 46; y: 8; width: 106; elide: Text.ElideRight; text: orderTitle(modelData); color: pal.text; font.family: mono; font.pixelSize: 12; font.bold: true; textFormat: Text.PlainText }
                        Text { x: 46; y: 27; width: 120; elide: Text.ElideRight; text: orderWhere(modelData); color: pal.dim; font.family: mono; font.pixelSize: 11; textFormat: Text.PlainText }
                        Text { x: parent.width - 18; y: 4; text: "×"; color: pal.dim; font.pixelSize: 15
                               MouseArea { anchors.fill: parent; anchors.margins: -6; onClicked: removeOrder(index) } }
                    }
                }
                Text { visible: plan.length === 0; y: 16; text: "Click a hex to give orders there."; color: pal.dim; font.family: mono; font.pixelSize: 13 }
            }
        }
        Rectangle {
            id: sealBtn
            anchors.right: parent.right; anchors.rightMargin: 24; anchors.verticalCenter: parent.verticalCenter
            width: 220; height: 58; radius: 8; color: sealMa.containsMouse ? rgba(pal.green, 0.3) : rgba(pal.green, 0.16); border.color: pal.green; border.width: 2
            Text { anchors.centerIn: parent; text: busy ? "…" : "SEAL DAY " + (view ? view.day : ""); color: pal.green; font.family: mono; font.pixelSize: 18; font.bold: true; font.letterSpacing: 2 }
            Text { anchors.horizontalCenter: parent.horizontalCenter; anchors.top: parent.bottom; anchors.topMargin: 2
                   text: turnsLeft() > 0 ? turnsLeft() + " turns unused · space" : "the day opens at once · space"; color: pal.dim; font.family: mono; font.pixelSize: 9 }
            MouseArea { id: sealMa; anchors.fill: parent; hoverEnabled: true; onClicked: seal() }
        }
    }
    function orderAtTurn(t) {
        var acc = 0
        for (var i = 0; i < plan.length; i++) { acc += cost(plan[i]); if (t < acc) return plan[i] }
        return null
    }

    // ================================================================ region card
    Rectangle {
        id: card
        visible: !!view && sel >= 0 && !replay
        z: 6
        readonly property var r: sel >= 0 && view ? region(sel) : null
        x: parent.width - cardW - 20; y: 80; width: cardW; height: parent.height - 80 - 112; radius: 8
        color: rgba(pal.panel, 0.96); border.color: pal.faint; border.width: 1
        Flickable {
            anchors.fill: parent; anchors.margins: 1; clip: true
            contentHeight: cardCol.height + 36
            Column {
                id: cardCol
                x: 22; y: 18; width: card.width - 44; spacing: 12
                Item { width: parent.width; height: 30
                    Text { text: card.r ? card.r.name.toUpperCase() : ""; color: card.r && card.r.freed ? pal.green : pal.text; font.family: mono; font.pixelSize: 22; font.bold: true; font.letterSpacing: 2; textFormat: Text.PlainText }
                    Text { anchors.right: parent.right; text: "×"; color: pal.dim; font.pixelSize: 22
                           MouseArea { anchors.fill: parent; anchors.margins: -8; onClicked: { root.sel = -1; root.action = "" } } }
                }
                Text { text: card.r ? (me && card.r.id === me.home ? "your home" : card.r.present ? "you are here" : card.r.can_recruit ? "next to you — you can grow here" : "out of reach") : ""
                       color: pal.dim; font.family: mono; font.pixelSize: 12 }
                // grip per house
                Column {
                    width: parent.width; spacing: 4
                    visible: !!card.r
                    Text { text: card.r ? (card.r.freed ? "FREE — keep it under the line" : "THE CONCORD'S GRIP  ·  free below " + Math.round(threshold() / 10)) : ""
                           color: card.r && card.r.freed ? pal.green : pal.dim; font.family: mono; font.pixelSize: 11; font.letterSpacing: 1 }
                    Repeater {
                        model: card.r ? 4 : 0
                        Row {
                            spacing: 8
                            Text { width: 84; text: houses[index]; color: houseCols[index]; font.family: mono; font.pixelSize: 11 }
                            Rectangle {
                                width: cardCol.width - 130; height: 8; radius: 2; anchors.verticalCenter: parent.verticalCenter; color: rgba(houseCols[index], 0.12)
                                Rectangle { width: parent.width * Math.min(1, card.r.grip[index] / 1000); height: parent.height; radius: 2; color: houseCols[index] }
                                Rectangle { x: parent.width * threshold() / 1000; width: 2; height: 14; y: -3; color: pal.green }
                            }
                            Text { text: Math.round(card.r.grip[index] / 10); color: pal.text; font.family: mono; font.pixelSize: 11 }
                        }
                    }
                }
                // who's here
                Flow {
                    width: parent.width; spacing: 10
                    Repeater {
                        model: card.r ? card.r.influence : []
                        Row {
                            spacing: 5
                            Rectangle { width: 20; height: 20; radius: 10; color: "#000"; border.color: commColor(modelData); border.width: 2
                                        Text { anchors.centerIn: parent; text: modelData.me ? "◆" : modelData.name.charAt(0); color: commColor(modelData); font.family: mono; font.pixelSize: 9; font.bold: true; textFormat: Text.PlainText } }
                            Text { anchors.verticalCenter: parent.verticalCenter; text: (modelData.me ? "you" : modelData.name) + " " + modelData.value
                                   color: pal.text; font.family: mono; font.pixelSize: 11; textFormat: Text.PlainText }
                        }
                    }
                }
                Rectangle { width: parent.width; height: 1; color: pal.faint }

                // ---- ISSUE: the region's issue tree (v4) — tiers of icons, the picked one below
                Column {
                    visible: action === "issue" && !!card.r
                    width: parent.width; spacing: 10
                    readonly property var tree: card.r ? card.r.tree : null
                    Item { width: parent.width; height: 16
                        Text { text: parent.parent.tree ? "THE TREE  ·  " + parent.parent.tree.label : "ISSUES HERE"; color: pal.amber; font.family: mono; font.pixelSize: 11; font.letterSpacing: 1 }
                        Text { anchors.right: parent.right; text: "icons? ›"; color: pal.cyan; font.family: mono; font.pixelSize: 10; font.bold: true
                               MouseArea { anchors.fill: parent; anchors.margins: -6; onClicked: legend = true } } }
                    Text { visible: !!parent.tree; width: parent.width; wrapMode: Text.WordWrap; text: parent.tree ? parent.tree.blurb : ""
                           color: pal.dim; font.family: mono; font.pixelSize: 10; textFormat: Text.PlainText }
                    // services need tending: 2 turns from anyone here every 4 days
                    Rectangle {
                        readonly property var tend: parent.tree ? parent.tree.tend : null
                        readonly property bool hasServices: parent.tree ? parent.tree.nodes.some(function (n) { return n.service && n.status === "solved" }) : false
                        visible: !!tend && hasServices
                        width: parent.width; height: 44; radius: 6; color: rgba(pal.cyan, 0.06); border.color: rgba(pal.cyan, 0.5)
                        Canvas { x: 8; y: 8; width: 28; height: 28; onPaint: { var g = getContext("2d"); ic.draw("tend", g, 14, 14, 9, pal.cyan) } }
                        Text { x: 42; y: 6; width: parent.width - 170; wrapMode: Text.WordWrap; color: pal.cyan; font.family: mono; font.pixelSize: 10
                               text: !parent.tend ? "" : (parent.tend.due_in === null || parent.tend.due_in === undefined ? "services: tend " + parent.tend.turns + " turns every 4 days"
                                     : parent.tend.due_in <= 0 ? "SERVICES STOP TONIGHT — tend " + Math.max(0, parent.tend.turns - parent.tend.pool) + " more turn(s)"
                                     : "services run " + parent.tend.due_in + " more day(s)") + " · tended " + parent.tend.pool + "/" + parent.tend.turns }
                        Stepper { anchors.right: parent.right; anchors.rightMargin: 6; anchors.verticalCenter: parent.verticalCenter; color: pal.cyan
                                  value: card.r ? turnsOf("Keep", { region: card.r.id, key: "" }) : 0
                                  onStep: function (d) { setTurns("Keep", { region: card.r.id, key: "" }, value + d) } }
                    }
                    // the picked issue
                    Rectangle {
                        readonly property var n: nodeByKey(card.r, pickedNode(card.r))
                        visible: !!n
                        width: parent.width; height: det.height + 20; radius: 6
                        color: n && n.status === "open" ? rgba(pal.amber, 0.07) : pal.panel2; border.color: n && n.status === "open" ? pal.amber : pal.faint
                        Column {
                            id: det
                            x: 12; y: 10; width: parent.width - 24; spacing: 5
                            readonly property var n: parent.n
                            Text { width: parent.width; wrapMode: Text.WordWrap; text: det.n ? det.n.title : ""; color: pal.text; font.family: mono; font.pixelSize: 13; font.bold: true; textFormat: Text.PlainText }
                            Row {
                                visible: !!det.n; spacing: 6
                                Canvas { width: 22; height: 22; property var nn: det.n; onNnChanged: requestPaint()
                                         onPaint: { var g = getContext("2d"); g.clearRect(0, 0, 22, 22); if (det.n) ic.draw(nodeIcon(det.n), g, 11, 11, 7, pal.cyan) } }
                                Text { anchors.verticalCenter: parent.verticalCenter; color: pal.cyan; font.family: mono; font.pixelSize: 10
                                       text: det.n ? (meaningOf(nodeIcon(det.n)) ? meaningOf(nodeIcon(det.n)).t : "") + "  ·  tier " + det.n.tier + (det.n.layer === "Keystone" ? " keystone" : "") + "  ·  " + det.n.status : "" }
                            }
                            Repeater { model: det.n ? det.n.perk : []
                                Text { width: det.width; wrapMode: Text.WordWrap; text: "→ " + modelData + (det.n.service ? "  (service: needs tending)" : ""); color: pal.green; font.family: mono; font.pixelSize: 10; textFormat: Text.PlainText } }
                            Text { visible: !!det.n && det.n.status === "locked"; width: det.width; wrapMode: Text.WordWrap; color: pal.dim; font.family: mono; font.pixelSize: 10; textFormat: Text.PlainText
                                   text: det.n ? "locked — needs " + det.n.missing.join(", ") : "" }
                            Text { visible: !!det.n && det.n.status === "solved"; width: det.width; wrapMode: Text.WordWrap; color: pal.green; font.family: mono; font.pixelSize: 10; textFormat: Text.PlainText
                                   text: det.n && det.n.solved_day ? "solved on day " + det.n.solved_day + (det.n.perk_active === false ? " · LAPSED: tend this region" : "") : "" }
                            Item {
                                visible: !!det.n && det.n.status === "open"
                                width: det.width; height: 34
                                readonly property var is: det.n && det.n.issue_id !== null && det.n.issue_id !== undefined ? issueOf(card.r.id, det.n.issue_id) : null
                                Text { anchors.verticalCenter: parent.verticalCenter; color: pal.dim; font.family: mono; font.pixelSize: 10
                                       text: parent.is ? parent.is.progress + "/" + parent.is.required + " · +" + parent.is.my_per_turn + " a turn" + (parent.is.my_focus ? " ×2" : "") : "" }
                                Stepper { anchors.right: parent.right; color: pal.amber
                                          value: det.n ? turnsOf("TackleIssue", { region: card.r.id, issue: det.n.issue_id }) : 0
                                          onStep: function (d) { setTurns("TackleIssue", { region: card.r.id, issue: det.n.issue_id }, value + d) } }
                            }
                        }
                    }
                    // the tree as a graph: tiers top to bottom, a line from each issue to what it opens
                    Item {
                        id: tg
                        visible: !!parent.tree
                        readonly property var tree: parent.tree
                        readonly property var tiers: { var t = []; if (tree) for (var i = 0; i < tree.nodes.length; i++) if (t.indexOf(tree.nodes[i].tier) < 0) t.push(tree.nodes[i].tier); t.sort(); return t }
                        readonly property real colW: (width - 26) / 4
                        readonly property real rowH: 92
                        width: parent.width; height: tiers.length * rowH
                        // every row on the same 4-column grid, so the gaps between columns stay free for lines
                        function pos(n) {
                            var row = tiers.indexOf(n.tier), col = 0
                            for (var i = 0, c = 0; i < tree.nodes.length; i++) if (tree.nodes[i].tier === n.tier) { if (tree.nodes[i].key === n.key) col = c; c++ }
                            return { x: 26 + (col + 0.5) * colW, y: row * rowH + 25, row: row, col: col }
                        }
                        function channel(row) { return row * rowH + 84 }   // the gap under a row
                        Repeater {
                            model: tg.tiers
                            Text { x: 0; y: index * tg.rowH + 18; text: "T" + modelData; color: pal.dim; font.family: mono; font.pixelSize: 10; font.bold: true }
                        }
                        Canvas {
                            anchors.fill: parent
                            property var deps: [tg.tree, root.nodePick, tg.width, tg.height, card.visible]
                            onDepsChanged: requestPaint()
                            onPaint: {
                                var g = getContext("2d"); g.clearRect(0, 0, width, height)
                                if (!tg.tree) return
                                var ns = tg.tree.nodes, picked = pickedNode(card.r), e = 0
                                // right angles only: down from the issue, along the gap, down into what it opens;
                                // an edge that skips tiers turns down a gap between columns.
                                var hotList = []
                                for (var pass = 0; pass < 2; pass++)
                                for (var i = 0; i < ns.length; i++) {
                                    var to = ns[i], rk = to.requires_keys || []
                                    for (var j = 0; j < rk.length; j++) {
                                        var from = nodeByKey(card.r, rk[j]); if (!from) continue
                                        var hot = from.key === picked || to.key === picked
                                        if ((pass === 0) === hot) continue      // hot lines drawn last, on top
                                        var a = tg.pos(from), b = tg.pos(to), off = 0   // shared stretches merge into one track
                                        g.beginPath(); g.moveTo(a.x, a.y + 24)
                                        var y1 = tg.channel(a.row) + off
                                        g.lineTo(a.x, y1)
                                        if (b.row > a.row + 1) {
                                            var lane = 26 + (b.col + (b.x >= a.x ? 0 : 1)) * tg.colW + off
                                            g.lineTo(lane, y1)
                                            var y2 = tg.channel(b.row - 1) + off
                                            g.lineTo(lane, y2); g.lineTo(b.x, y2)
                                        } else g.lineTo(b.x, y1)
                                        g.lineTo(b.x, b.y - 24)
                                        g.strokeStyle = from.status === "solved" ? rgba(pal.green, hot ? 1 : 0.5) : rgba(pal.dim, hot ? 0.85 : 0.28)
                                        g.lineWidth = hot ? 2.5 : 1.5; g.stroke()
                                    }
                                }
                            }
                        }
                        Repeater {
                            model: tg.tree ? tg.tree.nodes : []
                            Item {
                                readonly property var n: modelData
                                readonly property var p: tg.pos(n)
                                readonly property color c: n.status === "solved" ? pal.green : n.status === "open" ? pal.amber : rgba(pal.dim, 0.6)
                                readonly property bool picked: pickedNode(card.r) === n.key
                                x: p.x - 40; y: p.y - 25; width: 80; height: 78
                                Rectangle { anchors.horizontalCenter: parent.horizontalCenter; width: 48; height: 48; radius: n.layer === "Keystone" ? 6 : 24
                                            color: n.status === "solved" ? "#0b2a10" : "#000"; border.color: parent.picked ? pal.text : parent.c; border.width: parent.picked ? 3 : n.status === "locked" ? 1 : 2 }
                                Canvas { anchors.horizontalCenter: parent.horizontalCenter; width: 48; height: 48
                                    property var deps: [parent.c, n.progress, n.status]
                                    onDepsChanged: requestPaint()
                                    onPaint: { var g = getContext("2d"); g.clearRect(0, 0, 48, 48); ic.draw(nodeIcon(n), g, 24, 24, 11, parent.c)
                                        if (n.status === "open" && n.progress) { g.beginPath(); g.arc(24, 24, 22, -Math.PI / 2, -Math.PI / 2 + Math.PI * 2 * Math.min(1, n.progress / n.required)); g.strokeStyle = pal.green; g.lineWidth = 3; g.stroke() } } }
                                Rectangle { visible: n.service; x: 56; y: 0; width: 13; height: 13; radius: 7; color: "#000"; border.color: pal.cyan
                                            Text { anchors.centerIn: parent; text: "s"; color: pal.cyan; font.pixelSize: 8; font.bold: true } }
                                Rectangle { visible: (n.needs_commons || []).length > 0 && n.status !== "solved"; x: 8; y: 30; width: 16; height: 16; radius: 3; color: "#000"; border.color: pal.cyan
                                            Canvas { anchors.fill: parent; onPaint: { var g = getContext("2d"); ic.draw((n.needs_commons[0] || "").toLowerCase(), g, 8, 8, 5, pal.cyan) } } }
                                Rectangle { readonly property int t: turnsOf("TackleIssue", { region: card.r.id, issue: n.issue_id })
                                            visible: t > 0; x: 10; y: -2; width: 18; height: 18; radius: 9; color: pal.amber
                                            Text { anchors.centerIn: parent; text: parent.t; color: "#000"; font.pixelSize: 9; font.bold: true } }
                                Rectangle { anchors.horizontalCenter: parent.horizontalCenter; y: 50; width: ttl.paintedWidth + 6; height: ttl.paintedHeight + 2; color: "#06080a" }
                                Text { id: ttl; y: 51; width: parent.width; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap; maximumLineCount: 2; elide: Text.ElideRight
                                       text: n.title; color: n.status === "locked" ? pal.dim : pal.text; font.family: mono; font.pixelSize: 8; textFormat: Text.PlainText }
                                MouseArea { anchors.fill: parent; onClicked: root.nodePick = n.key }
                            }
                        }
                    }
                    // no tree (older worlds): the plain list
                    Repeater {
                        model: card.r && !card.r.tree ? card.r.issues : []
                        Rectangle {
                            readonly property int t: turnsOf("TackleIssue", { region: card.r.id, issue: modelData.id })
                            width: cardCol.width; height: 60; radius: 6; color: pal.panel2; border.color: t > 0 ? pal.amber : pal.faint
                            Text { x: 10; y: 8; width: parent.width - 140; elide: Text.ElideRight; text: modelData.title; color: pal.text; font.family: mono; font.pixelSize: 12; font.bold: true; textFormat: Text.PlainText }
                            Text { x: 10; y: 30; text: modelData.progress + " / " + modelData.required; color: pal.dim; font.family: mono; font.pixelSize: 10 }
                            Stepper { x: parent.width - 124; y: 15; value: parent.t; color: pal.amber
                                      onStep: function (d) { setTurns("TackleIssue", { region: card.r.id, issue: modelData.id }, parent.t + d) } }
                        }
                    }
                }
                // ---- GROW
                Column {
                    visible: action === "grow" && !!card.r
                    width: parent.width; spacing: 10
                    Text { text: "GROW  ·  more people, more presence"; color: pal.green; font.family: mono; font.pixelSize: 11; font.letterSpacing: 1 }
                    Text { width: parent.width; wrapMode: Text.WordWrap; color: pal.dim; font.family: mono; font.pixelSize: 11
                           text: card.r && card.r.can_recruit ? "Each turn brings about " + (card.r.recruit_per_turn_x10 / 10) + " people here. It also draws the Concord's eye a little."
                                                             : "You can only grow where you are or next to it." }
                    Stepper { visible: card.r && card.r.can_recruit; value: card.r ? turnsOf("Recruit", { region: card.r.id }) : 0; color: pal.green
                              onStep: function (d) { setTurns("Recruit", { region: card.r.id }, value + d) } }
                }
                // ---- PUSH (campaign)
                Column {
                    visible: action === "push" && !!card.r
                    width: parent.width; spacing: 10
                    Text { text: "PUSH BACK  ·  direct action against a house"; color: pal.magenta; font.family: mono; font.pixelSize: 11; font.letterSpacing: 1 }
                    Repeater {
                        model: card.r ? 4 : 0
                        Row {
                            spacing: 10
                            Text { width: 100; anchors.verticalCenter: parent.verticalCenter; text: houses[index] + " " + Math.round(card.r.grip[index] / 10); color: houseCols[index]; font.family: mono; font.pixelSize: 12 }
                            Text { width: 110; anchors.verticalCenter: parent.verticalCenter; color: pal.dim; font.family: mono; font.pixelSize: 10
                                   text: me ? "−" + (me.campaign_per_turn[index].grip / 10) + " a turn" : "" }
                            Stepper { value: turnsOf("Campaign", { region: card.r.id, house: houses[index] }); color: houseCols[index]
                                      onStep: function (d) { setTurns("Campaign", { region: card.r.id, house: houses[index] }, value + d) } }
                        }
                    }
                }
                // ---- BUILD
                Column {
                    visible: action === "build" && !!card.r
                    width: parent.width; spacing: 10
                    Text { text: "BUILD  ·  commons the whole region shares"; color: pal.violet; font.family: mono; font.pixelSize: 11; font.letterSpacing: 1 }
                    Text { visible: !!card.r; width: parent.width; wrapMode: Text.WordWrap; color: pal.dim; font.family: mono; font.pixelSize: 10
                           text: card.r ? "A pledge costs 2 turns and " + card.r.pledge_cost.supplies + " supplies, " + card.r.pledge_cost.credit + " credit, " + card.r.pledge_cost.knowledge + " knowledge." : "" }
                    Repeater {
                        model: [{ k: "Mesh", i: "mesh", t: "lowers exposure, halves the Watch's reach" }, { k: "Ledger", i: "ledger", t: "the Creditors can't freeze credit here" },
                                { k: "Vault", i: "vault", t: "the Ministry can't take knowledge" }]
                        Rectangle {
                            readonly property var c: commonsOf(card.r, modelData.k)
                            readonly property bool planned: card.r ? findOrder("BuildCommons", { region: card.r.id, kind: modelData.k }) >= 0 : false
                            width: cardCol.width; height: 64; radius: 6; color: planned ? rgba(pal.violet, 0.12) : pal.panel2
                            border.color: planned ? pal.violet : pal.faint; border.width: 1
                            Canvas { x: 10; y: 10; width: 44; height: 44; onPaint: { var g = getContext("2d"); ic.draw(modelData.i, g, 22, 22, 13, pal.cyan) } }
                            Text { x: 64; y: 10; text: modelData.k + (c ? (c.built ? "  ✓ built" : "  " + c.pledges + "/" + c.needed + " pledges") : ""); color: pal.text; font.family: mono; font.pixelSize: 13; font.bold: true }
                            Text { x: 64; y: 32; width: parent.width - 150; wrapMode: Text.WordWrap; text: modelData.t; color: pal.dim; font.family: mono; font.pixelSize: 10 }
                            Rectangle {
                                visible: !(c && c.built)
                                anchors.right: parent.right; anchors.rightMargin: 10; anchors.verticalCenter: parent.verticalCenter
                                width: 74; height: 30; radius: 4; color: parent.planned ? pal.violet : "transparent"; border.color: pal.violet
                                Text { anchors.centerIn: parent; text: parent.parent.planned ? "PLEDGED" : "PLEDGE"; color: parent.parent.planned ? "#000" : pal.violet; font.family: mono; font.pixelSize: 10; font.bold: true }
                                MouseArea { anchors.fill: parent; onClicked: toggleBuild(card.r.id, modelData.k) }
                            }
                        }
                    }
                }
                // ---- PRODUCE
                Column {
                    visible: action === "produce" && !!me
                    width: parent.width; spacing: 10
                    Text { text: "PRODUCE  ·  food, credit, knowledge"; color: pal.cyan; font.family: mono; font.pixelSize: 11; font.letterSpacing: 1 }
                    Text { width: parent.width; wrapMode: Text.WordWrap; color: pal.dim; font.family: mono; font.pixelSize: 11
                           text: me ? "Each turn: +" + me.yield.supplies + " supplies, +" + me.yield.credit + " credit, +" + me.yield.knowledge + " knowledge. You eat " + me.upkeep + " a day (" + me.days_food + " days of food left)." : "" }
                    Stepper { value: turnsOf("Produce", {}); color: pal.cyan
                              onStep: function (d) { setTurns("Produce", {}, value + d) } }
                }
                // what the core says about the plan
                Repeater {
                    model: (snap.check || []).slice(0, 3)
                    Text { width: cardCol.width; wrapMode: Text.WordWrap; text: "⚠ " + modelData; color: pal.amber; font.family: mono; font.pixelSize: 10; textFormat: Text.PlainText }
                }
            }
        }
    }
    function outcomeText(o) {
        var a = view ? view.accord : null
        var mine = a && a.authors_now && a.authors_now.length && me && a.authors_now[0].id === me.id
        if (o.Accord) return "The Accord is signed on day " + o.Accord.day + ". The Concord's houses lost their grip on " + (a ? a.freed : "") + " districts and couldn't take them back." + (mine ? "\n\nYour community led the way." : "")
        if (o.ConcordHolds) return "Day " + o.ConcordHolds.day + ": the Concord still holds the city. " + (a ? a.freed + " of the " + a.need + " districts needed were free." : "") + "\n\nAnother night, another try."
        return JSON.stringify(o)
    }
    // The tree: which node the card shows (picked, else the first open one with your turns, else the first open)
    property string nodePick: ""
    onSelChanged: nodePick = ""
    function nodeByKey(r, key) { if (!r || !r.tree) return null; for (var i = 0; i < r.tree.nodes.length; i++) if (r.tree.nodes[i].key === key) return r.tree.nodes[i]; return null }
    function pickedNode(r) {
        if (!r || !r.tree) return ""
        if (nodePick && nodeByKey(r, nodePick)) return nodePick
        var ns = r.tree.nodes, open = ""
        for (var i = 0; i < ns.length; i++) if (ns[i].status === "open") {
            if (turnsOf("TackleIssue", { region: r.id, issue: ns[i].issue_id }) > 0) return ns[i].key
            if (!open) open = ns[i].key
        }
        return open || (ns.length ? ns[0].key : "")
    }
    // What each issue icon means (the legend; nodeIcon picks one from the issue's effect).
    readonly property var iconMeanings: [
        { i: "turns", c: "#39ff14", t: "free time", d: "+1 turn a day for you or everyone living there" },
        { i: "supplies", c: "#39ff14", t: "food", d: "people there eat less" },
        { i: "produce", c: "#39ff14", t: "production", d: "more from every PRODUCE turn" },
        { i: "shield", c: "#39ff14", t: "safety", d: "fewer raids" },
        { i: "grow", c: "#39ff14", t: "growth", d: "GROW brings more people" },
        { i: "free", c: "#39ff14", t: "pressure", d: "grip falls faster, PUSH hits harder" },
        { i: "credit", c: "#39ff14", t: "money", d: "better trade, more credit" },
        { i: "knowledge", c: "#39ff14", t: "knowledge", d: "more knowledge" },
        { i: "build", c: "#39ff14", t: "commons", d: "pledges cost less" },
        { i: "mesh", c: "#39ff14", t: "momentum", d: "all issue work here goes faster" }
    ]
    function meaningOf(icon) { for (var i = 0; i < iconMeanings.length; i++) if (iconMeanings[i].i === icon) return iconMeanings[i]; return null }
    property bool legend: false
    // An icon for a tree node from what it does (until each issue gets its own art).
    function nodeIcon(n) {
        var p = (n.perk || []).join(" ").toLowerCase()
        if (p.indexOf("turn") >= 0) return "turns"
        if (p.indexOf("food") >= 0 || p.indexOf("upkeep") >= 0) return "supplies"
        if (p.indexOf("per produce") >= 0) return "produce"
        if (p.indexOf("raid") >= 0) return "shield"
        if (p.indexOf("recruit") >= 0) return "grow"
        if (p.indexOf("campaign") >= 0 || p.indexOf("grip") >= 0) return "free"
        if (p.indexOf("trade") >= 0 || p.indexOf("credit") >= 0) return "credit"
        if (p.indexOf("knowledge") >= 0) return "knowledge"
        if (p.indexOf("commons") >= 0 || p.indexOf("pledge") >= 0) return "build"
        if (p.indexOf("progress") >= 0) return "mesh"
        return "issue"
    }
    function commonsOf(r, kind) { if (!r) return null; for (var i = 0; i < r.commons.length; i++) if (r.commons[i].kind === kind) return r.commons[i]; return null }

    component Stepper: Row {
        id: st
        property int value: 0
        property color color: "#39ff14"
        signal step(int d)
        spacing: 6
        Rectangle { width: 30; height: 30; radius: 4; color: "transparent"; border.color: st.color
                    Text { anchors.centerIn: parent; text: "−"; color: st.color; font.pixelSize: 18; font.bold: true }
                    MouseArea { anchors.fill: parent; onClicked: st.step(-1) } }
        Text { width: 36; horizontalAlignment: Text.AlignHCenter; anchors.verticalCenter: parent.verticalCenter
               text: st.value + "t"; color: st.value > 0 ? st.color : pal.dim; font.family: mono; font.pixelSize: 15; font.bold: true }
        Rectangle { width: 30; height: 30; radius: 4; color: "transparent"; border.color: st.color
                    Text { anchors.centerIn: parent; text: "+"; color: st.color; font.pixelSize: 18; font.bold: true }
                    MouseArea { anchors.fill: parent; onClicked: st.step(1) } }
    }

    // ================================================================ playback overlay
    Repeater {
        model: replay ? replayEvents : []
        Rectangle {
            z: 7
            visible: index <= replayStep
            readonly property var r: region(modelData.region)
            x: hx(r) - width / 2; y: hy(r) - hs * 0.28
            height: 30; width: Math.min(hs * 1.66, lbl.implicitWidth + 44); radius: 15
            color: "#000"; border.color: modelData.color; border.width: index === replayStep ? 3 : 2
            opacity: index === replayStep ? 1 : 0.8
            Canvas { x: 6; y: 3; width: 26; height: 26; onPaint: { var g = getContext("2d"); ic.draw(modelData.icon, g, 13, 13, 8, modelData.color) } }
            Text { id: lbl; x: 34; width: parent.width - 40; elide: Text.ElideRight; anchors.verticalCenter: parent.verticalCenter; text: modelData.label; color: modelData.color
                   font.family: mono; font.pixelSize: 11; font.bold: true; textFormat: Text.PlainText }
        }
    }
    Rectangle {
        visible: replay
        z: 8
        anchors.horizontalCenter: parent.horizontalCenter; y: parent.height - 110; width: Math.min(parent.width - 80, 760); height: 86; radius: 10
        color: rgba(pal.panel, 0.96); border.color: pal.green; border.width: 2
        readonly property var cur: replayStep >= 0 && replayStep < replayEvents.length ? replayEvents[replayStep] : null
        Text { anchors.horizontalCenter: parent.horizontalCenter; y: 10
               text: view ? "DAY " + (view.day - 1) + " OPENED" : ""; color: pal.green; font.family: mono; font.pixelSize: 18; font.bold: true; font.letterSpacing: 3 }
        Text { x: 20; y: 40; width: parent.width - 40; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap; maximumLineCount: 2; elide: Text.ElideRight
               text: parent.cur ? parent.cur.text : (replayEvents.length ? "" : "A quiet day.")
               color: pal.text; font.family: mono; font.pixelSize: 11; textFormat: Text.PlainText }
        Text { anchors.right: parent.right; anchors.rightMargin: 12; anchors.bottom: parent.bottom; anchors.bottomMargin: 6
               text: "CONTINUE ›  (space)"; color: pal.green; font.family: mono; font.pixelSize: 10; font.bold: true }
        MouseArea { anchors.fill: parent; onClicked: endReplay() }
    }

    // ================================================================ legend
    Rectangle {
        visible: legend
        z: 11
        anchors.centerIn: parent; width: Math.min(parent.width - 60, 1040); height: Math.min(parent.height - 100, 700); radius: 12
        color: rgba(pal.panel, 0.98); border.color: pal.cyan; border.width: 2
        MouseArea { anchors.fill: parent }
        Text { x: 28; y: 20; text: "WHAT THE ICONS MEAN"; color: pal.cyan; font.family: mono; font.pixelSize: 18; font.bold: true; font.letterSpacing: 3 }
        Text { anchors.right: parent.right; anchors.rightMargin: 22; y: 16; text: "×"; color: pal.dim; font.pixelSize: 26
               MouseArea { anchors.fill: parent; anchors.margins: -8; onClicked: legend = false } }
        Row {
            x: 28; y: 64; spacing: 40
            // left: the issues
            Column {
                width: 470; spacing: 8
                Text { text: "ISSUES — the icon is what solving it gives"; color: pal.amber; font.family: mono; font.pixelSize: 11; font.letterSpacing: 1 }
                Repeater {
                    model: iconMeanings
                    Row {
                        spacing: 10
                        Rectangle { width: 34; height: 34; radius: 17; color: "#000"; border.color: pal.green; border.width: 2
                                    Canvas { anchors.fill: parent; onPaint: { var g = getContext("2d"); ic.draw(modelData.i, g, 17, 17, 9, pal.green) } } }
                        Column { anchors.verticalCenter: parent.verticalCenter
                            Text { text: modelData.t; color: pal.text; font.family: mono; font.pixelSize: 12; font.bold: true }
                            Text { text: modelData.d; color: pal.dim; font.family: mono; font.pixelSize: 10 } }
                    }
                }
            }
            // right: states and the map
            Column {
                width: 470; spacing: 8
                Text { text: "IN THE TREE"; color: pal.amber; font.family: mono; font.pixelSize: 11; font.letterSpacing: 1 }
                Repeater {
                    model: [{ c: "#39ff14", fill: true, t: "solved", d: "its effect works now" },
                            { c: "#ffb300", ring: true, t: "open", d: "you can work on it; the green ring is progress" },
                            { c: "#93ad9b", t: "locked", d: "solve what leads to it first" },
                            { c: "#e8ffe8", sq: true, t: "keystone", d: "a region's crowning issue (square)" }]
                    Row {
                        spacing: 10
                        Rectangle { width: 34; height: 34; radius: modelData.sq ? 5 : 17; color: modelData.fill ? "#0b2a10" : "#000"; border.color: modelData.c; border.width: 2
                                    Canvas { anchors.fill: parent; onPaint: { var g = getContext("2d"); ic.draw("issue", g, 17, 17, 8, modelData.c)
                                             if (modelData.ring) { g.beginPath(); g.arc(17, 17, 15, -Math.PI / 2, Math.PI * 0.6); g.strokeStyle = "#39ff14"; g.lineWidth = 3; g.stroke() } } } }
                        Column { anchors.verticalCenter: parent.verticalCenter
                            Text { text: modelData.t; color: pal.text; font.family: mono; font.pixelSize: 12; font.bold: true }
                            Text { text: modelData.d; color: pal.dim; font.family: mono; font.pixelSize: 10 } }
                    }
                }
                Text { width: 470; wrapMode: Text.WordWrap; color: pal.dim; font.family: mono; font.pixelSize: 10
                       text: "Lines: solving the upper issue opens the lower one (green once it's solved).  s = a service: it keeps working only while the region is tended (2 turns every 4 days, from anyone there).  A small square on an issue = it needs that commons built here." }
                Item { width: 1; height: 6 }
                Text { text: "ON THE MAP"; color: pal.amber; font.family: mono; font.pixelSize: 11; font.letterSpacing: 1 }
                Repeater {
                    model: [{ i: "issue", c: "#ffb300", t: "open issues", d: "how many you can work on there" },
                            { i: "mesh", c: "#00e5ff", t: "Mesh · Ledger · Vault", d: "commons built there (dim: being pledged)" },
                            { i: "eye", c: "#ff3355", t: "crackdown", d: "the Concord strikes here today: PUSH to blunt it" },
                            { i: "people", c: "#39ff14", t: "◆ you · letters = others", d: "the bigger the token, the stronger the presence" },
                            { i: "free", c: "#39ff14", t: "colour · bar", d: "colour = the house holding it most; the bar = grip left above the free line" }]
                    Row {
                        spacing: 10
                        Canvas { width: 34; height: 34; onPaint: { var g = getContext("2d"); ic.draw(modelData.i, g, 17, 17, 9, modelData.c) } }
                        Column { anchors.verticalCenter: parent.verticalCenter
                            Text { text: modelData.t; color: pal.text; font.family: mono; font.pixelSize: 12; font.bold: true }
                            Text { text: modelData.d; color: pal.dim; font.family: mono; font.pixelSize: 10 } }
                    }
                }
            }
        }
        Text { anchors.horizontalCenter: parent.horizontalCenter; anchors.bottom: parent.bottom; anchors.bottomMargin: 12
               text: "? or H opens this · Esc closes"; color: pal.dim; font.family: mono; font.pixelSize: 10 }
    }

    // ================================================================ core too old / not loaded
    Rectangle {
        visible: snap.mode === "oldcore"
        z: 9
        anchors.centerIn: parent; width: 640; height: 260; radius: 12
        color: rgba(pal.panel, 0.97); border.color: pal.amber; border.width: 2
        Column {
            anchors.centerIn: parent; width: parent.width - 80; spacing: 14
            Text { anchors.horizontalCenter: parent.horizontalCenter; text: "UPDATE UNDERGROWTH CORE"; color: pal.amber; font.family: mono; font.pixelSize: 22; font.bold: true; font.letterSpacing: 3 }
            Text { width: parent.width; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap; color: pal.text; font.family: mono; font.pixelSize: 13
                   text: "The quick game needs Undergrowth Core 0.9.16 or newer, and the one installed doesn't answer.\n\nOpen Package Manager, search \"Undergrowth Core\" and press UPGRADE. This screen starts the game by itself once the new core is running." }
        }
    }

    // ================================================================ no game / game over
    Rectangle {
        visible: snap.mode === "none" || (view && !!view.outcome && !replay)
        z: 9
        anchors.centerIn: parent; width: 620; height: 330; radius: 12
        color: rgba(pal.panel, 0.97); border.color: pal.green; border.width: 2
        Column {
            anchors.centerIn: parent; width: parent.width - 80; spacing: 16
            Text { anchors.horizontalCenter: parent.horizontalCenter; text: view && view.outcome ? (view.outcome.Accord ? "THE ACCORD" : "THE CONCORD HOLDS") : "A QUICK GAME"
                   color: pal.green; font.family: mono; font.pixelSize: 26; font.bold: true; font.letterSpacing: 4 }
            Text { width: parent.width; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap; color: pal.text; font.family: mono; font.pixelSize: 13
                   textFormat: Text.PlainText
                   text: view && view.outcome ? outcomeText(view.outcome)
                         : "Fourteen days. Nineteen districts under the Concord's four houses. You and six other communities build a parallel society: solve local issues, grow, push back. Free eight districts and hold them for two days, and the Accord is yours.\n\nNo clock: the day opens when you seal it." }
            Rectangle {
                anchors.horizontalCenter: parent.horizontalCenter
                width: 260; height: 54; radius: 8; color: ngMa.containsMouse ? rgba(pal.green, 0.3) : rgba(pal.green, 0.16); border.color: pal.green; border.width: 2
                Text { anchors.centerIn: parent; text: view && view.outcome ? "PLAY AGAIN" : "START"; color: pal.green; font.family: mono; font.pixelSize: 18; font.bold: true; font.letterSpacing: 3 }
                MouseArea { id: ngMa; anchors.fill: parent; hoverEnabled: true; onClicked: newGame() }
            }
        }
    }
    Rectangle {
        visible: root.toast !== ""
        z: 10
        anchors.horizontalCenter: parent.horizontalCenter; y: 76; height: 34; width: tt.implicitWidth + 40; radius: 6
        color: "#000"; border.color: pal.amber
        Text { id: tt; anchors.centerIn: parent; text: root.toast; color: pal.amber; font.family: mono; font.pixelSize: 12; textFormat: Text.PlainText }
    }

    // ================================================================ icons
    QtObject {
        id: ic
        function stroke(ctx, color, w) { ctx.strokeStyle = color; ctx.lineWidth = w; ctx.lineCap = "round"; ctx.lineJoin = "round" }

        function people(ctx, x, y, s, c) {
            stroke(ctx, c, Math.max(1.5, s / 6))
            ctx.beginPath(); ctx.arc(x, y - s * 0.45, s * 0.28, 0, Math.PI * 2); ctx.stroke()
            ctx.beginPath(); ctx.arc(x, y + s * 0.75, s * 0.62, Math.PI * 1.05, Math.PI * 1.95); ctx.stroke()
        }
        function supplies(ctx, x, y, s, c) { // a sheaf of grain
            stroke(ctx, c, Math.max(1.5, s / 6))
            ctx.beginPath(); ctx.moveTo(x, y + s); ctx.lineTo(x, y - s * 0.2); ctx.stroke()
            for (var i = 0; i < 3; i++) {
                var yy = y - s * 0.15 - i * s * 0.32
                ctx.beginPath(); ctx.moveTo(x, yy); ctx.quadraticCurveTo(x - s * 0.5, yy - s * 0.1, x - s * 0.55, yy - s * 0.45); ctx.stroke()
                ctx.beginPath(); ctx.moveTo(x, yy); ctx.quadraticCurveTo(x + s * 0.5, yy - s * 0.1, x + s * 0.55, yy - s * 0.45); ctx.stroke()
            }
        }
        function credit(ctx, x, y, s, c) { // a coin with a slot
            stroke(ctx, c, Math.max(1.5, s / 6))
            ctx.beginPath(); ctx.arc(x, y, s * 0.8, 0, Math.PI * 2); ctx.stroke()
            ctx.beginPath(); ctx.moveTo(x - s * 0.35, y); ctx.lineTo(x + s * 0.35, y); ctx.stroke()
        }
        function knowledge(ctx, x, y, s, c) { // an open book
            stroke(ctx, c, Math.max(1.5, s / 6))
            ctx.beginPath(); ctx.moveTo(x, y - s * 0.55); ctx.quadraticCurveTo(x - s * 0.5, y - s * 0.85, x - s, y - s * 0.6)
            ctx.lineTo(x - s, y + s * 0.6); ctx.quadraticCurveTo(x - s * 0.5, y + s * 0.35, x, y + s * 0.65); ctx.lineTo(x, y - s * 0.55)
            ctx.quadraticCurveTo(x + s * 0.5, y - s * 0.85, x + s, y - s * 0.6); ctx.lineTo(x + s, y + s * 0.6)
            ctx.quadraticCurveTo(x + s * 0.5, y + s * 0.35, x, y + s * 0.65); ctx.stroke()
        }
        function turns(ctx, x, y, s, c) { // an hourglass
            stroke(ctx, c, Math.max(1.5, s / 6))
            ctx.beginPath(); ctx.moveTo(x - s * 0.6, y - s); ctx.lineTo(x + s * 0.6, y - s); ctx.lineTo(x - s * 0.6, y + s)
            ctx.lineTo(x + s * 0.6, y + s); ctx.closePath(); ctx.stroke()
        }
        function grow(ctx, x, y, s, c) { // a sprout
            stroke(ctx, c, Math.max(1.5, s / 6))
            ctx.beginPath(); ctx.moveTo(x, y + s); ctx.lineTo(x, y - s * 0.1); ctx.stroke()
            ctx.beginPath(); ctx.moveTo(x, y - s * 0.1); ctx.quadraticCurveTo(x - s * 0.9, y - s * 0.2, x - s * 0.8, y - s * 0.9)
            ctx.quadraticCurveTo(x - s * 0.1, y - s * 0.8, x, y - s * 0.1); ctx.stroke()
            ctx.beginPath(); ctx.moveTo(x, y + s * 0.25); ctx.quadraticCurveTo(x + s * 0.8, y + s * 0.15, x + s * 0.75, y - s * 0.45)
            ctx.quadraticCurveTo(x + s * 0.1, y - s * 0.4, x, y + s * 0.25); ctx.stroke()
        }
        function issue(ctx, x, y, s, c) { // a raised fist, simplified: a hand-drawn flag on a pole
            stroke(ctx, c, Math.max(1.5, s / 6))
            ctx.beginPath(); ctx.moveTo(x - s * 0.6, y + s); ctx.lineTo(x - s * 0.6, y - s); ctx.stroke()
            ctx.beginPath(); ctx.moveTo(x - s * 0.6, y - s); ctx.quadraticCurveTo(x, y - s * 1.2, x + s * 0.8, y - s * 0.8)
            ctx.lineTo(x + s * 0.8, y - s * 0.05); ctx.quadraticCurveTo(x, y - s * 0.4, x - s * 0.6, y - s * 0.2); ctx.stroke()
        }
        function produce(ctx, x, y, s, c) { // a hammer
            stroke(ctx, c, Math.max(1.5, s / 6))
            ctx.beginPath(); ctx.moveTo(x - s * 0.7, y + s * 0.9); ctx.lineTo(x + s * 0.25, y - s * 0.05); ctx.stroke()
            ctx.beginPath(); ctx.moveTo(x - s * 0.1, y - s * 0.75); ctx.lineTo(x + s * 0.45, y - s * 0.95); ctx.lineTo(x + s * 0.95, y - s * 0.45)
            ctx.lineTo(x + s * 0.75, y + s * 0.1); ctx.closePath(); ctx.stroke()
        }
        function tend(ctx, x, y, s, c) { // a wrench-like loop: a circle with a gap and an arrow
            stroke(ctx, c, Math.max(1.5, s / 6))
            ctx.beginPath(); ctx.arc(x, y, s * 0.75, Math.PI * 0.2, Math.PI * 1.8); ctx.stroke()
            var ax = x + s * 0.75 * Math.cos(Math.PI * 0.2), ay = y + s * 0.75 * Math.sin(Math.PI * 0.2)
            ctx.beginPath(); ctx.moveTo(ax - s * 0.45, ay); ctx.lineTo(ax, ay); ctx.lineTo(ax, ay - s * 0.45); ctx.stroke()
        }
        function shield(ctx, x, y, s, c) { // defend
            stroke(ctx, c, Math.max(1.5, s / 6))
            ctx.beginPath(); ctx.moveTo(x, y - s); ctx.lineTo(x + s * 0.8, y - s * 0.6); ctx.quadraticCurveTo(x + s * 0.8, y + s * 0.5, x, y + s)
            ctx.quadraticCurveTo(x - s * 0.8, y + s * 0.5, x - s * 0.8, y - s * 0.6); ctx.closePath(); ctx.stroke()
        }
        function build(ctx, x, y, s, c) { // a house with a roof
            stroke(ctx, c, Math.max(1.5, s / 6))
            ctx.beginPath(); ctx.moveTo(x - s, y - s * 0.05); ctx.lineTo(x, y - s * 0.95); ctx.lineTo(x + s, y - s * 0.05); ctx.stroke()
            ctx.beginPath(); ctx.moveTo(x - s * 0.7, y - s * 0.3); ctx.lineTo(x - s * 0.7, y + s * 0.85); ctx.lineTo(x + s * 0.7, y + s * 0.85)
            ctx.lineTo(x + s * 0.7, y - s * 0.3); ctx.stroke()
            ctx.beginPath(); ctx.rect(x - s * 0.2, y + s * 0.3, s * 0.4, s * 0.55); ctx.stroke()
        }
        function mesh(ctx, x, y, s, c) { // three linked nodes
            stroke(ctx, c, Math.max(1.5, s / 6))
            var p = [[x, y - s * 0.8], [x - s * 0.8, y + s * 0.6], [x + s * 0.8, y + s * 0.6]]
            ctx.beginPath(); ctx.moveTo(p[0][0], p[0][1]); ctx.lineTo(p[1][0], p[1][1]); ctx.lineTo(p[2][0], p[2][1]); ctx.closePath(); ctx.stroke()
            for (var i = 0; i < 3; i++) { ctx.beginPath(); ctx.arc(p[i][0], p[i][1], s * 0.25, 0, Math.PI * 2); ctx.fillStyle = "#000"; ctx.fill(); ctx.stroke() }
        }
        function ledger(ctx, x, y, s, c) { // a page with ruled lines
            stroke(ctx, c, Math.max(1.5, s / 6))
            ctx.beginPath(); ctx.rect(x - s * 0.7, y - s, s * 1.4, s * 2); ctx.stroke()
            for (var i = 0; i < 3; i++) { ctx.beginPath(); ctx.moveTo(x - s * 0.4, y - s * 0.45 + i * s * 0.45); ctx.lineTo(x + s * 0.4, y - s * 0.45 + i * s * 0.45); ctx.stroke() }
        }
        function vault(ctx, x, y, s, c) { // a safe door with a dial
            stroke(ctx, c, Math.max(1.5, s / 6))
            ctx.beginPath(); ctx.rect(x - s * 0.9, y - s * 0.8, s * 1.8, s * 1.6); ctx.stroke()
            ctx.beginPath(); ctx.arc(x, y, s * 0.4, 0, Math.PI * 2); ctx.stroke()
            ctx.beginPath(); ctx.moveTo(x, y); ctx.lineTo(x + s * 0.3, y - s * 0.25); ctx.stroke()
        }
        function raid(ctx, x, y, s, c) { // a lightning bolt
            stroke(ctx, c, Math.max(1.5, s / 6))
            ctx.beginPath(); ctx.moveTo(x + s * 0.2, y - s); ctx.lineTo(x - s * 0.5, y + s * 0.1); ctx.lineTo(x + s * 0.05, y + s * 0.1)
            ctx.lineTo(x - s * 0.25, y + s); ctx.lineTo(x + s * 0.55, y - s * 0.2); ctx.lineTo(x, y - s * 0.2); ctx.closePath(); ctx.stroke()
        }
        function eye(ctx, x, y, s, c) { // the Concord's watch
            stroke(ctx, c, Math.max(1.5, s / 6))
            ctx.beginPath(); ctx.moveTo(x - s, y); ctx.quadraticCurveTo(x, y - s, x + s, y); ctx.quadraticCurveTo(x, y + s, x - s, y); ctx.stroke()
            ctx.beginPath(); ctx.arc(x, y, s * 0.3, 0, Math.PI * 2); ctx.stroke()
        }
        function free(ctx, x, y, s, c) { // a broken chain link
            stroke(ctx, c, Math.max(1.5, s / 6))
            ctx.beginPath(); ctx.arc(x - s * 0.45, y + s * 0.1, s * 0.4, Math.PI * 0.35, Math.PI * 1.75); ctx.stroke()
            ctx.beginPath(); ctx.arc(x + s * 0.45, y - s * 0.1, s * 0.4, Math.PI * 1.35, Math.PI * 0.75); ctx.stroke()
        }

        function draw(name, ctx, x, y, s, c) { var f = ic[name]; if (typeof f === "function") f(ctx, x, y, s, c) }
    }
}
