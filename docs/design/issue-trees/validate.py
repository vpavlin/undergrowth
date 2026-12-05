"""Check issue-tree.json: every requirement resolves (a slot, an issue of the same region, or
key@neighbour for any regional issue), requirements come from lower or equal tiers, no cycles.
Usage: python3 validate.py [issue-tree.json]"""
import json, sys
t = json.load(open(sys.argv[1] if len(sys.argv) > 1 else "issue-tree.json"))
errs = []
slots = {s["slot"]: s for s in t["common"]}
tier = {k: s["tier"] for k, s in slots.items()}
regional = {}
for ty, d in t["types"].items():
    for i in d["issues"]:
        regional[(ty, i["key"])] = i
for s in t["common"]:
    if len(s["options"]) < 1: errs.append(f"slot {s['slot']}: no options")
    for r in s.get("requires", []):
        if r not in slots: errs.append(f"slot {s['slot']} requires unknown {r}")
        elif slots[r]["tier"] > s["tier"]: errs.append(f"slot {s['slot']} (T{s['tier']}) requires higher-tier {r}")
for (ty, k), i in regional.items():
    for r in i.get("requires", []):
        if r in slots: rt = slots[r]["tier"]
        elif (ty, r) in regional: rt = regional[(ty, r)]["tier"]
        else: errs.append(f"{ty}/{k} requires unknown {r}"); continue
        if rt > i["tier"]: errs.append(f"{ty}/{k} (T{i['tier']}) requires higher-tier {r} (T{rt})")
all_keys = {k for (_, k) in regional} | set(slots)
for ks in t.get("keystones", []):
    home = ks.get("in")
    if home not in t["types"]: errs.append(f"keystone {ks['key']}: 'in' must name a region type, got {home!r}")
    for r in ks.get("requires", []):
        base, far = r.split("@")[0], "@" in r
        if base not in all_keys: errs.append(f"keystone {ks['key']} requires unknown {r}")
        elif not far and base not in slots and (home, base) not in regional:
            errs.append(f"keystone {ks['key']} (in {home}) requires {base}, which {home} doesn't have")
gates = t.get("rules", {}).get("tier_gates", {})
for tier_s, need in gates.items():
    for nt in need:
        if not any(s["tier"] == nt for s in t["common"]): errs.append(f"tier gate {tier_s} needs common tier {nt}, but there's none")
        if nt >= int(tier_s): errs.append(f"tier gate {tier_s} waits for tier {nt} (not lower)")
for ty in t["types"]:
    n = sum(1 for k in t.get("keystones", []) if k.get("in") == ty)
    if n != 1: errs.append(f"type {ty} has {n} keystones (want 1)")
# cycles (per type, slots included)
for ty, d in t["types"].items():
    graph = {s: s_["requires"] if "requires" in s_ else [] for s, s_ in slots.items()}
    graph.update({i["key"]: i.get("requires", []) for i in d["issues"]})
    seen, stack = set(), set()
    def visit(n):
        if n in stack: errs.append(f"{ty}: cycle through {n}"); return
        if n in seen: return
        stack.add(n); [visit(m) for m in graph.get(n, [])]; stack.discard(n); seen.add(n)
    [visit(n) for n in graph]
for ty, d in t["types"].items():
    n = len(slots) + len(d["issues"])
    print(f"{ty:18} {n} issues per region ({len(slots)} common slots + {len(d['issues'])} regional)")
print(f"common pool: {sum(len(s['options']) for s in t['common'])} options in {len(slots)} slots; keystones: {len(t.get('keystones', []))}")
print("OK" if not errs else "\n".join(["ERRORS:"] + errs)); sys.exit(1 if errs else 0)
