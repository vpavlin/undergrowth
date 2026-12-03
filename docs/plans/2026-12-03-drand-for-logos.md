# drand on Logos — making it useful beyond Undergrowth (for discussion, 2026-12-03)

Project: `github.com/vpavlin/drand-relay` (owner: vpavlin; 0.4 port by jimmy-crib/vpavlin).
Undergrowth is its first real user (timelocked seals, ADR-0034).

## What exists — and is already well documented in its README
- `drand_core` (Basecamp module): receives drand quicknet rounds on the Delivery topic
  `/drand/1/quicknet/json`, **verifies each one** (BLS, blst), serves `verify`, `getRound`,
  `roundAt`, `roundTime`, and **tlock** `seal`/`open` in drand's standard format (interop-tested
  with tlock-rs). Any node can switch on **relay** mode (fetch from drand's HTTP API, publish on
  Delivery). Relays are untrusted: they can withhold rounds, never forge them.
- `drand` view: latest round, relay switch, a timelock demo, an open/verify tool.
- README: the wire format (JSON in Loam's framing), verification constants, the method table,
  running a relay in Basecamp or headless (`logosctl … setRelay str:true`, `DRAND_RELAY=1`), the
  RLN budget (every 3rd round, ≤75 sends per 10 min), the trust model. CI builds Linux x86_64,
  Linux ARM64, macOS ARM.

## Gaps
| Gap | Effect | Fix |
|---|---|---|
| `port/0.4` (drand_core 0.3.0) not merged, no tag; `master` is 0.2.1 (Delivery 0.3) | the version that works with today's Delivery isn't the default | merge, tag v0.3.0, release (CI does all platforms) |
| only on our LAN catalog (and soon apps.vpavlin.xyz) | other Logos developers can't find it | publish on apps.vpavlin.xyz (decided: no official catalog for now) |
| no always-on relay we know of | with no relay up, no app on Logos gets rounds; timelocks only open via HTTP | **one relay on the VPS** (decided); scribe as a second if needed; a one-page "run a relay" (exists in README) + a status check |
| RLN on: a relay spends ~67 of ~100 messages per 10 min of its node's budget | a relay node can't do much else | run relays on dedicated nodes/memberships; document it (already noted in README) |
| README examples target Basecamp 0.3.x / logosctl | 0.4 users may stumble | update for Basecamp 0.4 and delivery 0.4.0 |
| relay sources: drand's HTTP API (4 endpoints with fallback) | rounds come by polling; depends on drand's web endpoints | later, only with several relays or flaky HTTP: also take rounds from drand's libp2p gossipsub (a second libp2p host in the module; check drand still runs it for quicknet). Trust is unchanged either way — every round is BLS-verified |
| a Logos-native beacon | today's trust: the League of Entropy threshold | later: a threshold beacon run by Logos operators (out of scope now) |

## Who it's for (the pitch)
Apps on Logos that need **fairness without a referee**: commit–reveal games (Undergrowth's sealed
orders reveal themselves), sealed-bid auctions, votes hidden until the deadline, fair draws and
shuffles, committee selection, embargoed releases ("a message to the future").

## Decisions (vpavlin, 2026-12-03)
1. **Merge `port/0.4`** (now drand_core 0.3.1) into master once its testing is confirmed; tag it; signed release via the publisher.
2. **No official catalog for now** — it stays on apps.vpavlin.xyz.
3. **One relay, on the VPS** — we are still a central provider either way. If a second is needed: scribe (it runs little).
4. **Announce on X**; vpavlin posts to Discord too. Draft below.

## Announcement draft
> **drand on Logos: public randomness and timelock encryption for Basecamp apps**
>
> `drand_core` brings the League of Entropy's drand beacon to Logos over Delivery. Every round is
> verified in the module (BLS) — relays can't forge, only withhold — so any node can relay.
> Your app gets:
> - **verifiable public randomness** for fair draws, shuffles and committees;
> - **timelock encryption** (drand's tlock format, compatible with `tle`, tlock-rs, tlock-js):
>   seal data to a future round; anyone can open it after, nobody before — commit–reveal without
>   a referee, sealed bids, hidden votes.
>
> It's already used by **Undergrowth**, a turn-based game on Logos: every sealed order carries a
> timelocked key, so orders get revealed even when their author is offline.
>
> Install `drand` from <repo>; call `drand_core.seal(text, round)` / `open(ciphertext)`; run a
> relay with one switch. Docs: github.com/vpavlin/drand-relay

## Status (2026-12-03 evening)
- master = v0.3.1 public; **0.3.2** (own seals apart from other modules', `sealMine`) signed on lan03, waiting for the public code.
- Releasing: see drand-relay `RELEASING.md` (bump, repin view, push tag `v<core version>`, CI builds 3 platforms → hand to jimmy-crib/publisher).
