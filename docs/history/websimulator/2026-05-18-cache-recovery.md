# Cache recovery

2026-05-18 · [Technical history](../README.md)

## What changed

- Updated `tools/sim/harness/run.py` so cached WebSimulator runtimes return
  before any GitHub release lookup.
- Converted corrupted or truncated simulator ZIPs into structured
  `download_failure` harness errors and removed the invalid archive from the
  local cache.
- Added regression coverage in `tests/test_sim_harness.py` for the cached
  runtime short-circuit and bad ZIP handling paths.

## Why

- Cached simulator runs should stay offline once the runtime is already
  present locally.
- Invalid archives should fail as machine-readable harness errors instead of a
  traceback.

## Validation

- `python -m pytest tests/test_sim_harness.py -q`
  - result: pass (`21 passed`)
- `python -m pytest tests/test_build_py.py -q`
  - result: pass (`70 passed`)
