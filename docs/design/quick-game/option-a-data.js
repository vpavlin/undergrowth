// Mock state for option A (pieces on the map): day 6 of 14.
.pragma library

// grip: 0..5 squares of the holding house. free: freed. issue: an open issue. commons: built.
var HEXES = [
    { q: 0, r: -2, name: "Northlock", house: "Creditor", grip: 4 },
    { q: 1, r: -2, name: "Gullhaven", house: "Creditor", grip: 5 },
    { q: 2, r: -2, name: "Saltmarsh", house: "Watch", grip: 3, issue: true },
    { q: -1, r: -1, name: "Inkwell", house: "Ministry", grip: 5 },
    { q: 0, r: -1, name: "Lowmarket", house: "Creditor", grip: 3, issue: true },
    { q: 1, r: -1, name: "Tanners Row", house: "Watch", grip: 2, commons: ["mesh"] },
    { q: 2, r: -1, name: "Upwell", house: "Watch", grip: 4 },
    { q: -2, r: 0, name: "Rookwood", house: "Patronage", grip: 4 },
    { q: -1, r: 0, name: "Cinder Lane", house: "Patronage", grip: 1, issue: true },
    { q: 0, r: 0, name: "Millbank", house: "Creditor", grip: 0, free: true, commons: ["ledger"] },
    { q: 1, r: 0, name: "Oxbow", house: "Watch", grip: 0, free: true },
    { q: 2, r: 0, name: "Wickhaven", house: "Watch", grip: 4 },
    { q: -2, r: 1, name: "Foxglove Yard", house: "Patronage", grip: 0, free: true },
    { q: -1, r: 1, name: "Hopfield", house: "Patronage", grip: 2, issue: true },
    { q: 0, r: 1, name: "Pumphouse", house: "Creditor", grip: 3 },
    { q: 1, r: 1, name: "Vetch Hill", house: "Ministry", grip: 4 },
    { q: -2, r: 2, name: "Driftwick", house: "Patronage", grip: 5 },
    { q: -1, r: 2, name: "Stillwater", house: "Ministry", grip: 4 },
    { q: 0, r: 2, name: "Elmstead", house: "Ministry", grip: 3 },
]

// Your organisers (green) and an ally's (white). order: what each will do (seal / resolve screens).
var PIECES = [
    { id: 1, who: "you", hex: "Cinder Lane", order: { act: "organise", to: "Cinder Lane" } },
    { id: 2, who: "you", hex: "Millbank", order: { act: "build", to: "Millbank" } },
    { id: 3, who: "you", hex: "Hopfield", order: { act: "recruit", to: "Foxglove Yard" } },
    { id: 4, who: "you", hex: "Lowmarket", danger: true, order: { act: "hide", to: "Lowmarket" } },
    { id: 5, who: "ally", hex: "Oxbow", order: { act: "organise", to: "Oxbow" } },
    { id: 6, who: "ally", hex: "Tanners Row", order: { act: "protest", to: "Tanners Row" } },
]

// The Concord's announced moves for tonight.
var PATROLS = [
    { house: "Watch", from: "Upwell", to: "Tanners Row" },
    { house: "Creditor", from: "Northlock", to: "Lowmarket", raid: true },
]
var CRACKDOWNS = [{ house: "Ministry", hex: "Elmstead", grip: 2 }]

var ME = { day: 6, days: 14, supplies: 14, organisers: 4, maxOrganisers: 6, free: 3, need: 8 }

var ACTIONS = [
    { a: "organise", icon: "people", t: "ORGANISE", d: "−1 grip" },
    { a: "protest", icon: "issue", t: "PROTEST", d: "−2 grip · exposed" },
    { a: "build", icon: "build", t: "BUILD", d: "a commons step" },
    { a: "recruit", icon: "grow", t: "RECRUIT", d: "+1 organiser" },
    { a: "hide", icon: "shield", t: "HIDE", d: "safe from raids" },
]
