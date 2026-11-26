# Undergrowth — Game Design Document

> Working title. Status: **draft / exploration**. Decisions with lasting impact are recorded as ADRs in [`adr/`](adr/README.md); this document describes the game as a whole and links to them.

## 1. Pitch

A turn-based, persistent multiplayer strategy game where players found **communities** that build a **parallel society** in a fictional world ruled by the **Concord** — four overlord houses that hold power through debt, surveillance, corruption and stagnation.

Communities don't storm the palace. They grow underground — solving local problems, building shared infrastructure, forming pacts — until the Concord's grip becomes irrelevant. They must cooperate with communities they disagree with to win, while competing over who shapes the world that comes after.

The game runs on the **Logos stack** as a **Basecamp app**. Every game day is archived on-chain, so the history of each world is provable and permanent.

## 2. Design pillars

1. **Build, don't storm.** Victory comes from building alternatives, not destroying enemies.
2. **Nobody wins alone.** Communities are specialised; big goals need coalitions.
3. **Trust is provable.** Pacts, bonds, betrayals and history live on-chain. Reputation is the most valuable resource.
4. **Privacy is power.** Being visible helps you grow and gets you targeted. Privacy is an investment, not a default.
5. **Every revolution becomes an establishment.** Ages end, the winners may become the next overlords, and the cycle continues.
6. **Text first, decorated.** Screens of words and buttons, framed with fun graphic ornaments. See [ADR-0003](adr/0003-text-first-ui.md).

## 3. World

- **The Concord** — the ruling order, made up of four houses. Each region has a **Grip** value for each house.

| House | Represents | Typical pressure |
|---|---|---|
| Creditor House | Debt | Freezes credit, debt traps, seizes assets |
| The Watch | Surveillance | Sweeps regions, raises Exposure, unmasks members |
| The Patronage | Corruption | Bribes, co-option offers, recruits infiltrators |
| Ministry of Continuity | Stagnation | Red tape, blocks construction, propaganda |

- **Regions** — the map. Each region has Grip per house, a deck of local **issues**, a **Compliance** level (how much everyday cooperation the Concord gets there), and slots for **commons**.
- **Legitimacy** — a global Concord meter. Heavy crackdowns lower it; low Legitimacy accelerates recruitment for the parallel side and unlocks Concord collapse stages.

## 4. Turn structure

See [ADR-0004](adr/0004-daily-recalculation.md).

- Each **day**, every community receives a number of **turns** (exact numbers TBD, influenced by focus and infrastructure). Unspent turns can be banked up to **3× the daily allowance**.
- Players spend turns on **orders** during the day. Orders are hidden (committed, not revealed) until the recalculation. See [ADR-0007](adr/0007-hidden-orders-commit-reveal.md).
- The **recalculation** resolves all orders simultaneously, runs the Concord engine, and publishes the **Daily Chronicle**.
- The tick length is configurable per world (24 h for live worlds, minutes for test worlds).
- An **age** is one full game round. When it ends the world resets and the rules may be adjusted for the next age.

## 5. Communities

### 5.1 Focus (asymmetric strengths)

Each community chooses one or two focuses:

| Focus | Strength |
|---|---|
| Weavers | Communication networks, coordination bonus |
| Archivists | Knowledge, censorship-proof records, refuting smears |
| Growers | Food and energy self-sufficiency |
| Makers | Fabrication, local manufacturing |
| Mutualists | Credit, microloans, treasuries |
| Organisers | Recruitment, tackling issues |
| Wardens | Defence, counter-surveillance |
| Envoys | Diplomacy, bridging communities with different values |

### 5.2 Resources

| Resource | Role |
|---|---|
| People | Members; each has skills that level up through use |
| Trust | Earned by delivering; spent on big asks |
| Supplies | Food, energy, materials |
| Credit | The parallel economy's currency |
| Knowledge | Research, education, archives |
| Influence | Per region; decides who recruits there, draws its issues and controls its commons |
| Exposure | How visible you are to the Concord. High Exposure grows you faster and draws crackdowns |
| Morale | Member satisfaction. Low Morale → members leave, protest or get poached |

Supporting mechanics (prototyped in the engine):

- **Upkeep:** members eat supplies every day; starvation drives members away.
- **Trade:** credit buys supplies (better rate where a Ledger runs).
- **Knowledge** can be spent to speed up issues.
- **Gather:** spend supplies on meals, festivals and assemblies to restore Morale. Morale also rises when fed, when an issue is solved and when aided; it falls with raids, starvation and being attacked.
- **Contribution score:** issue progress, commons pledges, campaigns and aid. Ranks communities and decides the Accord's authors (§10).

### 5.3 Members

Unhappy members either **leave** (to other communities or the diaspora), **protest** (Morale events, internal disruption) or **stay loyal**. Members gain skills and levels by doing work.

## 6. Core loop

1. **Organise** — recruit, tackle issues.
2. **Build** — infrastructure, own and shared.
3. **Operate** — maintain what you've built.
4. **Negotiate** — pacts, trade, charters.
5. **Act** — campaigns against the Concord, defence, conflict with rivals.
6. **Recalculation** → Chronicle → next day.

### 6.1 Issues

Each region has a deck of concrete local problems ("the park is a dump", "the bank won't serve us", "there's no school").

- Tackling an issue takes a mix of skills, Trust and turns.
- Success grants members, Trust and Influence, and reduces Grip and Compliance.
- Issues **escalate**: a small win unlocks a bigger one in the same chain.
- Large issues can only be solved jointly by several communities, with a reward split agreed upfront.

## 7. Cooperation

### 7.1 Pact ladder

Pacts are on-chain objects. Both sides post a **bond** of Credit. Breaking a pact slashes the bond and leaves a permanent, public mark on reputation.

1. **Truce** — no hostile actions against each other.
2. **Mutual Aid** — either side may request supplies or shelter.
3. **Shared Commons** — co-fund regional infrastructure.
4. **Confederation** — full alliance under a charter.

**Prototyped** ([ADR-0015](adr/0015-pacts-with-bonds.md)): Truce and Alliance (alliance = mutual aid + shared presence + mutual defence). Offers are private; a betrayal attack has surprise (double force, no allied defence), which makes betrayal tempting as well as costly.

### 7.2 Commons

Regional infrastructure that benefits every community in the region:

| Commons | Effect |
|---|---|
| Mesh | Lowers Exposure |
| Vault | Protects Knowledge |
| Ledger | Credit can't be frozen by the Creditor House here |

Funded by pledges; needs ongoing maintenance. Free riders are a real problem. Commons with well-designed rules (clear membership, local rule-making, monitoring, graduated sanctions) are more durable.

A community may **fork** a shared ledger and leave with its share. Legitimate, dramatic, divisive.

### 7.3 Confederations

Capped at roughly 8–12 communities. Founders fill in a **charter template**:

- membership rules and size cap
- voting thresholds
- who may declare actions on behalf of the confederation
- treasury rules
- exit terms (what a leaving member takes)
- elected coordinators and their limited powers

The engine enforces the charter.

### 7.4 Shelter and aid

**Aid** (prototyped): a community can gift supplies, credit or knowledge to another. Aid is **private** — only giver and recipient learn of it — and earns the giver trust and contribution score. **Envoys** make aid go further (+25%) and get double recognition: this is their mechanical identity.


When a member is hit by a crackdown, allies can spend turns to hide its members, absorb its Exposure, or send supplies. Aid can be sent via **private transfers**, invisible to the Concord and rivals.

## 8. Conflict

### 8.1 Against the Concord

| Action | Typical focus | Effect |
|---|---|---|
| Exposé | Archivists | Reduces Patronage (corruption) Grip |
| Debt strike | Mutualists | Reduces Creditor House Grip |
| Blackout | Weavers | Reduces Watch Grip |
| Parallel service | Makers, Growers | Reduces Ministry Grip; people stop needing the Ministry |
| Issues | Any | Reduce all Grip and Compliance |

Campaigns also lower Compliance and give the region **respite**: that house's Grip does not recover there for a few days. Issues are the big lever; campaigns hold ground.

The full action catalogue should draw on the broad real-world repertoire of non-violent action (boycotts, strikes, parallel institutions, symbolic acts). TBD.

### 8.2 Between communities

| Action | Effect | Cost / risk |
|---|---|---|
| Contest | Push Influence in a region against a rival | Turns, People |
| Poach | Recruit a rival's unhappy members | Only works if their Morale is low |
| Smear | Rival loses Trust | Archivists can refute with records; backfires |
| Sabotage | Damage a rival's infrastructure | Raises own Exposure; public proof if caught |
| Leak | Tip off the Concord about a rival | Dirtiest move; devastating if revealed |
| Fork / schism | Split a shared ledger or confederation | Reputation |
| Embargo | Cut a rival off from trade | Hurts both |

Resolution uses stats, skills, defences and verifiable on-chain randomness.

**Divide and rule:** every conflict between communities raises Concord Grip in that region.

**Sieges:** a community attacked several times in the same region on the same day rallies — each further attack faces a stronger defence. Prevents dogpiling.

### 8.2b Intelligence (prototyped, [ADR-0016](adr/0016-intelligence-and-the-open-archive.md))

- **Fog of war:** rivals' internals are visible only roughly unless allied or scouted.
- **Scout:** plant an observer to see a rival's exact state and orders; caught scouts are public scandals.
- **Inform:** secretly sell a rival to the Concord; the victim learns only that *someone* did it. Caught informers get a public betrayal mark.
- **Patronage bribes:** the Concord secretly pays extra to inform on the leader.
- **The archive opens:** each day's secrets are sealed (hashed) into the on-chain snapshot; at the end of the age the plaintext is published and verifiable. Hide during the age — not from history.

### 8.3 Shatter, not erase

See [ADR-0010](adr/0010-shatter-not-erase.md). A community can be reduced to nothing, but its members become **diaspora** (free to join others or help refound) and the founder keeps reputation and history. New communities get a **protection period** (10 days); players can **freeze** for holidays.

## 9. Overlords

See [ADR-0008](adr/0008-human-overlords.md) and [ADR-0009](adr/0009-winners-become-concord.md).

- **Base layer:** a deterministic Concord engine — Grip drift, routine pressure proportional to Exposure, bureaucratic friction. Always present; keeps the recalculation verifiable.
- **Directors:** four seats, one per house (more in large worlds), filled by **volunteer players**. Lottery if oversubscribed. Empty or inactive seats fall back to the engine.
- Directors spend a daily **Attention** budget that scales with the parallel side's total strength.
  - The Watch can see Exposure maps and break cover where Exposure is high, but cannot see through real privacy tech.
- **Legitimacy** constrains them: over-reaction drives people to the parallel side.
- **Goals:** shared — prevent the Accord before the age ends (or keep total Grip above a threshold); individual — each house has its own score, so houses compete and can be played against each other.
- **Defection:** a director may switch sides mid-age, giving up their win path.
- **Winners become the Concord (opt-in):** members of the coalition that ratified the last Accord get first right to director seats next age. Remaining seats go to the volunteer lottery.

### 9.1 Infiltrators (proposed)

Infiltrators are community players who **accepted a Patronage bribe**. The Patronage knows its agents; other houses and all communities do not. No one is assigned a hidden role. *Open — revisit after playtests.*

## 10. Endgame: the Accord

To end an age, a coalition must **ratify the Accord** — a founding charter for the post-Concord world — across a supermajority of regions, then defend it through a final crackdown period. The Accord's **authors** — the top contributors by contribution score — shape the next age's starting rules. The winning coalition enters the permanent on-chain hall of fame.

## 11. Technology

See [ADR-0002](adr/0002-logos-stack-basecamp.md), [ADR-0005](adr/0005-deterministic-engine.md), [ADR-0006](adr/0006-daily-onchain-snapshot.md), [ADR-0007](adr/0007-hidden-orders-commit-reveal.md).

| Concern | Approach |
|---|---|
| Client | Basecamp app (QML UI + Logos module) |
| Game rules | Deterministic Rust engine; same code everywhere; any day can be replayed |
| Orders | Committed (hashed) during the day, revealed at recalculation |
| Archive | Full state to Logos Storage (CID); state root + CID anchored daily via a LEZ program |
| Diplomacy | Logos Messaging (private) |
| Private feedback | Void orders and aid are delivered only to the parties involved |
| Pacts, bonds, charters | LEZ program state |
| Secret aid | Private transfers |
| Randomness | Verifiable, derived from chain data |
| Stretch | Prove each recalculation in the zkVM, not just archive it |

Open: who triggers and pays for the recalculation; how reveals are enforced (penalty for non-reveal); exact Basecamp/LEZ APIs — to be validated against current releases.

## 12. UI

Text-first screens with buttons, decorated with ornamental frames, headers and icons. See [ADR-0003](adr/0003-text-first-ui.md).

- **Dashboard** — resources, Grip meters, alerts
- **Orders** — spend turns
- **Regions** — map as a list/grid of regions with stats and issues
- **Diplomacy** — pacts, offers, messages
- **Charter** — confederation rules and votes
- **Daily Chronicle** — newspaper-style recap of the recalculation

## 13. AI

See [ADR-0012](adr/0012-ai-usage-and-cost.md).

- Core gameplay never depends on an LLM (verifiability, cost).
- The Chronicle is template-generated by default; optional LLM prose paid from a world treasury fee or a volunteer "Chronicler".
- AI-controlled communities are bring-your-own (own agent, own key), submitting orders like any player. Useful for playtesting.

## 14. Originality

See [ADR-0011](adr/0011-originality.md). We learn from books and games but borrow **no names, characters, terms, text or art**. Inspirations are credited below; the game's world and vocabulary are our own.

## 15. Inspirations (credit, not content)

- **Logos / Logos Circles** — parallel society thesis, privacy-first stack, winnable-issue organising
- *Farewell to Westphalia* (Hope, Ludlow) — governance after the nation state
- *Freedom™* (Suarez) — self-sufficient communities, public reputation, the old order fighting back
- Red Dragon 2 — daily turns, recalculation, alliances, ages
- Václav Benda, Václav Havel — parallel structures, power of everyday compliance
- Elinor Ostrom — governing the commons
- James C. Scott — legibility and evading it
- Gene Sharp — repertoire of non-violent action
- Albert Hirschman — exit, voice, loyalty
- David Graeber — debt as power
- Peter Kropotkin — mutual aid
- Le Guin, Older, Stephenson, Doctorow, Robinson — fiction on alternative societies
- Board/strategy games: semi-cooperative "everyone loses if the system survives" designs, asymmetric factions, escalating co-op enemies, simultaneous-order diplomacy, regional influence tug-of-war
- Persistent web strategy games and player-driven online politics
- On-chain games using zero-knowledge fog of war

## 16. Open questions

1. Working title — "Undergrowth" is crowded (an upcoming insect-survival MMO *The Undergrowth*, several itch.io games, *Empires of the Undergrowth*). Keep as codename only; pick a final title later.
2. Turn counts, banking cap, and costs per action (needs simulation).
3. World size for the first test world (communities, regions).
4. Who runs and pays for the recalculation; how non-reveals are penalised.
5. Infiltrator model (§9.1) — confirm after playtests.
6. Overlord-to-community ratio and Attention scaling.
7. Exact Accord ratification threshold and defence period.
8. ~~First milestone~~ — decided: engine CLI with bots ([ADR-0013](adr/0013-engine-first-milestone.md)).
