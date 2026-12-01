# ADR-0007: Hidden orders via commit–reveal

- **Status:** Accepted (implemented: sealed orders, test flight 2026-11-26)
- **Date:** 2026-11-26

## Context
Simultaneous hidden orders are essential for fog of war, surprise attacks and crackdowns. But with no trusted server, nobody can hold secrets on others' behalf.

## Decision
- During the day, players publish a **commitment** (hash of orders + salt).
- At recalculation, players **reveal** orders; the engine checks them against commitments.
- Overlord directors' orders follow the same scheme.

## Consequences
- Nobody, including other players and the recalculator, sees orders in advance.
- Requires a rule for **non-reveal** (e.g. orders void plus a penalty, or automatic reveal via a delegated key). Open.
- Alternatives to evaluate later: encrypted orders to a threshold key, or zero-knowledge proofs of valid orders.
