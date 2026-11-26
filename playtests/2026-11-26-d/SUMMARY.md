# Playtest 2026-11-26-d — 10 AI players

12 communities (10 Sonnet players with distinct personas, 2 bots), 6 regions, 35-day age, seed 21. ~590k subagent tokens.

| # | Persona | Score | Rank |
|---|---|---|---|
| 2 | Hearthkeepers — ambitious pragmatist | 1223 | 1 (author) |
| 5 | Seedbank — exploit hunter | 1217 | 2 (author) |
| 0 | Lantern — cooperative builder | 1205 | 3 (author) |
| 8 | Common Table — lone wolf | 1172 | 4 |
| 3 | Quiet Mill — cautious survivor | 1034 | 6 |
| 1 | Saltroad — idealist campaigner | 971 | 7 |
| 4 | Northside — coalition-builder | 951 | 8 |
| 7 | Riverwatch — diplomat / aid broker | 913 | 9 |
| 6 | Tinkers' Hall — opportunistic raider | 882 | 10 |
| 9 | Night School — newcomer | 828 | 12 |

**Outcome:** Accord ratified on **day 22** (5 of 6 regions freed by day 18; Fernhollow never needed). 13 of 35 days unplayed.

**Stats:** 26 messages; 17 pacts sealed, 9 kept, **0 broken**; 4 contests (all by the raider), 0 poaches; 65 raids.

## What happened
- Ten voices coordinated easily: a few players (Northside, Seedbank, Saltroad) named the next target region; everyone piled on. Low noise, little kingmaking.
- The raider found predation worthless: Poach needs morale < 450 but morale only rose (everyone 800+); contest gains were tiny. It switched to campaigning by day 14. Nobody retaliated — it never mattered enough.
- The lone wolf ranked 4th and was never punished: "a lone wolf is just a slightly weaker cooperator"; free-riding on others' region-freeing is optimal.
- The diplomat had nothing to do: no one was in trouble; aid earns little.
- The newcomer found the brief dense but workable ("clicked on day 2"); finished last because of weak recruiting.

## Findings (across C and D)
1. **Cooperation is strictly dominant; the conflict half of the game is unused.** 23 pacts sealed across both games, 0 broken. Betrayal and raiding have no score path.
2. **The Accord is too easy with capable players**: day 22 of 35 (10p), day 27–28 (3p). Bots need ~48.
3. **Morale only rises** in practice (Gather, fed bonus, issue bonus) → Poach is dead.
4. **Issue escalation** makes tier 3–4 (380–660 progress) unreachable solo; after ~day 9 everyone just campaigns — "only 4 of 36 days weren't campaigning".
5. **Endgame score farming**: campaigning in the last unfreed region during ratification yields full grip removal (~80 score/day); the ranking is a sprint at the end.
6. **Trust and surplus supplies have no use.**
7. **Free-riding**: campaign benefits are shared, score is private — fine thematically, but it removes tension.
8. **Usability**: orders voided after submission (issue already solved by someone else; self-aid) are only reported the next day; pact renewal blocked by an existing offer; no itemised raid losses; authorship benefit not explained; ratification day count confusing.

## Proposed next steps
- Make conflict meaningful: give influence a score/authorship value (regions you hold when the Accord is ratified), let raids and starvation actually bite morale, raise the poach threshold, betrayal steals influence.
- Harden the Accord: require more regions or a longer hold that scales with player count; stronger Concord recovery against heavily-campaigned houses (diminishing returns).
- Issues: make tier 3+ explicitly joint objectives (bigger rewards, cap solo progress) so they're the cooperative-but-competitive core.
- Give trust a use (e.g. pact bonds, recruiting, authorship tiebreak); add supply sinks.
- Validate orders at submit time; issue orders fall back to the next issue in the region; pact renewal; itemised raid report; explain authorship.
