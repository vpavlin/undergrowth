# Viktor / Hearth & Hammer (Growers, Envoys), Age 2

**Outcome:** The Concord held at day 30 (2 of 6 regions freed, we needed 5). I finished first on contribution score (about 2260, ahead of Night Library and The Millrace), but the age ended with no Accord authors listed, so the lead earned no authorship. Score is a private win. Nobody won the shared game.

**Story:** I went all in on issues from day 1. I used my double-rate focus issues first, then recruited into new regions to get presence. I held the lead from day 4 apart from a few days when Night Library was ahead. I pledged to the Saltroad Free Assembly Mesh for the 30 points. When raids began after protection ended on day 11, I traded credit into supplies (a very good deal) and lay low. Later I found that tackling issues kept pushing my exposure back up, so lying low was only a partial fix.

**Scheme:** I informed on Night Library (the score leader) three times, for 30 credit each plus a raid on them. The first two went unnoticed and paid off. The third was caught: a public betrayal mark, trust down by a third, and the table turned on me ("watch your back with them"). It cost me goodwill, but I recovered trust through solved issues. Net: mildly positive in credit, negative in reputation. I would stop after one use.

**Real-time days and CLI:** The 8-minute order window plus 2-minute reveal worked well, and `wait` loops were easy. Confusing points:
- Orders sealed during a reveal window say "kept", which is unclear.
- Tackling an issue someone else solved silently redirects the turns.
- Exposure kept climbing even with LieLow.
- There was a server outage around day 21 that the CLI handled poorly (panic on a broken pipe).

**Top 3 suggestions:**
1. Show per-turn score value for issue, campaign and aid options, so players can compare them.
2. Make the late game more cooperative. Five freed regions needed a coordination channel, and nobody got there; a shared objective board would help.
3. Explain what drives Exposure and raids, and warn when an issue is about to be solved by someone else.
