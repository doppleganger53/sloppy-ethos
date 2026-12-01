# Session notes 2026-12-01 — egui desktop delivery

- Artifact: `session`
- Scope: `repo`
- Concern: `implementation`

## What changed

The Windows ZIP launches the egui Inspector for comparison, single-sensor ID repair, dependency browsing and validation of a saved copy. Advanced tools opens the existing sensor-management interface. Both use the Inspector session and codec. The comparator retains the matched field in the current file so a repair can follow a sensor whose slot changed between backups.

## Why

The pilot selected egui after the [framework evaluation](../../../../../model-inspector/docs/usability-146/README.md). Staging the migration keeps group editing and structural operations available during the transition.

## Validation and follow-up

The [packaged QA report](../../../../../model-inspector/docs/usability-147/README.md) records the exercise on synthetic fixtures, the baseline screenshots and the pilot checks still open. Issue #142 owns folder discovery and can pass the earlier and current files to the normal desktop entry point.
