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
- **(a) LEZ** — the goal (ADR-0018): seals and reveals on chain, the chain is the clock. Status:
  the age program is written and host-tested (`lez/`), the local chain is being built tonight. The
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
