# ADR-0037: The balance package — crackdowns, the Watch listens, player author seats, the map (rules-6)

- **Status:** Accepted
- **Date:** 2026-11-30
- **Context from:** test ages 6–11: the Accord lands on day 17–23 of 30 every time; a longer hold
  (5 → 8, age 11) moved it by one day; mid-age is a loop of campaigns at grip 0; bots took 2 of
  3 author seats in age 11; plotting happens in public at no cost.

## Decision
- **Crackdowns.** Once `crackdown_from_pm` of the regions are free (333 in new ages), each day the
  Concord announces a crackdown for the next day on one of the two most fragile freed regions.
  When it lands, every house's grip there rises by `crackdown_grip` (200) minus the grip that
  campaigns there cut that day (counted before clamping at 0). Bots present defend with a third of
  their turns. A fresh, public decision every day of the mid-game.
- **The Watch listens.** Each public `Say` in the shared log adds `talk_exposure` (10) exposure to
  its author, at most `talk_exposure_cap` (3) a day. Private and group messages are free.
  Messages heard over gossip only are marked `heard` in the client and never counted, since their
  slot is the receiver's arrival time.
- **Player author seats.** `player_author_seats` (2) of the three authors are the best-scoring
  players (the fold records `World::players`); the rest by score. The Overview shows
  `authors_now` during the age.
- **The map** (added the same day, at the owner's request): new ages get region positions and
  borders generated from the seed (`setup::generate_map`: shortest spanning tree plus more short,
  non-crossing borders; 1–4 per region) and names drawn from a pool of 40 (`region_names`). RECRUIT
  needs presence (yours or an ally's) in the region or a bordering one, or the region is home.
  Bots grow along borders. Succession ages get a new map and names. Contests can now cut rivals off.
- All are config fields omitted when zero; new ages (`age_from_spec`) switch them on by default.

## Consequences
- Old ages fold exactly as before (roots of ages 2, 3, 4, 10, 11 checked).
- Bot-only simulations rarely reach the Accord at all, so they can't calibrate this; the
  first real calibration is the next mixed age.
- Human Concord players (docs/design/human-concord.md) would later replace the crackdown's
  choice of region with their own.
