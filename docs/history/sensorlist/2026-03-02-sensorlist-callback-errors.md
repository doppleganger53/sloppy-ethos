# SensorList callback errors

2026-03-02 · [Technical history](../README.md) · #48

## What changed

- Added fail-soft runtime error handling around `SensorList` `create()`, `paint()`, manual refresh, and `event()` callbacks.
- Runtime faults now emit `SLERR ...` lines to serial via `print()` and store a short widget error message instead of leaving the widget silently blank.
- Added a minimal on-screen error banner path so the widget can attempt to render `SensorList error` and direct the user to the serial log.
- Added Lua regression coverage proving `create()` now returns a widget and logs an error when refresh crashes.
- Updated the SensorList architecture note to document the new error reporting path.
- Files touched:
  - `scripts/SensorList/main.lua`
  - `tests/lua/test_sensorlist.lua`
  - `docs/SensorList/SENSORLIST_ARCHITECTURE.md`

## Why

- Root cause or objective:
  - The radio still showed a blank widget after the accessor hardening, so the next required step was to surface the exact runtime fault on the physical device instead of failing silently.
- Scope guardrails:
  - Kept the existing Issue #48 behavior changes intact and limited logging to fault cases only, avoiding constant debug spam.

## Validation

- `luac -p scripts/SensorList/main.lua`
  - result: pass
- `python -m pytest tests/test_sensorlist_widget.py -q`
  - result: pass (`6 passed`)
- `python -m pytest tests/test_docs_commands.py tests/test_docs_contracts.py -q`
  - result: pass (`89 passed, 14 skipped`)

## Follow-up

- Deploy to the radio and capture the first `SLERR ...` serial line if the widget still fails to render.
