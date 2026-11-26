# ADR-0015: Pacts with bonds — betrayal is possible, tempting and costly

- **Status:** Accepted
- **Date:** 2026-11-26

## Context
Two AI playtests showed no open betrayal: hostile actions never paid, and nothing made trust worth staking. The design (DESIGN §7.1) calls for a pact ladder with bonds, where trust is provable and betrayal permanent.

## Decision
First two rungs of the ladder are implemented in the engine:
- **Truce:** no Contest/Poach between the parties.
- **Alliance:** truce + shared presence (act in each other's regions) + mutual defence (allies' influence in a region adds to the defender).

Mechanics:
- `ProposePact` locks the proposer's credit **bond**; the target has until the end of the next day to `AcceptPact` (locking the same bond) or the offer lapses and the bond returns.
- A pact runs a fixed 3–30 days. **Kept** pacts return both bonds and give +5 trust each.
- **Breaking** a pact — `BreakPact`, or attacking/poaching the partner — forfeits the breaker's bond to the partner, costs a quarter of the breaker's trust and adds a **permanent public betrayal mark**.
- **Temptation:** a betrayal attack has surprise — double force, no siege rally, no allied defence.
- Offers are private to the two parties; sealing, keeping and breaking are public chronicle events. On-chain, pacts and bonds become LEZ program state (ADR-0006).

Higher rungs (shared commons treasuries, confederation charters) come later.

## Consequences
- Trust gets a price and a visible history; betrayal becomes a real strategic choice.
- Bots: peaceful bots offer alliances to peaceful neighbours and truces to raiders; raiders occasionally betray. ~26 pacts sealed, ~18 kept, ~3.5 broken per 12-community world.
- Open: should betrayal marks decay across ages? Should the Patronage (overlord) be able to pay for betrayals (ADR-0008)?
