# Overlay readability

2026-06-24 · [Technical history](../README.md) · #67

## What changed

- Added shadowed overlay text to BoundryMap status, warning, coordinates, stale distance, and normal distance readouts.
- Added compact placement logic so overlay text avoids the Draw/Delete/Save control stack when narrow widget sizes would otherwise collide.
- Guarded right-align detection so runtimes without a `RIGHT` global do not treat unflagged overlay text as right-aligned.
- Bumped `scripts/BoundryMap/VERSION` to `0.1.7` for the installable behavior change.
- Extended BoundryMap Lua regression coverage for shadow draw calls, normal placement, compact placement, missing-`RIGHT` compact placement, and existing touch/save behavior.

## Validation

- `luac -p scripts/BoundryMap/main.lua`
  - result: pass
- `python -m pytest scripts/BoundryMap/tests -q`
  - result: pass (`3 passed`)
- `python tools/build.py --project BoundryMap --deploy`
  - result: pass; deployed to the configured X20RS simulator path
- PR #101 review follow-up:
  - `luac -p scripts/BoundryMap/main.lua`
    - result: pass
  - `python -m pytest scripts/BoundryMap/tests -q`
    - result: pass (`3 passed`)
