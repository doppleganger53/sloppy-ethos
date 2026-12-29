# Latest firmware alias resolution

2026-05-30 · [Technical history](../README.md)

## What changed

- Updated `tools/sim/harness/run.py` so cached `latest-26.1` aliases are
  resolved from the local runtime cache before any GitHub release lookup.
- Kept `--no-download` fully offline: when no matching cached alias exists, the
  harness now reports structured `missing_runtime` without trying to resolve
  release metadata.
- Kept the explicit `download` command able to refresh a cached alias by
  resolving `latest-26.1` online unless `--no-download` is set.
- Updated harness/development docs to state that `latest-26.1` reuses a matching
  cached runtime before contacting GitHub.
- Added regression coverage in `tests/test_sim_harness.py` for both the cached
  latest-alias short circuit, the no-cache `--no-download` failure path, and
  the download-refresh path.

## Why

- The committed SensorList smoke suite uses `latest-26.1`, but cached offline
  smoke runs must not depend on GitHub once a concrete matching runtime such as
  `26.1.0-RC2` is present locally.
- This closes the critical branch-diff review finding from PR #94's subagent
  review iteration.

## Validation

- `python -m pytest tests/test_sim_harness.py -q`
  - result: pass (`25 passed`)
- `python -m pytest tests/test_build_py.py -q`
  - result: pass (`70 passed`)
- `python -m pytest tests/test_docs_commands.py tests/test_docs_contracts.py -q`
  - result: pass (`178 passed, 25 skipped`)
