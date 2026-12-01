# Session notes 2026-12-01 — egui desktop delivery

- Artifact: `session`
- Scope: `repo`
- Concern: `implementation`

## What changed

The Windows ZIP uses egui for both comparison and sensor management. The first iteration opened a second window for group operations. After pilot feedback, **Manage sensors** moved into the comparison session. Bulk ID changes, drafts, pasted sensors and reviewed deletions now share one staged preview and verified-copy export. The comparator retains the matched current field so a repair can follow a sensor whose slot changed between backups.

## Why

The pilot selected egui after the [framework evaluation](../../../../../model-inspector/docs/usability-146/README.md) and requested the same interface for advanced tools. Keeping the same model and selection context avoids saving an intermediate copy just to manage sensors.

## Validation and follow-up

The [packaged QA report](../../../../../model-inspector/docs/usability-147/README.md) records the exercise on synthetic fixtures, the baseline screenshots and the pilot checks still open. Issue #142 owns folder discovery and can pass the earlier and current files to the normal desktop entry point.
