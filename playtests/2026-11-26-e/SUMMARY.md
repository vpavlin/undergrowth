# Playtest 2026-11-26-e — 10 human-like players, spies and the open archive

Same setup as D (12 communities, 6 regions, 35 days, seed 21), after ADR-0016 (fog of war, Scout, Inform, Patronage bribes, fear, sealed secrets). Players were prompted to behave like people (named personas, gut decisions, casual chat, grudges, bluffing). ~660k subagent tokens.

**Outcome:** Accord ratified on day 25 (D: day 22). Authors: Oak & Wire (bot, 1360), Lantern Co-op / Maya (1251), Free Kitchen (bot, 1244). Scores 736–1360.

**Stats:** 58 messages (D: 26); 16 pacts sealed, 8 kept, 0 broken; 1 contest, 0 poaches; 62 raids; 4 informings by players; 12 Patronage bribe offers; 2 scouting attempts. **25 of 25 daily seals verified** when the archive opened.

## The story the archive told
- **Dex (villain)** informed on Saltroad on day 5 — caught at once because Saltroad had a scout inside the Tinkers' Hall. Openly boasted; became the table's known villain; nobody retaliated.
- **Viktor (schemer)** informed twice without being caught: on Priya the same day he offered her a truce (unprompted, 30 credit), and on Free Kitchen for an 80-credit bribe. He told Priya it wasn't him. Priya suspected Dex.
- **Kenji (optimiser)** took an 80-credit bribe against Free Kitchen; felt less guilty after reading Viktor's record.
- **Lena (peacemaker)** was offered bribes ~5 times (several against her friends) and refused all — only provable after the archive opened.
- Verdict across reports: "the loudest peacemakers were informing"; Maya, Amara, Sam all reassessed the friendly talkers. The quiet and the openly honest came out looking best.

## What worked
- Secret betrayal created real suspicion, misattribution (Priya blamed Dex) and moral tests (bribes).
- The archive reveal was described as fun and meaningful in nearly every report; reputation now has a story.
- Human-like prompting: twice the chat, personalities visible, mistakes and grudges, much closer to a real table.

## Problems
1. **Bots became 2 of 3 authors again.** Bots pour turns into issues every day; human-like players lie low, chat, spread effort — and focus-issue solving still out-scores everything else per turn when sustained.
2. **Informing is cheap and rarely caught** (20%); victims have no counterplay until the archive. Several asked for a clue for the victim or higher risk.
3. **Issue effort redirected silently** when someone else solves it first — the #1 frustration again (the redirect message is shown but easy to miss).
4. **The brief is long and repetitive;** players asked for a compact daily diff ("what changed for you and why").
5. Pact upgrade (truce → alliance) is blocked by the existing truce; offers lapse without notice.
6. Idle stockpiles (credit, knowledge, supplies) again; aid scores poorly.
7. After ~day 10 most players just campaign every day — repetitive mid-game.
8. No visibility of the author race until the end.

## Proposed next changes
- **Victim clue:** informing reveals a hint (e.g. "the informer has presence in Ashford" or their focus) — suspicion with counterplay; raise catch chance with each informing by the same community.
- **Author race visible:** show the top-3 cutoff and gaps daily.
- **Compact brief:** a "Today for you" diff at the top (raids, informing, issues solved under you, lapsed offers, score change by source); rules moved behind a `rules` command after day 1.
- **Pact upgrade** truce → alliance in place.
- **Mid-game variety:** diminishing returns for repeated campaigns against the same house in the same region; stockpile sinks (knowledge → issue progress at better rates, supplies → recruitment).
- **Bot strength:** either weaken bot issue-farming or make issue solving less dominant once a region is freed.
