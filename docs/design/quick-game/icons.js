// Line icons for the quick game, drawn on a Canvas 2D context in the game's neon-on-black style.
// Each: draw(ctx, cx, cy, s, color) — s is the icon's half-size.
.pragma library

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

var byName = { people: people, supplies: supplies, credit: credit, knowledge: knowledge, turns: turns, grow: grow,
               issue: issue, produce: produce, tend: tend, shield: shield, build: build, mesh: mesh, ledger: ledger,
               vault: vault, raid: raid, eye: eye, free: free }
function draw(name, ctx, x, y, s, c) { var f = byName[name]; if (f) f(ctx, x, y, s, c) }
