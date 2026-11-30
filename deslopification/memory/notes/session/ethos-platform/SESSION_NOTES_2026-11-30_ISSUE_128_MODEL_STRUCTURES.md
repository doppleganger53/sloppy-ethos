# Session Notes 2026-11-30 - Issue #128 ETHOS 0.1.37 Model Structure and Enum Decoding

## Note Placement

- Artifact: `session`
- Scope: `ethos-platform`
- Concern: `implementation`
- Store this file under:
  - `deslopification/memory/notes/session/ethos-platform/`

## What changed

- Decoded remaining ETHOS `0.1.37` X20 Pro AW FCC model structures, keyed collections, and enum labels across:
  - Source categories (`legacy.rs::Cursor::source`, categories `1, 8..=10, 12..=27, 29`).
  - Logic switches (`logic.rs`): all 15 keys (`1..=15`), `min_duration`/`max_duration` (`FixedPoint` tenths), `confirm_on`/`confirm_off` (`Off`/`On`), and trailing `check_interval` (`u8` tenths, positioned right after `negative` on `Delta` `7` and `|Delta|` `8`).
  - Special functions (`prefix.rs::functions`): all 11 ETHOS 1.6.8 keys (`0..=3, 5..=11`) and `enabled` (`Off`/`On`), including `Set failsafe`, `Play haptic`, `Write logs`, `Play text`, `Go to screen`, `Lock touchscreen`, `Load model`, and `Play vario`.
  - Telemetry sensors (`legacy.rs::read_telemetry`): `variant` enum (`S.Port`/`Calculated`/`DIY`), `display_unit` enum (`0..=45`), decoded DIY 8-byte key + `lost_delay`, and all 7 calculated sensor formulas (`0..=6`).
  - Free mixes (`prefix.rs::free_mix`): `operation` enum (`Add`/`Multiply`/`Replace`) and all 6 action keys (`0..=5`: `Curve`, `Weight`, `Differential`, `Offset`, `Slow`, `Trim`, reading `trim` source for `5`).
  - Subsystem enums: timers (`persistent`, `custom_stop`, typed `stored_value`), channels (`Custom`/`Default`), trims (`step` `0..=6`, `play_audio`), RF (`rf.module_types`, `bands[*].enabled`), and all 15 screen layouts (`0..=14`).
- Added `Field::is_opaque()` and `Field::is_unresolved_enum()` (`lib.rs`), explicit `[opaque]` / `[unresolved enum]` CLI tags (`ethos-model-cli/src/main.rs`), and `"Opaque"` / `"Unresolved enum"` Access column + help text (`ethos-model-desktop/src/session.rs`).
- Generated 28 firmware-verified fixtures in `model-editor/fixtures/` via `fixtures/structures.cjs` (wired into `cases.cjs`, `manifest.json`, and `packaging/build.ps1`), added `crates/ethos-model/tests/structures.rs`, updated `FORMAT.md` with the record-type coverage matrix, and added CLI/desktop tests.
- Files touched:
  - `model-editor/crates/ethos-model/src/{lib.rs,legacy.rs,logic.rs,prefix.rs,radio.rs,trims.rs,sections_after.rs,compare.rs,edit.rs,order.rs}`
  - `model-editor/crates/ethos-model-cli/{src/main.rs,tests/workflow.rs}`
  - `model-editor/crates/ethos-model-desktop/src/session.rs`
  - `model-editor/crates/ethos-model/tests/{radio.rs,structures.rs}`
  - `model-editor/fixtures/{structures.cjs,cases.cjs,manifest.json,*.bin}`
  - `model-editor/packaging/build.ps1`
  - `model-editor/FORMAT.md`

## Why

- Root cause or objective:
  - Implement GitHub issue #128 (Stage 5) by decoding the remaining `0.1.37` model structures, keyed variants, and enum labels while explicitly flagging opaque bytes and unresolved enums.
  - Simulator probes on ETHOS 1.6.8 + 26.2.0 also caught two layout facts: `Free mix` action `5` (`Trim`) stores a trailing trim source operand, and `Delta`/`|Delta|` logic switches persist `check_interval` between `negative` and `confirm_on`.
- Scope guardrails:
  - Stayed within X20 Pro AW FCC format `0.1.37`; new decoded structures remain read-only except where editing was already verified (full editing is tracked in #129).

## Validation run(s)

- `. .\.tmp_refs\binutils123\env.ps1; Set-Location model-editor; cargo fmt --all -- --check; cargo test --locked --workspace --all-targets`
  - result: passed (all 13 workspace test targets, 0 failures)
- `node fixtures/generate.cjs ... --case <28 cases>` and `node fixtures/verify-replay.cjs fixtures ... --partial`
  - result: passed (28/28 new fixtures verified against ETHOS 1.6.8, 26.1.2, and 26.2.0; replay check `34` files, `0` variations)
- `node --test simulator/runtime.test.cjs` (with `ETHOS_EDITOR_SIM_168`, `ETHOS_EDITOR_SIM_2612`, `ETHOS_EDITOR_SIM_2620`)
  - result: passed (`7` passed, `0` failed)
- `pwsh -NoProfile -Command "... .\packaging\build.ps1"` + `..\.tmp_refs\qa123\Scripts\python.exe packaging/smoke.py <extracted_dir> fixtures`
  - result: passed (release ZIP built and native Windows UI/CLI smoke checks passed)
- `uv run --with pytest python -m pytest tests/test_docs_commands.py tests/test_docs_contracts.py tests/test_memory_catalog_sync.py -q`
  - result: passed (`307 passed, 26 skipped`)
- `python tools/update_memory_catalog.py --check` and `git diff --check`
  - result: passed

## Follow-up items

- Enable editing for newly decoded fields in #129 where write/dependency rules are verified.
- Expand compatibility fixtures for additional boards and formats beyond X20 Pro AW FCC `0.1.37` separately.

## Current-State Index

- Retrieval pointer in `CURRENT_STATE.md` updated: no
- If `no`, reason: `CURRENT_STATE.md` already points to `docs/ETHOS_MODEL_EDITOR.md` and `model-editor/FORMAT.md`.
