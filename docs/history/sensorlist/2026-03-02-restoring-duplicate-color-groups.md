# Restoring duplicate color groups

2026-03-02 · [Technical history](../README.md) · #46

## What changed

- Reverted the Issue #9 conflict-severity behavior in `SensorList` so duplicate `Physical ID` rows return to simple color grouping.
- Preserved the separate Issue #17 long-press manual refresh feedback path while removing the severity-specific Lua test coverage.
- Updated SensorList docs to match the restored duplicate-highlighting behavior.
- Files touched:
  - `scripts/SensorList/main.lua`
  - `tests/lua/test_sensorlist.lua`
  - `scripts/SensorList/README.md`
  - `docs/SensorList/SENSORLIST_ARCHITECTURE.md`

## Why

- Root cause or objective:
  - Issue #46 reports that Issue #9 overcomplicated the widget by adding severity markers and two-level conflict cues that the user wants removed.
- Scope guardrails:
  - Kept Issue #17 refresh-feedback behavior intact and did not change sorting, scrolling, or sensor discovery behavior.

## Validation

- `luac -p scripts/SensorList/main.lua`
  - result: pass
- `python tools/build.py --project SensorList --dist`
  - result: pass (`dist/SensorList-0.1.1.zip`)
- `python -m pytest tests/test_sensorlist_widget.py -q`
  - result: pass (`6 passed`)
- `python -m pytest tests/test_docs_commands.py tests/test_docs_contracts.py -q`
  - result: pass (`89 passed, 14 skipped`)

## Follow-up

- Confirm on-device that the restored single-level duplicate color grouping is preferred in real telemetry layouts.
