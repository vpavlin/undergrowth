# Bot sweeps: issue trees (2026-12-08)

`ug-sim batch --age AGE.json` plays a published age with its own bots plus 6 **player bots**
(`crates/sim/src/smart.rs`, sim-only, never part of a fold): feed yourself, defend crackdowns,
KEEP perks before they lapse, build the commons the tree asks for, one issue deep (prefer issues
whose effects pay back), grow into a neighbour, produce. The Concord is the engine's rule-based
houses. ~300 ages a minute.

**Calibration.** With tree v2 the player bots solve per world T1 48 · T2 24 · T3 32 · T4 18 · T5 9;
the AI age sim-t1 solved 48 · 24 · 30 · 19 · 14. The harder map shows too (9191 below 4242).
Bots are weaker than LLM tables at the end (fewer capstones, fewer Accords).

**Noise.** Three 100-age batches of the same control: Accord 24% / 18% / 9%. The Accord rate is
a threshold and jumps; **free regions at the end** moved 8.4 / 8.4 / 7.9. Use 300 ages and the
free-regions average.

## Results (300 ages each, seeds 1–300)

| | 4242: Accord / free at end | 9191: Accord / free at end | player people · extra turns |
|---|---|---|---|
| control (no tree) | 17% / 8.2 | 11% / 7.9 | 203 · 0 |
| tree v3 (as shipped) | 5% / 7.0 | 5% / 7.2 | 145 · 1.0–1.2 |
| v3, KEEP every 8 days | 11% / 7.7 | 6% / 7.8 | 205 · 1.3–1.5 |
| **v3, KEEP every 8 days, 17 base turns** | **19% / 8.3** | **15% / 8.3** | 225 · 1.3–1.5 |

100-age probes (same seeds): dropping the tier-3 gate changes nothing (every T1 and T2 common
issue is always solved: 48 and 24 per world, so the gate never binds); doubling the turn perks:
7.6 free; base 18 alone with v3: 8.6 free, 19%; control at base 18: 9.5 free, 47%; v3 + KEEP 8 +
base 18: 9.0 / 8.7 free, 36% / 26% (too easy).

## Findings
1. **The tree's brake is KEEP, not the gates.** v3 has an effect on every issue, so there's much
   more to keep; at one turn every 4 days per perk the upkeep eats the turns that grow people
   (145 people vs 203). Every 8 days: 205 people.
2. **Turns are the strongest lever**: +1 base turn ≈ +0.5 free regions; +2 at control doubles
   the Accord rate.
3. Free-time perks give the player bots +1.0–1.5 turns on average (cap 4): they're top
   contributors of only some issues.
4. **Candidate:** v3 + KEEP every 8 days + 17 base turns ≈ the control on both maps (slightly
   above). To confirm in AI ages.

Reproduce: `ug-sim batch --age sim-t3a/age.json --runs 300 --set issue_tree=@tree-v3-keep8.json --set base_turns=17`
