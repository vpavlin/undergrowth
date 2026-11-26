# ADR-0019: Basecamp desktop only — no Android client

- **Status:** Accepted
- **Date:** 2026-11-26

## Context
The Logos app charter (rule 1) asks every app to ship Basecamp desktop and Android together. This game is a daily-turn strategy game played from Basecamp; the owner decided to focus on Basecamp only.

## Decision
Ship only the Basecamp app: a Rust core module (engine, crypto, chain and transport wiring) and a QML view. No React Native / Android work.

## Consequences
- An explicit, recorded exception to charter rule 1.
- The engine stays in Rust; if mobile is ever wanted, the same crate can be compiled for Android, so nothing here closes that door.
