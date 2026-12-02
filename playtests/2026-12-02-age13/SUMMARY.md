# Age 13 — the first AI Concord (2026-12-02)

World `http://files.pi5.office.mesh/undergrowth-tf/age-13`. 30 × 10-min days, 12 regions, **25
bots**, hold 8, rules-9: **one AI (Claude) played all four houses** (seats, ADR-0040). Undergrowth:
the owner (Brnox), five Claude players (`report-*.md`), five deepseek players from pi5/jimmy.

**The Concord won.** 0 of 12 regions were free on any day; the lowest regional average was ~559
(free < 350). No Accord, so no authors and no vote. Top scores: Night Shift Union 2340, Ink & Ledger
1936, The Quiet Cart 1919.

## The numbers (`grip-accounting.txt`, replayed with the engine)
| | per day |
|---|---|
| crackdowns added | **~1,500** (four houses × +400, ~5% blunted) |
| undergrowth cut (campaigns + issues + everything else) | ~1,100–2,000, falling as issues escalated to 1,020-progress tiers |
| total grip, day 1 → 30 | 33,472 → 37,617 (age 12 by day 12: 33,086 → 16,031) |
| legitimacy | 998 → 735 (crackdowns cost nothing; raids ~4–5 each) |

## What it tells us
1. **Crackdowns as built are ~4× too strong.** To free 9 regions by ~day 22 the table needs about
   −800 grip a day net; it cuts ~1,150–1,300, leaving room for ~400 a day of crackdown in total
   — one +400 a day, not four.
2. **The Concord AI played well and fairly:** cracked down with the house whose grip was lowest
   (no waste at the 1000 cap), stacked houses on any region that slid, raided players named in
   public talk, stopped raiding once the Accord was impossible (to save legitimacy). Its own
   verdict: "tools more than enough; balance tilts to the Concord."
3. **The Watch listens worked indirectly**: players went private or talked in cover stories
   ("dull kettle, nothing to see"), which made the Concord's raids "guesswork".
4. **Fewer bots** cut the undergrowth's capacity by ~30% — fine once crackdowns are rebalanced.
5. **Bugs/UX** (from reports): one invalid order voids the whole seal ("NOTHING WAS SEALED" —
   seal the valid part); no `tf talk` command; effort redirected when an issue is solved mid-day;
   crackdowns mostly land where a given player has no presence; a Concord win leaves no voters
   (ADR-0030: the Concord's seats should vote then); keepers broke on an earlier rejected Join
   (fixed); CLI couldn't open timelocks (fixed).

## From pi5/jimmy's five players (`jimmy-*`)
- **The played Concord changed what everyone said out loud** — named unprompted by all five:
  "I performed harmlessness", "it changed my mouth, not my hands".
- **The crackdown lever was never in their reach:** 59 crackdown warnings in 4 days, every one in
  a region none of them had presence in (they played deep in 2–3 regions). An AI Concord taxes a
  concentrated table just by naming regions nobody can defend; with ~25 bots there's nobody to ask.
  → rules-10's "only below 450 grip" points crackdowns at regions someone is freeing, which mostly
  fixes this; a stricter variant: only regions where at least one player is present.
- Only refusal mode left: turn miscounts ("19 turns but you have 18").

## Proposed balance for the next AI-Concord age
- The Concord gets **one crackdown a day** (shared by the four houses; the seats agree on which).
- Crackdowns only on **free or nearly free** regions (avg < 450): the regime pushes back where it is
  losing, not pre-emptively everywhere.
- Each crackdown costs **legitimacy** (e.g. 15); low legitimacy makes blunting cheaper.
- Keep 25–40 bots; re-run with the same AI Concord and compare with this accounting.
