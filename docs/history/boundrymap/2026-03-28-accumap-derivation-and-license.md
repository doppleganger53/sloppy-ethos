# AccuMap derivation and license

2026-03-28 · [Technical history](../README.md)

## What changed

- Added `scripts/BoundryMap/LICENSE` with MIT terms and an attribution note for the AccuMap-derived BoundryMap script.
- Files touched:
  - `scripts/BoundryMap/LICENSE`

## Why

- Root cause or objective:
  - BoundryMap was derived from `referenceProjects/Ethos-GPS-AccuMap`, so the script package needed an explicit license file that preserved the upstream MIT notice and attribution.
- Scope guardrails:
  - Did not change the script behavior, packaging logic, or repository-wide licensing.

## Validation

- `Get-Content scripts/BoundryMap/LICENSE`
  - result: pass; confirmed MIT terms plus AccuMap-derived attribution note
