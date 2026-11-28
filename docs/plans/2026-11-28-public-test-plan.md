# Testing with players outside our network — plan (written 2026-11-27, overnight)

Goal: next week, people elsewhere in the world install Undergrowth and play one age together.

## What already works for outsiders
- **Delivery** (talk, private messages/groups, seal relay) runs on the public logos.test fleet via
  `loam_core` — when the fleet is up (see "Tonight" below).
- **Storage** (day bundles) uses the public logos.test storage network; with the caveat that home
  machines behind NAT often can't serve files to each other (only fetch from reachable holders).
- **The website** is public: https://vpavlin.github.io/undergrowth/ — code: github.com/vpavlin/undergrowth.

## What only works inside our network today
1. **Module distribution**: the lan03 repository (`jimmy-crib.office.mesh`) is mesh-only.
2. **The world log / clock**: test flights live on `files.pi5.office.mesh` (mesh-only).

## Options

### 1. Distribution (pick one)
- **(a) apps.vpavlin.xyz** via jimmy-crib/publisher — public catalogue you already run; needs your
  approval per publish. *Recommended.* Outsiders add the repo URL in Basecamp and install
  "Undergrowth" (+ its dependencies loam_core, storage_module, delivery_module).
- (b) GitHub Releases on vpavlin/undergrowth with the `.lgx` files + manual install instructions.
  Works, but clunkier and no updates through Basecamp.

### 2. The world log (pick one)
- **(a) LEZ** — the goal (ADR-0018): seals and reveals on chain, the chain is the clock. Status
  (2026-11-28 04:00): **the age program runs on a local v0.4 chain and the chain enforces the
  windows** — seals/reveals in their windows accepted (~250k/~212k units at local base fees),
  early/late ones refused (`docs/research/lez-local-test-2026-11-28.md`). Still open: reading
  entries back as events (needs Bedrock finality; this CPU can't run the node — SPEL is checking
  on its machine), and the client side (submit via `lez_core`, read via the indexer). The
  public LEZ testnet wasn't answering on 2026-11-27 (moving to v0.4). Needs: a reachable v0.4
  testnet, funded player accounts (you have a faucet idea), and the client side (submit through
  `lez_core`, read events back). Realistic for next week only if the testnet is up in time.
- **(b) A public file server as a stopgap** — the same HTTP log the test flights use, on a public
  host (e.g. the Hetzner VPS behind TLS, permissionless to read, writes only of signed entries).
  Zero client changes; a day's work. The hub stays a single point of failure for the clock, but
  Delivery relays seals and Storage holds day bundles, so history survives it.
- **Recommendation:** prepare (b) as the safe path for next week and keep (a) moving; switch the
  age to LEZ when the testnet and funding are ready. An age can't move mid-way, so decide per age.

### 3. Days and timing for a global table
- 1-hour days (≈50 min orders + 10 min reveal) for a one-evening age, or 4-hour days for a
  weekend. 24-hour days for the real thing. Keepers (ADR-0025) matter more the shorter the day.

## Tonight (2026-11-27)
- **The logos.test Delivery fleet went down around 22:00 UTC** (confirmed from two other
  networks; likely today's infra changes at Status). Delivery talk/relay and store catch-up fail
  until it's back. jimmy-crib/vpavlin is telling you; the infra people may need a ping.
- **Your "skipped day"**: `ug-sim tf inspect --world …/age-3 --name Brnox` replays your age: every
  day 1–10 has a seal and a reveal with a full 16-turn set of orders (TackleIssue, Recruit, Produce,
  your alliance offer, Trade…), so nothing banked. If a specific moment felt wrong, tell me which.
- **Storage**: day bundles + store catch-up are built and committed (not released yet — waiting for
  the fleet to retest catch-up live). Two Basecamps independently stored identical day bundles
  (same CIDs) and announced them.

## Age 3 results and balance — decisions for you
Age 3 ended with the Concord holding: **no region was freed** (final average grips: Ashford 717,
Brinemouth 433, Coldwater 443 — Creditor at 10 there, the other houses 550–635 —, Dunmere 738,
Eastvale 823, Fernhollow 601; a region needs < 350). Jimmy's report:
`playtests/2026-11-28-jimmy/report-age3.md`.

**Why** (bot-only simulations, `ug-sim batch`, 60 runs each, 6 regions, Accord share 650‰):

| age length | 6 communities | 12 communities |
|---|---|---|
| 30 days | 0% | 5% |
| 60 days | 5% | 52% |
| 90 days | 13% | 65% |

The balance assumes ~12 communities over 60–90 days; our test flights are 30 days with 5–7.
Options (your call):
1. **Scale the Concord to the table** — e.g. grip recovery and the Concord's attention scale with
   the number of communities per region (fewer players → a weaker Concord), and/or fewer regions
   for small tables (2 humans → 3–4 regions).
2. **Longer ages / more bots** for test flights (60 days of 1 h ≈ 2.5 days — a weekend).
3. Both. I'd test (1) with AI playtesters before the public week.

Jimmy's other findings (my take in brackets):
- Pact offers nobody accepts vanish silently. [Add "lapsed" to the Chronicle/inbox — small.]
- Mark solved issues in the brief; say a redirected order scores only when its issue completes.
  [Small, clarity.]
- Morale ended at 986, while the rules text reads like a cap of 800. [Check and fix the text or the cap.]
- Exposure 550 and zero raids in 30 days — "a threat that never lands teaches players to ignore
  it". [Balance; goes with option 1.]
- Also: the archive opened correctly at the end — private talk is readable by everyone now.

### Large tables (simulated 2026-11-28, 12 regions, 20 runs each)
| communities | 30-day age | 60-day age |
|---|---|---|
| 50 | 5% | 80% |
| 100 | 75% | 90% |
| 200 | 100% (won by day ~14) | 100% (day ~14) |

The Concord is too strong for small tables and far too weak for big ones — it should scale with
communities per region (option 1 above), which these numbers make necessary, not optional.
(`ug-sim batch --communities` now goes up to 1000.)

## Update 2026-11-28 morning: table scaling built (ADR-0032, rules-4)
New ages scale grip cuts to communities per region and the age's length, calibrated with bots
for ~40% Accord wins. 60-day ages, bots: 3/3 → 20%, 6/6 → 46%, 12/6 → 44%, 24/6 → 43%,
50/12 → 15%, 100/12 → 35%, 200/12 → 64% (before: 0% … 95%). Weak spot: 50 communities in
12 regions over 30 days. Old ages unchanged. A networked run of 120 CLI players against the
invite-gated `ug-hub` worked (joins 0.4 s, seals 1.5 s, reveals 2.5 s per cold CLI call).

## Owner, 2026-11-28 evening
- **Public things wait until the logos.test bootstrap fleet is back**: public server, DNS,
  VPS setup, publishing 0.7.5.
- Storage off by default in 0.7.5. No contest caps for now (ADR-0033 deferred).
