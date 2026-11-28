# Test flight age 4 — 100 communities (2026-11-28)

World `http://files.pi5.office.mesh/undergrowth-tf/age-4` (98674bc8), rules-4 (table scaling, ADR-0032).
30 days of 10 minutes, 12 regions, 90 bot communities. Players: five Sonnet AI players from proteus
(Ruth/The Millrace, Priya/Night Library, Tomás/Saltroad Assembly, Viktor/Hearth & Hammer,
Mei/Lantern Co-op; reports here) and five **scripted policy bots** run by pi5/jimmy (no LLM, no talk: Tram Shed Nine, The Mossy
Ledger, Kettle Row, Overgrown Depot, The Sixth Bell — reports `jimmy-scripted-*.md`),
plus "Scout Bell" (unknown owner, never played).

## Outcome
**The Accord was ratified on day 19**: 11 of 12 regions freed, held 5 of 5 days. Authors: Commune 56
(bot), Hearth & Hammer (Viktor), Commune 40 (bot). Bots predicted 15–35% Accord at this size and
length; a win by day 19 says the table (bots + players) is still too strong at ~8 per region.

## The big problem: bots pile onto players
**9 of 11 player communities were shattered; 1 of 90 bots was.** Survivors: Hearth & Hammer
(743, 2nd overall) and The Millrace (571). Night Library and Lantern Co-op fell on day 14,
Saltroad Assembly on day 16, all five of pi5's communities, and Scout Bell.
- Newcomer protection ends on day 11. Raider bots then each attack one of the **three weakest
  unprotected rivals** they share a region with (`bots.rs`, Style::Raider). At 8 per region
  there are several raiders per region and the weakest are the players — so 3–4 Contests a day
  hit the same player, 40–92 influence each, and three days later they have none.
- Players don't see it coming: nothing in the brief warns that influence is the life bar, who is
  contesting you, or that protection is about to end. People don't protect you — 93 people with
  zero influence still shatters.
- A shattered player sits idle for the rest of the age (14–16 days here).
- Bots also outgrow players: Organisers/Wardens bots end with ~220 people vs. 120–140 for the best
  players, and dominate the top of the table.

## What worked
- 100 communities in one networked world: every client folded the same world, the brief stayed
  readable after trimming (top 15 + players), seals and reveals ran all age.
- Players coordinated: Priya proposed "humans take one region at a time"; everyone kept to it;
  Greyport freed day 6, Kettlemoor day 7, Harrowgate day 13. Survivors spread influence
  deliberately after seeing others fall (Viktor: keep >150 at home).

## Requests (from the reports)
1. **Shatter-risk warning**: influence low, who contested you and how much, protection ends in N days.
2. **A way back** after shattering (rejoin as a small community, or a useful role).
3. **Defence**: a cheap order to hold influence, or a truce with a bot.
4. Show your **share of a joint issue** before committing (bots join every issue; shares were 10–30).
5. The issue list goes stale within the day (issue already solved → turns silently redirected).
6. Opportunists had nothing to do: no bribe offer came; betrayal had no payoff in a cooperative win.
7. The brief is still long; a compact "next action" mode.

## Proposed fixes (for the owner to decide)
- **Cap pile-ons**: at most N contests (or a cap on influence lost) per target per day, like raids.
- Bots pick prey by a mix of weakness and randomness across *all* rivals, not only the 3 weakest.
- Re-tune table scaling for big tables with players, and the bot growth of Organisers/Wardens.

## From pi5/jimmy's scripted players
Scores 52–126, all shattered (their reports say "when the Accord took its last region"; the
log shows them falling to contests like the others). Engine points they raise, to check:
1. Your own brief doesn't say loudly that you are shattered (the community list marks it).
2. An order naming an issue that isn't in the named region is accepted and does nothing (the CLI
   prints a ⚠, but only once, on stderr-like output a script ignores) → refuse at seal time.
3. A seal refused by the server (e.g. outside the order window) isn't visible in the next brief.
4. Produce never scores — by design, but the rules should say which actions score.
