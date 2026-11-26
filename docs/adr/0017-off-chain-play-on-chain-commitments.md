# ADR-0017: Play off-chain (Delivery + Storage + ZK), commit on-chain once per day

- **Status:** Superseded by ADR-0018 (no single recalculator)
- **Date:** 2026-11-26
- **Refines:** ADR-0006 (daily snapshot), ADR-0007 (hidden orders), ADR-0016 (sealed secrets)

## Context
Private on-chain transactions are too complex and too slow for the game's many small private actions (orders, aid, scouting, informing, pact offers, messages). But nothing in the game needs a private transaction: credit, bonds and aid are **game state**, not chain tokens. What needs the chain is a tamper-proof, ordered, permanent record.

## Decision
Everything happens off-chain; the chain only receives small daily commitments.

| Concern | Where | How |
|---|---|---|
| Orders during the day | Logos Delivery | Player publishes `H(orders ‖ salt)` to the world's topic; the encrypted orders go only to the recalculator |
| Private feeds, offers, aid notices, diplomacy | Logos Delivery | Encrypted to the recipient |
| Recalculation | Off-chain | Deterministic engine (ADR-0005), run by the world's recalculator node |
| Full daily state, revealed orders, encrypted secret log | Logos Storage | Content-addressed (CID) |
| **Daily on-chain transaction** | LEZ program | `day, state_root, secrets_seal, storage_cid, orders_commitments_root` (+ optional ZK proof) |
| Correctness | ZK (stretch) | Prove "this state root follows from the previous root and the committed orders" in the zkVM; anyone can verify without replaying |
| End of age | Logos Storage + LEZ | Publish the secret logs (or their keys); everyone checks them against the daily seals — the archive opens (ADR-0016) |

## Trust model (honest about the trade-off)
Hidden information (fog of war, secret orders) means **someone computes the day with full knowledge** — the recalculator. It **cannot cheat undetected**: roots chain on-chain, orders are committed before reveal, and when the archive opens every day can be replayed and checked against its seals (and, with ZK, checked immediately). It **can leak** what it sees during the age. Mitigations, in order of cost: rotate or randomise the recalculator; run it inside the overlords' seat (thematically: the Concord sees everything); later, MPC/ZK with private state so no single party sees all.

## Consequences
- One small on-chain transaction per world per day; fast play over Delivery.
- The engine already produces every piece: state root (`hash_world`), secrets seal (`seal`), deterministic replay; the simulator's on-disk layout (orders/, sealed/, chronicle/, roots.txt) mirrors the Storage layout.
- Next technical step: a recalculator service that reads from Delivery, writes to Storage and posts the daily commitment to a LEZ program.
- ADR-0007 (commit–reveal) is kept, with commitments travelling over Delivery instead of on-chain.
