# Private, staked invitations ("rooted communities")

> Research note, 2026-11-27. Status: **exploration, no decision**. Anything marked *(unverified)* was not confirmed in the sources or by running code.

## 1. The problem

Today anyone can `Join` an age with a fresh Ed25519 key (ADR-0023). Sybils cost nothing: one person, or one AI harness, can run many communities. The owner wants a **rooted** tier: you can only enter it with an invitation, and an invitation costs the inviter something real. The requirements:

1. **Permissionless.** No issuer or registry operator. Anyone who puts up value can create invitations.
2. **No public social graph.** Public data must not show which stake (inviter) belongs to which game identity (invitee).
3. **Provable track record.** An inviter can later prove "N of my invitations went to players who are actually playing (e.g. played ≥ K ages)" without saying which players.
4. **Stake comes back** once the conditions are met. It may be forfeited if an invitee is shown to be a puppet.
5. **Sybil limits.** Every invitation locks value for a while, each invitation is redeemed once, and ideally each person runs one community per age.
6. **Zero-knowledge.** RLN-like pieces are welcome, but the design should not depend on RLN.

The hard constraint from ADR-0018/0023 is that **every client verifies everything from public data** (the log, the AgeConfig, later the chain). So proofs must be publicly verifiable, and each client's fold has to check them deterministically.

What "unlinkable" can mean here: the inviter usually hands the invitation to someone they know, so we cannot hide the social relation *from the inviter*. What we can hide, from everyone including the inviter, is **which game key or rooted credential the invitee ends up with**. Design B below manages that.

## 2. Shared vocabulary (one leaf per object, one nullifier per action)

Every candidate below is built from the same four pieces. They are the Zcash/Tornado note pattern, which is also how Semaphore and LEZ private accounts work:

- **Commitment in a Merkle tree.** It hides its contents, and its membership can be proven in ZK without saying which leaf it is. Semaphore groups are exactly this: Poseidon commitments in a LeanIMT ([Semaphore proofs](https://docs.semaphore.pse.dev/guides/proofs)).
- **Nullifier = H(secret, scope).** Publishing it marks "this secret was used for this scope" without revealing the leaf, so the same action can't happen twice. In Semaphore v4 the circuit computes `nullifier = Poseidon(scope, secret)` ([circuit](https://github.com/semaphore-protocol/semaphore/blob/main/packages/circuits/src/semaphore.circom)).
- **Per-epoch nullifier.** Using a scope such as `world_id` gives "one action per secret per age". RLN extends this to *k* per epoch and slashes over-use by leaking the secret through Shamir shares ([RLN docs](https://rate-limiting-nullifier.github.io/rln-docs/what_is_rln.html), [Logos LIP 32/RLN-V1](https://lip.logos.co/anoncomms/draft/32/rln-v1.html)).
- **Sets derived by the fold.** Every client already computes the same state. So sets like "game keys active in age *a*" can be Merkle roots that every client derives locally from the log. Nobody needs to post them.

## 3. Candidate designs

### Design A: blind-signature "mints" (Chaumian e-cash / Privacy Pass)

**Flow.** A *mint* publishes a blind-signature key, listed in the AgeConfig in the same way ADR-0027 lists witnesses. The inviter pays the mint stake *S* and receives a blind signature on a random serial. They give the token to the invitee, who puts `{serial, sig}` in their `Join`. Clients check the signature against the mint key and reject a serial they have already seen. Blind RSA is standardised and publicly verifiable (RFC 9474 / [RFC 9578 §6](https://datatracker.ietf.org/doc/rfc9578/)). The mint signs without seeing the serial, so issuance and redemption are unlinkable *to the mint*.

**What works:** requirement 2 (redemption reveals only the serial), the "one redemption" half of 5, very cheap verification, and mature libraries. No trusted setup and no circuits.

**Where it falls short:**
- **Req 1.** The mint holds the money and is a party you have to trust. "Anyone can run a mint" is permissionless only in the ADR-0027 sense: each age still picks which mints it trusts.
- **Req 3 and 4.** Refunds and track records need the inviter to show the mint (or the public) which serials were theirs. That re-links them to the `Join`s. A refund conditioned on "the invitee played K ages" can't be done without ZK. The only refund that keeps privacy is a pure time lock: refund after T, no matter what happened.
- RFC 9576 itself warns that unlinkability depends on separating issuance and redemption in time, and on large anonymity sets ([RFC 9578 / 9576](https://datatracker.ietf.org/doc/rfc9578/)).

**Verdict:** a good *no-money* stand-in for test flights. It is a dead end for the full requirements.

### Design B: shielded invitation pool with graduation tags (recommended target)

Everything below is a commitment, a nullifier or a set derived by the fold. Proofs are SNARK/STARK proofs that every client verifies at the fold. The stake sits in a time-locked account (testnet LEZ at first, later a LEZ program).

**Secrets.** Inviter: owner key `k_I`, owner tag `o = H(k_I)`. Invitation *i*: a random `s_i` the inviter hands to the invitee. Invitee: their own credential secret `u`, never shown to the inviter.

| Step | Who posts | Public data | Proven in ZK |
|---|---|---|---|
| **Deposit** | inviter | stake *S* (fixed denomination) and leaf `L_i = H("inv", s_i, o)` appended to the **Invitations** tree | – (the deposit itself is public, see §5) |
| **Redeem** | invitee, at least D days later | redemption nullifier `n_r = H("red", s_i)` and new leaf `C = H("cred", u, s_i)` in the **Rooted** tree | `L_i` is in Invitations at a past root, prover knows `s_i`, and `C` is well formed |
| **Join (per age)** | invitee | `Join` with a fresh game key `pk` and age nullifier `n_a = H("age", u, world_id)` | `C` is in Rooted, `n_a` is correct, and the proof is bound to `pk` |
| **Activity** | nobody: the fold | at age end every client derives the **Active_a** tree of leaves `H(n_a, pk)` for keys that met the activity bar and were not flagged | – |
| **Graduate** | invitee, at an age boundary | graduation tag `t_i = H("grad", s_i)` added to the **Graduates** set, plus nullifier `H("gradn", u)` | `C` is in Rooted, and for K distinct ages `H(n_a, pk)` is in Active_a |
| **Refund** | inviter | refund nullifier `H("ref", s_i)` and a payout | `L_i` is in Invitations with owner `o`, prover knows `k_I`, `t_i` is in Graduates |
| **Track record** | inviter | "≥ N" plus the current game key it is bound to | knowledge of N *distinct* `s_i` with owner `o` whose `t_i` are in Graduates |

**How it meets the requirements:**

1. **Permissionless:** anyone can deposit, and verifying needs only public data. *Yes.*
2. **No graph:** a redemption reveals `n_r`, not `L_i`. The Rooted leaf uses `u`, which the inviter never sees. So nobody, not even the inviter, can tell from the chain which game key their invitee plays under. `n_a` changes every age, which fits the per-age encryption keys of ADR-0026. *Yes, within the anonymity set (§5).*
3. **Track record:** the counting proof is one circuit with N Merkle paths. Distinctness is checked in the circuit. Bind it to a scope (for example `H(k_I, "record", age)`) so a proof can't be resold. A threshold proof ("≥ N") is the same circuit with a public bound. *Yes.*
4. **Refund / forfeit:** *forfeiture by failure to prove.* Flagged puppet keys are left out of Active_a by the fold, so a puppet can never graduate, `t_i` never appears, the refund proof can't be made, and after `T_max` the stake goes to a commons or is burned. Nothing is linked. What we lose is any *public* penalty on the inviter's reputation. That penalty is incompatible with unlinkability unless the inviter discloses voluntarily. zk-promises shows a more general way to do it ("anonymous callbacks" that a moderator posts and that the anonymous client is forced to apply before its next proof). It could later push negative reputation onto an inviter's private state without linking anything ([zk-promises, USENIX Sec '25](https://www.usenix.org/conference/usenixsecurity25/presentation/shih), [ePrint 2024/1260](https://eprint.iacr.org/2024/1260)). *Partly. Forfeiture works, public blame doesn't.*
5. **Sybil limits:** one redemption per invitation (`n_r`), one community per credential per age (`n_a`), and capital locked per credential. **Not** one community per *person*: that needs proof of personhood, and no amount of stake buys it (§5). *Partly.*
6. **ZK, not RLN-bound:** plain commitments and nullifiers. RLN's Shamir trick could be added so that a credential used twice in one age leaks `u` and becomes slashable. *Yes.*

**Optional "vouched" lane, closer to the gifter analogy:** a rooted player can issue up to *m* cheaper invitations per age, enforced RLN-style with nullifier `H("vouch", u, world_id, j)` for `j < m`. Lox's trust levels plus invitation counts are the precedent ([Lox, PETS 2023](https://petsymposium.org/popets/2023/popets-2023-0029.pdf)). This bounds how fast the tree can grow from a root. The paid lane stays open to anyone.

**Unannounced unredeemed invitations:** the inviter can cancel by publishing `n_r` themselves (a "revoke" proof) and reclaim after a delay. That avoids a non-membership proof on the nullifier set.

### Design C: Design B native on LEZ

The same objects, held by a LEZ program instead of being folded by clients from the log:

- **What LEZ already offers.** Private accounts are commitments with a nullifier set. The user proves private executions with RISC Zero and validators verify them. Any program can run on private accounts ([docs.logos.co/lez](https://docs.logos.co/lez), [LEZ repo](https://github.com/logos-blockchain/logos-execution-zone)). Shielded, private and deshielded transfers ship in `lez_core` (local atlas: `logos-module-atlas/stacks/blockchain-lez.md`). Private PDAs and real commitment-tree membership proofs exist in third-party prototypes ([Tessera PR #1](https://github.com/catalystlabsdev/logos-tessera/pull/1), [Cairn RFP-005](https://github.com/logos-co/rfp/issues/223)). In-circuit membership against a commitment root is landing in core ([LEZ PR #824](https://github.com/logos-blockchain/logos-execution-zone/pull/824)). A RISC Zero guest can verify other receipts via `env::verify` (composition) ([docs.rs](https://docs.rs/risc0-zkvm/latest/src/risc0_zkvm/guest/env/verify.rs.html)), so a program could in principle accept custom proofs as assumptions *(unverified whether LEZ's runtime exposes this to programs)*.
- **Mapping.** An invitation is a private account owned by an `invitations` program. Deposit is a shielded transfer into the program's vault plus a new note. That fixes Design B's main leak: deposits no longer come from a public account. Redeem is a private execution that consumes the note and creates a Rooted note. Join goes to the world program of ADR-0018: a private execution that reads a Rooted note and writes a *public* registry entry (`pk`, `n_a`). Refund is a private execution that pays to a shielded account.
- **Cost.** Measured on testnet with `lez_core` 0.4.0: **6–8 minutes, ~10 cores and ~9 GB RSS per private transfer** (atlas `stacks/blockchain-lez.md` §Keys and trust boundary). That is fine for a few actions per age on a desktop and unusable on phones. Proving can be outsourced, but only by sharing the nullifier and viewing keys ([docs.logos.co/lez](https://docs.logos.co/lez)), which gives the prover the privacy. Plain RISC Zero receipts are ~200–280 KB and verify in ~15 ms. Groth16 wrapping brings them to ~256 B at the cost of seconds to tens of seconds on a GPU ([RISC Zero datasheet](https://benchmarks.risczero.com/main/datasheet), [ePrint 2026/1729](https://eprint.iacr.org/2026/1729.pdf)). Poseidon is expensive in the RISC Zero guest and SHA-256 is cheap ([babybear-labs benchmark](https://github.com/babybear-labs/benchmark)), and LEZ commitments are SHA-256 ([Cairn](https://github.com/logos-co/rfp/issues/223)). So circuits for C should hash with SHA-256, not Poseidon.
- **Open.** Can a LEZ program read the commitment root and nullifier set of *another* program's notes? Can someone prove a statement about chain state without submitting a transaction (for the track-record proof)? Does the sequencer set see anything linking (IP, timing)? Sequencing is permissioned today ([docs.logos.co/lez](https://docs.logos.co/lez)).

### Why not Unirep directly

UniRep's model fits *graduation* closely. The game (the attester) attests "active" to unlinkable epoch keys, and the user proves a threshold after a user-state transition ([UniRep learn](https://unirep.pages.dev/learn), [circuits](https://developer.unirep.io/docs/circuits-api/circuits)). It even supports the inviter's count. The invitation includes one of the inviter's future epoch keys, and the graduation event attests +1 to it; epoch keys are unlinkable to each other. But UniRep is EVM/circom and **sunset by PSE** ([pse.dev](https://pse.dev/projects/unirep-protocol); last commits Feb 2025 per [github.com/unirep](https://github.com/unirep)). Borrow the epoch and user-state-transition ideas, not the code.

## 4. Building blocks: what exists and what we'd build

| Need | Exists | Notes |
|---|---|---|
| Blind signatures (A) | RFC 9474/9578 implementations (Rust: `blind-rsa-signatures` *(crate not checked)*) | trivial to fold-verify |
| Membership + nullifier circuit | Semaphore v4 (Groth16/BN254, ceremony done, JS `@semaphore-protocol/proof` 4.x); Rust: official `semaphore-protocol` crate (v0.1, v4 support *unverified*), Worldcoin `semaphore-rs` (v3-style) ([crates](https://crates.io/crates/semaphore-protocol), [worldcoin](https://github.com/worldcoin/semaphore-rs)) | covers Redeem and Join only |
| Issuer-free credentials in Merkle trees, custom predicates | zk-creds (Rust, arkworks, Groth16, <150 ms showing) ([ePrint 2022/878](https://eprint.iacr.org/2022/878), [zkcreds-rs](https://github.com/rozbb/zkcreds-rs)) | closest academic match to B; research code |
| Counting / graduation / refund circuits | **nothing off the shelf**: we write them | in a RISC Zero guest (plain Rust, SHA-256), so the same code moves into LEZ |
| Private stake custody | LEZ shielded transfers, private accounts, PDAs (testnet) | the `invitations` LEZ program is ours to write |
| Rate-limited vouching | RLN (Logos Messaging uses it; local skill `logos-rln-budget`) | RLN *memberships* rate-limit messages, not invites; we reuse only the construction |
| Fold-derived sets (Active_a) | our engine | add a Merkle root per age to the fold |

## 5. Attacks and limits

**Self-inviting (the inviter's own Sybils).** This is expected: the point is that each Sybil *costs*. Per extra community the cost is roughly `S·r·T + fees + p·S`. Here *r* is the opportunity cost of capital, *T* the lock time (≥ K ages plus the delay D), and *p* the chance the puppet is caught and the stake forfeited. With S = 100, r = 10 %/yr, T = 1 yr and p = 0, a Sybil costs about 10 units plus K ages of play, and AI makes the play cheap. **So stake is a capital barrier, not a deterrent, unless forfeiture is credible (p > 0).** Levers:
- convex pricing per rooted credential in the vouched lane (the *j*-th vouch in an age costs more);
- a large S for the open lane;
- in-game puppet detection that feeds the flag set (collusion patterns, a Watch "unmasking" mechanic);
- graduation needing K ≥ 2 ages, so capital stays locked.

One-person-one-community needs proof of personhood. ADR-0027 already notes this. Stake does not solve it.

**Timing correlation.**
- Deposit and redemption close in time shrink the anonymity set to "invitations open at that moment". Mitigations: a minimum delay D between deposit and redeem; redemptions only against the *previous day's* root; Joins admitted at the day boundary (already a rule, ADR-0023); fixed denominations (the Tornado lesson); refunds and graduations batched at age boundaries.
- The anonymity set is the number of invitations outstanding at once. In small test flights it is tiny, so say so in the UI.
- In design B a public deposit reveals "account X created an invitation", though not for whom. Design C's shielded deposit hides that too.
- Network-level metadata (whoever posts the Join, the hub's logs) is outside ZK. Posting via Delivery helps.

**Selling invitations.** The buyer gets a seat, the seller keeps the risk. If the buyer is a puppet, the seller loses S. That pushes inviters to vet buyers, which is the behaviour we want, so it's tolerable. A market price would also be an honest signal of what a seat is worth. It can't be detected in any case, because ZK makes the transfer invisible.

**Inviter front-running.** The inviter knows `s_i` and can redeem it themselves. That only spends their own invitation. The invitee's `u` stays secret, so the inviter can't track the invitee's game identity.

**Forfeiture vs unlinkability.** "Deny the refund" (B §4) is fully compatible. Taking *more* than S, or marking the inviter publicly, needs either voluntary disclosure or zk-promises-style callbacks. Judging who is a puppet is a game-design question, not a crypto one: whatever flags a key must be deterministic from the log.

**Trusted setup.** Groth16 (Semaphore, zk-creds) needs per-circuit ceremonies. Semaphore's exists, our custom circuits would not have one. RISC Zero STARKs are transparent. A Groth16-wrapped RISC Zero receipt relies on RISC Zero's own ceremony.

## 6. Recommendation: a first prototype

Keep **Design B's data structures from day one** and swap the proof system and the custody underneath them:

1. **Phase 0, test flights, "transparent mode" (no money, no ZK).**
   - New entries `Invite{L_i}` (from a rooted player, capped at *m* per age) and `Join{…, redeem: {s_i, C}}`.
   - The fold checks openings in the clear and derives Rooted, Active_a and Graduates exactly as specified.
   - The social graph is *public* in this phase, and the UI must say so.
   - Genesis roots are the age-1/2 test players.
   - Goal: tune m, K and D, and the "rooted tier" game rules, with AI playtesters.
2. **Phase 1, ZK proofs folded by clients, stake on testnet LEZ (public).**
   - Write the Redeem, Join, Graduate, Refund and Count statements as **RISC Zero guests using SHA-256**. Post STARK receipts in entries (~250 KB each; acceptable for a few per player per age on the hub, or put them in Storage and post the CID).
   - Every client verifies them (~15 ms each).
   - Deposits are public LEZ transfers to a time-locked account. Refunds are released by a Refund receipt (a small LEZ program, or manually by a multisig during testing).
   - Proving costs minutes per action, a few times per age.
3. **Phase 2, Design C.** Move the trees, nullifier sets and vault into an `invitations` LEZ program, using shielded deposits and refunds, once LEZ private execution, private PDAs and the world program from ADR-0018 exist.

Skip Design A unless we want a throwaway stub before Phase 1. It teaches nothing that carries forward. If Phase 1's proving time is too slow on players' machines, replace only Redeem and Join with **Semaphore v4 Groth16** (fast, with an existing ceremony) and keep the rest in RISC Zero.

## 7. Questions for the Logos team

1. Can a LEZ program (or a private execution) prove membership against the **commitment root of notes owned by another program**, and read a nullifier set, so the world program can check Rooted notes? Is PR #824's membership mechanism usable by app programs?
2. Can a program accept a **composed RISC Zero receipt** (`env::verify`) as a custom proof, and what does that cost on the per-transaction budget?
3. Is there a way to **prove a statement about chain state without a transaction** (a read-only private execution), for the track-record proof?
4. Planned **proving cost** for private executions on consumer hardware and phones. Is prover delegation without handing over the viewing and nullifier keys on the roadmap?
5. **Time locks:** can a program refuse a withdrawal before slot X, and read the block height or slot?
6. **Metadata:** what do the permissioned sequencers learn (IP, timing) from private transactions? Is a Mix/Delivery submission path planned?
7. **Fixed-denomination shielded deposits** and the anonymity-set size on testnet. How many private notes exist?
8. Any plans for a **proof-of-personhood or "rooted identity" primitive** on Logos (RLN memberships with stake, Karma as in [ePrint 2026/1666](https://eprint.iacr.org/2026/1666.pdf)) that the game could reuse instead of its own?

## Sources

- Semaphore v4: https://docs.semaphore.pse.dev/guides/proofs · https://semaphore.pse.dev/learn · https://github.com/semaphore-protocol/semaphore
- RLN: https://rate-limiting-nullifier.github.io/rln-docs/what_is_rln.html · https://lip.logos.co/anoncomms/draft/32/rln-v1.html · audit https://github.com/yAudit/RLN-audit-report
- UniRep: https://unirep.pages.dev/learn · https://developer.unirep.io/docs/circuits-api/circuits · status https://pse.dev/projects/unirep-protocol
- Privacy Pass: https://datatracker.ietf.org/doc/rfc9578/
- zk-creds: https://eprint.iacr.org/2022/878 · zk-promises: https://eprint.iacr.org/2024/1260 · Lox: https://petsymposium.org/popets/2023/popets-2023-0029.pdf
- LEZ: https://docs.logos.co/lez · https://github.com/logos-blockchain/logos-execution-zone · PR #824 https://github.com/logos-blockchain/logos-execution-zone/pull/824 · Tessera https://github.com/catalystlabsdev/logos-tessera · Cairn https://github.com/logos-co/rfp/issues/223
- RISC Zero: https://benchmarks.risczero.com/main/datasheet · https://docs.rs/risc0-zkvm · https://github.com/babybear-labs/benchmark · https://eprint.iacr.org/2026/1729.pdf
- Local: `~/devel/logos-module-atlas/stacks/blockchain-lez.md` (lez_core API, measured proving cost), `~/devel/logos-skills/logos-lez-program`, `~/devel/logos-skills/logos-rln-budget`
