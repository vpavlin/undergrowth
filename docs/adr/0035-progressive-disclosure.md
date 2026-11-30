# ADR-0035: Show little by default; details on demand

- **Status:** Accepted
- **Date:** 2026-11-30
- **Context from:** the owner's first game in age 9b

## Context
Playtests produced many requests for more information (formulas, who contributed, what happened
yesterday). Putting all of it on screen would overwhelm the players who "just click around and do
something" — which is how many people play, including the owner.

## Decision
- **Every control shows the minimum** needed to act: what it is, what it costs, the one number that
  matters.
- **Everything else sits behind a `details ›` link** that opens one shared details panel (closed
  by a click or Esc). Formulas, breakdowns, contributors, history and analytics live there.
- New information goes behind `details ›` by default; it earns a place on the main screen only if
  most players need it to make the next decision (e.g. warnings that something is about to be lost).
- Command-line/AI players get the same split: `tf brief --short` by default, the full brief on
  request.

## First uses
- Issue cards: `details ›` → your progress per turn and the formula, turns to finish alone, who is
  working on it, what finishing is worth.
- Overview: one quiet "Yesterday: …" line; `details ›` → everything about you yesterday, and the
  issues solved at the table.
