# Decisions for the owner — agenda for 2026-11-30

Context: test ages 4–7 (`playtests/2026-11-2*-age*`). With the information fixes the AI table
went from 2/11 survivors (age 4) to 8/10 and won the Accord twice (ages 6, 7). What's left needs
a design decision.

## 1. A defence order against pushes (Contest)
Asked for in every report since age 4. Age 8 measured the warnings: Claude players act on them
(recruit, lie low, move), deepseek players only trim — none can *hold* a region, so the warning
has nothing to point at (`playtests/2026-11-29-age8/SUMMARY.md`). Today the only answer to a push is to RECRUIT afterwards.
Options:
- **Hold ground** (×turns, one region): pushes against you there today are weaker (e.g. defence
  + 2 per turn). Cheap, reactive, uses turns that would otherwise grow you. *Recommended to
  prototype and simulate first.*
- **Rally neighbours**: allies present add more defence than today's influence/8.
- A per-day cap on influence lost (ADR-0033, deferred by you: "real life has no cap").

## 2. Refused orders → nothing sealed
Scripted/looping players keep losing whole days (Night Library age 6, Saltroad age 7) when one
order is invalid. Options:
- **Seal the valid orders, drop the invalid ones** and say which were dropped. *Recommended* —
  closer to what a person means; the warning stays loud.
- Keep refusing (today), relying on "NOTHING WAS SEALED" + "you sealed NOTHING yesterday".

## 3. Who votes on the next age when bots are among the Accord's authors
Age 7: two of three authors were bots, so one player decided (and didn't vote). Options:
- **Top 3 players by score** vote (bots skipped), not the top 3 overall. *Recommended.*
- All players who contributed to a freed region vote, weighted by score.
- Keep authors only.

## 4. Brainstorm: a way back after being shattered
Seen in play: shattered players kept advising and keeping others' seals (age 6). Ideas:
- **Rejoin as a small community** in the diaspora after N days (fresh, protected, low score cap).
- **Join another community** as advisor/keeper (connects to #5).
- A role that scores: "keeper of the archive", "organiser" — score from others' joint solves.

## 5. Brainstorm: communities with several members
Draft: `docs/design/multi-member-communities.md` (members bring focuses and turns; union of
skills; Sybil and leaving questions).

## 6. Bots fighting bots raise grip (divide and rule)
Each Contest raises every house's grip by 10 in that region; at ~90 bots freed regions slide
back. Ages 6–7 won anyway — maybe leave it. Option: only contests involving a player raise grip,
or halve it.

## 7. Public test (blocked)
Server (`world.undergrowth.vpavlin.xyz`), DNS, 0.7.5 release, VPS store node — waiting for the
logos.test bootstrap fleet (still refusing connections on 2026-11-29 20:15 UTC).
