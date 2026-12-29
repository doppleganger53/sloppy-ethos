# Cleaning distribution files

2026-02-26 · [Technical history](../README.md)

## What changed

- Extended `python tools/build.py --clean` so it removes simulator deployments and clears the `dist/` (`--out-dir`) output directory.
- Documented the new cleanup behavior in `README.md`, `docs/DEVELOPMENT.md`, and `tools/build_help.txt`.
- Added `clean_dist_dir` coverage and main-flow expectations in `tests/test_build_py.py`.

## Validation

- `python -m pytest tests/test_build_py.py -q`
