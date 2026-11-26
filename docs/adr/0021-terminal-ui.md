# ADR-0021: Terminal-style UI, hand-rolled in plain QtQuick

- **Status:** Accepted
- **Date:** 2026-11-26

## Context
The owner asked for a distinct look: black background, vibrant contrasting colours for dividers and text, terminal-like but with good UX flow and clear controls; clickable, with keyboard shortcuts; cool art where appropriate. The Logos skills recommend the Logos design system for views, mainly so apps look native and so a view only uses components the host bundles.

## Decision
- The view (`modules/undergrowth/Main.qml`) is **pure QML with no backend**, using only `QtQuick`, `QtQuick.Controls` (one `TextField`) and `QtQuick.Layouts` — no design-system types, so nothing can fail to load on an older host.
- A small in-file theme (`pal`): black, neon green / cyan / magenta / amber / red / violet, one monospace font; each Concord house has its own colour.
- Components are tiny inline ones (`T`, `Btn`, `Meter`, `Panel`, `Rule`). Every text item is `Text.PlainText` (checked with the skills' `qml-plaintext.py --check`).
- Every screen is clickable and has keyboard shortcuts (1–6 screens, E end day (twice), P/G/L/X quick orders, arrows/j/k, T/R/C on regions, +/−/Del on orders); any click gives the game keyboard focus.
- Art is ASCII/box-drawing: the title scene, the four house sigils, the Daily Chronicle masthead, and a mycelium "growth" piece that grows with Accord progress.
- All core calls are asynchronous (`callModuleAsync`), single-flight polling of `snapshot()`, every action reports success or the core's error.

## Consequences
- A deliberate departure from the design-system recommendation; the app looks like itself, not like Basecamp.
- Theme lives in one place, easy to tweak.
