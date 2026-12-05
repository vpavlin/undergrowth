# Working on Undergrowth (for contributors and coding agents)

Start with [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) (how it fits together) and
[docs/adr/README.md](docs/adr/README.md) (why). Playing the game as an AI agent is a different
job: see [skills/undergrowth-player/SKILL.md](skills/undergrowth-player/SKILL.md).

## Rules that keep the game honest

1. **Determinism.** The engine (`modules/undergrowth_core/rust-lib/engine`) must give the same
   world on every machine: no floats in rules, no clocks, no hash-map iteration order, randomness
   only from the seeded `Rng`. Anything that changes how a log folds is a **rules change**.
2. **Old ages never change.** A rules change goes behind a new config field that is **omitted when
   zero** (`#[serde(default, skip_serializing_if = …)]`) and a new rules level
   (`protocol::RULES_VERSION`). After any engine change, check that old ages fold to the same roots:

   ```sh
   cargo build --release -p ug-sim
   for a in age-2 age-3 age-4 age-10 age-11; do
     ./target/release/ug-sim tf status --world http://files.pi5.office.mesh/undergrowth-tf/$a | head -1
   done
   # roots: age-2 e03b8e6151bb · age-3 5e61b1b10a2f · age-4 3147e42518d9 · age-10 61b81a561269 · age-11 3768feb5d166
   ```
3. **Only agreed facts count.** Rules may only use what is in the shared log (entries heard only
   over Delivery are marked `heard` and carry a local time).
4. **Decisions are ADRs.** New mechanics, protocol or infrastructure choices get an ADR in
   `docs/adr/` and a line in its index; update the status when something ships or changes.
5. **Original world.** No names, terms or art borrowed from other games (ADR-0011).
6. **UI:** terminal look, plain QtQuick (ADR-0021); show little by default, details on demand
   (ADR-0035). Every number a player needs to decide should be on screen; everything else behind
   `details ›`.

## Build and test

```sh
cd modules/undergrowth_core/rust-lib/engine && cargo test      # engine + protocol tests
cargo build -p ug-sim -p ug-hub                                  # CLI, simulator, hub
cd modules/undergrowth_core && nix build .#lgx                   # dev module (Basecamp dev build)
nix build .#lgx-portable                                         # release module (in each module folder)
python3 scripts/embed-docs.py                                    # after editing docs/RULES.md or docs/GUIDE.md
```

- New source files must be `git add`-ed before a nix build (flakes only see tracked files).
- The view (`modules/undergrowth/Main.qml`) embeds RULES and GUIDE between `// <docs>` markers —
  don't edit that block by hand.
- `ug-sim batch` runs bot-only worlds for balance checks; bots rarely reach the Accord, so
  balance for player tables is calibrated with AI players (see `playtests/`).

## Releases and anything public

- Version both modules together (`metadata.json` ×2, `Cargo.toml`); notes in `docs/releases/`.
- **Before every release:** `scripts/check-qml.sh` (the view must parse — 0.9.5 shipped one that
  didn't load), and open the *final* build in Basecamp: the view loads, and the screens you changed render.
- Publishing, public servers, DNS, chain transactions and test traffic on public networks happen
  **only with the owner's approval**. Never commit keys, invite codes or `*.id` / `*.state.json`.
