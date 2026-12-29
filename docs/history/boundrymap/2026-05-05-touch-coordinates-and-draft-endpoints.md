# Touch coordinates and draft endpoints

2026-05-05 · [Technical history](../README.md) · #86

## What changed

- BoundryMap touch handling now normalizes Ethos raw touch Y coordinates into widget content space, activates Save on touch start without moving an active draft endpoint, and uses release slop only after a control touch starts.
- Files touched:
  - `scripts/BoundryMap/main.lua`
  - `scripts/BoundryMap/tests/lua/test_boundrymap.lua`

## Validation

- `luac -p scripts/BoundryMap/main.lua`
  - result: pass
- `python -m pytest scripts/BoundryMap/tests -q`
  - result: pass, `3 passed`
- `python tools/build.py --project BoundryMap --dist`
  - result: pass, packaged `dist/BoundryMap-0.1.6.zip`
- `python -m pytest -q`
  - result: pass, `253 passed, 16 skipped`
