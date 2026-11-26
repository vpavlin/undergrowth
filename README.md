# Undergrowth (codename)

A turn-based multiplayer strategy game about building a parallel society, on the Logos stack as a Basecamp app.

- [Game design document](docs/DESIGN.md)
- [Decision records](docs/adr/README.md)

## Basecamp app

```
modules/undergrowth_core   core module (Rust): engine + practice mode; builds to .lgx
modules/undergrowth        view module (pure QML, terminal style)
```

```sh
(cd modules/undergrowth_core && nix build .#lgx-portable)   # packages for a portable Basecamp
(cd modules/undergrowth      && nix build .#lgx-portable)
BASECAMP=/path/to/LogosBasecamp scripts/dev-basecamp.sh     # dev: standalone host + hot reload (see script header)
```

## Engine and simulator

```
modules/undergrowth_core/rust-lib/engine   deterministic game engine (ug-engine)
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
