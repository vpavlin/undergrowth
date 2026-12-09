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

# Tree v3 (rules-14, ADR-0044), three AI ages per arm (2026-12-08)

pi5/jimmy, seed 4242, 30 × 10-min days, hold 6, 6 deepseek players + the AI Concord. Data:
notes/undergrowth/sim-t3a|t3b|t3c|c1c|c1d and sim-t3-counts.txt.

| | free at the end / held | outcome |
|---|---|---|
| control c1b (rules-10) · c1c · c1d | Accord day 26 · 9/12 5/6 · 11/12 5/6 | **3 of 3 Accord** |
| tree v3 t3a · t3b · t3c | 8/12 0/6 · 9/12 2/6 · 7/12 0/6 | **0 of 3** |

- Tree issues solved per age 130/130/133: T1 48 · T2 24 · T3 29–30 · T4 18–19 · T5 10–12 (more
  capstones than under v2). KEEPs sealed 184/198/273; DISMANTLEs 0 (now 0 in five tree ages).
- **Free time barely reached the players** (+0 almost everywhere): briefs showed "perk LAPSED:
  Keep it" a dozen times a day. Keeping every perk every 4 days was a treadmill.
- **The bots predicted this** (playtests/sim-trees/bots): v3 ≈ 7.0 free vs control 8.2 (here ≈ 8.0
  vs ≈ 9.7 — the AI tables are stronger, same gap of ~1.5 regions), and the same tier profile
  (bots on v2: 48/24/32/18/9). The cause the bots found — KEEP upkeep eats the growth — is the one
  the AI tables show. So the bot sweeps can be trusted for direction and rough size.
- Already changed: **tree v4** (only services need tending, 2 pooled turns per region every 4
  days); bots: v4 ≈ control on both maps. Next: three AI ages of v4 to confirm.
- Dismantle: unused in five ages. Price it down (10 legitimacy, 2-day cooldown) or drop it; v4
  makes a neglected region the target, which may be enough reason to use it — watch in the v4 run.

# Tree v4 (services tended per region), three AI ages (2026-12-08/09) — VOID

**Void (found 2026-12-09):** from about day 10 every player in t4a/b/c sealed the harness's
fallback order `Produce 4` each day — the model calls were failing (quota). `ug-sim tf turns`
shows 1,100–1,200 player turns per age (controls and v3: 2,300–3,100) and 100% PRODUCE in the
second half; players banked 54 turns, some shattered. The numbers below describe bots and
fallbacks, not AI tables. Rerun needed. (The table is kept for the record.)


Same settings as t3 (seed 4242, hold 6, 6 deepseek players + AI Concord, dismantle from day 4).
Data: notes/undergrowth/sim-t4a|t4b|t4c and sim-t4-counts.txt.

| seed 4242 | free at the end / held | Accord |
|---|---|---|
| control c1b · c1c · c1d | — · 9/12 5/6 · 11/12 5/6 | 3 of 3 |
| tree v3 t3a · t3b · t3c | 8 · 9 · 7 / held 0 · 2 · 0 | 0 of 3 |
| **tree v4 t4a · t4b · t4c** | **10 · 9 · 11** / held 1 · 4 · 3 | 0 of 3 |

- **v4 removed the treadmill:** free regions 10.0 on average (v3 8.0), at or above the controls'.
  TEND turns sealed 27 / 35 / 25 (every player tends; ~1 turn per player every 6–7 days); keyed
  KEEPs 19 / 24 / 15 (left over from habit or the brief; harmless). DISMANTLE: 0 again (six ages).
- **But the Accord still didn't come:** the tables got to nine late (t4b by day 27) and ran out
  of clock for the 6-day hold; the Concord's legitimacy was spent (0 and 2 in t4b/t4c). The
  tree's remaining cost is *timing*, not size: the capstone climb ends late.
- Bots called v4 ≈ control in free regions (8.0 vs 8.2); the AI ages agree on that, and add the
  timing. The bot batch should report the 9-free day too.
- Note on reports: Concord reports regenerated from diaries can misstate the ending; outcomes come
  from the final brief only (pi5's fix).

# Tree v4 rerun, played by the models (sim-t4a2/b2/c2, 2026-12-09) — valid, 0 fallbacks

| seed 4242 | free at end / held | 9 regions free from day | 2nd half: campaigns in freed regions · tier 4–5 work | TEND turns |
|---|---|---|---|---|
| control c1b · c1c · c1d | — · 9/12 5/6 · 11/12 5/6 (3/3 Accord) | 22 · 24 · 25 | 27% · 22% · 39% · 14% · 28% · 4% | — |
| tree v3 t3a · t3b · t3c | 8 · 9 · 7 (0/3) | never · 29 · never | 9% · 28% · 14% · 23% · 21% · 35% | — |
| **tree v4 t4a2 · t4b2 · t4c2** | **10 · 10 · 10**, held 5 · 2 · 4 (0/3) | **25 · 29 · 27** | 28% · 16% · 18% · 28% · 30% · 23% | 124 · 171 · 111 |

(`ug-sim tf turns`; "9 free from day" counts regions free before the day.)

- **v4 fixed the size, not the timing.** Every v4 age ends with 10 of 12 free (v3: 8/9/7), so the
  tree no longer costs regions. But nine arrive 3–4 days later than in the controls (25–29 vs
  22–25), and with a 6-day hold that misses the clock — t4a2 by one day (held 5/6).
- **Why later:** tables still put a quarter to a third of the second half into tier 4–5 and spend
  less defending freed regions (16–18% in t4b2/t4c2 vs 22–39% in controls). The capstone climb
  still competes with the hold. TEND is used heavily and works (all services ran; no treadmill).
- DISMANTLE: 0 again (six tree ages). Bot sweeps did not see the timing gap (bots don't climb).
- **Options:** (a) hold 5 in tree ages (cheapest; emergencies already use hold 5); (b) capstones
  anchor their region (no grip recovery there), so the climb helps the hold; (c) advice in the
  brief/SPORE near the end ("defend the freed regions"). Decision pending (owner).
