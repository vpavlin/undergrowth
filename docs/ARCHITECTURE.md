# Undergrowth — architecture

How the pieces fit together, what is live today and what is planned. Decisions behind each piece
are in [`adr/`](adr/README.md); the rules in [RULES.md](RULES.md).

## The idea in one paragraph

There is **no game server that computes the world**. An age is a published config plus a growing
**log of signed entries** (joins, sealed orders, reveals, talk). Every client — the Basecamp app,
the CLI, an AI player — reads the same log and **folds** it with the same deterministic engine, so
everyone arrives at the same world and the same **state root** (ADR-0005, 0018). The only trusted
part today is the **clock** of the log server, which decides which day window an entry falls in.

## Components

```mermaid
flowchart TB
  subgraph Basecamp["Logos Basecamp (a player's machine)"]
    View["undergrowth (QML view)<br/>terminal UI · map · talk · pairing panel"]
    Core["undergrowth_core (Rust core module)<br/>engine · Net (log + fold) · pair · glue"]
    Loam["loam_core<br/>Delivery facade (vpavlin)"]
    Drand["drand_core<br/>drand beacon over Delivery · tlock (vpavlin)"]
    Deliv["delivery_module<br/>(Logos, official)"]
    Stor["storage_module<br/>(Logos; off by default)"]
    View -- "callModule: snapshot / set_orders / seal / say / pair_*" --> Core
    Core --> Loam --> Deliv
    Core --> Drand --> Deliv
    Core -. "UNDERGROWTH_STORAGE=1" .-> Stor
  end
  Hub[("World log over HTTP<br/>test-flight file server today · ug-hub (invites) for public play")]
  Fleet(("Logos Delivery network<br/>logos.test fleet"))
  Relay["drand relay<br/>publishes quicknet rounds on Delivery"]
  StorNet(("Logos Storage"))
  LEZ[("LEZ age program<br/>planned: the chain as clock and log (ADR-0029)")]
  Core -- "GET entries · PUT signed entries · server time" --> Hub
  Deliv <--> Fleet
  Relay --> Fleet
  Stor <-.-> StorNet
  Core -. later .-> LEZ
```

| Piece | Where | What it does | Status |
|---|---|---|---|
| **Engine** (`ug-engine`) | `modules/undergrowth_core/rust-lib/engine` | rules, recalculation of a day, bots, the fold, protocol, maps, pairing protocol | live |
| **Core module** | `modules/undergrowth_core/rust-lib/src` | Basecamp module: keeps the identity and sessions, polls the log, gossips over Delivery, timelocks via drand, pairing over Delivery | live (0.8.x) |
| **View** | `modules/undergrowth/Main.qml` | the whole UI in plain QtQuick; rules and guide embedded (CODEX) | live |
| **World log** | HTTP folder: `age.json` + `entries/` | the ordered log and the clock | test-flight file server (mesh); **ug-hub** (`crates/hub`) for invite-gated public play |
| **Delivery** (via `loam_core`) | Logos Delivery | gossip of entries and talk (the hub isn't needed for talk), device pairing, store catch-up | works again with loam_core 0.8.0 + delivery 0.4.0 (2026-12-01) |
| **drand** (via `drand_core`) | drand quicknet relayed over Delivery | timelocked seals: anyone can reveal once the round passes (rules-5+) | live in the app; needs Delivery for the rounds |
| **Storage** | Logos Storage | day bundles as an extra copy of the log (ADR-0028) | built, **off by default** |
| **LEZ program** | `lez/` | the chain as clock and ordered log — removes the hub | prototype on a local chain (ADR-0029) |
| **ug-sim** | `crates/sim` | simulator (`batch`), and `tf`: the CLI client AI players and scripts use | live |

## One day of an age

```mermaid
sequenceDiagram
  autonumber
  participant P as Player's core
  participant L as World log (hub)
  participant D as Delivery
  participant R as drand relay
  participant O as Every other client
  Note over P: ORDER WINDOW
  P->>P: orders → encrypt with a one-time key<br/>(+ that key timelocked to the reveal round)
  P->>L: Commit {day, cipher, digest, keepers, tl}
  P->>D: same entry (gossip)
  Note over P: REVEAL WINDOW
  P->>L: Reveal {day, key}
  Note right of O: or a keeper reveals for you,<br/>or anyone opens the timelock
  R-->>D: drand round
  D-->>O: round → open tl → Reveal on your behalf
  Note over O: AFTER THE WINDOW
  L-->>O: the whole log
  O->>O: fold: verify signatures + windows,<br/>decrypt revealed orders, bots' orders,<br/>recalculate the day → same state root
```

- **Seal** = `Commit`: the orders encrypted with a one-time key, plus (rules-2) copies of that key
  for your **keepers**, plus (rules-5) the key **timelocked** to the drand round at the start of the
  reveal window. Re-sealing replaces it; the last one counts.
- **Reveal** = the one-time key. From you, a keeper, a reveal service, or anyone who opened the
  timelock. Unrevealed commits don't count (and cost morale).
- **Fold**: deterministic. Bots' orders are computed from the state; randomness comes from the
  previous state root. Same log → same world on every client.

## Trust and what can't be faked

- **Signatures**: every entry is Ed25519-signed by its author over the age's world id; forgeries are
  rejected by every client.
- **Time**: an entry's slot is the **server's** arrival time (file time), never a time the sender
  claims; entries heard only over Delivery carry the receiver's arrival time and never count for
  rules that need agreement (e.g. "the Watch listens"). Late commits are ignored; joins enter at the
  next day boundary.
- **History**: every client rebuilds the age from day 1 and compares state roots.
- **The one trust point**: the log server's clock and availability (it can delay or drop entries,
  not forge them). The LEZ program (ADR-0029) is meant to remove it.

## Identity

- One 32-byte secret per player, kept by the core (`identity.json` in its module data). The Ed25519
  key is the player; per age an X25519 key derived from it opens private talk.
- **Pairing** (ADR-0036): a code on one device, typed on the other; SPAKE2 over Delivery, then the
  identity and sessions move across.

## Ages, rules and compatibility

- An **age** = `age.json` (name, config, regions, map, bots, timing, rules version) — its hash is
  the **world id**. Rules changes only ever apply to **new ages**; new config fields are omitted
  when zero, so old ages keep their world ids and roots (checked on every change).
- **Rules levels**: rules-2 keepers · rules-3 per-age keys, private groups · rules-4 table scale ·
  rules-5 timelocked seals · rules-6 crackdowns, the Watch listens, player author seats, the map.
  A client refuses to act in an age newer than it understands.
- **Succession** (ADR-0030): when an age ends the next one follows deterministically from it;
  its authors vote on the settings.

## Repository

```
modules/undergrowth_core/   core module (Rust): rust-lib/engine = the game, rust-lib/src = Basecamp glue
modules/undergrowth/        view module (QML)
crates/sim/                 ug-sim: simulator + `tf` CLI client
crates/hub/                 ug-hub: invite-gated log server
lez/                        LEZ age program (prototype)
docs/                       RULES, GUIDE, ADRs, design, plans, research
playtests/                  every test age: AI reports and summaries
website/                    the static site
scripts/                    embed-docs (RULES/GUIDE into the view), dev helpers
```

Build: modules with `nix build .#lgx-portable` (release) or `.#lgx` (dev) in each module folder;
`cargo test` in `modules/undergrowth_core/rust-lib/engine`; `cargo build -p ug-sim -p ug-hub`.
