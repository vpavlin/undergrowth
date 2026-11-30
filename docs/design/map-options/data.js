.pragma library
var regions = [
  { name: "Ashford",    x: 110, y: 300, grip: 210, mine: 60, home: true },
  { name: "Brinemouth", x: 330, y: 170, grip: 420, mine: 25 },
  { name: "Coldwater",  x: 560, y: 240, grip: 610, mine: 0 },
  { name: "Dunmere",    x: 300, y: 560, grip: 300, mine: 15, crackdown: true },
  { name: "Eastvale",   x: 800, y: 150, grip: 720, mine: 0 },
  { name: "Fernhollow", x: 640, y: 520, grip: 480, mine: 0 },
  { name: "Greyport",   x: 890, y: 440, grip: 650, mine: 0 },
  { name: "Harrowgate", x: 470, y: 820, grip: 380, mine: 0 },
]
var links = [[0,1],[0,3],[1,2],[1,3],[2,4],[2,5],[3,5],[3,7],[4,6],[5,6],[5,7]]
function reach(i) {
  if (regions[i].mine > 0) return true
  return links.some(function (l) { var o = l[0] === i ? l[1] : l[1] === i ? l[0] : -1; return o >= 0 && regions[o].mine > 0 })
}
var C = { bg: "#000000", panel: "#06080a", panel2: "#0b0f12", text: "#e8ffe8", dim: "#6f8a78", faint: "#24302a",
          green: "#39ff14", cyan: "#00e5ff", magenta: "#ff2bd6", amber: "#ffb300", red: "#ff3355", violet: "#a259ff" }
