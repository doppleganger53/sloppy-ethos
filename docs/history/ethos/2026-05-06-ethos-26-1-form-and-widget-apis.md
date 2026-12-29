# ETHOS 26.1 form and widget APIs

2026-05-06 · [Technical history](../README.md) · #77

## What changed

- Expanded `docs/ETHOS_26_1_COMPATIBILITY.md` with an API surface matrix that
  ties Ethos `26.1` widget, tool, task, source, form, and touch APIs to the
  current repo scripts and smoke targets.
- Aligned `scripts/BoundryMap/tests/lua/test_boundrymap.lua` with the checked
  `26.1` form surface by adding `addSourceField` support and removing the
  non-observed `addBooleanField` stub.
- Extended docs contract coverage so the matrix and smoke targets stay
  enforced.
- Files touched:
  - `docs/ETHOS_26_1_COMPATIBILITY.md`
  - `scripts/BoundryMap/tests/lua/test_boundrymap.lua`
  - `tests/test_docs_contracts.py`

## Why

- Root cause or objective:
  - Issue `#77` needed a concrete matrix tying Ethos `26.1` surfaces to repo
    scripts and smoke targets so the local stubs stop drifting silently.
- Scope guardrails:
  - Kept runtime behavior changes out of scope; this change only updated docs,
    tests, and local stubs.

## Validation

- `python -m pytest tests/test_docs_commands.py tests/test_docs_contracts.py -q`
  - result: pass (`161 passed, 18 skipped`)
- `python -m pytest scripts/SensorList/tests scripts/BoundryMap/tests -q`
  - result: pass (`9 passed`)
