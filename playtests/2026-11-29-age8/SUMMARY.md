# Test flight age 8 — do the warnings change decisions? (2026-11-29/30)

World `http://files.pi5.office.mesh/undergrowth-tf/age-8` (baf5604d). Same format as ages 6–7
(100 communities, 30 × 5 min, 12 regions, 90 bots, succession), client f55c2c8. Purpose: measure
whether the brief's warnings change what players do. Claude (Sonnet) players quoted the warnings
they acted on in their reports (`report-*.md`); pi5/jimmy's deepseek players logged every ⚠ line
into their diaries and pi5 matched them against the orders sealed (`jimmy-warnings-analysis.md`).

## Outcome
**Accord ratified on day 21** (10 of 12 regions, held 5/5) — the third win in a row (ages 6, 7, 8).
Authors: Overgrown Depot (860, deepseek), Lantern Co-op (830, Claude), Commune 24 (bot). Mei voted
`days=30, regions=8`; the next age was published as before.
Shattered: Kettle Row (day 17, over-recruited) and Hearth & Hammer (day 21, grew to 318 people;
food, exposure and influence collapsed together).

## Did the warnings change decisions? Two models, two answers
**Claude players: yes, often, and they can say when.** All five quote warnings that changed a day:
- "Your newcomer protection ends in 3 day(s)" (day 8) → all five recruited or lay low ahead of it.
- "R is barely free (average grip 3xx)" → players campaigned there: Ruth kept Harrowgate free for
  days; Priya put all 14 turns into Harrowgate's issue; Tomás campaigned in four such regions.
- "You're among the 3 weakest communities in R" → Mei moved her influence to a safer region; Ruth
  and Tomás recruited and lay low.
- Raid odds (20–41%) → lying low (Mei: 8 turns at 41%).
- Viktor saw "pushed back" and food warnings but "acted too late" — shattered on day 21.

**deepseek players: noticed, but only trimmed.** On 37 player-days with a threat warning vs 49
without: Lie Low 0.3 vs 0.0 turns, issue work 7.6 vs 9.6, campaigns unchanged; "no player ever
spent a day on defence". Kettle Row, shattered, sealed `{"Produce":{"turns":0}}` three days running.

## Findings
1. **A defence order would give the warning something to point at.** Both kinds of players react
   with what exists (recruit, lie low, move); none can *hold* a region. → agenda item 1.
2. **Growth that outruns food and influence** killed Hearth & Hammer twice (193 people in age 7,
   318 here) and Kettle Row. → warn when people grow faster than food/influence; show a safe
   recruit limit.
3. **"X mentioned you at the table"** was 101 of 197 warning lines on pi5 — repeated every brief.
   → show each mention once (it drowns the warnings that matter).
4. **Shattered players**: the line should say what they *can* do (talk, advise, keep seals), and
   a zero-turn seal shouldn't be accepted silently. → also agenda item 4 (a way back).
5. The brief jumps to "day 30 — over" when the Accord ends the age early: say "the Accord ended
   the age on day 21".
6. Pact offers lapse silently when the bond can't be paid — say so.
7. Priya: "Tram Shed's client had no Trade order" — likely pi5's harness, not the game; to check.
