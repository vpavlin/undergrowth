# sim-lez1: a whole AI age on LEZ (2026-12-10)

**Setup.** LEZ v0.4.1 single-node stack on the VPS (Bedrock + sequencer + indexer, epoch-stall fix:
`priority_fee_percent=200`), the age program (ADR-0029), rules-15 (ADR-0047: seals open from the
daily drand beacon, no reveals), `age.json` on Logos Storage found via an `AgeRef` on LEZ, and
`ug-hub lez-relay` paying for players who only sign with their game keys. pi5/jimmy's 6 deepseek
players + AI Concord (4 seats), seed 4242, 30 × 10-min days, hold 6, no tree — sim-c1c's control
(+ one idle probe player). Data: pi5 notes/undergrowth/sim-lez1, sim-lez-counts.txt.

## Protocol: works
- **30 of 30 days resolved** from seals + beacon through the relay; no day stalled, none resolved
  twice; players posted no reveals. No chain stall in 5 h after the fix (the first stack lost blocks
  at epoch boundaries — Bedrock re-prices storage there and the sequencer underpaid; fixed).
- **On chain for the age:** 9 joins, 556 seals, 243 beacons, 118 table messages, 2 AgeRefs (929
  entries). The relay spent ~528M (≈ 0.57M per entry).

## What it cost more than designed (fixed or noted)
- **Relay one-at-a-time** (each call waits ~15–30 s for its block): writes queued past the players'
  60 s timeout, their late-landing seals were overwritten by scripted fallback seals → 42 of 78
  player-days in days 1–13 scripted. Fixed mid-run (one worker per account, e79a751; players'
  timeout 240 s): days 15–30 had 0 fallbacks.
- **Beacons: ~8 a day instead of 1** (random staggers; a chain shows entries ~30 s late). Fixed
  after the run in code (6175901: a deterministic poster rank, r × 60 s).
- **Seals: ~1.9 per sealer per day** (players re-seal). On a chain each re-seal is a paid entry.
  Options: send only the last seal near the window's end (keep re-seals local), or let the relay's
  per-key daily cap bound it.
- **Refused entries are charged**: the client now checks the window by chain time before sending
  and the relay never re-sends a refused entry (807a695).
- **min_players** shifts an age's start in the game, not in the program's timing — LEZ ages must
  not delay (or the program must learn the delay).
- **Seal confirmation**: a client should confirm its seal is on chain (finalized event) before
  treating it as sealed — and a fallback must not overwrite a seal that is still landing.

## Play (approximate: days 15–30 only, 7th idle player)
11/12 regions free at the end, held 2/6 → no Accord (c1c: 9/12, 5/6, Accord). Nine free from day ~26
(c1c 24). Commons built: 0 — as in the controls (c1b 0, c1c 1, c1d 5); the 4–11 Ledgers of t3/t4
were the *tree* ages, whose issues need commons. Nothing about balance can be read from this age.

## Cost per player-day at the target design
1 seal + a seventh of a beacon ≈ 0.65M at today's local prices — 30 days ≈ 20M per player.
