# ADR-0024: Issues are content — a catalog each age can carry, later proposed by the community

- **Status:** Accepted
- **Date:** 2026-11-27

## Context
In the first test flight the owner found issues confusing: "tier 1, needs Weavers, 0/60" says nothing about what is being fixed. Issues are the heart of the game (they are the Logos Circles' "winnable issues") and should read like real local problems that build toward something. The owner also wants to edit, add and replace issues between ages, and eventually let the community (e.g. the Accord authors) propose them.

## Decision
- **The rules stay abstract** (focus, tier, progress). Everything an issue *is* comes from a **catalog**: chains per focus, five steps each (title + short story), plus one line of character per region. Built-in catalog: `engine/content/issues.json` (16 chains, 80 issues, 12 regions).
- A region keeps **one chain per focus**, chosen deterministically from the region name; an issue's tier is its step in that chain, so solving issues tells a story ("Clean up the park" → "Stop the bus cut" → … → "The district charter").
- The catalog is **display only**, so it can change mid-age without affecting the fold.
- **An age can ship its own catalog** (`AgeConfig.catalog`, `tf age-new --catalog FILE`). Absent fields are omitted from the age JSON, so existing ages keep their world id.
- **Rules versioning:** `AgeConfig.rules` records the rules version an age was published for; clients warn when theirs differs. Rule changes (e.g. region traits, lasting effects of solved issues) only arrive with a new age.
- **Later:** the Accord authors of an age propose the next age's catalog (additions, replacements), as a community-governance step.

## Consequences
- Writing issues is now content work, not code.
- Next: region traits (issue mix, house balance) and lasting effects of solved issues, as rules for age 3.
