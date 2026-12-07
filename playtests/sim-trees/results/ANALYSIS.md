# Issue trees (ADR-0042, rules-12): first simulation (2026-12-06)

Two AI-only ages by pi5/jimmy (6 players + the Concord each, deepseek), 30 × 10-min days, hold 6,
no emergencies; control: run 2's `sim-c1b` (seed 4242, no tree, Accord on day 26).

| | control sim-c1b (4242) | **sim-t1** (4242, tree) | **sim-t2** (9191, tree) |
|---|---|---|---|
| outcome | Accord, day 26 | Concord holds — **by one day** (9 free, held 4/6) | Concord holds (6 free) |
| 9+ free from | day 21 | **day 26** | never |
| issues solved | 137 | 135 | 124 |
| grip at the end | 10,831 (day 26) | 12,159 | 19,280 |
| sealed KEEP orders | — | **127** (every player) | 70 |
| sealed DISMANTLES | — | **0** | **0** |
| commons built (M/L/V) | 0/0/0 | 3/13/0 | 11/12/13 |

## Findings
1. **The tree slows the undergrowth by ~5 days** on the matched seed (9 free on day 26 vs 21):
   about the same number of issues get solved, but lower tiers (tier gates hold back tier 3+), so
   less grip is cut. t1 missed the Accord by a single day.
2. **KEEP works and is used**: 127 and 70 sealed keeps; players protect what they built.
3. **The Concord never dismantled anything** in 30 days, though it had the move from day 4 and
   discussed it 11 times: "we should not burn 20 legitimacy or a 3-day house cooldown early". With
   tables keeping their issues, few targets were open to it, and the price looked too high.
4. Players planned along the tree (Ledgers before finance: t1 built 13 Ledgers).

## Recommendation
- Make the tree a little faster: **drop the tier-3 gate** (keep "tier 4+ waits for all common tier
  1 and 2"), or raise tree issues' grip cut by ~20%. Then rerun t1 against c1b.
- **Make dismantle worth using:** 10 legitimacy and a 2-day cooldown, protected only 1 day after a
  keep — or accept it as a deterrent (keeps are the cost it imposes).
- Seed 9191 needs a control (see the emergencies analysis).
- Harness notes: dismantle was wired in from day 4 (no targets existed earlier); three Concord
  reports were regenerated from their diaries after a credit error (marked in each file).
