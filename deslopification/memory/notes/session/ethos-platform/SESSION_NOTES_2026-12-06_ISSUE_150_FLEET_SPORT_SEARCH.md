# Session Notes 2026-12-06 - Issue #150 Fleet S.Port Sensor ID Discovery

## Note Placement

- Artifact: `session`
- Scope: `ethos-platform`
- Concern: `implementation`
- Store this file under:
  - `deslopification/memory/notes/session/ethos-platform/`

## What changed

- Extracted shared read-only model/ZIP discovery helpers from `timeline.rs` into `model-inspector/crates/ethos-model/src/discovery.rs` (`open_model_source`, `open_zip_model`, `scan_zip_models`, `is_zip_model_name`, `is_radio_models_dir`, `relative_source_label`) and updated `timeline.rs` to reuse them without changing existing timeline behavior.
- Added `model-inspector/crates/ethos-model/src/fleet.rs` (`FleetIndex`, `SportFilter`, `FleetSearchReport`, `FleetModelSummary`, `MatchedModel`, `FleetSensor`, `UnreadableEntry`, `UnreadableKind`, plus shared ID/route parsers) to scan loose `.bin` models, `radio/models/` backup trees (skipping `radio/radio.bin` and `scripts/`), and backup ZIPs (skipping scripts-only archives) read-only and partition matched models/slots, unaffected models, and unreadable/unsupported files.
- Added `ethos-model fleet-find` (`--physical-id`, `--application-id`, optional `--module`, `--band`, `--routing`, `--sub-id`, `--json`) in `model-inspector/crates/ethos-model-cli/src/main.rs` and integration tests in `model-inspector/crates/ethos-model-cli/tests/workflow.rs`.
- Added the Windows desktop `Find S.Port ID…` modal in `model-inspector/crates/ethos-model-inspector/src/fleet_search.rs`, wired `Session::open_fleet_model` and archived read-only enforcement into `session.rs` and `desktop.rs`, extended `model-inspector/packaging/egui_smoke.py` (`fleet_search_workflow`), and documented both workflows in `model-inspector/README.md`.
- Files touched:
  - `model-inspector/crates/ethos-model/src/discovery.rs`
  - `model-inspector/crates/ethos-model/src/fleet.rs`
  - `model-inspector/crates/ethos-model/src/lib.rs`
  - `model-inspector/crates/ethos-model/src/timeline.rs`
  - `model-inspector/crates/ethos-model-cli/src/main.rs`
  - `model-inspector/crates/ethos-model-cli/tests/workflow.rs`
  - `model-inspector/crates/ethos-model-inspector/src/desktop.rs`
  - `model-inspector/crates/ethos-model-inspector/src/fleet_search.rs`
  - `model-inspector/crates/ethos-model-inspector/src/main.rs`
  - `model-inspector/crates/ethos-model-inspector/src/session.rs`
  - `model-inspector/packaging/egui_smoke.py`
  - `model-inspector/README.md`

## Why

- Root cause or objective:
  - Deliver Issue #150 (first part of #144): let pilots point the Model Inspector or CLI at a models folder, find every model and slot using an S.Port sensor identity with enough route/sub-ID/unit detail to distinguish similarly named sensors, inspect a matched model directly, and leave all input files untouched.
- Scope guardrails:
  - Read-only discovery only; fleet batch repairs and exclusive-output writing remain scoped to #144.

## Validation run(s)

- `cargo fmt --all -- --check` (from `model-inspector/`):
  - result: pass (exit 0)
- `cargo test --locked --workspace --all-targets` (from `model-inspector/`):
  - result: pass (`ethos-model`: 5 unit + 45 integration tests; `ethos-model-cli`: 9 workflow tests; `ethos-model-inspector`: 28 unit tests)
- `node --test simulator/runtime.test.cjs` (from `model-inspector/`):
  - result: pass (4 passed, 3 skipped with pinned simulator paths unset)
- `python -m unittest discover -s packaging -p test_prepare_release.py` (from `model-inspector/`):
  - result: pass (2 tests OK)
- `.\packaging\build.ps1` (from `model-inspector/` with `System.IO.Compression` loaded in PowerShell 5.1):
  - result: pass; produced `ethos-model-inspector-0.1.0-windows-x64.zip`
- Packaged non-UIA checks (`smoke.verify_bundled_evidence`, `smoke.check_build_paths`, and packaged `ethos-model.exe fleet-find --json` on a mixed folder):
  - result: pass (`matched=5, unaffected=2, unreadable=2`, inputs byte-identical)
- Local `packaging/egui_smoke.py` and `packaging/smoke.py`:
  - result: blocked locally because the Windows desktop session is locked (`GetForegroundWindow() == 0`, `GetCursorPos: Access is denied`); exercised by the PR's GitHub Actions `packaged-windows` job.
- `python -m pytest tests/test_docs_commands.py tests/test_docs_contracts.py -q`:
  - result: pass

## Follow-up items

- Reuse `ethos_model::fleet::{FleetIndex, SportFilter, FleetSearchReport}` in #144 when scoping fleet-wide S.Port ID repair previews and exclusive-output writes.
- Pilot check against real multi-model SD/backup folders (and physical radio verification for repaired outputs).

## Mixed-folder verification follow-up

- A folder containing `radio/models/` previously dropped loose models at the same level and in sibling directories. Fleet discovery now visits those models while limiting the recognized backup's `radio/` subtree to `radio/models/` and skipping its sibling `scripts/` directory.
- `scans_loose_models_alongside_a_radio_backup` reproduces the original omission and checks that all three matching sources are reported once, backup metadata is skipped, and fixture bytes stay unchanged.

## Current-State Index

- Retrieval pointer in `CURRENT_STATE.md` updated: no
- If `no`, reason: Existing Model Inspector architecture and desktop guide pointers in `CURRENT_STATE.md` already cover this surface.
