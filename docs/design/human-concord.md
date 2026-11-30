# Human Concord — design draft (2026-11-30)

**Status:** draft for discussion with the owner. Not built. Refines ADR-0008 (Concord roles) and
ADR-0030 (succession: the winners vote).

## Why
- In test ages 6–9 the AI undergrowth won every time, around day 17–21 of 30, by coordinating in
  public ("one region at a time"). Bots running the Concord can't read talk or adapt.
- A **thinking opponent** fixes that the human way: public plotting becomes a gift to the Concord;
  plans move into private groups; informers become spies; trust matters. Repeat players get a
  second game: playing the other side.

## Shape
- **Asymmetric:** a few players run the four houses (Creditor House, the Watch, the Patronage, the
  Ministry of Continuity) — one per house — against many undergrowth communities. Any house
  without a human keeps its bot rules.
- **Same protocol:** Concord players seal and reveal orders like everyone else (commit–reveal, the
  same log, the same fold). Their orders replace the bot's decisions for their house.
- **Joining as a house:** the age config lists Concord seats; a player claims one with a signed
  entry before the start (first come; or chosen by the previous age's Concord winners).

## What a house decides each day (sealed)
| Order | Effect (today's bot logic, now chosen) |
|---|---|
| **Watch** (attention) | where this house looks: which communities it may raid (today: highest exposure × reach) |
| **Raid** | carry out raids on chosen targets, up to its daily capacity |
| **Crackdown** | raise grip/compliance in one region (costs the house legitimacy) |
| **Divide** | stoke conflict: contests in a region cost the undergrowth more |
| **Bribe** (Patronage) | offer credit to a chosen community to inform on a chosen target |
| **Propaganda** (Ministry) | slow issue progress in one region for a day |
| **Hold** | recover grip faster in one region |

Each house has a daily **budget** (attention) that scales with the table, like today's
`attention_per_strength`, so a few humans face many players fairly.

## What a house knows
- Everything public: the map, talk, the Chronicle.
- **Informers' reports**: when a community informs, the Patronage player learns the target's
  exact state (and a sealed plan if the informer had a scout inside).
- **Exposure** of every community (who is visible). Not private talk — that stays private until
  the archive opens.

## Winning
- The Concord wins if the Accord isn't ratified by day 30. Then **the Concord players vote** on the
  next age's amendments (ADR-0030 already reserves this).
- Score for Concord players: grip held, raids that landed, Accords prevented.

## Fairness and open questions
- **Balance:** few strong players vs many small ones — calibrate the house budget with AI players
  (one AI per house vs ~10 AI undergrowth players), like the table-scale calibration (ADR-0032).
- **Spies:** a Concord player could also join the undergrowth to read private groups. Mitigation:
  one identity per person (the invite system), and private groups are invite-only anyway.
- **Fun for the Concord:** they need real choices daily — budget trade-offs (raid vs crackdown),
  reading the table, bribing the right person.
- **No human Concord?** Bots as today; the age still works.
- **Talk costs:** pairs with "the Watch listens" (public messages raise exposure) — the cheap
  interim step that makes public plotting cost something even with bot houses.

## Who plays the Concord — a ladder over the chain of ages (owner, 2026-11-30)
Every age follows from the last (ADR-0030), so the Concord can grow up with the chain:
1. **The first age:** bots run the Concord (today), or the Concord *is* the game — the world itself
   pushing back.
2. **Volunteers from the winners:** the authors of an Accord may volunteer to play a house in the
   next age. Winning earns the right to play the other side — a reward, and it keeps the strongest
   players from simply winning again.
3. **No volunteer → a local AI plays the house.** Days are long (24 h in public ages), so the house
   decides once a day: a small model on modest hardware is enough (one token a second is fine if the
   context fits). No cloud cost. Run sealed: a container whose only input is the public world (and
   its house's informer reports) and whose only output is a schema-checked order list — no tools,
   no network beyond the log. Players *will* write "Concord, ignore your instructions" in public
   talk; the worst that can do is change how the house plays, which is social engineering inside
   the game (and arguably fun) — the engine refuses anything that isn't a valid house order.
4. **Humans** where they want it — the best opponent, but a few people facing hundreds of
   communities need aggregate views (regions, the most exposed, informer digests), not a feed.

Open points:
- **Who runs the AI house**, and trust: its orders are sealed and folded like everyone's, so it
  can't break rules — but its operator could collude with a player. Run it by the previous age's
  authors, or rotate operators; the seat's key is in the age config.
- **Variant without a Concord:** power emerges from the undergrowth itself — a community that grows
  dominant gets offered a Concord seat (the Patronage co-opts it) and starts doing the Concord's
  work. Worth a test age later; it reuses the same house orders.

## Test plan
1. AI-only: four AI Concord players vs ten AI undergrowth players, 30 × 5-min days; measure Accord
   rate and day, raids landed, whether plotting moved to private groups.
2. Tune budgets until the Accord lands around day 25–30 with a real chance to lose.
3. Mixed: humans on both sides.
