# ADR-0002: Build on the Logos stack as a Basecamp app

- **Status:** Accepted
- **Date:** 2026-11-26

## Context
The game is about building a parallel society. The Logos stack is built for exactly that: private-by-default messaging, storage and blockchain, delivered through Basecamp, a local-first app launcher.

## Decision
- The game client is a **Basecamp app**: a QML UI plus a Logos module.
- On-chain logic lives in **LEZ programs** (Logos Execution Zone).
- Private communication uses **Logos Messaging**; archived game state uses **Logos Storage**.

## Consequences
- The game doubles as a showcase for the stack; theme and technology reinforce each other.
- We depend on the maturity of Basecamp, LEZ and their APIs (currently testnet). APIs must be validated against current releases before implementation.
- No conventional game server; coordination must be designed around the stack (see ADR-0005, ADR-0006, ADR-0007).
