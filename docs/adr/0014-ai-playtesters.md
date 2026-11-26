# ADR-0014: Step mode and AI playtesters

- **Status:** Accepted
- **Date:** 2026-11-26

## Context
Naive rule-based bots exercise the rules but don't find real strategies, exploits or confusing rules. LLM agents can play like (unusual) humans and report back. Per ADR-0012, AI must stay outside the core rules and its cost must be explicit.

## Decision
- `ug-sim` gets a **step mode**: a world on disk, advanced one day at a time. External players use `brief` (text view), `say` (messages), `submit` (JSON orders), `wait`; non-external communities are bots. The day resolves when all external players have submitted, or on `advance`.
- The step-mode flow (brief → orders → wait for recalculation) intentionally mirrors the planned Basecamp flow, so the brief doubles as a prototype of the text-first UI.
- **AI playtesters** are LLM agents (currently Claude Sonnet subagents) given a persona and a community; each writes a playtest report at the end of the age. Playtests and reports live in `playtests/`.
- Playtests are run deliberately, small (≈3 agents, ≈30 days), and only after a balance pass with naive bots.

## Consequences
- Qualitative feedback on rules, briefing clarity and emergent diplomacy, before real players exist.
- Cost is per playtest and visible; nothing in the game depends on it.
- Fair play is by instruction only (agents could read raw files); acceptable for playtests, not a security model.
