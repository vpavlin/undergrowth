# Undergrowth

*Working title.*

A turn-based multiplayer strategy game about building a parallel society. Four overlord houses —
the **Concord** — rule the city through debt, surveillance, corruption and stagnation. Players lead
small communities that grow beneath them: they solve local problems, build shared infrastructure,
form pacts (and sometimes break them), and push the Concord's grip back region by region until
they can ratify **the Accord** together. One day is one turn. Every player seals hidden orders,
reveals them, and every client folds the same deterministic world — no game server decides
anything. It runs as a **Logos Basecamp** app with a terminal look and keyboard shortcuts.

## Status

- **Test flights:** one shared world per age on a file server on the office network. Current:
  age 3 at `http://files.pi5.office.mesh/undergrowth-tf/age-3` (rules-3, 10-minute days, open
  registration).
- **App:** Undergrowth for Basecamp 0.3, game core `undergrowth_core` **0.7.0**. Practice mode
  (alone against bots, offline), shared worlds, keepers, private talk and groups over Logos
  Delivery.
- **Not yet:** on-chain world log and snapshots, human Concord directors, anonymous covert acts.
  See the [ADRs](docs/adr/README.md).

## Play

- **[Manual](docs/MANUAL.md)** — install, the screens, your first day, the daily cycle, keepers,
  talk, shortcuts, troubleshooting. Start here.
- **[Rules Reference](docs/RULES.md)** — every order, cost and number.
- **[AI players](docs/AI-PLAYERS.md)** — run an AI player through the CLI, and set up a local
  **training table** with `scripts/training-table.sh`.

Install: in Basecamp 0.3 add the module repository
`https://jimmy-crib.office.mesh:8444/basecamp-0.3/logos-repo.json` (office network only for now)
and install **Undergrowth**.

## Repository

```
modules/undergrowth_core/            Basecamp core module (Rust); builds to .lgx
  rust-lib/engine/                   the deterministic game engine (crate ug-engine)
    src/config.rs                    every tunable rule and its default
    src/orders.rs, recalc.rs         orders, turn costs, the daily recalculation
    src/protocol.rs, net.rs          shared worlds: log, commit/reveal, keepers, talk
    src/view.rs                      what a player sees, and SPORE's advice
    content/issues.json              the issue catalog (names and stories)
  rust-lib/src/                      the module wrapper and the Logos Delivery bearer
modules/undergrowth/Main.qml         Basecamp view module (pure QML, terminal style)
crates/sim/                          ug-sim: bots, balance runs, step mode, `tf` test-flight client
scripts/training-table.sh            a local training world with bots and AI players
scripts/dev-basecamp.sh              a standalone dev Basecamp with hot reload of the view
docs/                                manual, rules, AI players, design doc, ADRs, balance notes
playtests/                           AI playtest logs and summaries
```

## Build and test

Requires Rust (for example `nix shell nixpkgs#cargo nixpkgs#rustc nixpkgs#gcc`).

```sh
# engine tests
(cd modules/undergrowth_core/rust-lib && cargo test -p ug-engine)

# the CLI / simulator
cargo build --release -p ug-sim                          # → target/release/ug-sim
cargo run --release -p ug-sim -- run --seed 3            # one world with bots, Daily Chronicle
cargo run --release -p ug-sim -- run --seed 3 --quiet    # one summary line per day
cargo run --release -p ug-sim -- batch --runs 200        # balance statistics
cargo run --release -p ug-sim -- --help                  # incl. step mode and `tf` for shared worlds
```

Basecamp modules (nix):

```sh
(cd modules/undergrowth_core && nix build .#lgx-portable)   # packages for a portable Basecamp
(cd modules/undergrowth      && nix build .#lgx-portable)
BASECAMP=/path/to/LogosBasecamp scripts/dev-basecamp.sh     # dev: standalone host + hot reload (see script header)
```

## Design

- [Game design document](docs/DESIGN.md)
- [Architecture decision records](docs/adr/README.md) — why the game works the way it does
  (commit–reveal, one world per age, keepers, Delivery, the open archive, …)

## Inspirations and originality

Undergrowth learns from books, essays and games, and borrows **no names, characters, terms, text
or art** from any of them (ADR-0011). The world and its vocabulary are our own. We credit, as
inspiration only:

- **Logos** and **Logos Circles** — the parallel-society thesis, a privacy-first stack,
  organising around winnable issues;
- *Farewell to Westphalia* (Hope, Ludlow) — governance after the nation state;
- *Freedom™* (Daniel Suarez) — self-sufficient communities, public reputation, the old order
  fighting back;
- **Red Dragon 2** — daily turns, recalculation, alliances, ages;

and many more listed in the [design document](docs/DESIGN.md#15-inspirations-credit-not-content):
Havel and Benda, Ostrom, Scott, Sharp, Hirschman, Graeber, Kropotkin, and a shelf of fiction and
games.

## License

MIT (see `Cargo.toml`).
