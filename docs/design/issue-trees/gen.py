"""Lay out one region of issue-tree.json for the PoC (tree.qml): draw one option per slot from a
seed (as an age would), place issues in tier columns, write treedata.js with a sample state."""
import json, hashlib, sys
t = json.load(open("issue-tree.json"))
seed = sys.argv[1] if len(sys.argv) > 1 else "public-2"
def draw(slot):
    h = int(hashlib.sha256((seed + slot["slot"]).encode()).hexdigest(), 16)
    return slot["options"][h % len(slot["options"])]
nodes = []
for s in t["common"]:
    o = draw(s)
    nodes.append(dict(o, key=s["slot"], tier=s["tier"], requires=s.get("requires", []), needs_commons=s.get("needs_commons", []),
                      perk=s.get("perk"), layer="common", slotinfo=f"{s['slot']} · {s['options'].index(o) + 1} of {len(s['options'])}"))
for i in t["types"]["port"]["issues"]:
    nodes.append(dict(i, layer="port"))
for k in t["keystones"]:
    if k.get("in") == "port": nodes.append(dict(k, layer="key"))
rows_c = max(sum(1 for n in nodes if n["layer"] == "common" and n["tier"] == tr) for tr in range(1, 6))
for tr in range(1, 6):
    for r, n in enumerate([n for n in nodes if n["layer"] == "common" and n["tier"] == tr]): n["x"], n["y"] = 20 + (tr - 1) * 262, 40 + r * 108
    for r, n in enumerate([n for n in nodes if n["layer"] == "port" and n["tier"] == tr]): n["x"], n["y"] = 20 + (tr - 1) * 262, 40 + (rows_c + r) * 108
for r, n in enumerate([n for n in nodes if n["layer"] == "key"]): n["x"], n["y"] = 20 + 5 * 262, 40 + (rows_c + r) * 108
state = {
    "solved": {"money": "Copper Kettle 70% · Seedline 30%", "food": "Seedline", "network": "Night Shift Union",
               "welcome": "Thistle Ring", "making": "Copper Kettle", "night_meals": "Night Shift 60% · Hana 40%"},
    "progress": {"safety": [84, 120, "Thistle Ring, Commune 9"], "back_alley_courier": [40, 180, "Thistle Ring"]},
    "maintained": {"money": 1, "food": 3, "network": 0, "welcome": 5, "making": 2, "night_meals": 1},
    "commons": {"Mesh": "built", "Ledger": "7/10 pledged", "Vault": "—"},
    "neighbours": {"night_school@neighbour": "Greyport: open", "workshop@neighbour": "Lowmarket: locked"},
}
open("treedata.js", "w").write(".pragma library\nvar NODES = " + json.dumps(nodes, ensure_ascii=False) + ";\nvar STATE = "
                               + json.dumps(state, ensure_ascii=False) + ";\nvar COMMON_ROWS = " + str(rows_c) + ";\nvar GATES = " + json.dumps(t["rules"].get("tier_gates", {})) + ";\nvar SEED = " + json.dumps(seed) + ";\n")
print(len(nodes), "nodes,", rows_c, "common rows")
