# ADR-0040: Concord seats — the houses can be played (rules-9)

- **Status:** Accepted
- **Date:** 2026-12-02
- **Context from:** every test age (6–12) ended in an Accord; the owner: "if the undergrowth always
  wins it's less fun". First step of the Concord ladder (docs/design/human-concord.md): an AI plays.

## Decision
- An age may list **Concord seats** (`concord_seats: [{house, key}]`). The seat's key plays that
  house with the same seal/reveal as players: one sealed `Order::HousePlan {house, watch,
  crackdown}` a day. A house with no seat, or whose seat reveals nothing, keeps the bot rules.
- **Watch:** raids land only on the communities the plan watches (up to the house's daily
  capacity, unchanged: 1 + strength / attention_per_strength, doubled in ratification).
- **Crackdown:** the plan may announce one region for tomorrow, publicly; that house's grip there
  rises by `house_crackdown_grip` (400) less what campaigns **against that house** there cut that
  day. With seats, the automatic rules-6 crackdown is off.
- Seats see only the public world (`tf house`): map, grips, presence, exposure of everyone,
  announced crackdowns, yesterday, public talk. Private talk stays private.

## Consequences
- The Concord reads the table: it can watch the leaders, hit the region the Accord depends on,
  and coordinate four houses on one region (+400 each).
- Calibration comes from playing it (age 13: four AI seats, ~25 bots).
- Older ages unchanged (roots checked); `raid_watched` keeps the bots' random order.
