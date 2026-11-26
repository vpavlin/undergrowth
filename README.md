# Undergrowth (codename)

A turn-based multiplayer strategy game about building a parallel society, on the Logos stack as a Basecamp app.

- [Game design document](docs/DESIGN.md)
- [Decision records](docs/adr/README.md)

## Engine and simulator

```
crates/engine   deterministic game engine (ug-engine)
crates/sim      CLI with bot players for balancing (ug-sim)
```

Requires Rust (e.g. `nix shell nixpkgs#cargo nixpkgs#rustc nixpkgs#gcc`).

```sh
cargo test
cargo run --release -p ug-sim -- run --seed 3            # one world, Daily Chronicle
cargo run --release -p ug-sim -- run --seed 3 --quiet    # summary line per day
cargo run --release -p ug-sim -- batch --runs 200        # balance statistics
cargo run --release -p ug-sim -- --help                  # incl. step mode for human/AI players
```
