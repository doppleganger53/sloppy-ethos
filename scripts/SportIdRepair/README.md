# SportIdRepair

On-radio ETHOS `1.6.8` system tool (`S.Port ID Repair`) for inspecting telemetry sensor slots and repairing S.Port `Physical ID` and supported XACT `Application ID` values in place without breaking downstream timer, widget, logic-switch, or variable slot references.

## Why It Exists

In ETHOS `1.6.8`, the native Telemetry menu displays S.Port `Physical ID` and `Application ID` read-only (greyed out), and deleting/rediscovering a sensor loses its name, unit/range settings, and slot references. `SportIdRepair` updates the existing sensor record in place via `system.getSource({ category = CATEGORY_TELEMETRY_SENSOR, member = slot })` and marks `model.dirty()`.

## Supported Sensor & ID Rules

- **Target firmware:** ETHOS `1.6.8` (X20 Pro AW FCC verified in WebSimulator; `26.x+` validation is deferred).
- **Sensor variants:**
  - `S.Port`: `Physical ID` is editable in `00`–`1B` (`0`–`27`).
  - `S.Port` XACT (`6800`–`680F`) with Sub-ID in `{0, 1, 2, 4, 5, 6}`: `Application ID` is editable in `6800`–`680F`.
  - Other `S.Port` Application IDs (for example `F108`, `0210`): `Application ID` is read-only; only `Physical ID` may be edited.
  - `DIY`, `Calculated`, and `CRSF` sensors: shown in the list as read-only (`Info`).
- **Conflict protection:** Checks all other `S.Port` slots for duplicate `(module, band, subId, physId, appId)` keys and prompts for explicit confirmation (`Apply Anyway` vs `Cancel`) before saving a duplicate key.
- **First-release scope:** Covers in-place ID repair only. Creating new S.Port sensors (`model.createSensor()`) and group/servo-bank batch remap UI remain follow-up work outside this first release.

## Build & Install

Package the installable ZIP with:

```powershell
python tools/build.py --project SportIdRepair --dist
```

Install the generated `dist/SportIdRepair-0.1.0.zip` onto the radio or Ethos Suite under `/scripts/SportIdRepair/`.

## On-Radio Workflow

1. Open **System Tools** -> **S.Port ID Repair**.
2. Review the enumerated telemetry sensors (`#slot name`, variant, module/band/sub-ID, and current `Phys/App` hex IDs).
3. Tap **Edit** on an `S.Port` sensor (or **Info** on read-only `DIY` / `Calculated` / `CRSF` sensors).
4. Adjust **Physical ID (00-1B)** and, for supported XACT sensors, **Application ID**.
5. Check the live **Status** line, then tap **Apply** (confirming the **Duplicate S.Port Key** dialog only if an intentional duplicate is required).

## Verification Status

### Verified on Headless ETHOS 1.6.8 WebSimulator (`X20PROAW-FCC`, `a6b30b5e`, format `0.1.37`)

The source checkout includes eight synthetic models under `scripts/SportIdRepair/tests/fixtures/`.
The [original fixture manifest](https://github.com/doppleganger53/sloppy-ethos/blob/8272e8129a6848305845c37584cde3f63ed8ac7e/model-inspector/fixtures/manifest.json)
records how the simulator generated them. The install ZIP excludes these test files.

- Direct system tool launch on a 96-sensor model (`xact-matrix.bin`) succeeds without Lua instruction-limit errors.
- Mixed-variant enumeration accurately separates `S.Port`, `DIY`, and `Calculated` slots (`mixed-telemetry-before.bin`, `calculated-consumption.bin`).
- In-place repair of `throttle-before.bin` slots `0..3` (`6803` -> `6802`) matches `throttle-after.bin` byte-for-byte apart from header CRC (`14..16`) and the runtime counter byte (`607..608`).
- In-place repair of `layout-references.bin` slot `1` (`04/6802` -> `05/6803`) modifies only the 2 ID bytes (`421..423`), header CRC (`14..16`), and runtime counter (`546..547`), and survives reload into a fresh 1.6.8 simulator boot while keeping Timer 0's `startCondition()` bound to slot `1`.
- Duplicate-key conflict check blocks unconfirmed duplicates (`id-conflict.bin`) and commits only when explicitly confirmed.
- Bounds and read-only guards accept `00`–`1B`, reject `1C`, and reject Application ID edits on non-XACT sensors (`sensor-variants.bin`).

### Pending Physical Hardware Verification

Physical-radio verification on real hardware has **not** been executed yet. Before promoting `SportIdRepair` for field use, run the following check on a **copied model** on an **X20 Pro AW FCC** running **ETHOS 1.6.8**:

1. Edit a single S.Port sensor's `Physical ID` or XACT `Application ID` in `S.Port ID Repair` and tap **Apply**.
2. Power-cycle the radio and confirm the repaired ID persists on disk.
3. Confirm live S.Port telemetry resumes from the physical sensor/servo.
4. Confirm a downstream timer, widget, logic-switch, or variable reference to that slot continues working.

## Validation Commands

```powershell
luac -p scripts/SportIdRepair/main.lua
stylua --check --config-path tools/config/stylua.toml scripts/SportIdRepair/main.lua
python -m pytest scripts/SportIdRepair/tests -q
python tools/build.py --project SportIdRepair --dist
```
