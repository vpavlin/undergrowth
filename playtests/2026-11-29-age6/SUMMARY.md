# Test flight age 6 — 100 communities, 5-minute days (2026-11-29)

World `http://files.pi5.office.mesh/undergrowth-tf/age-6` (70800bf9), rules-5, succession (15-min
break). Same setup as age 5b — 30 days of 5 minutes, 12 regions, 90 bots — with the client from
3a3e6e0: the brief now says who pushed you, seals that were never revealed, pending pact offers,
an earlier shatter warning, the turn budget, and "NOTHING WAS SEALED" on refusal; entry fetches
are parallel and cached (status 35 s → 66 ms cold on pi5).
Players: five Sonnet AI players from proteus (`report-*.md`) and five LLM players from pi5/jimmy
(deepseek, `jimmy-report-*.md`, `jimmy-diary-*.txt`).

## Outcome
**The Accord was ratified on day 19** — 11 of 12 regions freed, held 5 of 5 days. (Age 5b, same
balance: the Concord held at 7 of 12.) Authors: Tram Shed Nine and The Long Shelf (pi5) and
Saltroad Assembly (proteus). Scores (players): Tram Shed Nine 796, The Long Shelf 785, Saltroad
Assembly 784, Lantern Co-op 725, The Sixth Bell 643, Hearth & Hammer 638, The Millrace 604,
Overgrown Depot 413, Night Library 329, Kettle Row 271.

**Survival: 8 of 10** (5b: 7 of 10; age 4: 2 of 11). Shattered: Night Library (day 16 — two days
lost to refused orders she didn't read, see below) and Kettle Row (day 19).

**Every seal counted** on pi5's side: zero "NEVER REVEALED", zero scripted fallbacks, five
refusals in 100 player-days (all one-turn overruns, fixed on retry).

**Succession with a vote, live:** Tomás voted `days=30, regions=8`, Tram Shed Nine `days=30`; with
three authors, days=30 won (2 of 3), regions didn't (1 of 3). After the vote closed, "Test Flight
6 · Age 2" was published at `w-6abf1c00…`, 30 days, 12 regions, **tightened** because the Accord
won (table reference 2000 → 1800), starting at the end of the break.

## Why the Accord won this time (same rules as 5b)
Better coordination ("one region at a time", players announcing their issue and sticking to it),
no lost days, fewer shattered players. Bots fighting bots still re-closed regions (Priya, Ruth) —
but a coordinated table outpaced it. One run each; not yet a balance verdict.

## Findings
1. **Refused orders still cost days** when a player doesn't read the output (Priya twice: wrong
   region; 17 of 16 turns). → seal the valid part instead of nothing? or keep yesterday's seal
   pattern; at least flag it in the next brief ("you sealed nothing yesterday").
2. **No defence against contests**: everyone asks for a cheap defensive order, or warning
   *before* the push. The new "pushed by" line helped (Mei: "warning, but no way to respond").
3. **Redirected TackleIssue** (issue solved first) still wastes turns; flag likely-finished
   issues at seal time.
4. **Authors don't know what they can vote on** (pi5): show the menu and defaults in the brief
   when you can vote. `tf next` works without `--id` since 3a3e6e0.
5. **`tf wait` stays silent when the age ends early** (Viktor's loop hung) → return at once.
6. Pre-sealing before day 1 (Ruth missed day 1 by only waiting).
7. Brief still long — a "changes since yesterday" view (Tomás).
8. Commons pledge display stuck at "1/2" after building (Mei) — check.
9. Late tier-4/5 issues pay poorly per turn (Viktor).
