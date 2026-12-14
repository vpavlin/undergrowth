// Mock state for the quick-game mockup: a 19-hex map, day 6 of 14, three players plus bot communities.
.pragma library

// q, r: axial hex coordinates (radius 2). house: whose grip; grip 0..100; free: freed by the undergrowth.
// here: communities present {who, n} (n = people). issues: open issues {icon, title, progress, need}.
// commons: built commons.
var HEXES = [
    { q: 0, r: -2, name: "Northlock", kind: "port", house: "Creditor", grip: 70, here: [], issues: [], commons: [] },
    { q: 1, r: -2, name: "Gullhaven", kind: "port", house: "Creditor", grip: 82, here: [{ who: "bot", n: 14 }], issues: [], commons: [] },
    { q: 2, r: -2, name: "Saltmarsh", kind: "mill town", house: "Watch", grip: 55, here: [{ who: "B", n: 22 }], issues: [{ icon: "supplies", title: "seed swap", progress: 40 }], commons: [] },
    { q: -1, r: -1, name: "Inkwell", kind: "Ministry quarter", house: "Ministry", grip: 90, here: [], issues: [], commons: [] },
    { q: 0, r: -1, name: "Lowmarket", kind: "market", house: "Creditor", grip: 48, here: [{ who: "you", n: 18 }, { who: "B", n: 9 }],
      issues: [{ icon: "credit", title: "rent pot", progress: 65 }, { icon: "issue", title: "phone tree", progress: 20 }], commons: ["ledger"] },
    { q: 1, r: -1, name: "Tanners Row", kind: "mill town", house: "Watch", grip: 38, here: [{ who: "B", n: 31 }], issues: [{ icon: "produce", title: "repair café", progress: 75 }], commons: ["mesh"] },
    { q: 2, r: -1, name: "Upwell", kind: "port", house: "Watch", grip: 64, here: [], issues: [], commons: [] },
    { q: -2, r: 0, name: "Rookwood", kind: "quarter", house: "Patronage", grip: 72, here: [{ who: "bot", n: 11 }], issues: [], commons: [] },
    { q: -1, r: 0, name: "Cinder Lane", kind: "quarter", house: "Patronage", grip: 41, here: [{ who: "you", n: 26 }],
      issues: [{ icon: "supplies", title: "street kitchen", progress: 55 }, { icon: "shield", title: "know your rights", progress: 10 }], commons: ["mesh"] },
    { q: 0, r: 0, name: "Millbank", kind: "mill town", house: "Creditor", grip: 0, free: true, here: [{ who: "you", n: 34 }, { who: "C", n: 12 }],
      issues: [{ icon: "turns", title: "tool library", progress: 30 }], commons: ["mesh", "ledger", "vault"] },
    { q: 1, r: 0, freeAfter: true, name: "Oxbow", kind: "market", house: "Watch", grip: 30, here: [{ who: "C", n: 20 }, { who: "B", n: 6 }], issues: [{ icon: "credit", title: "savings jar", progress: 85 }], commons: ["ledger"] },
    { q: 2, r: 0, name: "Wickhaven", kind: "port", house: "Watch", grip: 77, here: [{ who: "bot", n: 16 }], issues: [], commons: [] },
    { q: -2, r: 1, name: "Foxglove Yard", kind: "quarter", house: "Patronage", grip: 60, here: [], issues: [], commons: [] },
    { q: -1, r: 1, name: "Hopfield", kind: "mill town", house: "Patronage", grip: 52, here: [{ who: "you", n: 8 }], issues: [{ icon: "grow", title: "tea next street", progress: 15 }], commons: [] },
    { q: 0, r: 1, name: "Pumphouse", kind: "mill town", house: "Creditor", grip: 44, here: [{ who: "C", n: 27 }], issues: [{ icon: "supplies", title: "rain barrels", progress: 50 }], commons: ["vault"] },
    { q: 1, r: 1, name: "Vetch Hill", kind: "quarter", house: "Ministry", grip: 68, here: [], issues: [], commons: [] },
    { q: -2, r: 2, name: "Driftwick", kind: "port", house: "Patronage", grip: 85, here: [], issues: [], commons: [] },
    { q: -1, r: 2, name: "Stillwater", kind: "quarter", house: "Ministry", grip: 74, here: [{ who: "bot", n: 10 }], issues: [], commons: [] },
    { q: 0, r: 2, name: "Elmstead", kind: "mill town", house: "Ministry", grip: 80, here: [], issues: [], commons: [] },
]

var PLAYERS = [
    { id: "you", name: "Cinder Collective", color: "#39ff14", sealed: false },
    { id: "B", name: "Nenad", color: "#e8ffe8", sealed: true },
    { id: "C", name: "Lifþrasir", color: "#ffd27a", sealed: true },
]

var ME = { day: 6, days: 14, turns: 16, used: 11, people: 86, supplies: 42, credit: 31, knowledge: 18, free: 1, need: 8 }

// Orders queued in the selected hex (Cinder Lane), as the radial menu shows them.
var QUEUED = [
    { icon: "issue", hex: "Cinder Lane", turns: 5, text: "street kitchen" },
    { icon: "grow", hex: "Foxglove Yard", turns: 4, text: "grow" },
    { icon: "produce", hex: "home", turns: 2, text: "produce" },
]

// What the day brought, played back on the map.
var EVENTS = [
    { hex: "Lowmarket", icon: "raid", color: "#ff3355", text: "RAID −6 people", side: "l", dy: -70 },
    { hex: "Oxbow", icon: "free", color: "#39ff14", text: "FREE!", side: "r", dy: -20 },
    { hex: "Tanners Row", icon: "produce", color: "#00e5ff", text: "repair café solved · +1 turn", side: "r", dy: -70 },
    { hex: "Inkwell", icon: "eye", color: "#a259ff", text: "crackdown next: Cinder Lane", side: "l", dy: -18 },
    { hex: "Cinder Lane", icon: "grow", color: "#39ff14", text: "+7 people", side: "l", dy: 36 },
]
