# ADR-0048: Quick game — the same engine, a hex map, days that end when everyone has sealed (proposal)

- **Status:** Proposed (owner, 2026-12-14: "let's try it")
- **Date:** 2026-12-14
- **Context from:** the owner (2026-12-14): "people need to be excited and play it… at their own speed
  and at their will, not depending on whatever the time is"; "the UI has to be completely different…
  visual… I like the style… keep that and emphasize it"; "hexagons… a hex-based map and strategy";
  "days kicked off by everyone sealing"; "we don't need a server… every user is a server in a sense".
  Public 2 (empty by the end), Public 3 (3 humans from 20 invites), ADR-0045 (players have nothing
  to do between seals).

## Context

The slow public ages stay: they are where the Accord means something. But they ask a lot before
they give anything back: a wall-clock day, a text-heavy table, a fortnight before it gets
interesting. Most people who try it never get to the part where it's good. The Logos Arcade
already has short games; Undergrowth has none.

Most of a short game exists already: the deterministic fold, the Concord and the house
communities (part of the rules, nobody runs them), practice worlds that advance a day on a click
(`practice.rs`, `end_day`), the signed log heard over Delivery gossip (ADR-0026), and gamekit's
replay-as-proof for Arcade leaderboards.

## Decision (proposed)

1. **One game, two modes.** Same engine and rules family; no second codebase. *Ages* (slow, public,
   wall clock) and *quick games* (an evening, on demand).
2. **Simultaneous turns stay.** Everyone seals, then the day opens together; no alternating turns
   (the waiting player would have nothing to do, and planning blind is what makes co-operating
   against the Concord work).
3. **The day ends when everyone has sealed**, not on a clock. Solo: when you press END DAY.
4. **No server.** A host creates the game (config + seed) and shares a link; the game is a Delivery
   content topic; players join by posting a signed Join; every client folds the same log. What
   that needs that the slow ages don't:
   - **Agreeing the day is closed.** "Everyone has sealed" is unambiguous: every client waits for
     one seal per seated player for day N. Clients re-publish their own entries until they see
     the next day, so a lost Delivery message only delays.
   - **A player who goes quiet.** A local timer can't close a day (clients would disagree on which
     seals made it). Instead any player may post a signed `Skip{day, player}` after a grace period
     (say 2 minutes); the day closes when every player has a seal or a majority-agreed skip; the
     skipped player gets the fallback orders. Fold rule, so all clients agree.
   - **Opening the seals.** The quick game has no fixed deadline to timelock to, so it uses plain
     commit–reveal (ADR-0007): when all seals are in, each client posts its key; a seal that isn't
     opened within the grace period counts as fallback orders (refusing to open only hurts you).
   - **Catching up.** A client that rejoins asks peers for the log (a Delivery request on the game
     topic; any peer answers; entries are signed, so any peer will do) and uses Store if present.
   The host has no authority after creating the game; if they leave, the game goes on.
5. **A smaller, faster game.** A hex map of about 19 regions (one region per hex, borders are hex
   neighbours), 12–15 days, 2–4 players plus bot communities, 3–4 core order kinds on the map, a
   short tree, the Concord's pressure tuned for the length. Solo against the Concord first.
6. **A visual UI, in our style.** The map is the screen: hexes coloured by grip and by who's there,
   communities drawn as tokens, orders given by clicking a hex (radial menu, turn sliders), the day's
   result played back as events on the map (raids, crackdowns, a region going free), the tree as
   icons. Text only in tooltips and the day's short report. Same palette and type as the slow game.
7. **Order of work:** (a) the hex map and visual UI on a solo practice world (no rules change);
   (b) the quick-game config (map size, days, pressure), tuned by bot sweeps; (c) multiplayer over
   Delivery (join, day close, skip, reveal); (d) an Arcade entry and leaderboard by replay.

## Consequences

- A way in that needs no schedule and no reading; a quick game's log is its own replay and proof.
- The visual map is reused by the slow game, which gets less "complicated" by it.
- The quick game's day close, skip and reveal are new fold rules (a new rules level for quick
  games only); the slow ages don't change.
- Risk: the Arcade has few players online at once, so multiplayer may find empty lobbies; solo has
  to be good on its own.
- Not decided: the name; whether quick-game results count toward anything in the slow ages.

## Note (owner, 2026-12-14): the quick game is built on issue tree v4

"We need the issue tree… otherwise this is gonna be boring; build the quick one on top of it."
Quick games use the built-in tree v4 (ADR-0044: every issue moves a number, services need
tending) with cheaper tiers so 14 days climb it: an issue costs 15 + 10 × tier²
(25 / 55 / 105 / 175 / 265; ages: 60 / 180 / 380 / 660 / 1020). The rest of the quick balance:
free below 62 average grip, 8 of 19 districts held 2 days, issue grip cut 35 per tier, campaigns
160 %. Bot sweep (20 games, the player bot in your seat): first district free ~day 3, ~6.5 free
at the end, tiers solved per game T1 30 · T2 8.6 · T3 4.2 · T4 0.8, the Accord in 4/20.
The region card shows the region's tree: tiers of icons (solved / open / locked, services marked),
the picked issue's effect and what it still needs, and the TEND bar.
