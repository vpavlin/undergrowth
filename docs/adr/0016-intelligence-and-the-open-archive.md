# ADR-0016: Fog of war, spies, informers — and the archive opens when the age ends

- **Status:** Accepted
- **Date:** 2026-11-26

## Context
Playtests C and D (3 and 10 AI players) showed cooperation was strictly dominant: 23 pacts, 0 broken, almost no conflict. Every betrayal was public and unrewarded. Cooperative games come alive with *hidden* betrayal — the possibility that someone at the table is quietly working against you. Hidden play needs hidden information, and the game is about surveillance and privacy.

## Decision
- **Fog of war:** a community sees others' people, trust and morale only roughly, unless allied or scouting them. Scores, influence, pacts and betrayal marks stay public.
- **Scout:** plant an observer (odds grow with turns; Wardens resist). It reveals the target's exact state and previous day's orders for a few days. Scouts can be caught each day → public scandal.
- **Inform:** secretly sell a rival to the Concord for credit; their exposure jumps. The victim learns only that *someone* did it. The informer may be caught (more likely vs Wardens; certain if the victim has a scout inside the informer) → public betrayal mark, trust loss, any pact with the victim broken.
- **Patronage bribes:** the (AI) Concord secretly offers someone a higher price to inform on the current score leader. Human overlords (ADR-0008) will later make these offers themselves.
- **Fear:** exposure above a threshold erodes morale daily, so morale can actually fall (Poach becomes viable; threshold raised).
- **The archive opens:** every day's secret log (private feeds, informing, scouting, aid, bribes) is committed as a SHA-256 **seal** in the world state, and thus in the daily on-chain snapshot (ADR-0006). When the age ends, the plaintext is published and anyone can verify it against the seals. Privacy during play; full transparency afterwards — "you can hide during the age, not from history". Reputation carries across ages.

## Consequences
- Secret betrayal has a payoff and a risk; trust becomes a judgement call again.
- On Logos: secrets map to private state/messages; seals to on-chain commitments; the archive to Logos Storage content revealed at age end.
- Bots: raiders scout and usually take bribes; unhappy communities sometimes do.
- Bot Accord rate fell to ~36% (fear + informing) — acceptable since capable players won too easily (day 22 of 35).
