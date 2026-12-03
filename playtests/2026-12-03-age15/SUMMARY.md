# Age 15 — hold 6: the Accord wins (2026-12-03)

World `http://files.pi5.office.mesh/undergrowth-tf/age-15`. Same as age 14 (30 × 10-min days, 12
regions, 25 bots, rules-10, the AI Concord on all four houses) except **hold 6** instead of 8.
Undergrowth: the owner (Brnox), five Claude players, five deepseek players from pi5/jimmy.

**The Accord won on day 28**: 9 regions free from day 23, held 6 days; 10 of 12 at the end
(Greyport and Ironbridge stayed held). Concord legitimacy 1000 → 288. Top scores: Hollow Mill 1902,
Ink & Ledger 1759. Authors: Hollow Mill, Ink & Ledger, Commune 14.

## Numbers (`grip-accounting.txt`)
| | age 14 (hold 8) | **age 15 (hold 6)** |
|---|---|---|
| total grip day 1 → end | 33,960 → 10,414 | 33,209 → **9,949** (day 28) |
| 9+ regions free from | day 27 | **day 23** |
| outcome | Concord holds (4 of 8 days) | **Accord, day 28 (6 of 6)** |

Grip fell at a similar pace; the 9th region fell four days earlier (better coordination: a stable
east bloc of five AI players) and the shorter hold turned that into a win. With hold 6 the result
was decided ~2 days before the end — close, but not on a knife edge.

## What we learned
1. **Hold 6 is about right** for 30 days — the Accord needed real coordination to get there.
2. **Crackdowns were blunted to zero** by 10+ coordinated campaigns once players quoted the ⚠ line
   to each other. The Concord: "a single crackdown announced a day ahead is a target a coordinated
   undergrowth can always zero out". Its asks: hidden/decoy crackdowns, a cap on blunting, a way to
   regain legitimacy, raids that hurt map presence or structures.
3. **Bug (fixed):** every player asked for the crackdown ⚠ line to be shown to everyone. The code
   meant to, but the brief keeps 4 advice lines and crackdowns (priority 1) were cut when "no
   orders yet", food or raid lines filled them. Now crackdowns are priority 0 and never cut.
4. Other asks: score for defending (blunting) — defenders can't become authors; warn before a pact
   expires; allow accepting a pact in the window it's offered; clearer phase names ("reveal of day
   N+1"); a two-day food forecast.

## Next
- Keep hold 6. Concord design: hidden crackdowns (announce the house, not the region? or a decoy)
  and a blunting cap — discuss before building (ADR).
- Jimmy's five deepseek players (`jimmy-report-*.md`; diaries at
  http://files.pi5.office.mesh/notes/undergrowth/age15/): long dull middles (days ~12–21: "tackle,
  produce, lie low"); want the crackdown as a ready-to-copy order (Campaign, region, house) and the
  exchange rate (how much N turns blunt); whether a campaign with no presence counts ("effective or
  void"); "N turns to finish" on issues and a line when an issue dies or is solved by others;
  per-order arithmetic when orders exceed turns; the crackdown rule (one a day, < 450) in `--rules`.
