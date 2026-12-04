# Session notes 2026-12-01 — Windows Inspector UI choice

- Artifact: `session`
- Scope: `repo`
- Concern: `implementation`

## What changed

The [issue #146 study](../../../../../model-inspector/docs/usability-146/README.md) selects egui/eframe for desktop delivery. It preserves the packaged NWG walkthrough, the runnable egui comparison prototype, measurements and the migration work for #147.

## Why

The initial recommendation favored NWG for its existing repair and smoke coverage. After reviewing egui, the pilot preferred its appearance and found navigation and data examination easier. The selected design retains the prototype's labelled values and compact layout, with the packaged native workflow providing a reference for repair and dependency behavior.

## Validation

The study records the fixture pair, window settings, screenshots, keyboard and UI Automation results, and the distinction between automated observation and pilot testing.

## Follow-up

Issue #142 owns finding and ordering backups. Issue #147 owns the packaged egui comparison-to-repair flow, AccessKit support for result navigation, and checks against the existing workflows. The [current-state index](../../../CURRENT_STATE.md) links to the decision.
