# Simulator paths and default selection

2026-02-24 · [Technical history](../README.md)

## What changed

Refactored simulator-path configuration to a single contract: `ETHOS_SIM_PATHS` array only.

Behavior changes in `tools/build.py`:

- Removed `ETHOS_SIM_PATH` fallback handling from config resolution.
- Removed environment override dependency for simulator path resolution.
- `ETHOS_SIM_PATHS` now must be a JSON array of entries:
  - required keys: `radio`, `path`
  - optional key: `default` (boolean)
- `--sim-radio <MODEL>` resolves the path for that radio entry.
- When `--sim-radio` is omitted, build script now requires exactly one entry with `"default": true`.
- Added validation for:
  - missing `ETHOS_SIM_PATHS`
  - wrong container type
  - malformed entries
  - duplicate radios
  - invalid `default` type
  - multiple defaults

Config/docs updates:

- `tools/deploy.config.example.json`
  - switched to `ETHOS_SIM_PATHS` array-only example
  - marks `X20RS` as default
- `tools/build_help.txt`, `README.md`, `docs/DEVELOPMENT.md`, and `scripts/SensorList/README.md`
  - updated to document the new array-only schema and default-selection behavior

## Validation

- `python -m pytest tests/test_build_py.py -q`
  - result: `49 passed`
- `python -m pytest tests/test_docs_commands.py tests/test_docs_contracts.py -q`
  - result: `61 passed, 10 skipped`
- `python -m pytest -q`
  - result: `116 passed, 10 skipped`
