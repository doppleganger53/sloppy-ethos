# Refreshing visible values

2026-03-08 · [Technical history](../README.md)

## What changed

- Replaced the 5 Hz `wakeup()` full-refresh path with a cheaper visible-row value refresh that resolves live telemetry `source` handles and updates only value text on the existing rows.
- Limited the periodic value refresh path to visible widgets only; whole-list sensor discovery remains confined to initialization and the existing manual/deep refresh flows.
- Updated Lua regression coverage to prove the value-refresh path updates displayed values without rebuilding the sensor row list and stays idle while the widget is hidden.
- Files touched:
  - `scripts/SensorList/main.lua`
  - `tests/lua/test_sensorlist.lua`

## Why

- Root cause or objective:
  - The first Issue #58 implementation reused the full refresh pipeline during `wakeup()`, which exceeded the Ethos callback instruction budget and produced repeated `Max instructions count reached` runtime errors.
- Scope guardrails:
  - Did not change sort behavior, conflict grouping, or the explicit long-press full-rescan path.

## Validation

- `luac -p scripts/SensorList/main.lua`
  - result: pass
- `python -m pytest tests/test_sensorlist_widget.py -q`
  - result: pass (`6 passed`)
- Ethos Suite simulator verification after deploy
  - result: pass
- Physical X20RS verification
  - result: pass
