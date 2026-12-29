# Timeout logs

2026-05-30 · [Technical history](../README.md)

## What changed

- Updated `tools/sim/harness/run.py` so timeout and runner log writes normalize
  captured subprocess output to text before writing `websim.stdout.txt` and
  `websim.stderr.txt`.
- Added regression coverage in `tests/test_sim_harness.py` for
  `subprocess.TimeoutExpired` carrying byte-valued stdout and stderr.

## Why

- Python can expose timeout-captured stdout and stderr as bytes even when the
  subprocess was launched with `text=True`.
- The harness timeout path must preserve partial runner logs and return the
  structured `timeout` result instead of failing with a `TypeError`.

## Validation

- `python -m pytest tests/test_sim_harness.py -q`
  - result: pass (`22 passed`)
- `python -m pytest tests/test_build_py.py -q`
  - result: pass (`70 passed`)
