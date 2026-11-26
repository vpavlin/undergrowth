# ADR-0020: Covert acts without a referee — public facts, anonymous actors, the archive by obligation

- **Status:** Proposed
- **Date:** 2026-11-26
- **Revises:** ADR-0016 for the decentralised architecture (ADR-0018)

## Context
ADR-0016 (fog of war, Scout, Inform, Patronage bribes, sealed secrets) assumed a referee that sees everything. Without one (ADR-0018), every client folds the full state, so state-level secrets are impossible: anything that changes the public state is visible to everyone. Playtest E showed the covert layer is what makes the game come alive, so we keep it — re-expressed in what decentralisation *can* hide: **who did it**.

## Decision
1. **Fog of war becomes presentation.** All state is public and verifiable. The UI shows exact figures only for yourself, allies and scouted communities (honest framing: "what your community knows"); raw data is not secret, and the game says so.
2. **Covert acts are anonymous actions.** Inform (and similar acts) are submitted with a **linkable ring signature over all registered players**, tagged with the day: it proves "some player did this, at most once today", without saying who. Anyone can relay it to the chain (the relayer is not the author). Its effect on the target (exposure jump) is public and applied by every client.
3. **Rewards wait for the archive.** Anything paid to the actor would reveal them in public state, so the Concord pays informers **when the age ends**.
4. **Each day's covert acts are bound to their author** by a hidden term inside the author's own order commitment (`H(covert acts ‖ salt)` — present, and indistinguishable, for everyone, even when empty).
5. **The archive opens by obligation, not by a keyholder.** At the end of the age every player must publish their salts. Each anonymous act is matched to its author; rewards and betrayal marks are applied then. A player who refuses is marked publicly ("sealed their records"), forfeits authorship and hall of fame. "You can hide during the age — not from history."
6. **Scout is redefined.** With public state, "seeing exact figures" is meaningless; Scout instead becomes the counter-intelligence act: an active scout inside a community makes that community's covert acts linkable for the scout (the protocol requires the author's client to include a disclosure sealed to active scouts — enforced at the archive, where a missing disclosure is exposed as cheating). Details to be designed and playtested.
7. **Patronage bribes** become deterministic public offers derived from the seed (everyone can compute who was offered what); whether the offer was taken is an anonymous act.

## Consequences
- Covert play survives decentralisation, with identities hidden by cryptography (ring signatures, verified by every client in Rust — no SNARK, no private transactions, small player counts make rings cheap).
- Immediate catch-by-chance disappears (nobody can know); catching becomes counter-intelligence (scouts) and history (the archive).
- Engine changes: anonymous actions as fold inputs; deferred rewards; archive obligations. Needs a new balance pass and playtest.
- Open: the exact ring-signature scheme and library (Rust), and a careful design of the scout disclosure.
