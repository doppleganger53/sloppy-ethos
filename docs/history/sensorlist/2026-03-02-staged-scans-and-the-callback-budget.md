# Staged scans and the callback budget

2026-03-02 · [Technical history](../README.md) · #48

## What changed

- Reworked SensorList `system.getSource()` discovery into a staged scan model so category probing stays cheap and large known categories expand over later `wakeup()` ticks.
- Adjusted manual long-press refresh to queue a fresh staged scan instead of forcing a full inline rescan in the touch callback.
- Updated SensorList docs to describe background expansion and the queued long-press refresh behavior.
- Files touched:
  - `scripts/SensorList/main.lua`
  - `scripts/SensorList/README.md`
  - `docs/SensorList/SENSORLIST_ARCHITECTURE.md`

## Why

- Root cause or objective:
  - Issue #48 passed feature verification, but large sensor lists and long-press refreshes were still tripping the Ethos callback instruction budget on device.
- Scope guardrails:
  - Preserved the final SubID display/sort/conflict behavior while changing only the internal discovery and refresh scheduling strategy.

## Validation

- `luac -p scripts/SensorList/main.lua`
  - result: pass
- `python -m pytest tests/test_sensorlist_widget.py -q`
  - result: pass (`6 passed`)
- `python -m pytest tests/test_docs_commands.py tests/test_docs_contracts.py -q`
  - result: pass

## Follow-up

- Manual verification on the physical radio confirmed normal rendering; monitor whether staged refresh remains responsive with very large telemetry configurations.
