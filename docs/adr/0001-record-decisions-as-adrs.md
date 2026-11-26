# ADR-0001: Record architecture and design decisions as ADRs

- **Status:** Accepted
- **Date:** 2026-11-26

## Context
The game is being designed iteratively in conversation. Decisions get made, revisited and forgotten. We need a lightweight, durable record of *why* things are the way they are.

## Decision
- Significant design and technical decisions are recorded as ADRs in `docs/adr/`, numbered sequentially, using `template.md`.
- `docs/DESIGN.md` describes the game as a whole and links to ADRs; it may change freely.
- ADRs are not edited after acceptance except for status changes; a changed decision gets a new ADR that supersedes the old one.
- Ideas not yet agreed are recorded with status **Proposed**.

## Consequences
- Small overhead per decision; clear history for collaborators.
