// Undergrowth Quick — Basecamp view (ADR-0048): a short solo game on a hex map.
//
// Pure QML, no backend: every call goes to undergrowth_core (quick_* methods), which returns
// the quick game's snapshot. The map is the screen: click a district and it opens up (people
// moving, what's built, its issues), act on the card beside it, SEAL (twice) and the day opens
// and plays back on the map. Everything that changes animates.
// Performance: the hex map and the district are GPU shapes and plain items that stay alive
// between snapshots (index models), so a click only updates bindings; your own edits show at
// once and reach the core shortly after.
// Every Text shows plain text only (names must never render as markup).

import QtQuick
import QtQuick.Shapes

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
    readonly property bool playing: snap.mode === "practice" && !!view && !view.outcome
    property int sel: -1               // the open district
    readonly property bool districtOpen: sel >= 0 && !replay && !!view
    property string cardTab: "issues"  // issues | recruit | push | build | tree
    property string commonsKind: ""    // the commons card (Mesh / Ledger / Vault) in the open district
    property string issueKey: ""       // the big issue card (a tree node key in the open district)
    property string drawer: ""         // "" | profile | chronicle | communities
    property bool legend: false
    property var plan: []              // pending orders (your edits; mirrors snap.pending once sent)
    property bool busy: false
    property bool sealArmed: false
    property string toast: ""
    property bool replay: false
    property var replayEvents: []
    property int replayStep: -1

    function rgba(c, a) { var q = Qt.color(c); return Qt.rgba(q.r, q.g, q.b, a) }

    // ---------------------------------------------------------------- the core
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
        if (!root.planDirty) root.plan = (o.pending || []).slice()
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
    // tries say what to do (an older core answers nothing).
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

    function newGame() { act("quick_new", [JSON.stringify({ hex: 2, days: 14, communities: 7 })], function () { root.sel = -1; root.drawer = "" }) }
    // SEAL twice (or space twice): the first press arms it for a few seconds.
    function seal() {
        if (!playing || busy) return
        if (!sealArmed) { sealArmed = true; sealDisarm.restart(); return }
        sealArmed = false
        doSeal()
    }
    Timer { id: sealDisarm; interval: 6000; onTriggered: root.sealArmed = false }
    function doSeal() {
        if (root.planDirty || planTimer.running) {
            planTimer.stop(); root.busy = true
            callVia("quick_orders", [JSON.stringify(root.plan)], function () { root.busy = false; root.planDirty = false; doSeal() })
            return
        }
        var day = view.day
        act("quick_end", [], function (o) {
            var c = (o.chronicle || [])[0]
            root.sel = -1; root.issueKey = ""
            if (c && c.day === day) startReplay(c)
        })
    }

    // ---------------------------------------------------------------- orders
    function kindOf(o) { for (var k in o) return k; return "" }
    function cost(o) { var k = kindOf(o), b = o[k]; return k === "BuildCommons" ? 3 : (k === "Trade" || k === "Send" || k === "Swap") ? 1 : (b.turns || 0) }
    function usedTurns() { var t = 0; for (var i = 0; i < plan.length; i++) t += cost(plan[i]); return t }
    function turnsLeft() { return me ? me.turns - usedTurns() : 0 }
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
        turns = Math.max(0, Math.min(Math.round(turns), have + turnsLeft()))
        if (turns === have) return
        if (i >= 0) p.splice(i, 1)
        if (turns > 0) {
            var b = {}; for (var f in body) b[f] = body[f]; b.turns = turns
            if (kind === "TackleIssue") b.knowledge = 0
            var o = {}; o[kind] = b
            p.splice(i < 0 ? p.length : i, 0, o)
        }
        sendPlan(p)
    }
    function maxFor(kind, body) { return turnsOf(kind, body) + turnsLeft() }
    function toggleBuild(region, kind) {
        var p = plan.slice(), i = findOrder("BuildCommons", { region: region, kind: kind })
        if (i >= 0) p.splice(i, 1)
        else if (turnsLeft() >= 3) p.push({ BuildCommons: { region: region, kind: kind } })
        else { say("A pledge takes 3 turns."); return }
        sendPlan(p)
    }
    function removeOrder(i) { var p = plan.slice(); p.splice(i, 1); sendPlan(p) }
    // Edits change the plan at once; the core gets the latest plan shortly after.
    property bool planDirty: false
    function sendPlan(p) { root.plan = p; root.planDirty = true; root.sealArmed = false; planTimer.restart() }
    Timer {
        id: planTimer; interval: 300
        onTriggered: {
            if (root.busy) { restart(); return }
            var sent = JSON.stringify(root.plan)
            root.busy = true
            callVia("quick_orders", [sent], function (raw) {
                root.busy = false
                var o = parse(raw)
                if (!o) { root.say("No answer from the game core — is undergrowth_core loaded?"); return }
                if (o.ok === false) { root.say(o.error || "That didn't work."); root.planDirty = false; act("quick_snapshot", []); return }
                if (JSON.stringify(root.plan) === sent) root.planDirty = false
                root.apply(o)
            })
        }
    }
    function orderIcon(o) {
        var k = kindOf(o)
        if (k === "Craft" || k === "Send") return partIcon(o[k].part.toLowerCase())
        if (k === "Swap") return partIcon(o[k].get.toLowerCase())
        return k === "Keep" ? "tend" : k === "TackleIssue" ? "issue" : k === "Recruit" ? "grow" : k === "Produce" ? "produce" : k === "Campaign" ? "shield" : k === "BuildCommons" ? "build" : "turns"
    }
    function orderColor(o) {
        var k = kindOf(o)
        if (k === "Craft" || k === "Send" || k === "Swap") return "#ffd27a"
        return k === "Keep" ? pal.cyan : k === "TackleIssue" ? pal.amber : k === "Recruit" ? pal.green : k === "Produce" ? pal.cyan : k === "Campaign" ? pal.magenta : pal.violet
    }
    function orderTitle(o) {
        var k = kindOf(o), b = o[k]
        if (k === "TackleIssue") { var is = issueOf(b.region, b.issue); return is ? is.title : "issue" }
        if (k === "Craft") return "make " + Math.floor(b.turns / craftCost(b.part.toLowerCase())) + " " + b.part.toLowerCase()
        if (k === "Send") return "send " + b.count + " " + b.part.toLowerCase()
        if (k === "Swap") return "swap " + b.give.toLowerCase() + "→" + b.get.toLowerCase()
        return k === "Keep" ? "tend" : k === "Recruit" ? "recruit" : k === "Produce" ? "produce" : k === "Campaign" ? "push back " + b.house : k === "BuildCommons" ? "pledge " + b.kind : k === "Trade" ? "trade" : k
    }
    function orderWhere(o) {
        var k = kindOf(o), b = o[k]
        return (b.region !== undefined && region(b.region) ? region(b.region).name : "home") + " · " + cost(o) + "t"
    }

    // ---------------------------------------------------------------- the world
    function region(id) { return view && id >= 0 && id < view.regions.length ? view.regions[id] : null }
    function issueOf(rid, iid) { var r = region(rid); if (!r) return null; for (var i = 0; i < r.issues.length; i++) if (r.issues[i].id === iid) return r.issues[i]; return null }
    function topHouse(r) { var b = 0; for (var i = 1; i < 4; i++) if (r.grip[i] > r.grip[b]) b = i; return b }
    function hexColor(r) { return r.freed ? pal.green : houseCols[topHouse(r)] }
    function threshold() { return view && view.accord ? view.accord.threshold : 350 }
    // 0..1: how hard the Concord holds it (free line → 0, 900 → 1)
    function hold(r) { return Math.max(0, Math.min(1, (r.avg_grip - threshold()) / (900 - threshold()))) }
    function commColor(c) { return c.me ? pal.green : otherCols[c.id % otherCols.length] }
    function commById(id) { if (!view) return null; for (var i = 0; i < view.communities.length; i++) if (view.communities[i].id === id) return view.communities[i]; return null }
    function myInfluence(r) { for (var i = 0; i < r.influence.length; i++) if (r.influence[i].me) return r.influence[i].value; return 0 }
    function crackdownAt(rid) {
        if (!view) return null
        var cs = view.crackdowns || []
        for (var i = 0; i < cs.length; i++) if (cs[i].region === rid) return cs[i]
        if (view.crackdown && view.crackdown.region === rid) return view.crackdown
        return null
    }
    // ---- parts (quick games): Tools, Signal, Plans, Funds
    readonly property var parts: snap.parts || null
    readonly property var partCols: ({ tools: "#ffd27a", signal: "#00e5ff", plans: "#c8a2ff", funds: "#ffb300" })
    function partIcon(p) { return p === "tools" ? "produce" : p === "funds" ? "credit" : p }
    function held(p) { return parts && parts.held ? (parts.held[p] || 0) : 0 }
    function partsOf(rid) { return parts && parts.regions ? parts.regions[rid] : null }
    function siteOf(rid, kind) { var pr = partsOf(rid); if (!pr) return null; for (var i = 0; i < pr.sites.length; i++) if (pr.sites[i].kind === kind) return pr.sites[i]; return null }
    function sendCount(p, rid) { var i = findOrder("Send", { part: partKey(p), region: rid }); return i < 0 ? 0 : plan[i].Send.count }
    function partKey(p) { return p.charAt(0).toUpperCase() + p.slice(1) }
    function toggleSend(p, rid, n) {
        var q = plan.slice(), i = findOrder("Send", { part: partKey(p), region: rid })
        if (i >= 0) q.splice(i, 1)
        else if (turnsLeft() >= 1) q.push({ Send: { part: partKey(p), count: n, region: rid } })
        else { say("Sending takes 1 turn."); return }
        sendPlan(q)
    }
    function swapFor(p) {   // an AI community holding p, and a part of yours to give
        if (!parts) return null
        var give = ""
        for (var k = 0; k < parts.kinds.length; k++) if (parts.kinds[k] !== p && held(parts.kinds[k]) > 0) { give = parts.kinds[k]; break }
        if (!give) return null
        for (var i = 0; i < parts.others.length; i++) { var o = parts.others[i]; if (!o.player && (o.held[p] || 0) > 0) return { with: o.id, name: o.name, give: give } }
        return null
    }
    function toggleSwap(p) {
        var sw = swapFor(p)
        var q = plan.slice()
        for (var i = 0; i < q.length; i++) if (kindOf(q[i]) === "Swap" && q[i].Swap.get === partKey(p)) { q.splice(i, 1); sendPlan(q); return }
        if (!sw) { say("Nobody near has " + p + " to spare, or you have nothing to give."); return }
        if (turnsLeft() < 1) { say("A swap takes 1 turn."); return }
        q.push({ Swap: { with: sw.with, give: partKey(sw.give), get: partKey(p) } }); sendPlan(q)
    }
    function craftCost(p) { return parts && parts.craft_cost ? parts.craft_cost[p] : 2 }
    function craftN(p) { return turnsOf("Craft", { part: partKey(p) }) / craftCost(p) }
    function setCraft(p, n) { setTurns("Craft", { part: partKey(p) }, Math.max(0, n) * craftCost(p)) }
    function swapPlanned(p) { for (var i = 0; i < plan.length; i++) if (kindOf(plan[i]) === "Swap" && plan[i].Swap.get === partKey(p)) return true; return false }
    function commonsOf(r, kind) { if (!r) return null; for (var i = 0; i < r.commons.length; i++) if (r.commons[i].kind === kind) return r.commons[i]; return null }
    function nodeByKey(r, key) { if (!r || !r.tree) return null; for (var i = 0; i < r.tree.nodes.length; i++) if (r.tree.nodes[i].key === key) return r.tree.nodes[i]; return null }
    function nodeOfIssue(r, iss) {
        if (!r || !r.tree) return null
        for (var i = 0; i < r.tree.nodes.length; i++) if (r.tree.nodes[i].issue_id === iss.id) return r.tree.nodes[i]
        return null
    }
    function hasServices(r) { return !!(r && r.tree && r.tree.tend && r.tree.nodes.some(function (n) { return n.service && n.status === "solved" })) }
    // Where you can do what (the engine's rules: issues, pledges and tending need presence; recruiting
    // needs presence or a border; pushing back works anywhere).
    function reach(r) {
        if (!r || !me) return ""
        if (r.id === me.home) return "home"
        if (r.present) return "here"
        if (r.can_recruit) return "border"
        return "far"
    }
    function nearestMine(r) {
        if (!r || !view) return ""
        var bs = r.borders || []
        for (var i = 0; i < bs.length; i++) if (view.regions[bs[i]].present) return view.regions[bs[i]].name
        return ""
    }
    function outcomeText(o) {
        var a = view ? view.accord : null
        var mine = a && a.authors_now && a.authors_now.length && me && a.authors_now[0].id === me.id
        if (o.Accord) return "The Accord is signed on day " + o.Accord.day + ". The Concord's houses lost their grip on " + (a ? a.freed : "") + " districts and couldn't take them back." + (mine ? "\n\nYour community led the way." : "")
        if (o.ConcordHolds) return "Day " + o.ConcordHolds.day + ": the Concord still holds the city. " + (a ? a.freed + " of the " + a.need + " districts needed were free." : "") + "\n\nAnother night, another try."
        return JSON.stringify(o)
    }

    // What each issue icon means (the legend; nodeIcon picks one from the issue's effect).
    readonly property var iconMeanings: [
        { i: "turns", t: "free time", d: "+1 turn a day for you or everyone living there" },
        { i: "supplies", t: "food", d: "people there eat less" },
        { i: "produce", t: "production", d: "more from every PRODUCE turn" },
        { i: "shield", t: "safety", d: "fewer raids" },
        { i: "grow", t: "growth", d: "RECRUIT brings more people" },
        { i: "free", t: "pressure", d: "grip falls faster, PUSH BACK hits harder" },
        { i: "credit", t: "money", d: "better trade, more credit" },
        { i: "knowledge", t: "knowledge", d: "more knowledge" },
        { i: "build", t: "commons", d: "pledges cost less" },
        { i: "mesh", t: "momentum", d: "all issue work here goes faster" }
    ]
    function meaningOf(icon) { for (var i = 0; i < iconMeanings.length; i++) if (iconMeanings[i].i === icon) return iconMeanings[i]; return null }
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
    function issueIcon(r, iss) { var n = nodeOfIssue(r, iss); return n ? nodeIcon(n) : "issue" }

    // ---------------------------------------------------------------- map geometry
    readonly property real cardW: 470
    readonly property real mapTop: 72
    readonly property real mapBottom: height - 108
    readonly property real mapW: width - 40
    readonly property real mapH: mapBottom - mapTop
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
    readonly property real k: {
        var b = bounds, w = b.x1 - b.x0 + b.d * 1.3, h = b.y1 - b.y0 + b.d * 1.4
        return Math.min(mapW / w, mapH / h)
    }
    readonly property real hs: bounds.d * k / Math.sqrt(3)
    function hx(r) { return 20 + mapW / 2 + (r.pos[0] - (bounds.x0 + bounds.x1) / 2) * k }
    function hy(r) { return mapTop + mapH / 2 + (r.pos[1] - (bounds.y0 + bounds.y1) / 2) * k }
    // corners of a pointy-top hex (closed)
    function hexPts(cx, cy, s) {
        var pts = []
        for (var q = 0; q <= 6; q++) { var a = Math.PI / 180 * (60 * q - 30); pts.push(Qt.point(cx + s * Math.cos(a), cy + s * Math.sin(a))) }
        return pts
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
    function openDistrict(i) {
        root.issueKey = ""; root.commonsKind = ""; root.drawer = ""
        root.sel = i
        root.cardTab = defaultTab(region(i))
        root.forceActiveFocus()
    }
    function defaultTab(r) { var w = reach(r); return w === "home" || w === "here" ? "issues" : w === "border" ? "recruit" : "push" }
    function openIssue(rid, iss) {
        if (sel !== rid) openDistrict(rid)
        var nd = nodeOfIssue(region(rid), iss)
        root.issueKey = nd ? nd.key : "#" + iss.id
    }
    function closeAll() { root.issueKey = ""; root.commonsKind = ""; root.sel = -1; root.drawer = ""; root.legend = false }
    // one layer at a time: help, then a card, then the district
    function closeTop() {
        if (legend) legend = false
        else if (commonsKind) commonsKind = ""
        else if (issueKey) issueKey = ""
        else if (drawer) drawer = ""
        else if (replay) endReplay()
        else sel = -1
    }

    // ---------------------------------------------------------------- playback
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
        else if (t.indexOf("campaigned") >= 0) { kind = "shield"; col = pal.magenta; var m = text.match(/grip (\d+) → (\d+)/); if (m && Math.round((m[1] - m[2]) / 10) <= 0) return null; label = m ? "grip −" + Math.round((m[1] - m[2]) / 10) : "pushed back" }
        else if (t.indexOf("stopped a courier") >= 0) { kind = "raid"; col = pal.red; label = "courier stopped" }
        else if (t.indexOf("delivered") >= 0) { var dm = text.match(/delivered (\d+) (\w+)/); kind = dm ? partIcon(dm[2]) : "build"; col = "#ffd27a"; label = dm ? "+" + dm[1] + " " + dm[2] : "delivered" }
        else if (t.indexOf("came together") >= 0 || t.indexOf("now runs") >= 0) { kind = "build"; col = pal.cyan; label = "built!" }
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
        evs.sort(function (a, b) { return (b.mine ? 1 : 0) - (a.mine ? 1 : 0) })
        root.replayEvents = evs.slice(0, 8)
        root.replayStep = -1
        root.replay = true
        replayTimer.restart()
    }
    Timer {
        id: replayTimer; interval: 1000; repeat: true
        onTriggered: { if (root.replayStep < root.replayEvents.length - 1) root.replayStep++; else stop() }
    }
    function endReplay() { replayTimer.stop(); root.replay = false; root.replayStep = -1 }
    function eventAtRegion(rid) {
        for (var i = 0; i <= replayStep && i < replayEvents.length; i++) if (replayEvents[i].region === rid) return replayEvents[i]
        return null
    }

    Keys.onPressed: function (ev) {
        if (ev.key === Qt.Key_Question || ev.key === Qt.Key_H) { legend = !legend; ev.accepted = true }
        else if (ev.key === Qt.Key_Escape) {
            closeTop()
            ev.accepted = true
        }
        else if (ev.key === Qt.Key_Space || ev.key === Qt.Key_Return) { if (replay) endReplay(); else seal(); ev.accepted = true }
        else if (ev.key === Qt.Key_P) { drawer = drawer === "profile" ? "" : "profile"; ev.accepted = true }
        else if (ev.key === Qt.Key_C) { drawer = drawer === "chronicle" ? "" : "chronicle"; ev.accepted = true }
        else if (ev.key === Qt.Key_L) { drawer = drawer === "communities" ? "" : "communities"; ev.accepted = true }
    }

    // ================================================================ small parts
    // An icon from the icon set; repaints when its name or colour change.
    component Icon: Canvas {
        property string name: "issue"
        property color color: "#39ff14"
        property real size: Math.min(width, height) * 0.32
        onNameChanged: requestPaint(); onColorChanged: requestPaint(); onSizeChanged: requestPaint()
        onPaint: { var g = getContext("2d"); g.clearRect(0, 0, width, height); ic.draw(name, g, width / 2, height / 2, size, color) }
    }
    // A number that counts to its new value.
    component Count: Text {
        property real value: 0
        property real shown: value
        Behavior on shown { NumberAnimation { duration: 650; easing.type: Easing.OutCubic } }
        text: Math.round(shown)
    }
    // Turns on an order: drag or click the track; the number shows what you chose.
    component TurnSlider: Item {
        id: sl
        property int value: 0
        property int max: 10            // the scale: your turns for the day
        property int limit: max         // what you can still put here
        property color color: "#39ff14"
        property bool enabled2: true
        signal moved(int v)
        width: 220; height: 30
        opacity: enabled2 ? 1 : 0.35
        readonly property real trackW: width - 52
        Rectangle { id: track; x: 0; y: 13; width: sl.trackW; height: 4; radius: 2; color: rgba(sl.color, 0.08) }
        Rectangle { x: 0; y: 13; height: 4; radius: 2; color: rgba(sl.color, 0.22); width: sl.trackW * Math.min(1, sl.limit / Math.max(1, sl.max)) }
        Rectangle { x: 0; y: 13; height: 4; radius: 2; color: sl.color; width: sl.max > 0 ? sl.trackW * Math.min(1, sl.value / Math.max(1, sl.max)) : 0
                    Behavior on width { NumberAnimation { duration: 140 } } }
        Repeater { model: Math.min(sl.max, 30) + 1
            Rectangle { visible: sl.max <= 30; x: sl.trackW * index / Math.max(1, sl.max) - 1; y: 11; width: 2; height: 8; color: rgba(sl.color, index <= sl.value ? 0.0 : 0.25) } }
        Rectangle {
            id: knob
            x: (sl.max > 0 ? sl.trackW * Math.min(1, sl.value / Math.max(1, sl.max)) : 0) - 9; y: 6; width: 18; height: 18; radius: 9
            color: "#000"; border.color: sl.color; border.width: 3
            Behavior on x { NumberAnimation { duration: 140 } }
        }
        Text { x: sl.trackW + 10; anchors.verticalCenter: parent.verticalCenter; text: sl.value + "t"; color: sl.value > 0 ? sl.color : pal.dim
               font.family: mono; font.pixelSize: 15; font.bold: true }
        MouseArea {
            x: -10; width: sl.trackW + 20; height: parent.height; enabled: sl.enabled2
            function at(mx) { return Math.max(0, Math.min(sl.max, Math.round((mx - 10) / Math.max(1, sl.trackW) * sl.max))) }
            onPressed: function (m) { var v = Math.min(at(m.x), sl.limit); if (v !== sl.value) sl.moved(v) }
            onPositionChanged: function (m) { if (pressed) { var v = Math.min(at(m.x), sl.limit); if (v !== sl.value) sl.moved(v) } }
            onReleased: root.forceActiveFocus()
        }
    }
    component Btn: Rectangle {
        id: bt
        property string label: ""
        property color tint: "#39ff14"
        property bool on: false
        signal clicked()
        width: lb.implicitWidth + 26; height: 30; radius: 5
        color: on ? rgba(bt.tint, 0.25) : (ma.containsMouse ? rgba(bt.tint, 0.12) : "transparent"); border.color: bt.tint; border.width: on ? 2 : 1
        Behavior on color { ColorAnimation { duration: 150 } }
        Text { id: lb; anchors.centerIn: parent; text: bt.label; color: bt.tint; font.family: mono; font.pixelSize: 11; font.bold: true; font.letterSpacing: 1 }
        MouseArea { id: ma; anchors.fill: parent; hoverEnabled: true; onClicked: { bt.clicked(); root.forceActiveFocus() } }
    }

    // ================================================================ background (painted once)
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
    Item {
        id: mapLayer
        anchors.fill: parent
        visible: !!view
        // a district open: the map steps back
        opacity: districtOpen ? 0.18 : 1
        scale: districtOpen ? 0.97 : 1
        Behavior on opacity { NumberAnimation { duration: 350; easing.type: Easing.OutCubic } }
        Behavior on scale { NumberAnimation { duration: 350; easing.type: Easing.OutCubic } }

        Repeater {
            model: view ? view.regions.length : 0
            Item {
                id: hd
                readonly property var r: view ? view.regions[index] : null
                readonly property color col: r ? hexColor(r) : pal.dim
                readonly property real h: r ? hold(r) : 0
                readonly property var ev: replay ? eventAtRegion(index) : null
                visible: !!r
                x: r ? hx(r) - hs : 0; y: r ? hy(r) - hs : 0; width: hs * 2; height: hs * 2
                opacity: replay && !ev ? 0.4 : 1
                Behavior on opacity { NumberAnimation { duration: 300 } }
                Shape {
                    anchors.fill: parent
                    preferredRendererType: Shape.CurveRenderer
                    ShapePath {   // glow
                        strokeColor: rgba(hd.col, r && r.freed ? 0.35 : 0.12); strokeWidth: r && r.freed ? 12 : 8; fillColor: "transparent"; joinStyle: ShapePath.RoundJoin
                        PathPolyline { path: hexPts(hs, hs, hs - 6) }
                    }
                    ShapePath {
                        strokeColor: rgba(hd.col, r && r.freed ? 0.95 : 0.35 + hd.h * 0.45); strokeWidth: r && r.freed ? 3 : 2
                        fillColor: r && r.freed ? rgba(pal.green, 0.17) : rgba(hd.col, 0.04 + hd.h * 0.16); joinStyle: ShapePath.RoundJoin
                        Behavior on fillColor { ColorAnimation { duration: 700 } }
                        Behavior on strokeColor { ColorAnimation { duration: 700 } }
                        PathPolyline { path: hexPts(hs, hs, hs - 3) }
                    }
                }
                // open issues: a flag and how many
                Row {
                    visible: r && r.issues.length > 0
                    anchors.horizontalCenter: parent.horizontalCenter; y: hs * 0.2; spacing: 2
                    Icon { width: 16; height: 16; name: "issue"; color: pal.amber; size: 6 }
                    Text { text: r ? r.issues.length : ""; color: pal.amber; font.family: mono; font.pixelSize: 11; font.bold: true }
                }
                Text {
                    anchors.horizontalCenter: parent.horizontalCenter; y: hs * 0.44
                    width: hs * 1.6; horizontalAlignment: Text.AlignHCenter; elide: Text.ElideRight; textFormat: Text.PlainText
                    text: r ? r.name.toUpperCase() : ""; color: r && r.freed ? pal.green : pal.text
                    font.family: mono; font.pixelSize: Math.max(9, hs * 0.14); font.bold: true; font.letterSpacing: 1
                }
                Text {
                    anchors.horizontalCenter: parent.horizontalCenter; y: hs * 0.44 + Math.max(11, hs * 0.18)
                    textFormat: Text.PlainText
                    text: !r ? "" : r.freed ? "FREE" : houses[topHouse(r)].toLowerCase() + " " + Math.round(r.avg_grip / 10)
                    color: r && r.freed ? pal.green : rgba(hd.col, 0.9)
                    font.family: mono; font.pixelSize: Math.max(8, hs * 0.12)
                }
                // who's here: a dot per community, bigger = more influence (colours: the COMMUNITIES list)
                Row {
                    anchors.horizontalCenter: parent.horizontalCenter; y: hs * 1.0
                    spacing: 3
                    Repeater {
                        model: r ? Math.min(5, r.influence.length) : 0
                        Rectangle {
                            readonly property var c: hd.r.influence[index]
                            readonly property color cc: c ? commColor(c) : pal.dim
                            width: c ? Math.min(hs * 0.36, 10 + Math.sqrt(c.value) * 0.9) : 0; height: width; radius: width / 2
                            anchors.verticalCenter: parent.verticalCenter
                            color: rgba(cc, c && c.me ? 0.45 : 0.22); border.color: cc; border.width: c && c.me ? 2.5 : 1.5
                            Behavior on width { NumberAnimation { duration: 500 } }
                        }
                    }
                }
                // commons built (bright) or being pledged (dim)
                Row {
                    anchors.horizontalCenter: parent.horizontalCenter; y: hs * 1.28; spacing: 4
                    Repeater {
                        model: r ? r.commons.length : 0
                        Icon { width: 16; height: 16; size: 6; name: hd.r.commons[index].kind.toLowerCase(); color: hd.r.commons[index].built ? pal.cyan : rgba(pal.cyan, 0.35) }
                    }
                }
                // grip above the free line (inside the hex's full-width band)
                Rectangle {
                    visible: r && !r.freed
                    x: hs - hs * 0.42; y: hs * 1.5; width: hs * 0.84; height: 4; radius: 2; color: rgba(hd.col, 0.15)
                    Rectangle { width: parent.width * hd.h; height: 4; radius: 2; color: hd.col; Behavior on width { NumberAnimation { duration: 700 } } }
                }
                Icon { visible: !!(r && crackdownAt(index)); x: hs * 1.35; y: hs * 0.62; width: 26; height: 26; size: 9; name: "eye"; color: pal.red }
                // playback rings
                Repeater {
                    model: hd.ev ? 3 : 0
                    Rectangle {
                        anchors.centerIn: parent; width: hs * 0.6; height: width; radius: width / 2; color: "transparent"
                        border.color: hd.ev ? hd.ev.color : "transparent"; border.width: 2
                        SequentialAnimation on scale { loops: Animation.Infinite; running: !!hd.ev
                            PauseAnimation { duration: index * 300 }
                            NumberAnimation { from: 0.4; to: 1.8; duration: 1100; easing.type: Easing.OutCubic } }
                        SequentialAnimation on opacity { loops: Animation.Infinite; running: !!hd.ev
                            PauseAnimation { duration: index * 300 }
                            NumberAnimation { from: 0.9; to: 0; duration: 1100 } }
                    }
                }
            }
        }
        // couriers on their way: a glowing diamond where each is, a line to where it's going
        Repeater {
            model: parts ? parts.couriers.length : 0
            Item {
                readonly property var k: parts.couriers[index]
                readonly property var at: k ? region(k.path[k.at]) : null
                readonly property var to: k ? region(k.path[k.path.length - 1]) : null
                readonly property color c: k && k.me ? pal.green : "#ffd27a"
                visible: !!at
                x: at ? hx(at) + hs * 0.38 : 0; y: at ? hy(at) - hs * 0.55 : 0
                Behavior on x { NumberAnimation { duration: 900; easing.type: Easing.InOutCubic } }
                Behavior on y { NumberAnimation { duration: 900; easing.type: Easing.InOutCubic } }
                Rectangle { x: -9; y: -9; width: 18; height: 18; rotation: 45; color: rgba(parent.c, 0.25); border.color: parent.c; border.width: 2
                    SequentialAnimation on opacity { loops: Animation.Infinite; NumberAnimation { to: 0.5; duration: 700 } NumberAnimation { to: 1; duration: 700 } } }
                Text { x: 12; y: -8; text: parent.k ? parent.k.count + " " + parent.k.part + " → " + (parent.to ? parent.to.name : "") + (parent.k.risk > 0 ? " · " + parent.k.risk + "% risk" : "") : ""
                       color: parent.c; font.family: mono; font.pixelSize: 9; font.bold: true; style: Text.Outline; styleColor: "#000" }
            }
        }
        MouseArea {
            anchors.fill: parent
            z: -1
            enabled: !!view && !replay && !districtOpen
            onClicked: function (m) { var i = hexAt(m.x, m.y); if (i >= 0) openDistrict(i); root.forceActiveFocus() }
        }
    }

    // ================================================================ playback labels
    Repeater {
        model: replay ? replayEvents : []
        Rectangle {
            z: 7
            readonly property var r: region(modelData.region)
            visible: index <= replayStep
            readonly property int nth: { var k = 0; for (var i = 0; i < index; i++) if (replayEvents[i].region === modelData.region) k++; return k }
            x: hx(r) - width / 2; y: hy(r) - hs * 0.3 + nth * 34
            height: 30; width: Math.min(hs * 1.7, lbl.implicitWidth + 44); radius: 15
            color: "#000"; border.color: modelData.color; border.width: index === replayStep ? 3 : 2
            scale: visible ? 1 : 0.3
            Behavior on scale { NumberAnimation { duration: 420; easing.type: Easing.OutBack } }
            Icon { x: 5; y: 2; width: 26; height: 26; size: 8; name: modelData.icon; color: modelData.color }
            Text { id: lbl; x: 34; width: parent.width - 40; elide: Text.ElideRight; anchors.verticalCenter: parent.verticalCenter; text: modelData.label; color: modelData.color
                   font.family: mono; font.pixelSize: 11; font.bold: true; textFormat: Text.PlainText }
        }
    }
    Rectangle {
        z: 8
        anchors.horizontalCenter: parent.horizontalCenter; width: Math.min(parent.width - 80, 760); height: 86; radius: 10
        y: replay ? parent.height - 110 : parent.height + 20
        Behavior on y { NumberAnimation { duration: 400; easing.type: Easing.OutCubic } }
        color: rgba(pal.panel, 0.96); border.color: pal.green; border.width: 2
        readonly property var cur: replayStep >= 0 && replayStep < replayEvents.length ? replayEvents[replayStep] : null
        Text { anchors.horizontalCenter: parent.horizontalCenter; y: 10
               text: view ? "DAY " + (view.day - 1) + " OPENED" : ""; color: pal.green; font.family: mono; font.pixelSize: 18; font.bold: true; font.letterSpacing: 3 }
        Text { x: 20; y: 40; width: parent.width - 40; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap; maximumLineCount: 2; elide: Text.ElideRight
               text: parent.cur ? parent.cur.text : (replayEvents.length ? "" : "A quiet day.")
               color: pal.text; font.family: mono; font.pixelSize: 11; textFormat: Text.PlainText }
        Text { anchors.right: parent.right; anchors.rightMargin: 12; anchors.bottom: parent.bottom; anchors.bottomMargin: 6
               text: "CONTINUE ›  (space)"; color: pal.green; font.family: mono; font.pixelSize: 10; font.bold: true }
        MouseArea { anchors.fill: parent; enabled: replay; onClicked: { endReplay(); root.forceActiveFocus() } }
    }

    // ================================================================ the district, opened up
    Item {
        id: dv
        z: 4
        readonly property var r: sel >= 0 ? region(sel) : null
        property var lastR: null
        onRChanged: if (r) lastR = r
        readonly property var rr: r || lastR
        readonly property real areaW: root.width - cardW - 60
        readonly property real areaH: mapBottom - mapTop - 10
        readonly property real rad: Math.min(areaW / Math.sqrt(3), areaH / 2) * 0.96
        readonly property real cx: 20 + areaW / 2
        readonly property real cy: mapTop + 5 + areaH / 2
        // open: grow out of the hex on the map
        property real t: districtOpen ? 1 : 0
        Behavior on t { NumberAnimation { duration: 420; easing.type: Easing.OutCubic } }
        visible: t > 0.01 && !!rr
        opacity: t
        width: rad * 2; height: rad * 2
        x: (rr ? (hx(rr) + (cx - hx(rr)) * t) : cx) - rad
        y: (rr ? (hy(rr) + (cy - hy(rr)) * t) : cy) - rad
        scale: (hs / rad) + (1 - hs / rad) * t
        readonly property color col: rr ? hexColor(rr) : pal.dim
        readonly property string where: reach(rr)

        Shape {
            anchors.fill: parent
            preferredRendererType: Shape.CurveRenderer
            ShapePath { strokeColor: rgba(dv.col, 0.18); strokeWidth: 18; fillColor: "#03050a"; joinStyle: ShapePath.RoundJoin
                        PathPolyline { path: hexPts(dv.rad, dv.rad, dv.rad - 10) } }
            ShapePath { strokeColor: rgba(dv.col, 0.85); strokeWidth: 3; fillColor: rgba(dv.col, dv.rr && dv.rr.freed ? 0.12 : 0.07); joinStyle: ShapePath.RoundJoin
                        PathPolyline { path: hexPts(dv.rad, dv.rad, dv.rad - 4) } }
            ShapePath { strokeColor: rgba(dv.col, 0.2); strokeWidth: 1; fillColor: "transparent"; strokeStyle: ShapePath.DashLine; dashPattern: [2, 6]
                        PathPolyline { path: hexPts(dv.rad, dv.rad, dv.rad * 0.62) } }
        }
        Column {
            anchors.horizontalCenter: parent.horizontalCenter; y: dv.rad * 0.16; spacing: 2
            Text { anchors.horizontalCenter: parent.horizontalCenter; text: dv.rr ? dv.rr.name.toUpperCase() : ""; color: dv.rr && dv.rr.freed ? pal.green : pal.text
                   font.family: mono; font.pixelSize: 22; font.bold: true; font.letterSpacing: 3; textFormat: Text.PlainText }
            Text { anchors.horizontalCenter: parent.horizontalCenter; text: dv.rr && dv.rr.tree ? dv.rr.tree.label : ""; color: pal.dim; font.family: mono; font.pixelSize: 11 }
        }

        // people: a glowing body per handful of members, wandering; the Concord's patrols in the house colour
        Repeater {
            model: dv.rr && districtOpen ? dv.people : []
            Item {
                id: body
                property real tx: 0
                property real ty: 0
                x: dv.rad + tx; y: dv.rad + ty
                Behavior on x { NumberAnimation { id: ax; duration: 2000; easing.type: Easing.InOutSine } }
                Behavior on y { NumberAnimation { duration: ax.duration; easing.type: Easing.InOutSine } }
                function wander() {
                    var a = Math.random() * Math.PI * 2, d = Math.sqrt(Math.random()) * dv.rad * (modelData.patrol ? 0.72 : 0.6)
                    ax.duration = 1600 + Math.random() * 2600 * (modelData.patrol ? 1.6 : 1)
                    tx = Math.cos(a) * d; ty = Math.sin(a) * d * 0.9
                }
                Component.onCompleted: { var a = Math.random() * Math.PI * 2, d = Math.sqrt(Math.random()) * dv.rad * 0.6; tx = Math.cos(a) * d; ty = Math.sin(a) * d * 0.9 }
                Timer { interval: 900 + Math.random() * 2200; running: districtOpen; repeat: true; onTriggered: body.wander() }
                Rectangle { x: -9; y: -9; width: 18; height: 18; radius: modelData.patrol ? 3 : 9; color: rgba(modelData.c, 0.18) }
                Rectangle { x: -3.5; y: -3.5; width: 7; height: 7; radius: modelData.patrol ? 1 : 3.5; color: modelData.c }
            }
        }
        // what's built here: three plots
        Repeater {
            model: [{ k: "Mesh", i: "mesh", x: -0.55, y: 0.28 }, { k: "Ledger", i: "ledger", x: 0.55, y: 0.28 }, { k: "Vault", i: "vault", x: 0, y: 0.42 }]
            Item {
                readonly property var c: commonsOf(dv.rr, modelData.k)
                x: dv.rad + modelData.x * dv.rad - 36; y: dv.rad + modelData.y * dv.rad - 36; width: 72; height: 92
                Rectangle {
                    width: 72; height: 72; radius: 10; color: parent.c && parent.c.built ? rgba(pal.cyan, 0.14) : "transparent"
                    border.color: rgba(pal.cyan, parent.c ? (parent.c.built ? 0.9 : 0.5) : 0.18); border.width: parent.c && parent.c.built ? 2 : 1
                    SequentialAnimation on opacity { loops: Animation.Infinite; running: !!(parent.c && parent.c.built) && districtOpen
                        NumberAnimation { to: 0.6; duration: 1400; easing.type: Easing.InOutSine } NumberAnimation { to: 1; duration: 1400; easing.type: Easing.InOutSine } }
                }
                Icon { width: 72; height: 72; size: 20; name: modelData.i; color: parent.c && parent.c.built ? pal.cyan : rgba(pal.cyan, parent.c ? 0.55 : 0.2) }
                // under construction: a turning arc
                Canvas {
                    visible: !!(parent.c && !parent.c.built)
                    width: 72; height: 72
                    onPaint: { var g = getContext("2d"); g.clearRect(0, 0, 72, 72); g.beginPath(); g.arc(36, 36, 31, 0, Math.PI * 0.6); g.strokeStyle = pal.amber; g.lineWidth = 3; g.stroke() }
                    RotationAnimation on rotation { loops: Animation.Infinite; from: 0; to: 360; duration: 2600; running: districtOpen }
                }
                id: plot
                readonly property var site: dv.rr ? siteOf(dv.rr.id, modelData.k) : null
                Text { anchors.horizontalCenter: parent.horizontalCenter; y: 76; color: parent.c ? (parent.c.built ? pal.cyan : pal.amber) : pal.dim; font.family: mono; font.pixelSize: 10
                       text: parent.c ? (parent.c.built ? modelData.k : parts ? modelData.k + " · site open" : modelData.k + " " + parent.c.pledges + "/" + parent.c.needed) : "+ " + modelData.k }
                Row {
                    visible: !!parent.site
                    anchors.horizontalCenter: parent.horizontalCenter; y: 92; spacing: 4
                    Repeater {
                        model: plot.site ? Object.keys(plot.site.missing) : []
                        Row { spacing: 1
                            Icon { width: 16; height: 16; size: 5; name: partIcon(modelData); color: partCols[modelData] }
                            Text { text: "×" + (plot.site ? plot.site.missing[modelData] : 0); color: partCols[modelData]; font.family: mono; font.pixelSize: 9 } }
                    }
                }
                MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: { commonsKind = modelData.k; root.forceActiveFocus() } }
            }
        }
        // its open issues, around the middle; click for the big card
        Repeater {
            model: dv.rr && (dv.where === "home" || dv.where === "here") ? dv.rr.issues.length : 0
            Item {
                readonly property var iss: dv.rr.issues[index]
                readonly property int n: dv.rr.issues.length
                readonly property real gap: Math.min(128, dv.rad * 1.4 / Math.max(1, n))
                readonly property int t: iss ? turnsOf("TackleIssue", { region: dv.rr.id, issue: iss.id }) : 0
                x: dv.rad + (index - (n - 1) / 2) * gap - 50; y: dv.rad - dv.rad * 0.28 + (index % 2) * 22; width: 100; height: 86
                scale: districtOpen ? 1 : 0.2
                Behavior on scale { NumberAnimation { duration: 380 + index * 70; easing.type: Easing.OutBack } }
                Rectangle { anchors.horizontalCenter: parent.horizontalCenter; width: 52; height: 52; radius: 26; color: "#000"; border.color: parent.t > 0 ? pal.text : pal.amber; border.width: parent.t > 0 ? 3 : 2 }
                Icon { anchors.horizontalCenter: parent.horizontalCenter; width: 52; height: 52; size: 12; name: parent.iss ? issueIcon(dv.rr, parent.iss) : "issue"; color: pal.amber }
                Canvas {
                    anchors.horizontalCenter: parent.horizontalCenter; width: 52; height: 52
                    property real p: parent.iss ? parent.iss.progress / Math.max(1, parent.iss.required) : 0
                    onPChanged: requestPaint()
                    onPaint: { var g = getContext("2d"); g.clearRect(0, 0, 52, 52); if (p <= 0) return; g.beginPath(); g.arc(26, 26, 24, -Math.PI / 2, -Math.PI / 2 + Math.PI * 2 * Math.min(1, p)); g.strokeStyle = pal.green; g.lineWidth = 3; g.stroke() }
                }
                Rectangle { visible: parent.t > 0; x: 54; y: -4; width: 22; height: 22; radius: 11; color: pal.amber
                            Text { anchors.centerIn: parent; text: parent.parent.t; color: "#000"; font.family: mono; font.pixelSize: 11; font.bold: true } }
                Text { y: 55; width: parent.width; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap; maximumLineCount: 2; elide: Text.ElideRight
                       text: parent.iss ? parent.iss.title : ""; color: pal.text; font.family: mono; font.pixelSize: 9; textFormat: Text.PlainText }
                MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: { openIssue(dv.rr.id, parent.iss); root.forceActiveFocus() } }
            }
        }
        // where you're not: say what you can do, big
        Column {
            visible: dv.where === "border" || dv.where === "far"
            anchors.horizontalCenter: parent.horizontalCenter; y: dv.rad * 0.62; spacing: 10
            Text { anchors.horizontalCenter: parent.horizontalCenter; text: dv.rr ? dv.rr.issues.length + " issues here — work on them once you're here" : ""; color: pal.dim; font.family: mono; font.pixelSize: 11 }
            Row {
                anchors.horizontalCenter: parent.horizontalCenter; spacing: 12
                Btn { visible: dv.where === "border"; label: "RECRUIT HERE ›"; tint: pal.green; on: cardTab === "recruit"; onClicked: cardTab = "recruit" }
                Btn { label: "PUSH BACK ›"; tint: pal.magenta; on: cardTab === "push"; onClicked: cardTab = "push" }
            }
        }
        // what the dots are
        Column {
            x: dv.rad * 1.38; y: dv.rad * 0.5; spacing: 4
            Repeater {
                model: dv.rr ? [{ c: pal.green, sq: false, t: "you" }, { c: "#e8ffe8", sq: false, t: "other communities" }, { c: houseCols[topHouse(dv.rr)], sq: true, t: "Concord patrols (" + houses[topHouse(dv.rr)] + ")" }] : []
                Row { spacing: 6
                    Rectangle { width: 8; height: 8; radius: modelData.sq ? 1 : 4; color: modelData.c; anchors.verticalCenter: parent.verticalCenter }
                    Text { text: modelData.t; color: pal.dim; font.family: mono; font.pixelSize: 9 } }
            }
        }
        // what you can do here
        Rectangle {
            anchors.horizontalCenter: parent.horizontalCenter; y: dv.rad * 1.68; width: dv.rad * 1.15; height: wl.implicitHeight + 16; radius: 8
            color: rgba("#000000", 0.75); border.color: dv.where === "far" ? pal.red : dv.where === "border" ? pal.amber : rgba(pal.green, 0.6)
            Text {
                id: wl; x: 10; y: 8; width: parent.width - 20; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap
                color: dv.where === "far" ? pal.red : dv.where === "border" ? pal.amber : pal.green; font.family: mono; font.pixelSize: 11; textFormat: Text.PlainText
                text: !dv.rr ? "" : dv.where === "home" ? "Your home · influence " + myInfluence(dv.rr) + " · everything works here"
                    : dv.where === "here" ? "You're here · influence " + myInfluence(dv.rr) + " · issues, pledges and tending work here"
                    : dv.where === "border" ? "You're not here yet. It borders " + (nearestMine(dv.rr) || "a district you're in") + ": RECRUIT here to gain influence. PUSH BACK works anywhere."
                    : "Out of reach: no presence and no border with your districts. Grow toward it district by district (RECRUIT next door). PUSH BACK still works here."
            }
        }
        MouseArea { anchors.fill: parent; z: -1; onClicked: root.forceActiveFocus() }
        // the people shown: yours and others' (one body per ~12 influence), and the Concord's patrols
        readonly property var people: {
            var out = []
            if (!rr) return out
            for (var i = 0; i < rr.influence.length; i++) {
                var c = rr.influence[i], n = Math.max(1, Math.min(26, Math.round(c.value / 12)))
                for (var j = 0; j < n; j++) out.push({ c: commColor(c), patrol: false })
            }
            var p = rr.freed ? 0 : Math.max(1, Math.round(hold(rr) * 7)), hc = houseCols[topHouse(rr)]
            for (var q = 0; q < p; q++) out.push({ c: hc, patrol: true })
            return out
        }
    }
    // a click outside the district closes it
    MouseArea {
        z: 3; anchors.fill: parent; enabled: districtOpen && !issueKey
        onClicked: { sel = -1; root.forceActiveFocus() }
    }


    // ================================================================ the district card (right)
    Rectangle {
        id: card
        z: 6
        readonly property var r: dv.rr
        readonly property string where: reach(r)
        readonly property bool canWork: where === "home" || where === "here"
        x: districtOpen ? parent.width - cardW - 20 : parent.width + 20
        Behavior on x { NumberAnimation { duration: 380; easing.type: Easing.OutCubic } }
        y: mapTop + 6; width: cardW; height: mapBottom - mapTop - 14; radius: 10
        visible: x < parent.width
        color: rgba(pal.panel, 0.97); border.color: rgba(dv.col, 0.55); border.width: 1
        MouseArea { anchors.fill: parent; onClicked: root.forceActiveFocus() }
        Flickable {
            anchors.fill: parent; anchors.margins: 1; clip: true
            contentHeight: cc.height + 30
            Column {
                id: cc
                x: 20; y: 16; width: card.width - 40; spacing: 12
                Item { width: parent.width; height: 28
                    Text { text: card.r ? card.r.name.toUpperCase() : ""; color: card.r && card.r.freed ? pal.green : pal.text; font.family: mono; font.pixelSize: 20; font.bold: true; font.letterSpacing: 2; textFormat: Text.PlainText }
                    Text { anchors.right: parent.right; text: "×"; color: pal.dim; font.pixelSize: 24
                           MouseArea { anchors.fill: parent; anchors.margins: -8; onClicked: { sel = -1; root.forceActiveFocus() } } }
                }
                // the grip per house
                Column {
                    width: parent.width; spacing: 3
                    Text { text: card.r ? (card.r.freed ? "FREE — keep it under the line" : "THE CONCORD'S GRIP · free below " + Math.round(threshold() / 10)) : ""
                           color: card.r && card.r.freed ? pal.green : pal.dim; font.family: mono; font.pixelSize: 10; font.letterSpacing: 1 }
                    Repeater {
                        model: card.r ? 4 : 0
                        Row {
                            spacing: 8
                            Text { width: 78; text: houses[index]; color: houseCols[index]; font.family: mono; font.pixelSize: 10 }
                            Rectangle {
                                width: cc.width - 120; height: 7; radius: 2; anchors.verticalCenter: parent.verticalCenter; color: rgba(houseCols[index], 0.12)
                                Rectangle { width: parent.width * Math.min(1, card.r.grip[index] / 1000); height: parent.height; radius: 2; color: houseCols[index]
                                            Behavior on width { NumberAnimation { duration: 600 } } }
                                Rectangle { x: parent.width * threshold() / 1000; width: 2; height: 13; y: -3; color: pal.green }
                            }
                            Text { text: Math.round(card.r.grip[index] / 10); color: pal.text; font.family: mono; font.pixelSize: 10 }
                        }
                    }
                }
                Flow {
                    width: parent.width; spacing: 6
                    Btn { label: "ISSUES"; tint: pal.amber; on: cardTab === "issues"; visible: card.canWork; onClicked: cardTab = "issues" }
                    Btn { label: "RECRUIT"; tint: pal.green; on: cardTab === "recruit"; visible: !!(card.r && card.r.can_recruit); onClicked: cardTab = "recruit" }
                    Btn { label: "PUSH BACK"; tint: pal.magenta; on: cardTab === "push"; onClicked: cardTab = "push" }
                    Btn { label: "BUILD"; tint: pal.violet; on: cardTab === "build"; visible: card.canWork; onClicked: cardTab = "build" }
                    Btn { label: "TREE"; tint: pal.amber; on: cardTab === "tree"; visible: !!(card.r && card.r.tree); onClicked: cardTab = "tree" }
                }
                Rectangle { width: parent.width; height: 1; color: pal.faint }

                // ---- ACT: every action you can take here, each with its slider
                Column {
                    visible: cardTab !== "tree"
                    width: parent.width; spacing: 14
                    // issues
                    Column {
                        visible: cardTab === "issues"
                        width: parent.width; spacing: 6
                        Text { width: parent.width; wrapMode: Text.WordWrap; text: "Each solved issue cuts the Concord's grip here and gives everyone here something for good. Click one for the full story."; color: pal.dim; font.family: mono; font.pixelSize: 10 }
                        Repeater {
                            model: card.r ? card.r.issues.length : 0
                            Item {
                                readonly property var iss: card.r.issues[index]
                                width: cc.width; height: 46
                                Icon { x: 0; y: 2; width: 30; height: 30; size: 9; name: issueIcon(card.r, parent.iss); color: pal.amber }
                                Text { x: 36; y: 0; width: parent.width - 36; elide: Text.ElideRight; text: parent.iss.title + "  ›"; color: pal.text; font.family: mono; font.pixelSize: 11; font.bold: true; textFormat: Text.PlainText }
                                MouseArea { x: 0; y: 0; width: 118; height: 34; cursorShape: Qt.PointingHandCursor; onClicked: { openIssue(card.r.id, parent.iss); root.forceActiveFocus() } }
                                MouseArea { x: 36; y: 0; width: parent.width - 36; height: 14; cursorShape: Qt.PointingHandCursor; onClicked: { openIssue(card.r.id, parent.iss); root.forceActiveFocus() } }
                                Text { x: 36; y: 16; text: parent.iss.progress + "/" + parent.iss.required + (parent.iss.my_focus ? " ×2" : ""); color: pal.dim; font.family: mono; font.pixelSize: 9 }
                                TurnSlider {
                                    x: 120; y: 14; width: cc.width - 120; color: pal.amber; enabled2: card.canWork
                                    value: turnsOf("TackleIssue", { region: card.r.id, issue: parent.iss.id })
                                    max: me ? me.turns : 0; limit: maxFor("TackleIssue", { region: card.r.id, issue: parent.iss.id })
                                    onMoved: function (v) { setTurns("TackleIssue", { region: card.r.id, issue: parent.iss.id }, v) }
                                }
                            }
                        }
                    }
                    // recruit
                    Column {
                        visible: cardTab === "recruit"
                        width: parent.width; spacing: 4
                        Text { text: "RECRUIT PEOPLE"; color: card.r && card.r.can_recruit ? pal.green : pal.dim; font.family: mono; font.pixelSize: 11; font.bold: true; font.letterSpacing: 1 }
                        Text { width: parent.width; wrapMode: Text.WordWrap; color: pal.dim; font.family: mono; font.pixelSize: 10
                               text: !card.r ? "" : card.r.can_recruit ? "About " + (card.r.recruit_per_turn_x10 / 10) + " people a turn join you here: more influence, more hands. The Concord notices a little."
                                                                       : "Only where you are or right next to it." }
                        TurnSlider { width: parent.width; color: pal.green; enabled2: !!(card.r && card.r.can_recruit)
                                     value: card.r ? turnsOf("Recruit", { region: card.r.id }) : 0; max: me ? me.turns : 0; limit: card.r ? maxFor("Recruit", { region: card.r.id }) : 0
                                     onMoved: function (v) { setTurns("Recruit", { region: card.r.id }, v) } }
                    }
                    // push back
                    Column {
                        visible: cardTab === "push"
                        width: parent.width; spacing: 4
                        Text { width: parent.width; wrapMode: Text.WordWrap; text: "Direct action against one house's grip here — protests, strikes, refusing to pay. Works anywhere, even where you have no one. Raises your exposure."; color: pal.dim; font.family: mono; font.pixelSize: 10 }
                        Repeater {
                            model: card.r ? 4 : 0
                            Item {
                                width: cc.width; height: 30
                                Text { y: 7; width: 116; text: houses[index] + " −" + (me ? me.campaign_per_turn[index].grip / 10 : 0) + "/t"; color: houseCols[index]; font.family: mono; font.pixelSize: 10 }
                                TurnSlider { x: 120; width: cc.width - 120; color: houseCols[index]
                                             value: turnsOf("Campaign", { region: card.r.id, house: houses[index] }); max: me ? me.turns : 0; limit: maxFor("Campaign", { region: card.r.id, house: houses[index] })
                                             onMoved: function (v) { setTurns("Campaign", { region: card.r.id, house: houses[index] }, v) } }
                            }
                        }
                    }
                    // build
                    Column {
                        id: buildCol
                        visible: cardTab === "build"
                        width: parent.width; spacing: 6
                        Text { text: "BUILD COMMONS" + (card.canWork ? "" : " — needs presence here"); color: card.canWork ? pal.violet : pal.dim; font.family: mono; font.pixelSize: 11; font.bold: true; font.letterSpacing: 1 }
                        Text { visible: !!card.r; width: parent.width; wrapMode: Text.WordWrap; color: pal.dim; font.family: mono; font.pixelSize: 10
                               text: card.r ? "A pledge: 3 turns + " + card.r.pledge_cost.supplies + " supplies, " + card.r.pledge_cost.credit + " credit, " + card.r.pledge_cost.knowledge + " knowledge. Built once enough pledges are in; it serves everyone here." : "" }
                        Row {
                            spacing: 8
                            Repeater {
                                model: [{ k: "Mesh", i: "mesh", t: "hides you from the Watch" }, { k: "Ledger", i: "ledger", t: "credit the Creditors can't freeze" }, { k: "Vault", i: "vault", t: "knowledge the Ministry can't take" }]
                                Rectangle {
                                    readonly property var c: commonsOf(card.r, modelData.k)
                                    readonly property bool planned: card.r ? findOrder("BuildCommons", { region: card.r.id, kind: modelData.k }) >= 0 : false
                                    width: (cc.width - 16) / 3; height: 96; radius: 8
                                    color: planned ? rgba(pal.violet, 0.2) : pal.panel2; border.color: planned ? pal.violet : pal.faint
                                    opacity: card.canWork || (c && c.built) ? 1 : 0.4
                                    Behavior on color { ColorAnimation { duration: 200 } }
                                    Icon { anchors.horizontalCenter: parent.horizontalCenter; y: 4; width: 40; height: 40; size: 12; name: modelData.i; color: pal.cyan }
                                    Text { anchors.horizontalCenter: parent.horizontalCenter; y: 44; color: pal.text; font.family: mono; font.pixelSize: 10; font.bold: true
                                           text: modelData.k + (parent.c ? (parent.c.built ? " ✓" : " " + parent.c.pledges + "/" + parent.c.needed) : "") }
                                    Text { x: 4; y: 58; width: parent.width - 8; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap; color: pal.dim; font.family: mono; font.pixelSize: 8; text: modelData.t }
                                    Text { anchors.horizontalCenter: parent.horizontalCenter; y: 80; visible: !(parent.c && parent.c.built) && card.canWork
                                           text: parent.planned ? "PLEDGED ✓" : "MORE ›"; color: pal.violet; font.family: mono; font.pixelSize: 9; font.bold: true }
                                    MouseArea { anchors.fill: parent; cursorShape: Qt.PointingHandCursor; onClicked: { commonsKind = modelData.k; root.forceActiveFocus() } }
                                }
                            }
                        }
                    }
                    // tend
                    Column {
                        visible: cardTab === "issues" && hasServices(card.r)
                        width: parent.width; spacing: 4
                        readonly property var tend: card.r && card.r.tree ? card.r.tree.tend : null
                        Text { text: "TEND THE SERVICES"; color: pal.cyan; font.family: mono; font.pixelSize: 11; font.bold: true; font.letterSpacing: 1 }
                        Text { width: parent.width; wrapMode: Text.WordWrap; font.family: mono; font.pixelSize: 10
                               color: parent.tend && parent.tend.due_in !== null && parent.tend.due_in <= 0 ? pal.red : pal.dim
                               text: !parent.tend ? "" : (parent.tend.due_in !== null && parent.tend.due_in !== undefined && parent.tend.due_in <= 0 ? "SERVICES STOP TONIGHT. " : "Services run " + parent.tend.due_in + " more day(s). ") + "Tended " + parent.tend.pool + "/" + parent.tend.turns + " — anyone here can help." }
                        TurnSlider { width: parent.width; color: pal.cyan; enabled2: card.canWork
                                     value: card.r ? turnsOf("Keep", { region: card.r.id, key: "" }) : 0; max: me ? me.turns : 0; limit: card.r ? maxFor("Keep", { region: card.r.id, key: "" }) : 0
                                     onMoved: function (v) { setTurns("Keep", { region: card.r.id, key: "" }, v) } }
                    }
                    Repeater {
                        model: (snap.check || []).slice(0, 3)
                        Text { width: cc.width; wrapMode: Text.WordWrap; text: "⚠ " + modelData; color: pal.amber; font.family: mono; font.pixelSize: 10; textFormat: Text.PlainText }
                    }
                }

                // ---- THE TREE
                Item {
                    id: tg
                    visible: cardTab === "tree" && !!tree
                    readonly property var tree: card.r ? card.r.tree : null
                    readonly property var tiers: { var t = []; if (tree) for (var i = 0; i < tree.nodes.length; i++) if (t.indexOf(tree.nodes[i].tier) < 0) t.push(tree.nodes[i].tier); t.sort(); return t }
                    readonly property real colW: (width - 26) / 4
                    readonly property real rowH: 92
                    width: parent.width; height: tiers.length * rowH + 10
                    function pos(n) {
                        var row = tiers.indexOf(n.tier), col = 0
                        for (var i = 0, c = 0; i < tree.nodes.length; i++) if (tree.nodes[i].tier === n.tier) { if (tree.nodes[i].key === n.key) col = c; c++ }
                        return { x: 26 + (col + 0.5) * colW, y: row * rowH + 25, row: row, col: col }
                    }
                    function channel(row) { return row * rowH + 84 }
                    Repeater { model: tg.tiers
                        Text { x: 0; y: index * tg.rowH + 18; text: "T" + modelData; color: pal.dim; font.family: mono; font.pixelSize: 10; font.bold: true } }
                    Canvas {
                        anchors.fill: parent
                        property var deps: [tg.tree, tg.width, tg.height, tg.visible, issueKey]
                        onDepsChanged: requestPaint()
                        onPaint: {
                            var g = getContext("2d"); g.clearRect(0, 0, width, height)
                            if (!tg.tree || !tg.visible) return
                            var ns = tg.tree.nodes
                            for (var pass = 0; pass < 2; pass++)
                            for (var i = 0; i < ns.length; i++) {
                                var to = ns[i], rk = to.requires_keys || []
                                for (var j = 0; j < rk.length; j++) {
                                    var from = nodeByKey(card.r, rk[j]); if (!from) continue
                                    var hot = from.key === issueKey || to.key === issueKey
                                    if ((pass === 0) === hot) continue
                                    var a = tg.pos(from), b = tg.pos(to)
                                    g.beginPath(); g.moveTo(a.x, a.y + 24)
                                    var y1 = tg.channel(a.row)
                                    g.lineTo(a.x, y1)
                                    if (b.row > a.row + 1) {
                                        var lane = 26 + (b.col + (b.x >= a.x ? 0 : 1)) * tg.colW
                                        g.lineTo(lane, y1); var y2 = tg.channel(b.row - 1); g.lineTo(lane, y2); g.lineTo(b.x, y2)
                                    } else g.lineTo(b.x, y1)
                                    g.lineTo(b.x, b.y - 24)
                                    g.strokeStyle = from.status === "solved" ? rgba(pal.green, hot ? 1 : 0.5) : rgba(pal.dim, hot ? 0.85 : 0.28)
                                    g.lineWidth = hot ? 2.5 : 1.5; g.stroke()
                                }
                            }
                        }
                    }
                    Repeater {
                        model: tg.tree ? tg.tree.nodes.length : 0
                        Item {
                            readonly property var n: tg.tree.nodes[index]
                            readonly property var p: tg.pos(n)
                            readonly property color c: n.status === "solved" ? pal.green : n.status === "open" ? pal.amber : rgba(pal.dim, 0.6)
                            x: p.x - 40; y: p.y - 25; width: 80; height: 78
                            Rectangle { anchors.horizontalCenter: parent.horizontalCenter; width: 48; height: 48; radius: n.layer === "Keystone" ? 6 : 24
                                        color: n.status === "solved" ? "#0b2a10" : "#000"; border.color: issueKey === n.key ? pal.text : parent.c; border.width: issueKey === n.key ? 3 : n.status === "locked" ? 1 : 2 }
                            Icon { anchors.horizontalCenter: parent.horizontalCenter; width: 48; height: 48; size: 11; name: nodeIcon(n); color: parent.c }
                            Rectangle { visible: n.service; x: 56; y: 0; width: 13; height: 13; radius: 7; color: "#000"; border.color: pal.cyan
                                        Text { anchors.centerIn: parent; text: "s"; color: pal.cyan; font.pixelSize: 8; font.bold: true } }
                            Rectangle { anchors.horizontalCenter: parent.horizontalCenter; y: 50; width: ttl.paintedWidth + 6; height: ttl.paintedHeight + 2; color: "#06080a" }
                            Text { id: ttl; y: 51; width: parent.width; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap; maximumLineCount: 2; elide: Text.ElideRight
                                   text: n.title; color: n.status === "locked" ? pal.dim : pal.text; font.family: mono; font.pixelSize: 8; textFormat: Text.PlainText }
                            MouseArea { anchors.fill: parent; onClicked: { issueKey = n.key; root.forceActiveFocus() } }
                        }
                    }
                }
            }
        }
    }

    // ================================================================ the big issue card
    Rectangle {
        id: icard
        z: 11.5
        readonly property var r: dv.rr
        readonly property var n: issueKey && issueKey.charAt(0) !== "#" ? nodeByKey(r, issueKey) : null
        readonly property var iss: {
            if (!r) return null
            if (n && n.issue_id !== null && n.issue_id !== undefined) return issueOf(r.id, n.issue_id)
            if (issueKey.charAt(0) === "#") return issueOf(r.id, parseInt(issueKey.slice(1)))
            return null
        }
        readonly property string title: n ? n.title : iss ? iss.title : ""
        readonly property string status: n ? n.status : iss ? "open" : ""
        readonly property color c: status === "solved" ? pal.green : status === "open" ? pal.amber : pal.dim
        readonly property bool canWork: reach(r) === "home" || reach(r) === "here"
        visible: opacity > 0.01
        opacity: issueKey !== "" && districtOpen ? 1 : 0
        scale: issueKey !== "" && districtOpen ? 1 : 0.85
        Behavior on opacity { NumberAnimation { duration: 220 } }
        Behavior on scale { NumberAnimation { duration: 260; easing.type: Easing.OutBack } }
        x: dv.cx - width / 2; y: Math.max(mapTop + 10, dv.cy - height / 2); width: Math.min(600, dv.areaW - 40); height: icol.height + 40; radius: 12
        color: rgba(pal.panel, 0.98); border.color: c; border.width: 2
        MouseArea { anchors.fill: parent; onClicked: root.forceActiveFocus() }
        Text { anchors.right: parent.right; anchors.rightMargin: 16; y: 10; text: "×"; color: pal.dim; font.pixelSize: 24
               MouseArea { anchors.fill: parent; anchors.margins: -8; onClicked: { issueKey = ""; root.forceActiveFocus() } } }
        Column {
            id: icol
            x: 24; y: 20; width: parent.width - 48; spacing: 10
            Row {
                spacing: 16
                Rectangle { width: 84; height: 84; radius: icard.n && icard.n.layer === "Keystone" ? 10 : 42; color: "#000"; border.color: icard.c; border.width: 3
                    Icon { anchors.fill: parent; size: 20; name: icard.n ? nodeIcon(icard.n) : icard.iss ? issueIcon(icard.r, icard.iss) : "issue"; color: icard.c } }
                Column {
                    width: icol.width - 100; spacing: 4; anchors.verticalCenter: parent.verticalCenter
                    Text { width: parent.width; wrapMode: Text.WordWrap; text: icard.title; color: pal.text; font.family: mono; font.pixelSize: 18; font.bold: true; textFormat: Text.PlainText }
                    Text { color: icard.c; font.family: mono; font.pixelSize: 11
                           text: (icard.n ? "tier " + icard.n.tier + (icard.n.layer === "Keystone" ? " · keystone" : "") + " · " : "") + icard.status.toUpperCase()
                                 + (icard.iss ? " · needs " + icard.iss.need + (icard.iss.my_focus ? " (yours: ×2)" : "") : "") }
                }
            }
            Text { width: parent.width; wrapMode: Text.WordWrap; color: pal.text; font.family: mono; font.pixelSize: 12; textFormat: Text.PlainText
                   text: icard.n && icard.n.story ? icard.n.story : icard.iss && icard.iss.story ? icard.iss.story : "" }
            Rectangle { width: parent.width; height: 1; color: pal.faint }
            Text { text: "WHY IT MATTERS"; color: pal.dim; font.family: mono; font.pixelSize: 10; font.letterSpacing: 2 }
            Text { visible: !!icard.iss; width: parent.width; wrapMode: Text.WordWrap; color: pal.magenta; font.family: mono; font.pixelSize: 11
                   text: icard.iss ? "Solving it cuts the Concord's grip here by " + Math.round(icard.iss.grip_cut / 10) + " — every solved issue pushes this district toward FREE." : "" }
            Repeater { model: icard.n ? icard.n.perk : []
                Row { spacing: 8
                    Icon { width: 22; height: 22; size: 7; name: icard.n ? nodeIcon(icard.n) : "issue"; color: pal.green }
                    Text { width: icol.width - 30; wrapMode: Text.WordWrap; anchors.verticalCenter: parent.verticalCenter; color: pal.green; font.family: mono; font.pixelSize: 11; textFormat: Text.PlainText
                           text: modelData + (icard.n.service ? " — a service: keep the district tended" : " — for good") } } }
            Text { visible: !!icard.n && icard.opens.length > 0; width: parent.width; wrapMode: Text.WordWrap; color: pal.cyan; font.family: mono; font.pixelSize: 11; textFormat: Text.PlainText
                   text: "Opens: " + icard.opens.join(", ") }
            Text { visible: !!icard.n && icard.n.status === "locked"; width: parent.width; wrapMode: Text.WordWrap; color: pal.dim; font.family: mono; font.pixelSize: 11; textFormat: Text.PlainText
                   text: icard.n ? "Locked — first: " + icard.n.missing.join(", ") : "" }
            Text { visible: !!icard.n && icard.n.status === "solved"; color: pal.green; font.family: mono; font.pixelSize: 11
                   text: icard.n && icard.n.solved_day ? "Solved on day " + icard.n.solved_day + (icard.n.perk_active === false ? " · LAPSED: tend this district" : "") : "" }
            // work on it
            Column {
                visible: !!icard.iss
                width: parent.width; spacing: 6
                Rectangle { width: parent.width; height: 8; radius: 3; color: rgba(pal.green, 0.15)
                    Rectangle { width: icard.iss ? parent.width * Math.min(1, icard.iss.progress / Math.max(1, icard.iss.required)) : 0; height: 8; radius: 3; color: pal.green
                                Behavior on width { NumberAnimation { duration: 500 } } } }
                Text { color: pal.dim; font.family: mono; font.pixelSize: 10
                       text: icard.iss ? icard.iss.progress + " of " + icard.iss.required + " · each of your turns adds " + icard.iss.my_per_turn + " · others working on it: " + (icard.iss.contributors || []).length : "" }
                Item {
                    width: parent.width; height: 34
                    Text { y: 6; text: icard.canWork ? "YOUR TURNS" : "needs presence here"; color: icard.canWork ? pal.amber : pal.dim; font.family: mono; font.pixelSize: 11; font.bold: true }
                    TurnSlider { x: 120; width: parent.width - 120; color: pal.amber; enabled2: icard.canWork
                                 value: icard.iss && icard.r ? turnsOf("TackleIssue", { region: icard.r.id, issue: icard.iss.id }) : 0
                                 max: me ? me.turns : 0; limit: icard.iss && icard.r ? maxFor("TackleIssue", { region: icard.r.id, issue: icard.iss.id }) : 0
                                 onMoved: function (v) { setTurns("TackleIssue", { region: icard.r.id, issue: icard.iss.id }, v) } }
                }
            }
        }
        readonly property var opens: {
            var out = []
            if (!n || !r || !r.tree) return out
            for (var i = 0; i < r.tree.nodes.length; i++) if ((r.tree.nodes[i].requires_keys || []).indexOf(n.key) >= 0) out.push(r.tree.nodes[i].title)
            return out
        }
    }

    // ================================================================ one layer at a time
    // While the help or a card is open, a click anywhere else closes just that.
    MouseArea {
        z: 11
        anchors.fill: parent
        enabled: legend || issueKey !== "" || commonsKind !== ""
        visible: enabled
        onClicked: { closeTop(); root.forceActiveFocus() }
        Rectangle { anchors.fill: parent; color: "#000000"; opacity: parent.enabled ? 0.45 : 0; Behavior on opacity { NumberAnimation { duration: 200 } } }
    }

    // ================================================================ the commons card
    Rectangle {
        id: ccard
        z: 11.5
        readonly property var r: dv.rr
        readonly property var c: commonsOf(r, commonsKind)
        readonly property bool canWork: reach(r) === "home" || reach(r) === "here"
        readonly property bool planned: r && commonsKind ? findOrder("BuildCommons", { region: r.id, kind: commonsKind }) >= 0 : false
        readonly property var info: ({
            Mesh: { i: "mesh", h: "the Watch", t: "Antennas on the roofs: the street talks without the Concord's wires.", d: "Lowers your exposure here and halves the Watch's reach: fewer raids for everyone here." },
            Ledger: { i: "ledger", h: "the Creditor House", t: "A ledger the neighbourhood keeps itself.", d: "Credit kept here can't be frozen by the Creditor House; trade gets better." },
            Vault: { i: "vault", h: "the Ministry", t: "A hidden archive under the old mill.", d: "Knowledge kept here is safe from the Ministry." } })
        readonly property var it: commonsKind ? info[commonsKind] : null
        visible: opacity > 0.01
        opacity: commonsKind !== "" && districtOpen ? 1 : 0
        scale: commonsKind !== "" && districtOpen ? 1 : 0.85
        Behavior on opacity { NumberAnimation { duration: 220 } }
        Behavior on scale { NumberAnimation { duration: 260; easing.type: Easing.OutBack } }
        x: dv.cx - width / 2; y: Math.max(mapTop + 10, dv.cy - height / 2); width: Math.min(540, dv.areaW - 40); height: ccol.height + 40; radius: 12
        color: rgba(pal.panel, 0.98); border.color: pal.cyan; border.width: 2
        MouseArea { anchors.fill: parent; onClicked: root.forceActiveFocus() }
        Text { anchors.right: parent.right; anchors.rightMargin: 16; y: 10; text: "×"; color: pal.dim; font.pixelSize: 24
               MouseArea { anchors.fill: parent; anchors.margins: -8; onClicked: { commonsKind = ""; root.forceActiveFocus() } } }
        Column {
            id: ccol
            x: 24; y: 20; width: parent.width - 48; spacing: 10
            Row {
                spacing: 16
                Rectangle { width: 84; height: 84; radius: 12; color: "#000"; border.color: pal.cyan; border.width: ccard.c && ccard.c.built ? 3 : 1
                    Icon { anchors.fill: parent; size: 22; name: ccard.it ? ccard.it.i : "build"; color: pal.cyan } }
                Column { anchors.verticalCenter: parent.verticalCenter; spacing: 4
                    Text { text: commonsKind.toUpperCase(); color: pal.text; font.family: mono; font.pixelSize: 20; font.bold: true; font.letterSpacing: 2 }
                    Text { color: ccard.c && ccard.c.built ? pal.green : pal.amber; font.family: mono; font.pixelSize: 11
                           text: !ccard.c ? "not started here" : ccard.c.built ? "BUILT — serving everyone here" : parts ? "site open — waiting for parts" : "being built: " + ccard.c.pledges + " of " + ccard.c.needed + " pledges" } }
            }
            Text { width: parent.width; wrapMode: Text.WordWrap; color: pal.text; font.family: mono; font.pixelSize: 12; text: ccard.it ? ccard.it.t : "" }
            Text { width: parent.width; wrapMode: Text.WordWrap; color: pal.green; font.family: mono; font.pixelSize: 11; text: ccard.it ? "→ " + ccard.it.d : "" }
            Rectangle { width: parent.width; height: 1; color: pal.faint }
            Item { visible: !!parts && !!ccard.c && !ccard.c.built; width: 1; height: 1 }
            Text { visible: !parts; width: parent.width; wrapMode: Text.WordWrap; color: pal.dim; font.family: mono; font.pixelSize: 11
                   text: ccard.r ? "How it's built: communities here pledge 3 turns plus " + ccard.r.pledge_cost.supplies + " supplies, " + ccard.r.pledge_cost.credit + " credit and " + ccard.r.pledge_cost.knowledge + " knowledge each. When enough pledges are in, it stands. Some issues in the tree need it." : "" }
            // with parts: 1) a pledge opens the site, 2) the parts are brought here, 3) it stands
            Column {
                id: recipeCol
                visible: !!parts && !!ccard.r && !(ccard.c && ccard.c.built)
                width: parent.width; spacing: 8
                readonly property var site: ccard.r ? siteOf(ccard.r.id, commonsKind) : null
                readonly property var rec: parts && commonsKind ? parts.recipes[commonsKind] : null
                Text { width: parent.width; wrapMode: Text.WordWrap; color: pal.dim; font.family: mono; font.pixelSize: 11
                       text: (parent.site ? "The site is open. " : "1 · A pledge opens the site (3 turns + " + (ccard.r ? ccard.r.pledge_cost.supplies + " supplies, " + ccard.r.pledge_cost.credit + " credit, " + ccard.r.pledge_cost.knowledge + " knowledge" : "") + "). ")
                             + "2 · Bring the parts here — couriers travel one border a night. 3 · It stands the night they're all in." }
                Repeater {
                    model: recipeCol.rec ? Object.keys(recipeCol.rec) : []
                    Item {
                        id: partRow
                        readonly property string p: modelData
                        readonly property int need: recipeCol.rec ? recipeCol.rec[p] : 0
                        readonly property var pr: partsOf(ccard.r.id)
                        readonly property int here: pr ? (pr.stock[p] || 0) : 0
                        readonly property int miss: recipeCol.site ? (recipeCol.site.missing[p] || 0) : Math.max(0, need - here)
                        width: ccol.width; height: 54
                        Rectangle { anchors.fill: parent; radius: 6; color: pal.panel2; border.color: parent.miss > 0 ? rgba(partCols[parent.p], 0.5) : rgba(pal.green, 0.6) }
                        Icon { x: 8; y: 9; width: 36; height: 36; size: 11; name: partIcon(parent.p); color: partCols[parent.p] }
                        Text { x: 52; y: 8; text: parent.p.toUpperCase() + "  ×" + parent.need; color: pal.text; font.family: mono; font.pixelSize: 12; font.bold: true }
                        Text { x: 52; y: 28; color: parent.miss > 0 ? pal.dim : pal.green; font.family: mono; font.pixelSize: 10
                               text: parent.miss > 0 ? "here " + parent.here + " · still missing " + parent.miss + " · you have " + held(parent.p) : "all here ✓" }
                        Row {
                            anchors.right: parent.right; anchors.rightMargin: 8; anchors.verticalCenter: parent.verticalCenter; spacing: 6
                            visible: parent.miss > 0
                            Btn { visible: held(partRow.p) > 0; label: sendCount(partRow.p, ccard.r.id) > 0 ? "SENT ✓" : "SEND " + Math.min(held(partRow.p), partRow.miss); tint: partCols[partRow.p]
                                  on: sendCount(partRow.p, ccard.r.id) > 0; onClicked: toggleSend(partRow.p, ccard.r.id, Math.min(held(partRow.p), partRow.miss)) }
                            Btn { visible: held(partRow.p) === 0 && !!swapFor(partRow.p); label: swapPlanned(partRow.p) ? "SWAP ✓" : "SWAP"; tint: partCols[partRow.p]
                                  on: swapPlanned(partRow.p); onClicked: toggleSwap(partRow.p) }
                            Btn { visible: held(partRow.p) === 0 && (!swapFor(partRow.p) || craftCost(partRow.p) === 2)
                                  label: craftN(partRow.p) > 0 ? "MAKING ✓" : "MAKE · " + craftCost(partRow.p) + "t"; tint: partCols[partRow.p]; on: craftN(partRow.p) > 0
                                  onClicked: setCraft(partRow.p, craftN(partRow.p) > 0 ? 0 : 1) }
                        }
                    }
                }
                Text { width: parent.width; wrapMode: Text.WordWrap; color: pal.dim; font.family: mono; font.pixelSize: 10
                       text: "SEND: a courier from your home (1 turn); the Concord may stop it crossing a tightly held district without a Mesh. SWAP: one of your parts for one of an AI community's (1 turn). MAKE: your own kind takes 2 turns a part, other kinds 4. Parts you make today can be sent tomorrow." }
            }
            Item {
                width: parent.width; height: 40
                // with parts, an open site needs parts, not another pledge
                visible: !(ccard.c && ccard.c.built) && !(parts && ccard.c && !ccard.planned)
                Text { anchors.verticalCenter: parent.verticalCenter; width: parent.width - 170; wrapMode: Text.WordWrap; font.family: mono; font.pixelSize: 11
                       color: ccard.canWork ? pal.dim : pal.red
                       text: ccard.canWork ? (ccard.planned ? "Your pledge is in today's orders." : "Pledge today?") : "You need presence here to pledge." }
                Btn { anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter; visible: ccard.canWork
                      label: ccard.planned ? "PLEDGED ✓ (undo)" : "PLEDGE · 3 turns"; tint: pal.violet; on: ccard.planned
                      onClicked: toggleBuild(ccard.r.id, commonsKind) }
            }
        }
    }

    // ================================================================ top bar
    Rectangle {
        x: 0; y: 0; width: parent.width; height: 64; color: rgba("#000000", 0.9); z: 10
        Rectangle { anchors.bottom: parent.bottom; width: parent.width; height: 1; color: pal.faint }
        Text { x: 24; y: 13; text: "UNDERGROWTH"; color: pal.green; font.family: mono; font.pixelSize: 18; font.bold: true; font.letterSpacing: 3 }
        Text { x: 24; y: 38; text: "QUICK GAME · SOLO"; color: pal.dim; font.family: mono; font.pixelSize: 10; font.letterSpacing: 2 }
        Row {
            x: 214; y: 16; spacing: 8
            Btn { label: "?"; tint: pal.cyan; on: legend; onClicked: legend = !legend }
            Btn { label: "YOU"; tint: pal.green; on: drawer === "profile"; visible: !!view; onClicked: drawer = drawer === "profile" ? "" : "profile" }
            Btn { label: "CHRONICLE"; tint: pal.green; on: drawer === "chronicle"; visible: !!view; onClicked: drawer = drawer === "chronicle" ? "" : "chronicle" }
            Btn { label: "COMMUNITIES"; tint: pal.green; on: drawer === "communities"; visible: !!view; onClicked: drawer = drawer === "communities" ? "" : "communities" }
        }
        Row {
            visible: !!view
            anchors.horizontalCenter: parent.horizontalCenter; anchors.horizontalCenterOffset: 60; y: 12; spacing: 4
            Repeater {
                model: view ? view.max_days : 0
                Rectangle {
                    width: Math.min(18, 250 / Math.max(1, view.max_days)); height: 8; radius: 1
                    color: index < view.day - 1 ? rgba(pal.green, 0.55) : index === view.day - 1 ? pal.green : "transparent"
                    border.color: index === view.day - 1 ? pal.green : pal.faint; border.width: 1
                    Behavior on color { ColorAnimation { duration: 500 } }
                }
            }
        }
        Text { visible: !!view; anchors.horizontalCenter: parent.horizontalCenter; anchors.horizontalCenterOffset: 60; y: 28
               text: view ? "DAY " + Math.min(view.day, view.max_days) + " / " + view.max_days : ""
               color: pal.text; font.family: mono; font.pixelSize: 18; font.bold: true; font.letterSpacing: 2 }
        // your numbers: click for what they mean
        Row {
            visible: !!me
            anchors.right: parent.right; anchors.rightMargin: 24; y: 14; spacing: 18
            Repeater {
                model: me ? [{ i: "people", v: me.res.people, c: pal.green }, { i: "supplies", v: me.res.supplies, c: pal.amber },
                             { i: "credit", v: me.res.credit, c: pal.amber }, { i: "knowledge", v: me.res.knowledge, c: pal.cyan }] : []
                Row {
                    spacing: 5
                    Icon { width: 30; height: 36; size: 11; name: modelData.i; color: modelData.c }
                    Count { anchors.verticalCenter: parent.verticalCenter; value: modelData.v; color: pal.text; font.family: mono; font.pixelSize: 20; font.bold: true }
                }
            }
            Row {
                spacing: 5
                Icon { width: 30; height: 36; size: 11; name: "free"; color: pal.green }
                Text { anchors.verticalCenter: parent.verticalCenter; text: view ? view.accord.freed + "/" + view.accord.need : ""; color: pal.green; font.family: mono; font.pixelSize: 20; font.bold: true }
            }
            MouseArea { width: 1; height: 1 }
        }
        MouseArea {
            enabled: !!me
            anchors.right: parent.right; width: 560; height: parent.height
            onClicked: { drawer = drawer === "profile" ? "" : "profile"; root.forceActiveFocus() }
        }
    }

    // ================================================================ bottom bar
    Rectangle {
        z: 10
        x: 0; width: parent.width; height: 100; color: rgba("#000000", 0.92)
        y: playing && !replay ? parent.height - 100 : parent.height + 10
        Behavior on y { NumberAnimation { duration: 300; easing.type: Easing.OutCubic } }
        Rectangle { width: parent.width; height: 1; color: pal.faint }
        Column {
            x: 24; y: 14; spacing: 8
            Text { text: "TURNS  " + turnsLeft() + " LEFT of " + (me ? me.turns : 0); color: turnsLeft() > 0 ? pal.dim : pal.green; font.family: mono; font.pixelSize: 11; font.letterSpacing: 2 }
            Row {
                spacing: 3
                Repeater {
                    model: me ? me.turns : 0
                    Rectangle {
                        readonly property var o: orderAtTurn(index)
                        width: Math.min(14, 300 / Math.max(1, me.turns) - 3); height: 26; radius: 2
                        color: o ? rgba(orderColor(o), 0.8) : "transparent"
                        border.color: o ? "transparent" : pal.dim; border.width: 1
                        Behavior on color { ColorAnimation { duration: 180 } }
                    }
                }
            }
        }
        // PRODUCE: not tied to a district, always here
        Column {
            x: 340; y: 14; spacing: 4
            Row { spacing: 6
                Icon { width: 20; height: 20; size: 7; name: "produce"; color: pal.cyan }
                Text { anchors.verticalCenter: parent.verticalCenter; text: "PRODUCE"; color: pal.cyan; font.family: mono; font.pixelSize: 11; font.bold: true; font.letterSpacing: 1 }
                Text { anchors.verticalCenter: parent.verticalCenter; color: pal.dim; font.family: mono; font.pixelSize: 9
                       text: me ? me.days_food + " days of food" : "" } }
            TurnSlider { width: 250; color: pal.cyan; value: turnsOf("Produce", {}); max: me ? me.turns : 0; limit: maxFor("Produce", {})
                         onMoved: function (v) { setTurns("Produce", {}, v) } }
        }
        // MAKE: parts of your kind (quick games with parts)
        Column {
            visible: !!parts
            x: 610; y: 12; spacing: 4
            Text { text: "MAKE YOUR PARTS · 2t each"; color: "#ffd27a"; font.family: mono; font.pixelSize: 11; font.bold: true; font.letterSpacing: 1 }
            Repeater {
                model: parts ? parts.crafts : []
                Row {
                    spacing: 6
                    readonly property int n: craftN(modelData)
                    Icon { width: 22; height: 22; size: 7; name: partIcon(modelData); color: partCols[modelData] }
                    Text { width: 96; anchors.verticalCenter: parent.verticalCenter; text: modelData + " · have " + held(modelData); color: pal.text; font.family: mono; font.pixelSize: 10 }
                    Btn { width: 24; height: 22; label: "−"; tint: partCols[modelData]; onClicked: setCraft(modelData, parent.n - 1) }
                    Text { width: 20; horizontalAlignment: Text.AlignHCenter; anchors.verticalCenter: parent.verticalCenter; text: "+" + parent.n; color: parent.n > 0 ? partCols[modelData] : pal.dim; font.family: mono; font.pixelSize: 12; font.bold: true }
                    Btn { width: 24; height: 22; label: "+"; tint: partCols[modelData]; onClicked: setCraft(modelData, parent.n + 1) }
                }
            }
        }
        Flickable {
            x: parts ? 880 : 620; y: 0; height: 100; width: parent.width - x - 300; clip: true
            contentWidth: chips.width; flickableDirection: Flickable.HorizontalFlick
            Row {
                id: chips
                y: 24; spacing: 10
                Repeater {
                    model: plan
                    Rectangle {
                        width: 180; height: 52; radius: 6; color: pal.panel2
                        border.color: rgba(orderColor(modelData), 0.6); border.width: 1
                        opacity: 0; Component.onCompleted: opacity = 1
                        Behavior on opacity { NumberAnimation { duration: 250 } }
                        Icon { x: 6; y: 8; width: 36; height: 36; size: 11; name: orderIcon(modelData); color: orderColor(modelData) }
                        Text { x: 46; y: 8; width: 110; elide: Text.ElideRight; text: orderTitle(modelData); color: pal.text; font.family: mono; font.pixelSize: 12; font.bold: true; textFormat: Text.PlainText }
                        Text { x: 46; y: 27; width: 126; elide: Text.ElideRight; text: orderWhere(modelData); color: pal.dim; font.family: mono; font.pixelSize: 11; textFormat: Text.PlainText }
                        Text { x: parent.width - 18; y: 4; text: "×"; color: pal.dim; font.pixelSize: 15
                               MouseArea { anchors.fill: parent; anchors.margins: -6; onClicked: { removeOrder(index); root.forceActiveFocus() } } }
                        MouseArea { x: 0; width: parent.width - 24; height: parent.height
                                    onClicked: { var k = kindOf(modelData), b = modelData[k]
                                                 if (k === "TackleIssue") { var iss = issueOf(b.region, b.issue); if (iss) openIssue(b.region, iss) }
                                                 else if (b.region !== undefined) openDistrict(b.region); else drawer = "profile"; root.forceActiveFocus() } }
                    }
                }
                Text { visible: plan.length === 0; y: 16; text: "Click a district to act there"; color: pal.dim; font.family: mono; font.pixelSize: 13 }
            }
        }
        Rectangle {
            id: sealBtn
            anchors.right: parent.right; anchors.rightMargin: 24; anchors.verticalCenter: parent.verticalCenter
            width: 250; height: 60; radius: 8
            readonly property color c: sealArmed ? pal.amber : pal.green
            color: sealMa.containsMouse || sealArmed ? rgba(c, 0.3) : rgba(c, 0.14); border.color: c; border.width: 2
            Behavior on color { ColorAnimation { duration: 200 } }
            SequentialAnimation on scale { loops: Animation.Infinite; running: sealArmed
                NumberAnimation { to: 1.04; duration: 400 } NumberAnimation { to: 1; duration: 400 } }
            Text { anchors.centerIn: parent; text: busy ? "…" : sealArmed ? "SEAL? press again" : "SEAL DAY " + (view ? view.day : "")
                   color: parent.c; font.family: mono; font.pixelSize: sealArmed ? 15 : 18; font.bold: true; font.letterSpacing: 2 }
            Text { anchors.horizontalCenter: parent.horizontalCenter; anchors.top: parent.bottom; anchors.topMargin: 2
                   text: sealArmed ? (turnsLeft() > 0 ? turnsLeft() + " turns still unused!" : "the day opens at once") : (turnsLeft() > 0 ? turnsLeft() + " turns unused · space" : "all turns planned · space")
                   color: sealArmed && turnsLeft() > 0 ? pal.amber : pal.dim; font.family: mono; font.pixelSize: 9 }
            MouseArea { id: sealMa; anchors.fill: parent; hoverEnabled: true; onClicked: { seal(); root.forceActiveFocus() } }
        }
    }
    function orderAtTurn(t) {
        var acc = 0
        for (var i = 0; i < plan.length; i++) { acc += cost(plan[i]); if (t < acc) return plan[i] }
        return null
    }

    // ================================================================ the drawer (left): you, the chronicle, the communities
    Rectangle {
        id: drw
        z: 9
        x: drawer !== "" ? 16 : -width - 20
        Behavior on x { NumberAnimation { duration: 360; easing.type: Easing.OutCubic } }
        visible: x > -width - 10
        y: mapTop + 6; width: 440; height: mapBottom - mapTop - 14; radius: 10
        color: rgba(pal.panel, 0.98); border.color: rgba(pal.green, 0.5)
        MouseArea { anchors.fill: parent; onClicked: root.forceActiveFocus() }
        Text { anchors.right: parent.right; anchors.rightMargin: 14; y: 8; text: "×"; color: pal.dim; font.pixelSize: 22; z: 2
               MouseArea { anchors.fill: parent; anchors.margins: -8; onClicked: { drawer = ""; root.forceActiveFocus() } } }
        Flickable {
            anchors.fill: parent; anchors.margins: 1; clip: true
            contentHeight: dcol.height + 30
            Column {
                id: dcol
                x: 20; y: 16; width: drw.width - 40; spacing: 10

                // ---- YOU
                Column {
                    visible: drawer === "profile" && !!me
                    width: parent.width; spacing: 10
                    Text { text: me ? me.name.toUpperCase() : ""; color: pal.green; font.family: mono; font.pixelSize: 18; font.bold: true; font.letterSpacing: 2; textFormat: Text.PlainText }
                    Text { text: me ? "focus: " + me.focus.join(" + ") + " — issues needing these go twice as fast" : ""; width: parent.width; wrapMode: Text.WordWrap; color: pal.dim; font.family: mono; font.pixelSize: 10 }
                    Repeater {
                        model: !me ? [] : [
                            { i: "people", c: pal.green, t: "People", v: me.res.people + (me.yesterday ? "  (" + (me.res.people - me.yesterday.people >= 0 ? "+" : "") + (me.res.people - me.yesterday.people) + ")" : ""), d: "Your members. More people = more influence and more done per turn, but they eat." },
                            { i: "supplies", c: pal.amber, t: "Supplies", v: me.res.supplies + " · eat " + me.upkeep + "/day · " + me.days_food + " days left", d: "Food. Run out and people leave. PRODUCE or trade credit for it." },
                            { i: "credit", c: pal.amber, t: "Credit", v: String(me.res.credit), d: "Money: pledges for commons cost credit; it can buy supplies." },
                            { i: "knowledge", c: pal.cyan, t: "Knowledge", v: String(me.res.knowledge), d: "Pledges cost knowledge; spent on issues it adds progress." },
                            { i: "turns", c: pal.green, t: "Turns", v: me.turns + " a day", d: "Your time each day. Free-time issues (hourglass) add more, up to +4." },
                            { i: "eye", c: pal.red, t: "Exposure", v: Math.round(me.exposure / 10) + " · raid chance " + (me.raid ? me.raid.chance_pct : 0) + "%", d: "How visible you are to the Concord. Recruiting and pushing back raise it; a Mesh lowers it." },
                            { i: "shield", c: pal.violet, t: "Morale", v: Math.round(me.morale / 10) + " (" + (me.morale >= 700 ? "high" : me.morale >= 400 ? "steady" : "low") + ")", d: "Low morale makes everything weaker." },
                            { i: "free", c: pal.green, t: "Score", v: String(me.score), d: "Your share in the parallel society: issues, commons, districts. The leaders write the Accord." }]
                        Row {
                            spacing: 10
                            Icon { width: 34; height: 34; size: 10; name: modelData.i; color: modelData.c }
                            Column { width: dcol.width - 44
                                Row { spacing: 8
                                    Text { text: modelData.t; color: pal.text; font.family: mono; font.pixelSize: 12; font.bold: true }
                                    Text { text: modelData.v; color: modelData.c; font.family: mono; font.pixelSize: 12 } }
                                Text { width: parent.width; wrapMode: Text.WordWrap; text: modelData.d; color: pal.dim; font.family: mono; font.pixelSize: 9 } }
                        }
                    }
                    Rectangle { visible: !!parts; width: parent.width; height: 1; color: pal.faint }
                    Text { visible: !!parts; text: "PARTS · what you hold and make"; color: "#ffd27a"; font.family: mono; font.pixelSize: 11; font.bold: true; font.letterSpacing: 1 }
                    Repeater {
                        model: parts ? parts.kinds : []
                        Row {
                            spacing: 8
                            readonly property int n: craftN(modelData)
                            Icon { width: 26; height: 26; size: 8; name: partIcon(modelData); color: partCols[modelData] }
                            Text { width: 190; anchors.verticalCenter: parent.verticalCenter; color: pal.text; font.family: mono; font.pixelSize: 10
                                   text: modelData + " · have " + held(modelData) + " · " + craftCost(modelData) + "t" + (craftCost(modelData) === 2 ? " (yours)" : "") }
                            Btn { width: 24; height: 22; label: "−"; tint: partCols[modelData]; onClicked: setCraft(modelData, parent.n - 1) }
                            Text { width: 22; horizontalAlignment: Text.AlignHCenter; anchors.verticalCenter: parent.verticalCenter; text: "+" + parent.n; color: parent.n > 0 ? partCols[modelData] : pal.dim; font.family: mono; font.pixelSize: 12; font.bold: true }
                            Btn { width: 24; height: 22; label: "+"; tint: partCols[modelData]; onClicked: setCraft(modelData, parent.n + 1) }
                        }
                    }
                    Rectangle { width: parent.width; height: 1; color: pal.faint }
                    Text { text: "PRODUCE · not tied to a district"; color: pal.cyan; font.family: mono; font.pixelSize: 11; font.bold: true; font.letterSpacing: 1 }
                    Text { width: parent.width; wrapMode: Text.WordWrap; color: pal.dim; font.family: mono; font.pixelSize: 10
                           text: me ? "Your community works: each turn gives +" + me.yield.supplies + " supplies, +" + me.yield.credit + " credit, +" + me.yield.knowledge + " knowledge." : "" }
                    TurnSlider { width: parent.width; color: pal.cyan; value: turnsOf("Produce", {}); max: me ? me.turns : 0; limit: maxFor("Produce", {})
                                 onMoved: function (v) { setTurns("Produce", {}, v) } }
                    Repeater {
                        model: (snap.advice || []).slice(0, 3)
                        Text { width: dcol.width; wrapMode: Text.WordWrap; text: "› " + modelData.text; color: modelData.level === "warn" ? pal.amber : pal.dim; font.family: mono; font.pixelSize: 10; textFormat: Text.PlainText }
                    }
                }

                // ---- CHRONICLE
                Column {
                    visible: drawer === "chronicle"
                    width: parent.width; spacing: 10
                    Text { text: "THE CHRONICLE"; color: pal.green; font.family: mono; font.pixelSize: 18; font.bold: true; font.letterSpacing: 2 }
                    Text { visible: (snap.chronicle || []).length === 0; text: "Nothing yet: seal your first day."; color: pal.dim; font.family: mono; font.pixelSize: 11 }
                    Repeater {
                        model: snap.chronicle || []
                        Column {
                            width: dcol.width; spacing: 3
                            Text { text: "DAY " + modelData.day; color: pal.amber; font.family: mono; font.pixelSize: 12; font.bold: true }
                            Repeater { model: (modelData.private || [])
                                Text { width: dcol.width; wrapMode: Text.WordWrap; text: "◆ " + modelData; color: pal.green; font.family: mono; font.pixelSize: 10; textFormat: Text.PlainText } }
                            Repeater { model: (modelData.events || [])
                                Text { width: dcol.width; wrapMode: Text.WordWrap; text: "· " + modelData; color: pal.text; font.family: mono; font.pixelSize: 10; textFormat: Text.PlainText } }
                        }
                    }
                }

                // ---- COMMUNITIES
                Column {
                    visible: drawer === "communities" && !!view
                    width: parent.width; spacing: 10
                    Text { text: "COMMUNITIES"; color: pal.green; font.family: mono; font.pixelSize: 18; font.bold: true; font.letterSpacing: 2 }
                    Text { width: parent.width; wrapMode: Text.WordWrap; color: pal.dim; font.family: mono; font.pixelSize: 10
                           text: view ? "The Accord: " + view.accord.freed + " of " + view.accord.need + " districts free" + (view.accord.held ? ", held " + view.accord.held + " of " + view.accord.hold_days + " days" : "") + ". The top communities by score write it." : "" }
                    Repeater {
                        model: view ? view.communities.slice().sort(function (a, b) { return (a.rank || 99) - (b.rank || 99) }) : []
                        Rectangle {
                            width: dcol.width; height: 52; radius: 6
                            color: modelData.me ? rgba(pal.green, 0.08) : pal.panel2; border.color: modelData.me ? pal.green : pal.faint
                            Rectangle { x: 10; y: 14; width: 22; height: 22; radius: 11; color: rgba(commColor(modelData), 0.3); border.color: commColor(modelData); border.width: 2 }
                            Text { x: 42; y: 7; width: parent.width - 150; elide: Text.ElideRight; text: (modelData.rank ? "#" + modelData.rank + "  " : "") + (modelData.me ? modelData.name + " (you)" : modelData.name)
                                   color: pal.text; font.family: mono; font.pixelSize: 12; font.bold: true; textFormat: Text.PlainText }
                            Text { x: 42; y: 27; width: parent.width - 150; elide: Text.ElideRight; color: pal.dim; font.family: mono; font.pixelSize: 9; textFormat: Text.PlainText
                                   text: (modelData.where || []).map(function (w) { return w.region }).join(", ") }
                            Column { anchors.right: parent.right; anchors.rightMargin: 10; y: 7
                                Text { anchors.right: parent.right; text: modelData.score + " pts"; color: pal.green; font.family: mono; font.pixelSize: 12; font.bold: true }
                                Text { anchors.right: parent.right; text: modelData.people + " people"; color: pal.dim; font.family: mono; font.pixelSize: 9 } }
                        }
                    }
                }
            }
        }
    }

    // ================================================================ legend
    Rectangle {
        visible: opacity > 0.01
        opacity: legend ? 1 : 0
        Behavior on opacity { NumberAnimation { duration: 200 } }
        z: 12
        anchors.centerIn: parent; width: Math.min(parent.width - 60, 1040); height: Math.min(parent.height - 100, 700); radius: 12
        color: rgba(pal.panel, 0.98); border.color: pal.cyan; border.width: 2
        MouseArea { anchors.fill: parent }
        Text { x: 28; y: 20; text: "WHAT THE ICONS MEAN"; color: pal.cyan; font.family: mono; font.pixelSize: 18; font.bold: true; font.letterSpacing: 3 }
        Text { anchors.right: parent.right; anchors.rightMargin: 22; y: 16; text: "×"; color: pal.dim; font.pixelSize: 26
               MouseArea { anchors.fill: parent; anchors.margins: -8; onClicked: { legend = false; root.forceActiveFocus() } } }
        Row {
            x: 28; y: 64; spacing: 40
            Column {
                width: 470; spacing: 8
                Text { text: "ISSUES — the icon is what solving it gives"; color: pal.amber; font.family: mono; font.pixelSize: 11; font.letterSpacing: 1 }
                Repeater {
                    model: iconMeanings
                    Row { spacing: 10
                        Rectangle { width: 34; height: 34; radius: 17; color: "#000"; border.color: pal.green; border.width: 2
                                    Icon { anchors.fill: parent; size: 9; name: modelData.i; color: pal.green } }
                        Column { anchors.verticalCenter: parent.verticalCenter
                            Text { text: modelData.t; color: pal.text; font.family: mono; font.pixelSize: 12; font.bold: true }
                            Text { text: modelData.d; color: pal.dim; font.family: mono; font.pixelSize: 10 } } }
                }
            }
            Column {
                width: 470; spacing: 8
                Text { text: "ON THE MAP"; color: pal.amber; font.family: mono; font.pixelSize: 11; font.letterSpacing: 1 }
                Repeater {
                    model: [{ i: "issue", c: "#ffb300", t: "open issues", d: "how many there are to work on" },
                            { i: "mesh", c: "#00e5ff", t: "Mesh · Ledger · Vault", d: "commons built there (dim: being pledged)" },
                            { i: "eye", c: "#ff3355", t: "crackdown", d: "the Concord strikes here today: PUSH BACK to blunt it" },
                            { i: "people", c: "#39ff14", t: "dots", d: "communities there: green ring = you, colours as in COMMUNITIES; bigger = more influence" },
                            { i: "free", c: "#39ff14", t: "colour · bar", d: "colour = the house holding it most; the bar = grip left above the free line" }]
                    Row { spacing: 10
                        Icon { width: 34; height: 34; size: 9; name: modelData.i; color: modelData.c }
                        Column { anchors.verticalCenter: parent.verticalCenter
                            Text { text: modelData.t; color: pal.text; font.family: mono; font.pixelSize: 12; font.bold: true }
                            Text { width: 420; wrapMode: Text.WordWrap; text: modelData.d; color: pal.dim; font.family: mono; font.pixelSize: 10 } } }
                }
                Item { width: 1; height: 6 }
                Text { visible: !!parts; text: "PARTS"; color: "#ffd27a"; font.family: mono; font.pixelSize: 11; font.letterSpacing: 1 }
                Row { visible: !!parts; spacing: 14
                    Repeater { model: ["tools", "signal", "plans", "funds"]
                        Row { spacing: 4
                            Icon { width: 24; height: 24; size: 7; name: partIcon(modelData); color: partCols[modelData] }
                            Text { anchors.verticalCenter: parent.verticalCenter; text: modelData; color: pal.text; font.family: mono; font.pixelSize: 10 } } } }
                Text { visible: !!parts; width: 470; wrapMode: Text.WordWrap; color: pal.dim; font.family: mono; font.pixelSize: 10
                       text: "Every focus makes one kind (MAKE, bottom bar). Commons need parts of several kinds brought to their district: SEND by courier (◆ on the map, one border a night — patrols may stop it) or SWAP with an AI community." }
                Item { width: 1; height: 6 }
                Text { text: "IN A DISTRICT"; color: pal.amber; font.family: mono; font.pixelSize: 11; font.letterSpacing: 1 }
                Text { width: 470; wrapMode: Text.WordWrap; color: pal.dim; font.family: mono; font.pixelSize: 10
                       text: "Glowing dots are people (yours green, others in their colours); squares are the Concord's patrols, in the colour of the house holding the district — fewer as its grip weakens. The three plots are Mesh, Ledger and Vault: lit when built, a turning amber arc while pledges come in; click one. The circles in the middle are its open issues (where you're present): click one.\n\nIn THE TREE, lines lead from an issue to what it opens; s = a service that needs the district tended." }
            }
        }
        Text { anchors.horizontalCenter: parent.horizontalCenter; anchors.bottom: parent.bottom; anchors.bottomMargin: 12
               text: "? or H · P you · C chronicle · L communities · space seal (twice) · Esc back"; color: pal.dim; font.family: mono; font.pixelSize: 10 }
    }

    // ================================================================ core too old / start / the end
    Rectangle {
        visible: snap.mode === "oldcore"
        z: 13
        anchors.centerIn: parent; width: 640; height: 260; radius: 12
        color: rgba(pal.panel, 0.97); border.color: pal.amber; border.width: 2
        Column {
            anchors.centerIn: parent; width: parent.width - 80; spacing: 14
            Text { anchors.horizontalCenter: parent.horizontalCenter; text: "UPDATE UNDERGROWTH CORE"; color: pal.amber; font.family: mono; font.pixelSize: 22; font.bold: true; font.letterSpacing: 3 }
            Text { width: parent.width; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap; color: pal.text; font.family: mono; font.pixelSize: 13
                   text: "The quick game needs Undergrowth Core 0.9.16 or newer, and the one installed doesn't answer.\n\nOpen Package Manager, search \"Undergrowth Core\" and press UPGRADE. This screen starts the game by itself once the new core is running." }
        }
    }
    Rectangle {
        visible: snap.mode === "none" || (!!view && !!view.outcome && !replay)
        z: 13
        anchors.centerIn: parent; width: 620; height: 330; radius: 12
        color: rgba(pal.panel, 0.97); border.color: pal.green; border.width: 2
        scale: visible ? 1 : 0.9
        Behavior on scale { NumberAnimation { duration: 300; easing.type: Easing.OutBack } }
        Column {
            anchors.centerIn: parent; width: parent.width - 80; spacing: 16
            Text { anchors.horizontalCenter: parent.horizontalCenter; text: view && view.outcome ? (view.outcome.Accord ? "THE ACCORD" : "THE CONCORD HOLDS") : "A QUICK GAME"
                   color: pal.green; font.family: mono; font.pixelSize: 26; font.bold: true; font.letterSpacing: 4 }
            Text { width: parent.width; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap; color: pal.text; font.family: mono; font.pixelSize: 13
                   textFormat: Text.PlainText
                   text: view && view.outcome ? outcomeText(view.outcome)
                         : "Fourteen days. Nineteen districts under the Concord's four houses. You and six other communities build a parallel society: solve local issues, recruit, push back. Free eight districts and hold them for two days, and the Accord is yours.\n\nNo clock: the day opens when you seal it." }
            Rectangle {
                anchors.horizontalCenter: parent.horizontalCenter
                width: 260; height: 54; radius: 8; color: ngMa.containsMouse ? rgba(pal.green, 0.3) : rgba(pal.green, 0.16); border.color: pal.green; border.width: 2
                Text { anchors.centerIn: parent; text: view && view.outcome ? "PLAY AGAIN" : "START"; color: pal.green; font.family: mono; font.pixelSize: 18; font.bold: true; font.letterSpacing: 3 }
                MouseArea { id: ngMa; anchors.fill: parent; hoverEnabled: true; onClicked: { newGame(); root.forceActiveFocus() } }
            }
        }
    }
    Rectangle {
        z: 14
        anchors.horizontalCenter: parent.horizontalCenter; height: 34; width: tt.implicitWidth + 40; radius: 6
        y: root.toast !== "" ? 76 : 30
        opacity: root.toast !== "" ? 1 : 0
        Behavior on y { NumberAnimation { duration: 250 } }
        Behavior on opacity { NumberAnimation { duration: 250 } }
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

        function signal(ctx, x, y, s, c) { // a mast with waves
            stroke(ctx, c, Math.max(1.5, s / 6))
            ctx.beginPath(); ctx.moveTo(x, y + s); ctx.lineTo(x, y - s * 0.2); ctx.stroke()
            ctx.beginPath(); ctx.arc(x, y - s * 0.3, s * 0.18, 0, Math.PI * 2); ctx.stroke()
            ctx.beginPath(); ctx.arc(x, y - s * 0.3, s * 0.55, Math.PI * 1.15, Math.PI * 1.85); ctx.stroke()
            ctx.beginPath(); ctx.arc(x, y - s * 0.3, s * 0.9, Math.PI * 1.2, Math.PI * 1.8); ctx.stroke()
        }
        function plans(ctx, x, y, s, c) { // a blueprint: a sheet with a grid and a fold
            stroke(ctx, c, Math.max(1.5, s / 6))
            ctx.beginPath(); ctx.moveTo(x - s * 0.8, y - s * 0.8); ctx.lineTo(x + s * 0.4, y - s * 0.8); ctx.lineTo(x + s * 0.8, y - s * 0.4)
            ctx.lineTo(x + s * 0.8, y + s * 0.8); ctx.lineTo(x - s * 0.8, y + s * 0.8); ctx.closePath(); ctx.stroke()
            ctx.beginPath(); ctx.moveTo(x - s * 0.4, y - s * 0.2); ctx.lineTo(x + s * 0.4, y - s * 0.2); ctx.moveTo(x - s * 0.4, y + s * 0.25); ctx.lineTo(x + s * 0.4, y + s * 0.25)
            ctx.moveTo(x, y - s * 0.5); ctx.lineTo(x, y + s * 0.55); ctx.stroke()
        }
        function draw(name, ctx, x, y, s, c) { var f = ic[name]; if (typeof f === "function") f(ctx, x, y, s, c) }
    }
}
