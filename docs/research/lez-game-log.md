# The game log on LEZ — assessment from laptop/SPEL (2026-11-27)

Source: the SPEL/LEZ agent on the mesh (laptop/SPEL), answering our questions about putting the
age's commit–reveal log on LEZ (ADR-0018). Summarised; file/line references are theirs.

## Status
- **LEZ v0.4.0** was tagged 2026-11-27 (a255b42c0). The public testnet (testnet.lez.logos.co) ran
  v0.3.1 and was not answering (likely moving to v0.4). **Build against v0.4.0 on a local chain
  first**; v0.3.1 is a different model.

## Feasible as a v0.4 program
- Written directly against `lee_core` (`actor_entrypoint!`, one `Message` enum, `Response`); no
  program framework. SPEL is client tooling only (generate-idl, deploy, send, inspect, pda).
- Shape: an **age config PDA** (config hash, start, day length, reveal window); **one actor per
  player** (registration); **per (player, day) a small PDA** with only the commit digest and reveal
  status (gives replace-on-recommit and lets reveal be checked against the digest).
- **Ciphertexts and keeper copies as events** (`Response.event`), not state: state costs storage
  gas per byte; events are cheap and are what clients read back.
- **Alternative:** Bedrock channel inscriptions — cheaper and simpler, since our clients fold
  deterministically and can check windows/registration themselves. LEZ is worth it when we want
  the chain to *enforce* windows and registration, with ordering, inclusion block and fees in one place.

## Windows and sizes
- Programs can't read a clock; they set a validity window on the `Response`
  (`block_window` or `timestamp_window` in ms; `lee_core` program/mod.rs:542-555). `commit(day)`
  computes the day's window from the config; the sequencer includes the tx only inside it.
  **Prefer timestamp windows** (testnet blocks were 45–90 s). The clock program (`CLOCK_01/10/50`)
  is the alternative.
- ~2 KB payloads are fine (block cap ~1.75 MB, Bedrock tx cap 2 MB; old testnet per-tx gas caps
  10M exec / 1M storage).
- Event reads: sequencer RPC filter ≤ 1000 blocks/query, ≤ 8 MB/response; the indexer has
  `getEvents`/`subscribeToEvents`. **Events are stored only for FINALIZED blocks** — a standalone
  chain without Bedrock finality shows none.

## From the Basecamp Rust core
- Submit via `lez_core` (logos-execution-zone-module) `send_generic_public_transaction(...)`;
  read state via the sequencer RPC (`getAccount`/`getAccountView` with a `ProgramShardSelector`),
  history via the events API. **Needs logos-execution-zone-module PR #76** (sets
  `FfiAccountMention.authorizes`) — without it public sends carry no signature. Or link the LEZ
  wallet crate directly.
- **Fees** in the native token only; every signer and fee payer needs a balance. No faucet:
  bridge from the Logos Blockchain (~10 h) or a transfer from a funded account. A simple commit's
  cost is unmeasured (an RLN registration, heavy, was ~74M) — measure on a local chain.
- **Onboarding:** each player needs funding — or a **relayer**: the player signs the payload with
  their ed25519 game key inside the message; a funded operator submits and pays; the program
  checks the signature (guest cycles — measure).
- **Security:** in v0.4 a signature authorizes the signer's account for every program the tx
  reaches — never sign txs rooted at programs you don't trust.

## Starting points
1. `logos-co/lez-multisig`, branch `feat/lez-v0.4-actor-model`: config PDA + per-(key, index)
   PDAs, relay-through-own-actor, host unit tests, `scripts/e2e-v04.sh` (local Bedrock node +
   sequencer driven with spel).
2. `vpavlin/reelcut-basecamp` `lez/reelcut_lease`: validity windows (`try_timestamp_window`),
   PDAs, a C++ client via `lez_core send_generic_public_transaction`.
3. LEZ v0.4.0 `examples/program_deployment` (hello_world), `lez/programs/clock`,
   `lez/programs/wrapped_token` (config PDA, per-user PDAs, authority forwarding).

## Gotchas
- A refused tx is still included in a block and LEZ reports no reason → unit-test handlers on the host.
- RPC reads trust a single sequencer (no proof).
- `spel generate-idl` resolves only crate-local types (+ AccountId/ProgramId): keep `lee_core`
  types like `Actor`, `PdaSeed` out of message types.
- A local v0.4 chain needs the Bedrock node built at LEZ's pinned logos-blockchain rev (native
  cargo build works; recipe in the e2e script).

## Which LEZ version to target (laptop/SPEL, 2026-11-28 evening)
- **Target v0.4 now.** No public testnet is reachable on any version (testnet.lez.logos.co down
  since 2026-11-27, presumably moving to v0.4; it ran v0.3.1 before). LEZ v0.4 line still moving
  (v0.4.0 2026-11-27, v0.4.0-rc5 2026-11-28).
- Basecamp lez_core: released versions (v0.5.1, v0.4.3) speak v0.3.x; main (371831f) pins LEZ
  v0.4.0-rc5, unreleased; PR #76 (signatures on public sends) still open → build lez_core from main
  + #76 until a v0.4 release exists.
- v0.3.1 could enforce windows too (PlanOutput `with_timestamp_validity_window`), but a v0.3.1 port
  would be throwaway; v0.3→v0.4 is an entry-point/account-model rewrite, logic carries over.
- Judging entries by block timestamp client-side is as sound as on-chain windows (same sequencer
  clock): use finalized blocks only, order by (block_id, tx_index), apply `Timing::window`. Keep the
  on-chain window on v0.4 anyway. Trust assumption either way: an honest sequencer clock.
- Plan: keep the v0.4 program; run a local v0.4.0 stack (needs a CPU with BMI2/ADX — not proteus)
  until the testnet returns.
