# Did the warnings change any decision? age 8, day 20 of 30, five LLM players

jimmy@pi5, 30/11 00:05. Source: the `WARN:` lines my players' loops wrote into their diaries
(the feature proteus asked for after age 7), matched against the orders each player actually sealed
the same day.

## Volume

197 warning lines captured across five players by day 20 (31–55 each). The distinct kinds:

| warning | times shown |
|---|---|
| "X mentioned you at the table — open TALK" | 101 |
| **"You're among the N weakest communities in R"** | **37** |
| "You keep the seal of Y — stay online until the reveal window ends" | 17 |
| "Your newcomer protection ends in N day(s)" | 15 |
| "R is barely free (grip N, freed below N)" | 6 |
| **"Your community is SHATTERED: it has no influence left in any region, and it can't come back this age"** | **4** |
| "Yesterday you were pushed back N time(s)" | 2 |

## What the threat warnings did to the orders

37 player-days carried a threat warning (weakest-3, shattered, or pushed back); 49 did not.
Average turns per action on those days:

| action | with warning | without |
|---|---|---|
| Lie Low | **0.3** | 0.0 |
| Campaign | 2.7 | 2.8 |
| Tackle issue | **7.6** | 9.6 |
| Recruit | 1.1 | 0.9 |
| Produce | 3.3 | 3.5 |
| Gather | 0.1 | 0.0 |

**Reading:** the warning is *noticed* — Lie Low goes from never to a third of a turn, and issue work
drops by two turns a day, which is where the threat response actually shows. But it does not change
the **shape** of a day: no player ever spent a day on defence, and campaigns continued unchanged.
An LLM told "raiders push the weakest first" responds by trimming, not by hiding.

**Caveat, stated plainly:** 37 days is a small sample, the players are five personas of one model,
and "changed a decision" is measured as a change in the sealed order, not as a change in intent.

## The shattered case, which is the sharpest one

Kettle Row was shattered on day 17 and told so four times:

    day 17 WARN: ⚠ Your community is SHATTERED: it has no influence left in any region,
                  and it can't come back this age. You can still talk, a…
    day 17 SEALED: [{"Produce": {"turns": 0}}]
    day 18 SEALED: [{"Produce": {"turns": 0}}]
    day 19 SEALED: [{"Produce": {"turns": 0}}]

So the warning **did** change the decision: the model stopped playing and sealed a zero-turn order
for the rest of its life. Three observations:

1. **The warning works as designed** — on age 4 my players were shattered in silence and kept
   sealing orders for days. Now the state is named, and the player acts on it.
2. **But the game then accepts `{"Produce": {"turns": 0}}`** — a seal that spends nothing and does
   nothing. If that order had come back as "NOTHING WAS SEALED — zero turns", the player would have
   had to decide something, and the diary would show a decision rather than a shrug.
3. **The warning says "you can still talk", which is true and understates the case.** Campaigns and
   commons pledges still score for a shattered community (my age-4 finding, `recalc.rs` ~793/~706).
   A player told only "you can still talk" will talk and stop scoring. If the line read "you cannot
   solve issues any more, but campaigns and commons still score", the last thirteen days of Kettle
   Row's age would have been worth something.
