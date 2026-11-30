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
    // Who each focus is, what it gives you, and why you'd pick it (RULES §2.3).
    readonly property var focusInfo: ({
        Weavers: { who: "Networkers who knit people and news together — messengers, mesh-builders, the ones who know who knows whom.",
                   edge: "+2 turns every day: more of everything.", counters: "the Watch (surveillance)",
                   good: "Flexible; the most turns at the table.", bad: "No production bonus." },
        Archivists: { who: "Keepers of records, libraries and evidence — they remember what the Concord wants forgotten.",
                   edge: "PRODUCE gives +2 knowledge per turn; knowledge speeds up issues.", counters: "the Patronage (corruption)",
                   good: "Finishes hard issues fast.", bad: "Short on food and credit." },
        Growers: { who: "Gardeners and farmers who feed the street — seed swaps, allotments, kitchens.",
                   edge: "PRODUCE gives +3 supplies per turn.", counters: "the Ministry of Continuity (stagnation)",
                   good: "Never starves; can feed allies.", bad: "Little credit or knowledge." },
        Makers: { who: "Repairers, builders and tinkerers — tool libraries, workshops, fixing what others throw away.",
                   edge: "PRODUCE gives +1 supplies and +1 credit per turn.", counters: "the Ministry of Continuity (stagnation)",
                   good: "Balanced economy; good at commons.", bad: "No single big strength." },
        Mutualists: { who: "Mutual aid and shared money — lending circles, co-ops, debt strikes.",
                   edge: "PRODUCE gives +2 credit per turn; credit buys food (TRADE) and posts pact bonds.", counters: "Creditor House (debt)",
                   good: "Rich in credit; good at pacts and trade.", bad: "Credit isn't food — trade it." },
        Organisers: { who: "People who bring people — meetings, door-knocking, getting a street to show up.",
                   edge: "+1 turn a day, and RECRUIT brings in twice as many people.", counters: "none directly",
                   good: "Grows fast; holds regions with influence.", bad: "Growth costs food and draws the Concord's eye." },
        Wardens: { who: "Those who keep the community safe — safe houses, watching the watchers, walking each other home.",
                   edge: "Half the exposure from recruiting and campaigns; LIE LOW twice as strong; raids 25% less likely; +50% defence when pushed; spies against you get caught more.", counters: "none directly",
                   good: "Hard to raid, hard to push out.", bad: "No production bonus." },
        Envoys: { who: "Go-betweens who build trust between communities — alliances, shared projects.",
                   edge: "AID you send arrives +25% and earns about twice the score and trust; extra trust from joint solves.", counters: "none directly",
                   good: "Thrives at a cooperative table.", bad: "Needs others to work with." }
    })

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
    // Minutes while more than a minute is left, seconds only in the last minute:
    // the text then changes once a minute, so the window isn't repainted every second.
    // Players whose seal for today is in the log (contents secret, the seal itself public).
    // Seconds until a pending join is admitted: joins count from the next day whose order window
    // hasn't started yet, i.e. at the end of the next reveal window after today's orders.
    function joinLeft() {
        if (!root.net) return 0
        if (root.net.phase === "waiting") return root.startLeft()
        if (root.net.phase === "orders") return root.phaseLeft() + root.net.reveal_slots
        return root.phaseLeft() + root.net.day_slots  // in a reveal window: the whole next day, then its reveal
    }
    function revealedCount() { return root.net ? root.net.players.filter(function (p) { return p.reveal === "revealed" }).length : 0 }
    function sealedYesterday() { return root.net ? root.net.players.filter(function (p) { return p.reveal === "revealed" || p.reveal === "waiting" }).length : 0 }
    // Progressive disclosure (ADR-0035): little by default, "details ›" opens the rest.
    property string detailsTitle: ""
    property string detailsBody: ""
    function showDetails(title, body) { root.detailsTitle = title; root.detailsBody = body }
    function issueDetails(i) {
        var per = i.my_per_turn || 1
        var alone = Math.ceil(i.remaining / per)
        var who = (i.contributors || []).map(function (c) { return c.name + " " + c.value }).join(", ")
        return (i.title ? i.title + "\n" + (i.story || "") + "\n\n" : "")
            + "NEEDS     " + i.need + (i.my_focus ? "  (your focus: ×2)" : "") + "\n"
            + "PROGRESS  " + i.progress + " / " + i.required + "  — " + i.remaining + " to go\n"
            + "YOU       +" + per + " per turn  (1 + people/10, people capped at 200; ×2 if it needs your focus;\n"
            + "          +1 per knowledge you spend)  → about " + alone + " of your turns alone\n"
            + "WHEN DONE every house's grip in this region drops by " + i.grip_cut + "; the score (about " + (4 * i.grip_cut) + ")\n"
            + "          is shared by how much each community put in. Unfinished issues cut nothing.\n"
            + "WORKING   " + (who || "nobody yet") + "\n"
            + (who ? "\nTalk to them (TALK 7): finishing together is faster, and joint solves earn extra trust." : "")
    }
    function yesterdayItems() {
        var c = snap.chronicle || [], me = v ? v.me.name : ""
        if (!c.length || !me) return []
        var mine = (c[0].events || []).filter(function (e) { return e.indexOf(me) >= 0 })
        var solved = (c[0].events || []).filter(function (e) { return e.indexOf(" solved ") >= 0 && e.indexOf(me) < 0 })
        return mine.concat((c[0].private || []).map(function (e) { return "(private) " + e }))
                   .concat(solved.length ? ["AT THE TABLE — issues solved:"].concat(solved) : [])
    }
    function yesterdaySummary() {
        var c = snap.chronicle || [], me = v ? v.me.name : ""
        if (!c.length || !me) return ""
        var ev = c[0].events || []
        var pushed = ev.filter(function (e) { return e.indexOf(" pushed " + me + " back") >= 0 }).length
        var solved = ev.filter(function (e) { return e.indexOf(" solved ") >= 0 }).length
        var dp = v.me.res.people - v.me.yesterday.people
        var parts = []
        if (yesterdayItems().length) parts.push(yesterdayItems().length + " thing" + (yesterdayItems().length === 1 ? "" : "s") + " about you")
        if (pushed) parts.push("pushed back " + pushed + "×")
        if (dp) parts.push("people " + (dp > 0 ? "+" : "") + dp)
        if (solved) parts.push(solved + " issue" + (solved === 1 ? "" : "s") + " solved at the table")
        return "Yesterday (day " + c[0].day + "): " + (parts.length ? parts.join(" · ") : "quiet")
    }
    function sealedCount() { return root.net ? root.net.players.filter(function (p) { return p.sealed }).length : 0 }
    function clock(secs) { return secs > 60 ? Math.ceil(secs / 60) + "m" : secs + "s" }
    // Countdowns tick locally from deadlines, so the polled state doesn't change
    // every second (replacing it re-renders every list on screen — CPU).
    property double phaseDeadline: 0
    property double startDeadline: 0
    property double nowMs: Date.now()
    Timer {
        // tick every second only in the last minute of a phase, otherwise every 15 s
        interval: (root.phaseLeft() <= 70 || (root.startLeft() > 0 && root.startLeft() <= 70)) ? 1000 : 15000
        repeat: true
        running: root.isNet && root.visible
        onTriggered: root.nowMs = Date.now()
    }
    function phaseLeft() { return Math.max(0, Math.round((root.phaseDeadline - root.nowMs) / 1000)) }
    function startLeft() { return Math.max(0, Math.round((root.startDeadline - root.nowMs) / 1000)) }
    property string snapKey: ""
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
    // Take a new snapshot. The clock fields only move the local deadlines; the
    // rest replaces `snap` only if it actually changed.
    property string snapHash: ""
    // A "same" answer: only the clock moved. Correct the deadlines on real drift.
    function applyClock(o) {
        var now = Date.now()
        var pd = now + (o.net.seconds_to_next_phase || 0) * 1000, sd = now + (o.net.starts_in || 0) * 1000
        if (Math.abs(pd - root.phaseDeadline) > 1500) root.phaseDeadline = pd
        if (Math.abs(sd - root.startDeadline) > 1500) root.startDeadline = sd
    }
    function applySnap(o) {
        root.snapHash = o.hash || ""
        if (o.net) {
            // move the deadlines only on real drift: each change re-renders the clock
            var now = Date.now()
            var pd = now + (o.net.seconds_to_next_phase || 0) * 1000, sd = now + (o.net.starts_in || 0) * 1000
            if (Math.abs(pd - root.phaseDeadline) > 1500) root.phaseDeadline = pd
            if (Math.abs(sd - root.startDeadline) > 1500) root.startDeadline = sd
        }
        var copy = JSON.parse(JSON.stringify(o))
        if (copy.net) { delete copy.net.seconds_to_next_phase; delete copy.net.starts_in }
        delete copy.notice
        var key = JSON.stringify(copy)
        if (key === root.snapKey) return
        root.snapKey = key
        root.snap = o
        if (root.page === 7) Qt.callLater(root.markRead)
    }
    function say(msg, color) { root.toast = msg; root.toastColor = color || pal.green; toastTimer.restart() }
    function refresh() {
        if (root.pollBusy) { root.pollAgain = true; return }
        root.pollBusy = true
        callVia("snapshot_since", [root.snapHash], function (raw) {
            var o = parse(raw)
            if (o && o.same) { root.applyClock(o); root.misses = 0 }
            else if (o && o.ok !== false) { root.applySnap(o); root.misses = 0 } else { root.misses++ }
            root.pollBusy = false
            if (root.pollAgain) { root.pollAgain = false; root.refresh() }
        })
    }
    // Every action: one in flight, both outcomes visible.
    // Actions that go over the network say so at once (local edits answer instantly).
    property string inFlight: ""
    readonly property var networkActions: ({ seal_orders: "Sealing your orders…", net_say: "Sending…", net_join: "Joining the age…", net_open: "Opening the world…", set_keepers: "Updating keepers…", net_vote: "Casting your vote…", net_next: "Opening the next age…" })
    function act(method, args, okMsg) {
        if (root.busy) { say(root.inFlight ? root.networkActions[root.inFlight] || "Working…" : "Still working on the last action…", pal.amber); return }
        root.busy = true
        if (root.networkActions[method]) { root.inFlight = method; say(root.networkActions[method], pal.dim) }
        callVia(method, args, function (raw) {
            root.busy = false
            root.inFlight = ""
            var o = parse(raw)
            if (!o) { say("No answer from the game core — is undergrowth_core loaded?", pal.red); return }
            if (o.ok === false) { say(o.error || "That didn't work.", pal.red); return }
            root.applySnap(o)
            if (o.notice) say(o.notice, pal.green)
            else if (okMsg) say(okMsg, pal.green)
        })
    }
    Timer { interval: root.isNet ? 2000 : 2500; running: true; repeat: true; onTriggered: root.refresh() }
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
    // During a reveal window the world on screen is still yesterday's (it updates when the window
    // ends), so orders built on it would be stale: e.g. accepting an offer already resolved.
    function revealing() { return root.isNet && !!root.net && root.net.phase === "reveal" && root.net.phase_day > 1 }
    function addOrder(o, msg) {
        if (!v) return
        if (root.revealing()) { say("Yesterday's orders are being revealed — the world updates in " + root.clock(root.phaseLeft()) + ". Orders open after that.", pal.violet); return }
        o = JSON.parse(JSON.stringify(o))
        var free = turnsLeft(), body = orderBody(o)
        if (body.turns !== undefined) {
            if (free <= 0) { say("No turns left today — lower another order on ORDERS [3] first.", pal.amber); return }
            if (body.turns > free) { body.turns = free; msg = msg.replace(/\+\d+/, "+" + free) }
        } else if (orderCost(o) > free) {
            say("That needs " + orderCost(o) + " turn(s) and you have " + free + " left — lower another order on ORDERS [3] first.", pal.amber); return
        }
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
    // Index of today's AcceptPact for pact `id` among the pending orders, or -1.
    function acceptIndex(id) {
        for (var i = 0; i < root.pending.length; i++) { var o = root.pending[i]; if (o.AcceptPact && o.AcceptPact.pact === id) return i }
        return -1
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
    onPageChanged: if (page === 7 && isNet) Qt.callLater(function () { talkInput.forceActiveFocus(); root.markRead() })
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
    // ---- big tables: filters so 200 communities stay usable
    property string commFilter: ""
    property string commMode: "all"     // all | players | pacts
    function commMatches(c) {
        if (root.commMode === "players" && !netPlayer(c.id)) return false
        if (root.commMode === "pacts" && !c.pact && !isKeeper(c.id) && !isWard(c.name)) return false
        var f = root.commFilter.trim().toLowerCase()
        return !f || c.name.toLowerCase().indexOf(f) >= 0 || c.focus.join(" ").toLowerCase().indexOf(f) >= 0
    }
    function others() { if (!v) return []; var a = []; for (var i = 0; i < v.communities.length; i++) { var c = v.communities[i]; if (!c.me && commMatches(c)) a.push(c) } return a }
    function shownCommunities() { if (!v) return []; return v.communities.filter(function (c) { return c.me || commMatches(c) }) }
    function myPacts() { return v ? v.pacts.filter(function (p) { return p.mine || p.to_me }) : [] }
    property bool allPacts: false
    property var chronOpen: []
    // players that matter to me: pact partners, keepers, wards
    function topInfluence(r) {
        var inf = r.influence.slice().sort(function (a, b) { return b.value - a.value })
        var top = inf.slice(0, 8), mine = inf.filter(function (i) { return i.me })
        if (mine.length && top.indexOf(mine[0]) < 0) top.push(mine[0])
        return top.map(function (i) { return (i.me ? "YOU" : i.name) + " " + i.value }).join(", ") + (inf.length > top.length ? "  … +" + (inf.length - top.length) + " more" : "")
    }
    function closePlayers() {
        var ps = snap.net ? snap.net.players : []
        return ps.filter(function (p) { var c = null; if (v) for (var i = 0; i < v.communities.length; i++) if (v.communities[i].id === p.id) c = v.communities[i]; return p.me || p.keeper || isWard(p.name) || (c && c.pact) })
    }
    // ---- notifications: unread talk, mentions, private messages, pact offers
    function unreadTalk() { return snap.net && root.page !== 7 ? (snap.net.unread || 0) : 0 }
    function unreadMentions() { return snap.net && root.page !== 7 ? (snap.net.unread_mentions || 0) : 0 }
    function unreadPrivate() { return snap.net && root.page !== 7 ? (snap.net.unread_private || 0) : 0 }
    function navAlert(n) { return (n === 7 && unreadTalk() > 0) || (n === 4 && offersToMe().length > 0 && root.page !== 4) }
    function navBadge(n) {
        if (n === 3 && root.pending.length) return "  ·" + root.pending.length
        if (n === 4 && offersToMe().length) return "  ●" + offersToMe().length
        if (n === 7 && unreadMentions()) return "  @" + unreadMentions()
        if (n === 7 && unreadPrivate()) return "  🔒" + unreadPrivate()
        if (n === 7 && unreadTalk()) return "  ·" + unreadTalk()
        return ""
    }
    property bool reading: false
    function markRead() {
        if (root.reading || !snap.net || !snap.net.unread) return
        root.reading = true
        callVia("net_read", [], function (raw) { root.reading = false; var o = parse(raw); if (o && o.ok !== false) applySnap(o) })
    }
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
    // ---- keepers (rules-2, ADR-0025)
    function keepersOn() { return !!(snap.net && snap.net.keepers_on) }
    function netPlayer(cid) { var ps = snap.net ? snap.net.players : []; for (var i = 0; i < ps.length; i++) if (ps[i].id === cid) return ps[i]; return null }
    function isKeeper(cid) { var p = netPlayer(cid); return !!p && p.keeper }
    function isWard(name) { return !!snap.net && (snap.net.wards || []).indexOf(name) >= 0 }
    function keeperNames() { return snap.net ? (snap.net.keepers || []).map(function (k) { return k.name }) : [] }
    // a reveal service (ADR-0031): a keeper that isn't a player — trusted, opt-in
    function toggleService(key, name) {
        var keys = (snap.net.keepers || []).map(function (k) { return k.key })
        var svc = snap.net.reveal_services || []
        for (var i = 0; i < svc.length; i++) if (svc[i].keeper && keys.indexOf(svc[i].key) < 0) keys.push(svc[i].key)
        var at = keys.indexOf(key)
        if (at >= 0) keys.splice(at, 1); else keys.push(key)
        act("set_keepers", [JSON.stringify(keys)], at >= 0 ? name + " no longer reveals for you." : name + " will reveal your orders when you're offline (from your next seal).")
    }
    function toggleKeeper(cid) {
        var p = netPlayer(cid)
        if (!p) { say("Only players can keep seals — not bot communities.", pal.amber); return }
        if (!p.can_keep) { say(p.name + " joined without a keeper key.", pal.amber); return }
        var keys = (snap.net.keepers || []).map(function (k) { return k.key })
        var svc = snap.net.reveal_services || []
        for (var j = 0; j < svc.length; j++) if (svc[j].keeper && keys.indexOf(svc[j].key) < 0) keys.push(svc[j].key)
        var i = keys.indexOf(p.key)
        if (i >= 0) keys.splice(i, 1); else keys.push(p.key)
        act("set_keepers", [JSON.stringify(keys)], i >= 0 ? p.name + " no longer keeps your seal." : p.name + " now keeps your seal (from your next seal).")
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
        if (root.detailsTitle !== "" && e.key === Qt.Key_Escape) { root.detailsTitle = ""; e.accepted = true; return }
        if (newWorldName.activeFocus || worldAddr.activeFocus || joinName.activeFocus || talkInput.activeFocus) return
        var k = e.key
        if (k >= Qt.Key_1 && k <= Qt.Key_7) { root.page = k - Qt.Key_0; e.accepted = true; return }
        if (k === Qt.Key_Question || k === Qt.Key_F1) { root.page = 6; e.accepted = true; return }
        if (!v) { if (!root.isNet && (k === Qt.Key_Return || k === Qt.Key_Enter)) { startWorld(); e.accepted = true } return }
        var up = k === Qt.Key_Up || k === Qt.Key_K, down = k === Qt.Key_Down || k === Qt.Key_J
        if (k === Qt.Key_E) { endDay(); e.accepted = true; return }
        if (k === Qt.Key_S && root.isNet) { root.sealOrders(); e.accepted = true; return }
        if (k === Qt.Key_P) { addOrder({ Produce: { turns: 1 } }, "+1 Produce"); e.accepted = true; return }
        if (k === Qt.Key_G) { addOrder({ Gather: { turns: 1 } }, "+1 Gather"); e.accepted = true; return }
        if (k === Qt.Key_L) { addOrder({ LieLow: { turns: 1 } }, "+1 Lie low"); e.accepted = true; return }
        if (k === Qt.Key_X) { addOrder({ Trade: { credit: 10 } }, "+10 credit to trade"); e.accepted = true; return }
        if (root.page === 2) {
            var r = selRegion()
            if (up) { root.regionSel = Math.max(0, root.regionSel - 1); root.issueSel = 0 }
            else if (down) { root.regionSel = Math.min(v.regions.length - 1, root.regionSel + 1); root.issueSel = 0 }
            else if (k === Qt.Key_Left || k === Qt.Key_H) root.issueSel = Math.max(0, root.issueSel - 1)
            else if (k === Qt.Key_Right) root.issueSel = Math.min((r ? r.issues.length : 1) - 1, root.issueSel + 1)
            else if (k === Qt.Key_T && selIssue()) addOrder({ TackleIssue: { region: r.id, issue: selIssue().id, turns: 1, knowledge: 0 } }, "+1 Tackle #" + selIssue().id)
            else if (k === Qt.Key_R && r) addOrder({ Recruit: { region: r.id, turns: 1 } }, "+1 Recruit in " + r.name)
            else if (k === Qt.Key_C && r) { var best = 0; for (var h = 1; h < 4; h++) if (r.grip[h] > r.grip[best]) best = h; addOrder({ Campaign: { region: r.id, house: root.houses[best], turns: 1 } }, "+1 Campaign vs " + root.houses[best]) }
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
        implicitHeight: 2  // layouts size by implicit height: without it the next line overlaps the rule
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
    // A focus to pick: who they are, what they give you, which house they counter, good and bad.
    component FocusCard: Rectangle {
        id: fc
        property string name: ""
        property var info: root.focusInfo[name] || ({})
        property bool picked: root.pickedFocus.indexOf(name) >= 0
        width: 370
        implicitHeight: fcCol.implicitHeight + 16
        radius: 2
        color: picked ? Qt.rgba(pal.magenta.r, pal.magenta.g, pal.magenta.b, 0.12) : (fcMa.containsMouse ? pal.panel2 : "transparent")
        border.color: picked ? pal.magenta : pal.faint
        border.width: 1
        Column {
            id: fcCol
            x: 8; y: 8; width: parent.width - 16; spacing: 3
            T { text: (fc.picked ? "◆ " : "◇ ") + fc.name.toUpperCase(); color: fc.picked ? pal.magenta : pal.cyan; font.bold: true; font.pixelSize: 13 }
            T { width: parent.width; wrapMode: Text.Wrap; text: fc.info.who || ""; color: pal.text; font.pixelSize: 11 }
            T { width: parent.width; wrapMode: Text.Wrap; text: "▸ " + (fc.info.edge || "") + "  Issues needing " + fc.name + " go twice as fast for you."; color: pal.green; font.pixelSize: 11 }
            T { width: parent.width; wrapMode: Text.Wrap; text: "▸ Campaigns count double against: " + (fc.info.counters || "—"); color: pal.amber; font.pixelSize: 11 }
            T { width: parent.width; wrapMode: Text.Wrap; text: "+ " + (fc.info.good || "") + "   − " + (fc.info.bad || ""); color: pal.dim; font.pixelSize: 11 }
        }
        MouseArea { id: fcMa; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: { root.toggleFocus(fc.name); root.forceActiveFocus() } }
    }
    component FocusPicker: Column {
        spacing: 6
        T { text: "WHO ARE YOU? pick one or two focuses — they set what you're good at. Two that complement each other work best (e.g. Growers feed, Envoys bind)."; color: pal.dim; font.pixelSize: 12; width: 760; wrapMode: Text.Wrap }
        Flow {
            width: 760; spacing: 8
            Repeater { model: root.focuses; delegate: FocusCard { required property string modelData; name: modelData } }
        }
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
                        text: !root.net ? "" : root.net.phase === "orders" ? "ORDER WINDOW · " + root.clock(root.phaseLeft()) + " left" + (root.net.sealed_today ? (root.net.seal_current === false ? " · CHANGED — RE-SEAL" : " · SEALED ✓") : " · not sealed") + " · " + root.sealedCount() + " of " + root.net.players.length + " sealed"
                              : root.net.phase === "reveal" ? (root.net.phase_day <= 1 ? "ORDERS OPEN IN " + root.clock(root.phaseLeft()) : "REVEALING day " + (root.net.phase_day - 1) + " · " + root.clock(root.phaseLeft()) + " · " + root.revealedCount() + " of " + root.sealedYesterday() + " revealed")
                              : root.net.phase === "over" ? "THE AGE IS OVER" : "starts in " + root.clock(root.phaseLeft())
                        color: !root.net ? pal.dim : root.net.phase === "orders" ? (root.net.sealed_today && root.net.seal_current !== false ? pal.green : pal.amber) : pal.violet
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
                                text: "[" + modelData.n + "] " + modelData.label + root.navBadge(modelData.n)
                                color: root.page === modelData.n ? modelData.c : root.navAlert(modelData.n) ? (modelData.n === 7 && root.unreadMentions() ? pal.magenta : modelData.c) : pal.text
                                font.bold: root.page === modelData.n || root.navAlert(modelData.n)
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

                // ---------- No world: start screen (scrolls: the focus cards are tall)
                Flickable {
                    anchors.fill: parent
                    anchors.margins: 24
                    visible: root.snap.mode !== "practice" && root.snap.mode !== "net"
                    contentHeight: startCol.height + 24
                    clip: true
                    boundsBehavior: Flickable.StopAtBounds
                    ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
                    Column {
                        id: startCol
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
                                cursorDelegate: Rectangle { width: 2; color: pal.cyan; visible: newWorldName.activeFocus }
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
                        FocusPicker {}
                        Btn { label: "BEGIN THE AGE"; hint: "ENTER"; c: pal.green; onHit: root.startWorld() }
                        Item { width: 1; height: 8 }
                        Rule { width: 640; c: pal.magenta }
                        T { text: "OR PLAY THE TEST FLIGHT · one shared world, everyone folds the same log"; color: pal.magenta; font.bold: true; font.letterSpacing: 2 }
                        T { text: "world address (test flight server; later: the chain) ›"; color: pal.dim; font.pixelSize: 12 }
                        Row {
                            spacing: 10
                            TextField {
                                id: worldAddr
                                cursorDelegate: Rectangle { width: 2; color: pal.magenta; visible: worldAddr.activeFocus }
                                width: 560; text: "http://files.pi5.office.mesh/undergrowth-tf/age-9b"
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

                // ---------- Lobby: in a networked world but not (yet) playing (scrolls)
                Flickable {
                    anchors.fill: parent
                    anchors.margins: 24
                    visible: root.isNet && !v
                    contentHeight: lobbyCol.height + 24
                    clip: true
                    boundsBehavior: Flickable.StopAtBounds
                    ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }
                    Column {
                        id: lobbyCol
                        spacing: 14
                        T { text: root.net ? "▓▒░ " + (root.net.age || "this world") + " ░▒▓" : ""; color: pal.magenta; font.pixelSize: 22; font.bold: true; font.letterSpacing: 2 }
                        T { text: root.net && root.net.error ? "⚠ " + root.net.error : ""; visible: !!root.net && !!root.net.error; color: pal.red; width: 900; wrapMode: Text.WordWrap }
                        T {
                            visible: !!root.net && !!root.net.error
                            width: 900; wrapMode: Text.WordWrap; color: pal.dim; font.pixelSize: 13
                            text: "The world log can't be read right now. If other players have stored the days on Logos Storage, your client rebuilds the world from them as soon as it hears about them over Delivery — keep this open, or try again later."
                        }
                        T {
                            visible: !!root.net && !root.net.error
                            text: !root.net ? "" : root.net.phase === "waiting" ? "The age begins in " + root.clock(root.startLeft()) + ". Join now to be there from day 1."
                                  : root.net.phase === "over" ? "The age is over — the archive is open."
                                  : "Day " + root.net.day + " of " + root.net.max_days + " · " + (root.net.phase === "orders" ? "order window" : "reveal window") + " · " + root.clock(root.phaseLeft()) + " left"
                            color: pal.cyan; font.pixelSize: 15
                        }
                        T { visible: !!root.net && !root.net.error; text: root.net && !root.net.error ? "days last " + root.clock(root.net.day_slots) + " (orders, then a " + root.clock(root.net.reveal_slots) + " reveal window) · " + root.net.players.length + "/" + root.net.max_players + " players" + (root.net.joining ? " · " + root.net.joining + " joining" : "") : ""; color: pal.dim; font.pixelSize: 12 }
                        Rule { width: 640; c: pal.cyan }
                        // joining
                        // Joined, waiting to be admitted: make the wait unmistakable.
                        Rectangle {
                            visible: !!root.net && root.net.status === "joining"
                            width: 900; height: waitCol.implicitHeight + 28
                            color: Qt.rgba(pal.green.r, pal.green.g, pal.green.b, 0.08)
                            border.color: pal.green; border.width: 2; radius: 2
                            Column {
                                id: waitCol
                                x: 16; y: 14; width: parent.width - 32; spacing: 8
                                T { text: "✓ YOU HAVE JOINED — WAITING TO ENTER THE WORLD"; color: pal.green; font.pixelSize: 18; font.bold: true; font.letterSpacing: 1 }
                                T { text: root.net ? "in " + root.clock(root.joinLeft()) : ""; color: pal.green; font.pixelSize: 30; font.bold: true }
                                T {
                                    width: parent.width; wrapMode: Text.Wrap; color: pal.text; font.pixelSize: 13
                                    text: "New communities enter when the current day is resolved. Nothing to do until then — this screen turns into the game by itself. You can close Basecamp and come back; your place is kept."
                                }
                            }
                        }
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
                                cursorDelegate: Rectangle { width: 2; color: pal.green; visible: joinName.activeFocus }
                                    width: 320; text: ""; placeholderText: "your community's name (required)"
                                    color: pal.text; font.family: pal.mono; font.pixelSize: 14; selectByMouse: true
                                    background: Rectangle { color: pal.panel2; border.color: joinName.activeFocus ? pal.green : pal.faint; border.width: 1 }
                                    Keys.onReturnPressed: root.joinWorld()
                                    Keys.onEscapePressed: root.forceActiveFocus()
                                }
                                T { text: "invite ›"; color: pal.dim; anchors.verticalCenter: parent.verticalCenter }
                                TextField {
                                    id: joinInvite
                                    cursorDelegate: Rectangle { width: 2; color: pal.green; visible: joinInvite.activeFocus }
                                    width: 200
                                    placeholderText: "if this world needs one"
                                    color: pal.text; font.family: pal.mono; font.pixelSize: 14; selectByMouse: true
                                    background: Rectangle { color: pal.panel2; border.color: joinInvite.activeFocus ? pal.green : pal.faint; border.width: 1 }
                                    Keys.onReturnPressed: root.joinWorld()
                                    Keys.onEscapePressed: root.forceActiveFocus()
                                }
                            }
                            FocusPicker {}
                            Btn { label: root.inFlight === "net_join" ? "JOINING…" : "JOIN THE AGE"; c: pal.green; enabledBtn: root.inFlight !== "net_join"; onHit: root.joinWorld() }
                        }
                        Rule { width: 640; c: pal.amber }
                        T { text: "AT THE TABLE"; color: pal.amber; font.bold: true; font.letterSpacing: 2 }
                        Flow {
                            width: 760; spacing: 16
                            Repeater {
                                model: root.net ? root.net.players.slice(0, 40) : []
                                delegate: T { required property var modelData; text: "● " + modelData.name + "  " + modelData.fingerprint; color: modelData.me ? pal.cyan : pal.text; font.pixelSize: 12 }
                            }
                        }
                        T { visible: !!root.net && root.net.players.length > 40; text: root.net ? "… and " + (root.net.players.length - 40) + " more" : ""; color: pal.dim; font.pixelSize: 12 }
                        T { visible: !!root.net && root.net.players.length === 0; text: "Nobody yet. Be the first."; color: pal.dim; font.pixelSize: 12 }
                        Btn {
                            // Before joining: just close this world. After joining: you only leave this screen —
                            // your join stays in the world and reopening the address brings you back.
                            label: !root.net || root.net.status !== "joining" ? "CANCEL" : (root.confirmLeave ? "CONFIRM: LEAVE (your join stays)" : "LEAVE THIS WORLD")
                            c: root.confirmLeave ? pal.red : pal.dim
                            onHit: {
                                if (root.net && root.net.status === "joining" && !root.confirmLeave) { root.confirmLeave = true; leaveTimer.restart(); return }
                                root.confirmLeave = false
                                root.act("abandon", [], "")
                            }
                        }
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
                        // succession (ADR-0030): the next age follows from this one
                        Rectangle {
                            id: nextAge
                            property var su: root.snap && root.snap.succession ? root.snap.succession : null
                            Layout.fillWidth: true
                            Layout.preferredHeight: nextCol.implicitHeight + 20
                            visible: root.isNet && !!su && su.over === true
                            color: "transparent"
                            border.color: pal.green
                            ColumnLayout {
                                id: nextCol
                                anchors.fill: parent
                                anchors.margins: 10
                                spacing: 6
                                T {
                                    color: pal.green; font.bold: true
                                    text: !nextAge.su ? "" : "NEXT: " + (nextAge.su.next_name || "the next age")
                                          + (nextAge.su.final ? " — starts in " + root.clock(nextAge.su.seconds_to_start)
                                                              : " — votes close in " + root.clock(nextAge.su.seconds_to_close) + ", starts in " + root.clock(nextAge.su.seconds_to_start))
                                }
                                T {
                                    color: pal.dim; font.pixelSize: 11; Layout.fillWidth: true; wrapMode: Text.Wrap
                                    text: !nextAge.su ? "" : (nextAge.su.voters > 0 ? "The Accord's authors vote on the next age's rules (" + nextAge.su.voters + " voter" + (nextAge.su.voters === 1 ? "" : "s") + "). " : "Nobody votes this time: the next age carries this one's rules, a little easier after a lost age and a little harder after a won one. ")
                                          + (Object.keys(nextAge.su.tally || {}).length ? "Winning so far: " + JSON.stringify(nextAge.su.tally) : "")
                                }
                                RowLayout {
                                    visible: !!nextAge.su && nextAge.su.can_vote === true
                                    spacing: 8
                                    T { text: "YOUR VOTE"; color: pal.amber; font.pixelSize: 11 }
                                    Repeater {
                                        id: voteFields
                                        model: [ { k: "days", label: "days" }, { k: "day_secs", label: "day (s)" }, { k: "regions", label: "regions" }, { k: "npcs", label: "bots" } ]
                                        delegate: RowLayout {
                                            required property var modelData
                                            property alias value: fld.text
                                            spacing: 3
                                            T { text: modelData.label; color: pal.dim; font.pixelSize: 11 }
                                            TextField { id: fld; implicitWidth: 64; placeholderText: "keep"; font.family: pal.mono; font.pixelSize: 12; color: pal.text; selectByMouse: true; background: Rectangle { color: pal.panel2; border.color: fld.activeFocus ? pal.cyan : pal.faint; border.width: 1 } }
                                        }
                                    }
                                    Btn {
                                        label: root.inFlight === "net_vote" ? "VOTING…" : "VOTE"; c: pal.amber
                                        onHit: {
                                            var amend = {}
                                            for (var i = 0; i < voteFields.count; i++) {
                                                var it = voteFields.itemAt(i), n = parseInt(it.value)
                                                if (!isNaN(n)) amend[it.modelData.k] = n
                                            }
                                            root.act("net_vote", [JSON.stringify(amend)], "Vote cast — you can change it until voting closes.")
                                        }
                                    }
                                }
                                Btn {
                                    visible: !!nextAge.su && nextAge.su.final === true
                                    label: root.inFlight === "net_next" ? "OPENING…" : "GO TO THE NEXT AGE"; c: pal.green
                                    onHit: root.act("net_next", [], "Welcome to the next age — join it from the start screen.")
                                }
                            }
                        }
                        // one quiet line about yesterday; details on demand (ADR-0035)
                        Row {
                            visible: !!v && root.yesterdaySummary() !== ""
                            spacing: 12
                            T { text: root.yesterdaySummary(); color: pal.dim; font.pixelSize: 12 }
                            T {
                                visible: root.yesterdayItems().length > 0
                                text: "details ›"; color: pal.cyan; font.pixelSize: 12; font.underline: ydMa.containsMouse
                                MouseArea { id: ydMa; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: root.showDetails("YESTERDAY", root.yesterdayItems().join("\n\n") + "\n\nThe whole day: CHRONICLE (5).") }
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
                                    T { visible: root.isNet; text: (root.net && root.net.phase === "reveal" && root.net.phase_day > 1
                                        ? "THE TABLE · yesterday's orders being revealed  ·  " + root.revealedCount() + " of " + root.sealedYesterday() + " revealed"
                                        : "THE TABLE · sealed orders today" + (root.net ? "  ·  " + root.sealedCount() + " of " + root.net.players.length + " players" : "")); color: pal.cyan; font.bold: true; font.letterSpacing: 2; font.pixelSize: 13 }
                                    Flow {
                                        visible: root.isNet
                                        width: 560; spacing: 14
                                        Repeater {
                                            model: !root.net ? [] : root.net.players.length > 12 ? root.closePlayers() : root.net.players
                                            delegate: T {
                                                required property var modelData
                                                // Reveal window: ▣ revealed · ■ sealed, waiting · □ didn't seal. Otherwise: today's seals.
                                                property string rv: modelData.reveal || ""
                                                text: (rv === "revealed" ? "▣ " : rv === "waiting" ? "■ " : rv === "none" ? "□ " : modelData.sealed ? "■ " : "□ ") + modelData.name + (modelData.me ? (modelData.sealed && root.net.seal_current === false ? " (you — changed, re-seal)" : " (you)") : "")
                                                color: rv === "revealed" ? pal.green : rv === "waiting" ? pal.amber : rv === "none" ? pal.dim : modelData.sealed ? (modelData.me && root.net.seal_current === false ? pal.amber : pal.green) : pal.dim
                                                font.pixelSize: 12
                                            }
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
                                            // Accepted (in today's orders) → say so, offer UNDO; otherwise ACCEPT.
                                            T { visible: root.acceptIndex(modelData.id) >= 0; anchors.verticalCenter: parent.verticalCenter; text: "✓ ACCEPTING — in today's orders"; color: pal.green; font.pixelSize: 12; font.bold: true }
                                            Btn { visible: root.acceptIndex(modelData.id) >= 0; label: "UNDO"; c: pal.dim; onHit: root.removeOrder(root.acceptIndex(modelData.id)) }
                                            Btn { visible: root.acceptIndex(modelData.id) < 0 && !root.revealing(); label: "ACCEPT"; c: pal.green; onHit: root.addOrder({ AcceptPact: { pact: modelData.id } }, "Accepting pact #" + modelData.id + " — seal (or re-seal) today's orders to make it count.") }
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
                                T {
                                    width: parent.width; wrapMode: Text.WordWrap; color: pal.dim; font.pixelSize: 11
                                    text: "How tightly each of the four houses controls this region (0–1000). Solving issues here lowers all four; a campaign lowers one. Grip creeps back every day — unless a campaign gave that house RESPITE (no recovery for 3 days). When the average drops below " + (v ? v.accord.threshold : 350) + ", the region is FREED; free enough regions for long enough and the Accord is won."
                                }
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
                                            label: "CAMPAIGN +1"
                                            c: root.houseColor(modelData)
                                            enabledBtn: !!v && !v.outcome
                                            onHit: root.addOrder({ Campaign: { region: selRegion().id, house: modelData, turns: 1 } }, "+1 Campaign vs " + modelData)
                                        }
                                        T { text: v ? "−" + v.me.campaign_per_turn[index].grip + "/turn" : ""; color: pal.dim; font.pixelSize: 12; anchors.verticalCenter: parent.verticalCenter }
                                    }
                                }
                                T { text: selRegion() ? "compliance " + selRegion().compliance + "   ·   influence: " + root.topInfluence(selRegion()) : ""; color: pal.dim; font.pixelSize: 12; width: parent.width; wrapMode: Text.WordWrap }
                                Row {
                                    spacing: 8
                                    Btn { label: "RECRUIT +1"; hint: "R"; c: pal.green; enabledBtn: !!v && !v.outcome; onHit: root.addOrder({ Recruit: { region: selRegion().id, turns: 1 } }, "+1 Recruit in " + selRegion().name) }
                                    Repeater {
                                        model: ["Mesh", "Vault", "Ledger"]
                                        delegate: Btn {
                                            required property string modelData
                                            property var cm: { var r = selRegion(); if (!r) return null; for (var i = 0; i < r.commons.length; i++) if (r.commons[i].kind === modelData) return r.commons[i]; return null }
                                            label: (cm && cm.built ? "MAINTAIN " : "BUILD ") + modelData.toUpperCase() + (cm ? (cm.built ? " ♥" + cm.health : " " + cm.pledges + "/" + cm.needed) : "")
                                            c: cm && cm.built ? pal.green : pal.violet
                                            enabledBtn: !!v && !v.outcome && !!selRegion() && selRegion().present
                                            onHit: cm && cm.built ? root.addOrder({ Maintain: { region: selRegion().id, kind: modelData, turns: 1 } }, "+1 Maintain " + modelData) : root.addOrder({ BuildCommons: { region: selRegion().id, kind: modelData } }, "Pledge to a " + modelData)
                                        }
                                    }
                                }
                                Rule { width: parent.width; c: pal.amber }
                                T { text: "LOCAL ISSUES  ←→ select · [T] +1 turn"; color: pal.dim; font.pixelSize: 12; font.letterSpacing: 2 }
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
                                            Row {
                                                spacing: 12
                                                T { text: "#" + modelData.id + " · needs " + modelData.need.toUpperCase() + (modelData.my_focus ? "  ★ your focus ×2" : "") + "  · solving cuts all grip by " + modelData.grip_cut; color: modelData.my_focus ? pal.amber : pal.dim; font.pixelSize: 12 }
                                                T {
                                                    text: "details ›"; color: pal.cyan; font.pixelSize: 12; font.underline: idMa.containsMouse
                                                    MouseArea { id: idMa; anchors.fill: parent; hoverEnabled: true; cursorShape: Qt.PointingHandCursor; onClicked: root.showDetails("ISSUE #" + modelData.id, root.issueDetails(modelData)) }
                                                }
                                            }
                                            Row { spacing: 10; Meter { value: modelData.progress; max: modelData.required; cells: 30; c: pal.amber } T { text: modelData.progress + "/" + modelData.required + "  (" + modelData.remaining + " to go)"; color: pal.dim; font.pixelSize: 12 } }
                                        }
                                        Btn {
                                            anchors.right: parent.right; anchors.rightMargin: 10; anchors.verticalCenter: parent.verticalCenter
                                            label: "TACKLE +1"; c: pal.amber
                                            enabledBtn: !!v && !v.outcome && !!selRegion() && selRegion().present
                                            onHit: root.addOrder({ TackleIssue: { region: selRegion().id, issue: modelData.id, turns: 1, knowledge: 0 } }, "+1 Tackle #" + modelData.id)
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
                            Btn { width: 270; label: "PRODUCE +1"; hint: "P"; c: pal.green; onHit: root.addOrder({ Produce: { turns: 1 } }, "+1 Produce") }
                            T { text: v ? "  → " + v.me.yield.supplies + "s " + v.me.yield.credit + "c " + v.me.yield.knowledge + "k per turn" : ""; color: pal.dim; font.pixelSize: 12 }
                            Btn { width: 270; label: "GATHER +1"; hint: "G"; c: pal.cyan; onHit: root.addOrder({ Gather: { turns: 1 } }, "+1 Gather") }
                            T { text: v ? "  → +" + v.costs.gather_morale + " morale for " + v.costs.gather_supplies + " supplies" : ""; color: pal.dim; font.pixelSize: 12 }
                            Btn { width: 270; label: "LIE LOW +1"; hint: "L"; c: pal.violet; onHit: root.addOrder({ LieLow: { turns: 1 } }, "+1 Lie low") }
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
                        title: "COMMUNITIES  ↑↓  · pick one, act on the right  (≈ = rough figures)"
                        accent: pal.magenta
                        Column {
                            width: parent.width
                            spacing: 3
                            Row {
                                visible: !!v && v.communities.length > 12
                                spacing: 8
                                TextField {
                                    id: commFind
                                    width: 220; height: 26
                                    placeholderText: "find a community…"
                                    color: pal.text; font.family: pal.mono; font.pixelSize: 12; selectByMouse: true
                                    cursorDelegate: Rectangle { width: 2; color: pal.magenta; visible: commFind.activeFocus }
                                    background: Rectangle { color: pal.panel2; border.color: commFind.activeFocus ? pal.magenta : pal.faint; border.width: 1 }
                                    onTextChanged: { root.commFilter = text; root.commSel = 0 }
                                    Keys.onEscapePressed: root.forceActiveFocus()
                                }
                                Btn { label: "ALL"; c: root.commMode === "all" ? pal.magenta : pal.dim; onHit: { root.commMode = "all"; root.commSel = 0 } }
                                Btn { label: "PLAYERS"; c: root.commMode === "players" ? pal.magenta : pal.dim; onHit: { root.commMode = "players"; root.commSel = 0 } }
                                Btn { label: "MY PACTS"; c: root.commMode === "pacts" ? pal.magenta : pal.dim; onHit: { root.commMode = "pacts"; root.commSel = 0 } }
                                T { anchors.verticalCenter: parent.verticalCenter; text: v ? root.shownCommunities().length + " of " + v.communities.length : ""; color: pal.dim; font.pixelSize: 12 }
                            }
                            T { x: 6; font.pixelSize: 13; color: pal.dim; text: "  #  " + "NAME".padEnd(22, " ") + "FOCUS".padEnd(26, " ") + "SCORE".padStart(5, " ") + "  " + "PEOPLE".padStart(6, " ") + "  " + "MORALE".padEnd(10, " ") + " PACT / MARKS" }
                            ListView {
                                id: commList
                                width: parent.width
                                height: Math.min(count * 28, 28 * 14)
                                clip: true
                                boundsBehavior: Flickable.StopAtBounds
                                model: root.shownCommunities()
                                currentIndex: { var s = root.selComm(); if (!s) return -1; var m = root.shownCommunities(); for (var i = 0; i < m.length; i++) if (m[i].id === s.id) return i; return -1 }
                                onCurrentIndexChanged: if (currentIndex >= 0) positionViewAtIndex(currentIndex, ListView.Contain)
                                delegate: Rectangle {
                                    required property var modelData
                                    property bool sel: { var s = root.selComm(); return !!s && s.id === modelData.id }
                                    width: commList.width; height: 28
                                    color: sel ? Qt.rgba(1, 0.17, 0.84, 0.14) : "transparent"
                                    T {
                                        x: 6; width: parent.width - 12; elide: Text.ElideRight; anchors.verticalCenter: parent.verticalCenter
                                        font.pixelSize: 13
                                        color: modelData.me ? pal.cyan : (modelData.shattered ? pal.dim : (modelData.betrayals > 0 ? pal.red : pal.text))
                                        text: String(modelData.rank).padStart(3, " ") + "  " + modelData.name.substring(0, 20).padEnd(22, " ")
                                              + modelData.focus.join("/").substring(0, 24).padEnd(26, " ")
                                              + String(modelData.score).padStart(5, " ") + "  " + ((modelData.exact ? "" : "≈") + modelData.people).padStart(6, " ")
                                              + "  " + modelData.morale_word.padEnd(10, " ") + " " + (modelData.pact ? modelData.pact : "") + (modelData.betrayals > 0 ? "  ✖ betrayed " + modelData.betrayals : "") + (modelData.shattered ? "  SHATTERED" : "") + (modelData.me ? "  ← you" : "") + (root.isKeeper(modelData.id) ? "  ⚿ your keeper" : "") + (root.isWard(modelData.name) ? "  ⚷ your ward" : "")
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
                            Row {
                                spacing: 12
                                T { text: "PACTS"; color: pal.cyan; font.bold: true; font.letterSpacing: 2 }
                                T { visible: !!v && v.pacts.length > root.myPacts().length; anchors.verticalCenter: parent.verticalCenter; text: v ? "yours: " + root.myPacts().length + " · in the world: " + v.pacts.length : ""; color: pal.dim; font.pixelSize: 12 }
                                Btn { visible: !!v && v.pacts.length > root.myPacts().length; label: root.allPacts ? "ONLY MINE" : "SHOW ALL"; c: pal.dim; onHit: root.allPacts = !root.allPacts }
                            }
                            T { visible: !v || (root.allPacts ? v.pacts : root.myPacts()).length === 0; text: root.allPacts || !v || v.pacts.length === 0 ? "No pacts yet." : "None of yours yet."; color: pal.dim; font.pixelSize: 12 }
                            Repeater {
                                model: !v ? [] : root.allPacts ? v.pacts.slice(0, 40) : root.myPacts()
                                delegate: Row {
                                    required property var modelData
                                    spacing: 10
                                    T {
                                        anchors.verticalCenter: parent.verticalCenter
                                        font.pixelSize: 13
                                        color: modelData.to_me ? pal.amber : (modelData.mine ? pal.cyan : pal.dim)
                                        text: "#" + modelData.id + " " + modelData.kind.toUpperCase() + "  " + modelData.a_name + " ↔ " + modelData.b_name + "  bond " + modelData.bond + (modelData.status === "active" ? "  until day " + modelData.until_day : "  OFFER")
                                    }
                                    T { visible: modelData.to_me && root.acceptIndex(modelData.id) >= 0; anchors.verticalCenter: parent.verticalCenter; text: "✓ accepting"; color: pal.green; font.pixelSize: 12 }
                                    Btn { visible: modelData.to_me && root.acceptIndex(modelData.id) >= 0; label: "UNDO"; c: pal.dim; onHit: root.removeOrder(root.acceptIndex(modelData.id)) }
                                    Btn { visible: modelData.to_me && root.acceptIndex(modelData.id) < 0 && !root.revealing(); label: "ACCEPT"; c: pal.green; onHit: root.addOrder({ AcceptPact: { pact: modelData.id } }, "Accepting pact #" + modelData.id + " — seal (or re-seal) today's orders to make it count.") }
                                    Btn { visible: modelData.mine && modelData.status === "active"; label: "BREAK"; c: pal.red; onHit: root.addOrder({ BreakPact: { pact: modelData.id } }, "Break pact #" + modelData.id + " — everyone will know.") }
                                }
                            }
                            Item { width: 1; height: 10; visible: root.keepersOn() }
                            Rule { width: parent.width; c: pal.amber; visible: root.keepersOn() }
                            T { visible: root.keepersOn(); text: "SEALS · KEEPERS"; color: pal.amber; font.bold: true; font.letterSpacing: 2 }
                            T {
                                visible: root.keepersOn(); width: parent.width; wrapMode: Text.WordWrap; color: pal.dim; font.pixelSize: 12
                                text: "A keeper gets a sealed copy of your daily key. If your Basecamp is off in the reveal window, their client reveals your orders for you — one online keeper is enough. A keeper who is online and doesn't reveal breaks the seal: everyone sees it, they lose a quarter of their trust and any pact with you."
                            }
                            T { visible: root.keepersOn(); font.pixelSize: 13; color: keeperNames().length ? pal.green : pal.amber; text: "Your keepers: " + (keeperNames().length ? keeperNames().join(", ") : "nobody — if you're offline at the reveal, your day is lost") }
                            T { visible: root.keepersOn(); font.pixelSize: 13; color: pal.cyan; text: "You keep the seals of: " + (snap.net && snap.net.wards && snap.net.wards.length ? snap.net.wards.join(", ") + " — stay online in the reveal window" : "nobody") }
                            Repeater {
                                model: root.keepersOn() && snap.net ? (snap.net.reveal_services || []) : []
                                delegate: Column {
                                    required property var modelData
                                    spacing: 4
                                    Btn {
                                        label: modelData.keeper ? "✓ " + modelData.name.toUpperCase() + " REVEALS FOR YOU · STOP" : "USE THE REVEAL SERVICE " + modelData.name.toUpperCase()
                                        c: modelData.keeper ? pal.green : pal.amber
                                        onHit: root.toggleService(modelData.key, modelData.name)
                                    }
                                    T {
                                        width: 700; wrapMode: Text.WordWrap; color: pal.dim; font.pixelSize: 11
                                        text: "A reveal service is always online and reveals your sealed orders if you can't be. It's trusted: it holds a copy of your daily key, so it could read your orders before the deadline. Use it if you have no keepers and can't stay online."
                                    }
                                }
                            }
                            T { visible: root.keepersOn() && !!selComm() && !root.netPlayer(selComm().id); font.pixelSize: 12; color: pal.dim; text: selComm() ? selComm().name + " is a bot community — only players can keep seals." : "" }
                            Btn {
                                visible: root.keepersOn() && !!selComm() && !!root.netPlayer(selComm().id)
                                label: !selComm() ? "" : (root.isKeeper(selComm().id) ? "REMOVE " + selComm().name.toUpperCase() + " AS KEEPER" : "MAKE " + selComm().name.toUpperCase() + " YOUR KEEPER")
                                c: pal.amber
                                onHit: root.toggleKeeper(selComm().id)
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
                            T { width: 300; wrapMode: Text.WordWrap; text: "Pacts are promises with a credit bond. Kept: both bonds come back + trust. Broken: your bond goes to them and everyone sees it. They answer tomorrow; 1 turn each."; color: pal.dim; font.pixelSize: 11 }
                            Btn { width: 300; label: "OFFER TRUCE · bond 10 · 10 days"; c: pal.cyan; onHit: root.addOrder({ ProposePact: { target: selComm().id, kind: "Truce", bond: 10, days: 10 } }, "Truce offered — they decide tomorrow.") }
                            T { width: 300; wrapMode: Text.WordWrap; text: "Truce: neither of you may attack or poach the other."; color: pal.dim; font.pixelSize: 11 }
                            Btn { width: 300; label: "OFFER ALLIANCE · bond 15 · 15 days"; c: pal.green; onHit: root.addOrder({ ProposePact: { target: selComm().id, kind: "Alliance", bond: 15, days: 15 } }, "Alliance offered — they decide tomorrow.") }
                            T { width: 300; wrapMode: Text.WordWrap; text: "Alliance: a truce, plus you can work issues in each other's regions and you defend each other."; color: pal.dim; font.pixelSize: 11 }
                            Btn { width: 300; label: "SEND AID · 20 supplies"; c: pal.amber; onHit: root.addOrder({ Aid: { target: selComm().id, supplies: 20, credit: 0, knowledge: 0 } }, "Aid prepared (private).") }
                            T { width: 300; wrapMode: Text.WordWrap; text: "A private gift (1 turn). Earns trust and score; Envoys give 25% more."; color: pal.dim; font.pixelSize: 11 }
                            Rule { width: 300; c: pal.violet }
                            T { text: "SHADOWS · secret until the age ends"; color: pal.violet; font.pixelSize: 12; font.letterSpacing: 2 }
                            Btn { width: 300; label: "SCOUT · 3 turns"; c: pal.violet; onHit: root.addOrder({ Scout: { target: selComm().id, turns: 3 } }, "A scout sets out.") }
                            T { width: 300; wrapMode: Text.WordWrap; text: "See their exact state and orders for a few days. A caught scout is a public scandal."; color: pal.dim; font.pixelSize: 11 }
                            Btn { width: 300; label: "INFORM ON THEM · 1 turn"; c: pal.red; onHit: root.addOrder({ Inform: { target: selComm().id } }, "Secret. Until the archive opens.") }
                            T { width: 300; wrapMode: Text.WordWrap; text: "Sell them out to the Concord for credit: their exposure jumps, raids follow. If caught: a public betrayal mark."; color: pal.dim; font.pixelSize: 11 }
                            Rule { width: 300; c: pal.red }
                            T { text: "CONFLICT · feeds the Concord"; color: pal.red; font.pixelSize: 12; font.letterSpacing: 2 }
                            T { width: 300; wrapMode: Text.WordWrap; text: "Every fight between communities raises the Concord's grip in that region. Not possible while either side is protected."; color: pal.dim; font.pixelSize: 11 }
                            Btn { width: 300; label: "POACH MEMBERS · 3 turns"; c: pal.red; onHit: root.addOrder({ Poach: { target: selComm().id, turns: 3 } }, "+3 Poach") }
                            Btn {
                                width: 300; label: "CONTEST " + (selRegion() ? selRegion().name : "?") + " · 3 turns"
                                c: pal.red
                                onHit: root.addOrder({ Contest: { region: selRegion().id, target: selComm().id, turns: 3 } }, "+3 Contest")
                            }
                            T { width: 300; wrapMode: Text.WordWrap; text: "Poach works only on unhappy communities. Contest takes their influence in the region selected on REGIONS."; color: pal.dim; font.pixelSize: 11 }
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
                                    property bool showAll: root.chronOpen.indexOf(modelData.day) >= 0
                                    property var aboutMe: v ? modelData.events.filter(function (e) { return e.indexOf(v.me.name) >= 0 }) : []
                                    property var rest: v ? modelData.events.filter(function (e) { return e.indexOf(v.me.name) < 0 }) : modelData.events
                                    Repeater {
                                        model: parent.showAll || parent.rest.length <= 12 ? modelData.events : parent.aboutMe.concat(parent.rest.slice(0, 8))
                                        delegate: T {
                                            required property string modelData
                                            width: chron.width
                                            wrapMode: Text.WordWrap
                                            font.pixelSize: 13
                                            property bool aboutMe: !!v && modelData.indexOf(v.me.name) >= 0
                                            font.bold: aboutMe
                                            text: (aboutMe ? "▶ " : "• ") + modelData
                                            color: /raided|shattered|ran out|collapsing|caught/.test(modelData) ? pal.red
                                                 : /solved|ratified|now runs|freed|slipped/.test(modelData) ? pal.green
                                                 : /sealed|kept by both/.test(modelData) ? pal.cyan
                                                 : /broke its|betray/.test(modelData) ? pal.magenta
                                                 : /campaigned/.test(modelData) ? pal.amber : pal.text
                                        }
                                    }
                                    Btn {
                                        visible: parent.rest.length > 12
                                        label: parent.showAll ? "SHOW LESS" : "SHOW ALL " + modelData.events.length + " EVENTS"
                                        c: pal.dim
                                        onHit: { var o = root.chronOpen.slice(), d = modelData.day, i = o.indexOf(d); if (i >= 0) o.splice(i, 1); else o.push(d); root.chronOpen = o }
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
                    title: !root.isNet ? "TALK · only in shared worlds" : root.talkGroup.length ? "🔒 PRIVATE · only you and " + root.groupNames(root.talkGroup) + " can read it" : "TABLE TALK · public · everyone at the table reads it"
                    accent: root.talkGroup.length ? pal.violet : pal.amber
                    ColumnLayout {
                        anchors.fill: parent
                        spacing: 8
                        T {
                            Layout.fillWidth: true
                            visible: root.isNet
                            wrapMode: Text.WordWrap; color: pal.dim; font.pixelSize: 12
                            text: "Coordinate here: which region to free next, who pledges to a commons, pact offers, warnings. Write @Name to call someone — they get a notice. Some players are AIs playing like people; the bot communities never talk."
                                  + (snap.net && snap.net.private_talk ? "\n🔒 Private messages and groups are readable only by their members during the age — and open with the archive when it ends, like everything else. For anything that must never be public, use another channel." : "")
                        }
                        T {
                            Layout.fillWidth: true
                            visible: root.isNet && !!snap.net
                            font.pixelSize: 12
                            color: snap.net && snap.net.hub_error ? pal.amber : pal.dim
                            text: !snap.net ? "" : "delivery: " + (snap.net.delivery || "off") + (snap.net.delivery ? " (" + (snap.net.heard || 0) + " heard)" : "") + "   ·   world log: " + (snap.net.hub_error ? "unreachable — talk still flows over Delivery; seals are relayed by peers" : "ok")
                        }
                        // conversations: everything, the table, each private thread
                        Flow {
                            Layout.fillWidth: true
                            visible: root.isNet && root.conversations().length > 0
                            spacing: 8
                            T { text: "show ›"; color: pal.dim; font.pixelSize: 12; height: 26; verticalAlignment: Text.AlignVCenter }
                            Btn { label: "ALL"; c: root.convSel === "" ? pal.amber : pal.dim; onHit: { root.convSel = ""; root.talkGroup = [] } }
                            Repeater {
                                model: root.conversations()
                                delegate: Btn {
                                    required property var modelData
                                    label: modelData.conv === "table" ? "TABLE" : "🔒 " + modelData.people.join(" + ").toUpperCase()
                                    c: root.convSel === modelData.conv ? (modelData.conv === "table" ? pal.amber : pal.violet) : pal.dim
                                    onHit: { root.convSel = modelData.conv; root.talkGroup = modelData.keys; talkInput.forceActiveFocus() }
                                }
                            }
                        }
                        // recipients: pick one or several players for a private message / group
                        Flow {
                            Layout.fillWidth: true
                            visible: root.isNet && !!snap.net && snap.net.private_talk
                            spacing: 8
                            T { text: "to ›"; color: pal.dim; font.pixelSize: 12; height: 26; verticalAlignment: Text.AlignVCenter }
                            Btn { label: "EVERYONE"; c: root.talkGroup.length ? pal.dim : pal.amber; onHit: { root.talkGroup = []; root.convSel = "" } }
                            TextField {
                                id: talkFind
                                visible: !!snap.net && snap.net.players.length > 10
                                width: 180; height: 26
                                placeholderText: "add a player…"
                                color: pal.text; font.family: pal.mono; font.pixelSize: 12; selectByMouse: true
                                cursorDelegate: Rectangle { width: 2; color: pal.violet; visible: talkFind.activeFocus }
                                background: Rectangle { color: pal.panel2; border.color: talkFind.activeFocus ? pal.violet : pal.faint; border.width: 1 }
                                Keys.onEscapePressed: { text = ""; root.forceActiveFocus() }
                            }
                            Repeater {
                                model: root.recipientChoices(talkFind.text)
                                delegate: Btn {
                                    required property var modelData
                                    label: (root.talkGroup.indexOf(modelData.key) >= 0 ? "✓ " : "+ ") + modelData.name.toUpperCase()
                                    c: root.talkGroup.indexOf(modelData.key) >= 0 ? pal.violet : pal.dim
                                    onHit: { root.toggleRecipient(modelData.key); talkInput.forceActiveFocus() }
                                }
                            }
                        }
                        RowLayout {
                            Layout.fillWidth: true
                            visible: root.isNet
                            spacing: 10
                            TextField {
                                id: talkInput
                                cursorDelegate: Rectangle { width: 2; color: root.talkGroup.length ? pal.violet : pal.amber; visible: talkInput.activeFocus }
                                Layout.fillWidth: true
                                placeholderText: root.talkGroup.length ? "privately to " + root.groupNames(root.talkGroup) + "…" : "say something to the table… (@Name to call someone)"
                                color: pal.text; font.family: pal.mono; font.pixelSize: 13; selectByMouse: true
                                background: Rectangle { color: pal.panel2; border.color: talkInput.activeFocus ? (root.talkGroup.length ? pal.violet : pal.amber) : pal.faint; border.width: 1 }
                                Keys.onReturnPressed: root.sayIt()
                                Keys.onEscapePressed: root.forceActiveFocus()
                            }
                            Btn { label: root.inFlight === "net_say" ? "SENDING…" : root.talkGroup.length ? "SEND 🔒" : "SAY"; c: root.talkGroup.length ? pal.violet : pal.amber; enabledBtn: root.inFlight !== "net_say"; onHit: root.sayIt() }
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
                                T { visible: root.shownTalk().length === 0; text: "Silence here."; color: pal.dim }
                                Repeater {
                                    model: root.shownTalk()
                                    delegate: Rectangle {
                                        required property var modelData
                                        width: talkCol.width
                                        height: msgText.implicitHeight + 14
                                        color: modelData.mention ? Qt.rgba(1, 0.17, 0.84, 0.10) : modelData.private ? Qt.rgba(0.6, 0.3, 1, 0.10) : modelData.mine ? Qt.rgba(0, 0.9, 1, 0.07) : pal.panel2
                                        border.color: modelData.mention ? pal.magenta : modelData.private ? Qt.rgba(0.6, 0.3, 1, 0.5) : modelData.mine ? Qt.rgba(0, 0.9, 1, 0.35) : pal.faint
                                        T {
                                            id: who
                                            x: 10; y: 7; width: 250
                                            elide: Text.ElideRight
                                            font.bold: true; font.pixelSize: 13
                                            color: modelData.mention ? pal.magenta : modelData.private ? pal.violet : modelData.mine ? pal.cyan : pal.amber
                                            text: (modelData.archived ? "📜 " : modelData.private ? "🔒 " : modelData.mention ? "@ " : "") + modelData.from + (modelData.to ? " → " + modelData.to : "")
                                            MouseArea {
                                                anchors.fill: parent
                                                enabled: !modelData.mine
                                                cursorShape: Qt.PointingHandCursor
                                                onClicked: root.mention(modelData.from)
                                            }
                                        }
                                        T {
                                            id: msgText
                                            x: 270; y: 7; width: parent.width - 280
                                            wrapMode: Text.WordWrap; font.pixelSize: 13
                                            text: modelData.text
                                        }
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
                                "KEYS   1–7 screens (7 = table talk) · ? codex · S seal orders (shared worlds) / E end day, twice (practice) · P produce · G gather · L lie low · X trade",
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
                T { Layout.fillWidth: true; text: root.toast !== "" ? root.toast : "1–7 screens · ? help · " + (root.isNet ? "S seal orders" : "E end day") + " · P produce · G gather · L lie low · X trade"; color: root.toast !== "" ? root.toastColor : pal.dim; elide: Text.ElideRight; font.pixelSize: 12 }
                Btn { visible: !!v && !v.outcome && !root.isNet; label: root.confirmEnd ? "CONFIRM END DAY" : "END DAY"; hint: "E"; c: root.confirmEnd ? pal.magenta : pal.red; onHit: root.endDay() }
                Btn { visible: !!v && !v.outcome && root.isNet; label: root.inFlight === "seal_orders" ? "SEALING…" : root.net && root.net.sealed_today ? "RE-SEAL ORDERS" : "SEAL ORDERS"; hint: "S"; c: root.net && root.net.sealed_today && root.net.seal_current !== false ? pal.green : pal.amber; enabledBtn: !!root.net && root.net.phase === "orders" && root.inFlight !== "seal_orders"; onHit: root.sealOrders() }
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
        act("net_join", [JSON.stringify({ name: joinName.text, focus: root.pickedFocus, invite: joinInvite.text })], "Joined! You enter the world at the next day boundary.")
    }
    // ---- talk: groups and conversations
    property var talkGroup: []
    property string convSel: ""
    function nameOfKey(k) { var ps = snap.net ? snap.net.players : []; for (var i = 0; i < ps.length; i++) if (ps[i].key === k) return ps[i].name; return "?" }
    function groupNames(keys) { return keys.map(nameOfKey).join(", ") }
    function toggleRecipient(k) {
        var g = root.talkGroup.slice(); var i = g.indexOf(k)
        if (i >= 0) g.splice(i, 1); else g.push(k)
        root.talkGroup = g; root.convSel = ""
    }
    // with a big table: the chosen recipients plus up to 8 matches for what you typed
    function recipientChoices(q) {
        var ps = snap.net ? snap.net.players.filter(function (p) { return !p.me && p.can_keep }) : []
        if (ps.length <= 10) return ps
        q = (q || "").trim().toLowerCase()
        var chosen = ps.filter(function (p) { return root.talkGroup.indexOf(p.key) >= 0 })
        var hits = q.length < 2 ? [] : ps.filter(function (p) { return root.talkGroup.indexOf(p.key) < 0 && p.name.toLowerCase().indexOf(q) >= 0 }).slice(0, 8)
        return chosen.concat(hits)
    }
    function conversations() {
        var seen = {}, out = [], said = snap.said || []
        for (var i = 0; i < said.length; i++) {
            var m = said[i]
            if (seen[m.conv]) continue
            seen[m.conv] = true
            out.push({ conv: m.conv, people: m.people || [], keys: m.conv === "table" ? [] : (m.group_keys || []) })
        }
        return out.slice(0, 10)
    }
    function shownTalk() { var said = snap.said || []; return root.convSel ? said.filter(function (m) { return m.conv === root.convSel }) : said }
    function mention(name) {
        var w = name.split(/[^A-Za-z0-9]+/).filter(function (x) { return x.length >= 3 && x.toLowerCase() !== "the" })
        talkInput.text = (talkInput.text ? talkInput.text + " " : "") + "@" + (w.length ? w[0] : name) + " "
        talkInput.forceActiveFocus()
    }
    function sayIt() {
        var t = talkInput.text.trim(); if (!t) return
        var g = root.talkGroup
        act("net_say", [JSON.stringify({ to: g.length ? g : null, text: t })], g.length ? "Sent privately to " + groupNames(g) + "." : "Said.")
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
    // The bubble tucks itself away after 20 s so it never sits on top of controls;
    // the mushroom stays, and new advice or a click brings the bubble back.
    Timer { id: sporeTuck; interval: 20000; running: !root.sporeHidden && !!v && root.sporeItems.length > 0; onTriggered: root.sporeHidden = true }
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

    // The details panel (ADR-0035): opened by "details ›" links, closed by a click or Esc.
    Rectangle {
        anchors.fill: parent
        visible: root.detailsTitle !== ""
        color: Qt.rgba(0, 0, 0, 0.7)
        z: 100
        MouseArea { anchors.fill: parent; onClicked: root.detailsTitle = "" }
        Rectangle {
            anchors.centerIn: parent
            width: Math.min(parent.width - 80, 860); height: Math.min(parent.height - 80, dCol.implicitHeight + 40)
            color: pal.panel; border.color: pal.cyan; border.width: 1; radius: 2
            MouseArea { anchors.fill: parent }  // clicks inside don't close it
            Column {
                id: dCol
                x: 20; y: 20; width: parent.width - 40; spacing: 12
                Row {
                    spacing: 20
                    T { text: root.detailsTitle; color: pal.cyan; font.bold: true; font.letterSpacing: 2 }
                    Btn { label: "CLOSE"; hint: "Esc"; c: pal.dim; onHit: root.detailsTitle = "" }
                }
                Flickable {
                    width: parent.width; height: Math.min(dText.implicitHeight, 560); contentHeight: dText.implicitHeight; clip: true
                    T { id: dText; width: parent.width; wrapMode: Text.Wrap; text: root.detailsBody; font.pixelSize: 13 }
                }
            }
        }
    }
}
