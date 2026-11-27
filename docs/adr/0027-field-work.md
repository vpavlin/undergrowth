# ADR-0027: Field work — real-world tasks with verifiable proofs

- **Status:** Proposed — parked until the game goes live (owner, 2026-11-27)
- **Date:** 2026-11-27

## Context
The game is about building a parallel society; its players already use the tools such a society
runs on (Basecamp, Delivery, Storage, the Logos blockchain, chat apps). Rewarding real actions —
running a node, using an app, pinning data — would make the theme literal and teach the stack by
playing. The constraint is the engine: every client folds the same log into the same world
(ADR-0005), so a task only counts if **its proof can be checked by every client from the log and
the age config alone**, deterministically, at the fold.

## Decision (proposed)
A new order, `FieldWork { task, proof }`, sealed and revealed like any other order (so nobody can
copy a proof within the day). The age config lists the day's tasks (authored per age, like issues,
ADR-0024). At the fold each proof is checked; a valid one pays the task's reward. Three kinds of
proof:

1. **Attested by a named witness.** The age config lists witness keys (a bot, a script, a
   headless Basecamp). The witness gives a voucher `sig_witness(world_id, task, player_key)` to
   whoever does the thing — answers its riddle in a chat app, hears a message from your node,
   fetches a CID you pin. The voucher is bound to the player's key, so sharing it is useless.
   Trust is explicit and bounded: everyone sees which witnesses an age trusts.
2. **Hidden answer, fetched from Logos Storage.** The task carries a CID and
   `H(task id ‖ answer)`; the answer is inside the file at that CID, so the player has to fetch it
   with a Storage node (Basecamp's, or any). No witness needed at verify time, and the file stays
   available as long as someone pins it (the task author, any player — pinning can itself be a
   task). The answer leaks once revealed, so these tasks last one day — and
   telling allies the answer is allowed (that's cooperation).
3. **Read from the chain (once seals live on LEZ, ADR-0018).** A fact the chain itself proves —
   a transaction from an address the player linked (by signing it), a program call, a balance at
   a slot. Every client reads the same chain at the same slot.

"Running a node" is the hard one: uptime can't be proved cheaply. The owner is discussing with
the blockchain team how a node can prove its operation (candidates: a chain fact such as having
produced a block, kind 3; or a witness that challenges the node at random times, kind 1).

### Rewards
- **In-game** (all kinds): small, capped per community per day, and costing turns — field work
  competes with issues and campaigns instead of replacing them. Thematic payouts: supplies, credit,
  knowledge, trust; e.g. running infrastructure → exposure down ("hard to watch"), pinning
  archives → knowledge.
- **Outside the game** (design tokens, badges): **only after the age**, written into the archive
  (e.g. Accord authors, "kept 20 seals", "ran a node all age"), recognition first. Anything with
  real value attracts farming and Sybils (one person, many communities) — before that we'd need
  one-person-one-community (e.g. an RLN membership or proof of personhood per player).

## Consequences
- The age config grows a `tasks` list and a `witnesses` list; rules-4 (old clients warn).
- Witness bots are services someone runs — permissionless (anyone can run one; the age chooses
  which it trusts), but each is a trusted party for its tasks. Prefer kinds 2 and 3 where possible.
- Task authors need care: a task must be doable from anywhere in the world, cheap, and not leak
  personal data (proofs are public; vouchers name only the player's game key).

## Open questions
- First prototype: a chat-bot riddle (kind 1) and a hidden answer fetched from Storage (kind 2).
  Which chat app hosts the witness bot?
- Reward size and the per-day cap (balance pass with AI playtesters).
- Whether out-of-game rewards should exist at all before Sybil resistance.
