# ethos_events icon resolution and color

2026-02-23 · [Technical history](../README.md)

## What changed

- Re-encoded `src/scripts/ethos_events/ethos_events.png` for radio compatibility:
  - target DPI metadata set to 72 (PNG stores this as pixels-per-meter; reads back as ~71.98 DPI due rounding)
  - color depth converted to 24-bit RGB (`Format24bppRgb`)
- Built distribution package for `ethos_events`:
  - `dist/ethos_events-0.1.1.zip`

## Validation

- `python tools/build.py --project ethos_events --dist`
  - result: Lua syntax check passed; ZIP packaged successfully.
- `python -m pytest -q`
  - result: `98 passed, 10 skipped`

## Follow-up

- Confirm icon rendering on physical radio after installing `dist/ethos_events-0.1.1.zip`.
