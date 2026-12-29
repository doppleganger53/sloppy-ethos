# Shared simulator storage experiment

2026-05-18 · [Technical history](../README.md)

This experiment used a shared profile. The [current harness](../../../tools/sim/harness/README.md) defaults to isolated storage.

## What changed

- Updated `tools/sim/harness/run.py` so headless and GUI WebSimulator modes
  stage projects into the Ethos Suite persist directory for the selected
  runtime version and radio:
  - `{Ethos Suite data}/.simulator/{EthosVersion}/persist/{Radio}`
- Added `--persist-dir` for nonstandard simulator persist roots.
- Kept per-run logs and generated GUI wrapper files under `tools/sim/runs/`.
- Removed the best-effort headless `_stop()` call after reload/settle because
  the shared-persist smoke reached shutdown and then hung inside that runtime
  export before structured JSON could be emitted.
- Updated focused harness coverage and docs for the shared-persist behavior.

## Why

- The harness should exercise the same simulator state that Ethos Suite uses
  instead of creating an isolated per-run persist tree.
- The staging path no longer deletes the persist root; it overlays the selected
  project files through the existing `tools/build.py` install-spec helpers.

## Validation

- `python -m pytest tests/test_sim_harness.py -q`
  - result: pass (`18 passed`)
- `python tools/sim/harness/run.py headless --project SensorList --radio X20RS-FCC --ethos-version 26.1.0-RC2 --no-download --run-dir tools/sim/runs/shared-persist-headless-validation --timeout-ms 12000`
  - result: timeout after `12000 ms` using the local Suite profile
- `python tools/sim/harness/run.py headless --project SensorList --radio X20RS-FCC --ethos-version 26.1.0-RC2 --no-download --run-dir tools/sim/runs/shared-persist-headless-validation-retry --timeout-ms 30000`
  - result: timeout after `30000 ms`; stderr showed the runner reached `stopping simulator`
- `python tools/sim/harness/run.py headless --project SensorList --radio X20RS-FCC --ethos-version 26.1.0-RC2 --no-download --run-dir tools/sim/runs/shared-persist-headless-validation-final --timeout-ms 30000`
  - result: pass (`status=success`, `started=true`, `reloaded=true`, shared Ethos Suite `persistDir`)
