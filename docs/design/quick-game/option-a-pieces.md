# Quick game, option A: pieces on the map

*One-page proposal to compare with option B (the current quick game, made faster, clearer and
animated). Mockups: `option-a-plan.png`, `option-a-seal.png`, `option-a-resolve.png`.*

## The idea in one sentence
Your community is a handful of **organisers you can see and move on the map**. Each one does one
thing where it stands. The Concord's patrols are on the map too, and **you see where they'll go
before you commit**.

## What's on the board
- **19 districts** (the same hex map). Each shows the Concord's grip as **up to 5 squares** in the
  colour of the house that holds it (Creditor amber, Watch cyan, Patronage magenta, Ministry violet).
- **Your organisers**: green figures, 4 at the start, at most 6. Other players' organisers have
  their own colours.
- **The Concord's patrols**: one or two per house, a diamond with an eye in the house's colour.
- An **issue** (flag) in some districts, and **commons** (Mesh, Ledger, Vault) where they're built.

## A turn, step by step
1. **Read the Concord's next moves.** Before you plan, every patrol shows a dashed arrow to the
   district it moves to. A **raid** is a red target on a district. A **crackdown** is a violet mark
   on a district: it gets +2 grip. A short list top left says the same in words.
2. **Give each organiser one order.** Click an organiser. The districts it can reach light up (its
   own and its neighbours). Click one to move there, then pick **one action**:
   - **ORGANISE**: −1 grip in that district. On an issue, it moves the issue on instead; a solved
     issue keeps working for everyone there.
   - **PROTEST**: −2 grip, but the organiser is exposed: a patrol arriving there arrests it.
   - **BUILD**: a step towards a commons. A **Mesh** hides organisers from raids, a **Ledger**
     gives supplies every day, a **Vault** keeps an issue's effect when the grip comes back.
   - **RECRUIT**: a new organiser in a free district you hold (costs supplies).
   - **HIDE**: does nothing, but can't be raided or arrested.
3. **See the result before you commit.** The map shows the order straight away: the ghost of the
   organiser where it's going, the squares it would remove, "FREE at dawn" if the district would
   fall, a red warning if a patrol or raid will reach it.
4. **SEAL.** A confirmation shows your orders and what the Concord will do. Everyone seals at once.
5. **The day plays out on the map**, in fixed order: organisers move → patrols move and raid →
   actions → districts with 0 grip and one of your organisers in them **turn free**.

## Winning
Free **8 of the 19 districts and hold them 2 days** before day 14: the Accord, shared by everyone at
the table. The Concord fights back by retaking districts (crackdowns) and arresting organisers
(an arrested organiser is out for 2 days). Each player's score is the districts they freed, issues
they solved and organisers they kept, as now.

## A turn in 30 seconds
Day 6. The Creditor patrol points at Lowmarket with a red target: a raid. Your organiser there has
a red "!" on it. You click it and order **HIDE**: the "!" goes away. Cinder Lane has 1 grip square
left, so you send your second organiser there to **ORGANISE**: "FREE at dawn" glows on the hex.
The third **BUILDs** the Mesh in Millbank, and the fourth moves to Foxglove Yard to **RECRUIT**. You
press SEAL, check the summary and confirm. The day plays out: the raid finds no one in Lowmarket,
the Watch patrol arrests an ally's organiser in Tanners Row, and Cinder Lane turns green. 3 of 8.

## How it differs
| | slow ages | quick game now (B) | option A |
|---|---|---|---|
| what you manage | a budget of turns over abstract orders | the same, on a hex map | 4–6 organisers you can see |
| where things happen | in the day's report | in the report, replayed on the map | on the map, where your pieces stand |
| the Concord | hidden; you read about it afterwards | same | patrols and raids **shown before you commit** |
| result of an order | known the next day | known the next day | **shown while you choose** |
| length | 30 days, wall clock | 14 days, on demand | 14 days, on demand, about 5 minutes a day |

## Engine: reused and new
**Reused:**
- the signed log, seals and day folding;
- simultaneous turns and multiplayer over Delivery without a server (ADR-0048);
- the hex map, houses, commons and the issue catalogue;
- the bot framework and balance sweeps.

**New:** a small, separate deterministic ruleset for the quick game, about 600–900 lines:
- pieces;
- the Concord's announced moves;
- the five actions;
- districts flipping free;
- a bot for the empty seats.

The slow ages don't change.

**The Concord's moves are drawn at the start of the day** from the shared seed and the board. Every
client therefore shows the same arrows, and nobody can see further ahead than the others.

## Multiplayer
Unchanged from ADR-0048:
- The day opens when everyone has sealed; a quiet player can be skipped by majority.
- Orders are sealed, so nobody copies anyone else's moves.
- Players at one table share the Accord. They can also block each other: two organisers can't
  RECRUIT in the same free district on the same day.

## Effort, roughly
- **Rules and bot:** 3–4 days.
- **New map screen** (pieces, arrows, previews, animated playback): 4–5 days.
- **Balance sweeps:** 1–2 days.

About **2 weeks to a solo game you can play**, then about 1 more for multiplayer over Delivery.

## Open questions
- Should the economy (food, credit, knowledge) stay, or only supplies for recruiting?
- How hard should the Concord be: one patrol per house, or more as districts fall?
- Should players be able to hurt each other, or only compete for score?
