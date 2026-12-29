# Arming the Save control

2026-04-26 · [Technical history](../README.md)

## What changed

- Required BoundryMap Save touches to be armed by a touch start on the Save button before the touch end can persist boundaries.
- Added regression coverage for a map draw that starts on the map and releases over the Save overlay; the release now finalizes the drawn boundary instead of saving unexpectedly.
- Files touched:
  - `scripts/BoundryMap/main.lua`
  - `tests/lua/test_boundrymap.lua`

## Why

- Root cause or objective:
  - PR #70 review identified that an unarmed touch end over Save could intercept a normal map draw release near the lower-right overlay.
- Scope guardrails:
  - No docs, workflow, build-contract, or public API changes were needed for this script-local behavior fix.

## Validation

- `luac -p scripts/BoundryMap/main.lua`
  - result: pass
- `python -m pytest tests/test_boundrymap_widget.py -q`
  - result: pass (`3 passed`)
- `python tools/build.py --project BoundryMap --deploy`
  - result: pass; deployed to the configured X20RS Ethos simulator path
