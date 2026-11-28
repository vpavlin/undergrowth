# The age program on a local LEZ v0.4 chain — results (2026-11-28)

Setup: LEZ v0.4.0 (a255b42c) built on proteus; **standalone sequencer** (`--features standalone`,
mocked Bedrock), RISC0 dev mode, r0vm 3.1.0; the age program (`lez/`) deployed with
`wallet program-loader deploy` (4 segments, 386 KB); messages sent with `wallet program call`
(Borsh hex from `lez/age_core/examples/msg.rs`). Reproduce: `lez/scripts/local-test.sh`.

| step | result | fee (base − refund) |
|---|---|---|
| deploy (4 segment txs + header) | ok | dry run: ~479k per segment tx |
| `CreateAge` (writes the age account) | ok | ~230k |
| seal for day 0 **before** its order window | **refused** (`success: false`, still charged) | 410k |
| seal for day 0 **in** its window (537-byte real seal entry) | ok | ~250k (329,864 − 80,304) |
| reveal for day 0 **too early** | **refused** | 410k |
| reveal for day 0 **in** its reveal window | ok | ~212k (281,240 − 68,720) |
| seal for day 0 **after** its window | **refused** | 410k |
| `Any` entry (talk/join) before the age ends | ok | ~213k |

For scale: a plain native transfer's fee cap was ~8k. Base fees were exec 8 / stor 8 per unit.
So a player's day (one seal + one reveal) ≈ 460k units on a local chain at these base fees.

**Findings**
- The chain enforces the windows: the sequencer includes a transaction outside its window but
  marks it failed and **charges the full fee** — clients must check the window against chain
  time before sending (and show "too late" instead of sending).
- Not yet tested here: reading entries back as events (`getEvents` on the indexer) — events are
  stored only for finalized blocks, which needs a Bedrock node, and the node (and `spel`) crash on
  this CPU (Intel i7-2600S: no BMI2/ADX; the bundled ZK prover uses `mulx`/`adcx`). Next: run the
  same script on a newer machine with the full stack (node + indexer), or rebuild the provers
  from source without ADX.

## Events — confirmed on a full stack (laptop/SPEL, 2026-11-28)
SPEL ran the same flow on Bedrock node 0.4.0-rc.2 + sequencer + indexer (LEZ v0.4.0):
- `getEvents [{"from_block":0,"program_account_id":"<prog>","selector":"d9f48616778ae6a5"}]`
  returned the seal and the reveal (the refused seal emitted none):
  `{"block_id":20,"tx_index":0,"tx_hash":…,"program_account_id":…,"selector":"d9f48616778ae6a5","data":"<base64 borsh EntryEvent>"}`;
  decoded `Commit`/`Reveal` day 0 with our entry intact.
- No timestamp on the record: `getBlockById([id])` → `header.timestamp` (ms) — block 20 fell inside
  the commit window, block 26 inside the reveal window. Cache one lookup per block; order by
  (block_id, tx_index); page with from_block/to_block (≤ 1000 blocks); events only once finalized
  (finality lagged ~1 block locally).

## Hardening after SPEL's review (same day)
- **Squatting fixed:** the age account's seed is sha256(world ‖ borsh(timing)) — creating an age
  for a world id with other timing makes a *different* account, which clients ignore. `Publish`
  carries the timing; the age account checks it is the account for that timing.
- **Checked arithmetic** in the windows (hostile timing can't wrap).
- Rerun on the standalone sequencer: create ok (~341k net), seal in window ok (~310k), reveal in
  window ok (~310k), early/late seal and early reveal refused (~513k charged each).
- Client rules from this: check the window against chain time with a margin before sending (a
  refused transaction is charged in full); treat `by` (the LEZ account) as payer, not identity —
  the entry's game-key signature is the identity.
