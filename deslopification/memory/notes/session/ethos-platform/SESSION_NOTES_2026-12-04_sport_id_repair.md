# Session Notes 2026-12-04 - SportIdRepair ETHOS 1.6.8 Implementation

## Note Placement

- Artifact: `session`
- Scope: `ethos-platform`
- Concern: `implementation`
- Store this file under:
  - `deslopification/memory/notes/{artifact}/{scope}/`

## What changed

- Implemented `SportIdRepair` (`S.Port ID Repair`) as a standalone ETHOS `1.6.8` system tool (`scripts/SportIdRepair/main.lua`, `scripts/SportIdRepair/VERSION`, `scripts/SportIdRepair/sport_id_repair.png`, `scripts/SportIdRepair/README.md`) for issue `#139`.
- Added local Lua unit tests (`scripts/SportIdRepair/tests/lua/test_sport_id_repair.lua`), headless ETHOS `1.6.8` WebSimulator integration tests (`scripts/SportIdRepair/tests/websim_1_6_8.cjs`), pytest wrapper (`scripts/SportIdRepair/tests/test_sport_id_repair.py`), and simulator suite manifest (`tools/sim/harness/suites/SportIdRepair-X20PROAW-FCC-1.6.8.json`).
- Updated `README.md` and `docs/REPOSITORY_LAYOUT.md` to inventory `SportIdRepair` as in-progress/unreleased.
- Files touched:
  - `scripts/SportIdRepair/main.lua`
  - `scripts/SportIdRepair/VERSION`
  - `scripts/SportIdRepair/sport_id_repair.png`
  - `scripts/SportIdRepair/README.md`
  - `scripts/SportIdRepair/tests/lua/test_sport_id_repair.lua`
  - `scripts/SportIdRepair/tests/websim_1_6_8.cjs`
  - `scripts/SportIdRepair/tests/test_sport_id_repair.py`
  - `tools/sim/harness/suites/SportIdRepair-X20PROAW-FCC-1.6.8.json`
  - `README.md`
  - `docs/REPOSITORY_LAYOUT.md`

## Why

- Root cause or objective:
  - ETHOS `1.6.8` displays S.Port `Physical ID` and `Application ID` read-only in the native Telemetry menu, while `system.getSource({category = CATEGORY_TELEMETRY_SENSOR, member = n})` exposes `:physId(v)` and `:appId(v)` setters plus `model.dirty()` to repair IDs in place without losing slot references.
  - Probing `X20PROAW-FCC` ETHOS `1.6.8` (`a6b30b5e`) showed:
    - Sensor sources have no `:type()` method; variants are classified via `subId`/`physId`/`appId`/`crsfId`.
    - Raw `:physId(0x1C)` and non-XACT `:appId()` setters are not bounds-checked by firmware Lua bindings, so `SportIdRepair` enforces `00`–`1B` and XACT `6800`–`680F` (Sub-IDs `{0,1,2,4,5,6}`) in Lua.
    - Per-field closure + double `pcall` overhead hit `Max instructions count reached` on 96-sensor models (`xact-matrix.bin`); consolidating normal reads into a single `pcall` per sensor slot keeps 96-sensor enumeration and `form` rendering clean.
- Scope guardrails:
  - Excluded follow-up items outside the first release (`model.createSensor()` UI and group/servo-bank batch ID remap UI).

## Validation run(s)

- `node scripts/SportIdRepair/tests/websim_1_6_8.cjs`
  - result: pass on `1.6.8 (a6b30b5e)` across all 5 cases (`variant_enumeration_mixed_calc_96_xact`, `throttle_before_to_after_byte_parity`, `layout_references_preservation_and_reload`, `duplicate_key_conflict_block_and_confirm`, `physical_bounds_and_non_xact_readonly`).

## Follow-up items

- Physical-radio verification on an **X20 Pro AW FCC** running **ETHOS 1.6.8**: on a copied model, repair a single S.Port sensor ID, power-cycle the radio, confirm persistence on disk, confirm live S.Port telemetry resumes, and verify a downstream slot reference still works before promoting for field use.
- ETHOS `26.x+` compatibility check remains deferred until `1.6.8` hardware verification is complete.

## Current-State Index

- Retrieval pointer in `CURRENT_STATE.md` updated: no
- If `no`, reason: existing `CATALOG.md` and `scripts/SportIdRepair/README.md` pointers cover this script scope.
