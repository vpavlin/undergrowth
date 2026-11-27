# Test flight age 2 — summary (2026-11-27)

One shared world on the test-flight file server, 30 days of 10 minutes (8 min orders + 2 min
reveal), 6 regions, 4 bot communities. Players: vpavlin (Brnox, from Basecamp) and four AI players
(Sonnet agents via the CLI, role-playing humans): Ruth (The Millrace), Priya (Night Library),
Tomás (Saltroad Free Assembly), Viktor (Hearth & Hammer). Reports: `report-*.md`.

## Outcome
**The Concord held.** Only Coldwater and Eastvale were freed — 2 of 6, with 5 needed (the 667‰
share rounds up). Score: Hearth & Hammer 2260, Night Library 2118, The Millrace 2028, Brnox, then
Saltroad Free Assembly 1266 (shattered around day 27, its influence ground to zero).

## Stories worth keeping
- **The informer.** Viktor (Hearth & Hammer) took the Patronage's bribe and informed on the leader,
  Night Library, three times. Twice unseen; the third time caught — public betrayal mark, a third
  of his trust gone, the table turned on him. He finished first anyway, and said he'd stop after
  one use next time. Priya felt it as raids (lost 12 members, exposure ~900, six days lying low).
- **A slow death.** Tomás built a Mesh with Hearth & Hammer, lost Brinemouth to Hearthkeepers'
  pushes, and watched his last region's influence slide from 86 to 0 with no warning until his
  community shattered.
- **Quiet competence.** Ruth joined late, cleared Eastvale's first issues, freed Coldwater with a
  Wardens issue and pushed Eastvale under the line by campaigning. Made no pacts, trusted nobody.

## What worked
- 10-minute real-time days: comfortable, easy to script (`wait` loop); one brief per day was enough.
- Commit–reveal and the shared fold held up: every client agreed on roots (verified repeatedly).
- The informer/bribe loop produced real drama and real consequences.

## Problems and requests (→ backlog)
1. **The Accord is out of reach** at this table size: 5 of 6 regions, and Ministry grip barely moves
   without Makers/Growers. → lower the share or fix the rounding for small maps; give campaigns
   against any house a little more bite; a shared-goal view ("what the table needs next").
2. **Day 1 is confusing:** the age opens with an (empty) reveal window and two players missed the
   first order window.
3. **Warnings that were missing:** food within 2 days (exists in Basecamp, not in the CLI brief),
   influence in your last region near zero / shatter risk, exposure → raids, an issue about to be
   solved by someone else.
4. **Show value:** score per turn for issues, campaigns, aid; who pushed you and by how much (private feed).
5. **Newcomers:** day-1 starter orders and a plain explanation of the loop; say outright that
   tackling issues raises exposure.
6. **CLI:** `say --to` only takes player names (bots aren't players — say so in the error); a
   broken-pipe panic when output is cut short; "kept" wording for orders sealed outside the window
   (fixed in 0.7.1: orders are saved and sealed by the next brief/wait).
7. **Infrastructure:** the file server dropped out twice (around day 21) — exactly the single point
   of failure the decentralisation work removes (Delivery relay in 0.7.0; LEZ next).
