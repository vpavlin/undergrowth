# Playtest 2026-11-26-a — summary

Setup: 6 communities, 4 regions, 30-day age, seed 11. Sonnet agents played Lantern Co-op (0, cooperative), Hearthkeepers (2, ambitious), Northside Assembly (4, coalition-builder/exploit-hunter); 3 bots. ~155k subagent tokens total.

**Outcome:** Accord ratified on day 29 (Brinemouth, Coldwater, Dunmere freed). A Pyrrhic win: two of three AI players ended with morale ≈ 15 and their community close to collapse.

## What happened
- Diplomacy from day 1 (21 messages): region split proposed, a Mesh co-built in Coldwater, repeated calls to avoid conflict (divide and rule was understood and respected).
- No Contest at all. But Hearthkeepers **poached 27 members from its ally Northside** while Northside's morale was collapsing — while publicly asking everyone for peace. Its own report says "nobody betrayed anyone". Quiet betrayal emerged without being designed for.

## Findings (agreed by all three unless noted)
1. **Food economy is the dominant pain.** Upkeep grows with members; non-Grower focuses starve; days of repetitive Produce.
2. **Credit and knowledge have no use.** Northside ended with ~490 credit idle; Lantern with 217 knowledge.
3. **Morale only goes down** in practice and players can't see why; raids snowball (morale → starvation → members leave).
4. **Issues are the only strategy that matters.** Campaigns barely beat grip drift.
5. **Hostile actions don't pay** and there's no personal score, so no reason to defect (Hearthkeepers).
6. **Briefing gaps:** produce yields, remaining progress per issue, Accord distance per region, food forecast, morale/exposure drivers and trends, campaign expected effect.
7. **Rule friction:** Recruit + TackleIssue in a *new* region on the same day is void (presence checked before Recruit resolves).

## Proposed changes
- Economy: `Trade` (credit → supplies at a rate; Ledger regions better), `Aid` (gift resources to another community — the base for Mutual Aid pacts and secret aid), knowledge spent to boost issue progress.
- Morale: a `Gather` order (spend supplies/credit to restore morale); show morale/exposure drivers.
- Campaigns: distinct role — e.g. also cut compliance and suppress grip drift in that region for a few days.
- Personal stakes: visible contribution score (issues, commons, campaigns) deciding who authors the Accord; ranking at age end.
- Allow presence gained by Recruit to count for same-day orders (validate after Recruit), or state clearly.
- Brief: all items in finding 6.
- Envoys: mechanical identity via Aid/pacts.
