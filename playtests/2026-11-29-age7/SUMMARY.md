# Test flight age 7 — 100 communities, 5-minute days (2026-11-29)

World `http://files.pi5.office.mesh/undergrowth-tf/age-7` (928728ce). Same setup as age 6 (30 × 5
min, 12 regions, 90 bots, succession) with the client from 3f959b3: warning when you're among the
3 weakest in a region, "you sealed NOTHING", raid houses named, `tf brief --short` (used daily by
all ten players), vote menu for authors, `tf next` without `--id`.
Players: five Sonnet AI players from proteus (`report-*.md`), five deepseek LLM players from
pi5/jimmy (`jimmy-report-*.md`, `jimmy-diary-*.txt`).

## Outcome
**Accord ratified on day 17** (age 6: day 19; age 5b: Concord held), 11 of 12 regions, held 5/5.
Authors: The Sixth Bell (pi5) and two bots, Commune 48 and Free Kitchen. Player scores: Sixth Bell
711, Lantern Co-op 658, Night Library 571, Saltroad Assembly 556, The Millrace 521, The Long Shelf
494, Hearth & Hammer 468, Kettle Row 405, Tram Shed Nine 355, Overgrown Depot 264.

**Survival 8 of 10** (same as age 6). Shattered: Hearth & Hammer (day 16 — grew to 193 people,
food and exposure ate the turns he needed for influence) and Lantern Co-op (day 17, the last day).

**`--short` works**: 3 987 B vs 16 672 B per brief (−76%, ~1.3 MB less prompt text across pi5's
run), zero scripted fallbacks, four refusals in ~90 player-days (arithmetic).

**Succession**: the only human author (The Sixth Bell) didn't vote; the next age "Test Flight 7 ·
Age 2" was published at `w-4336fcd4…` (tightened after a win). Priya: two of three authors were
bots — "give non-authors a say".

## Findings
1. **Day 1 is still missed** (Ruth, Tomás): an age opens with a "reveal" phase although there is
   nothing to reveal, and players wait through what they think is a reveal window. → show it as
   "waiting — day 1's order window opens in Ns"; "next window opens in Ns" in the brief.
2. **Refused orders still loop** (Tomás, days 16–17: an issue in another region; he looped
   without reading "NOTHING WAS SEALED"). The "you sealed NOTHING yesterday" line came, but a
   scripted loop doesn't read it either. → seal the valid part (owner decision) or refuse less.
3. **Growth can kill**: Viktor went 20 → 193 people; food 6 → 64 a day; exposure > 300. A food
   and exposure projection as people grow would have warned him.
4. **No focus issues left** in a region by day 8 (Priya, Ruth) → say so and point to another
   region or to campaigns/commons.
5. **Freed regions drift back** without warning → warn when a freed region trends toward 350.
6. **Defence** against contests: asked for again by everyone (owner decision).
7. **Voice in the next age**: two of three authors were bots (bots don't vote) — consider
   letting the top human contributors vote when bots are among the authors.
8. pi5 will log warning lines into diaries next run, so we can tell whether "among the 3
   weakest" changed decisions.
