# Ignoring local map files

2026-04-27 · [Technical history](../README.md)

## What changed

- Moved the BoundryMap local map ignore rule from the root `.gitignore` to a script-local `scripts/BoundryMap/.gitignore`.
- Changed the rule to `/maps/**` so nested map folders and files remain local-only.
- Ran an index removal pass for `scripts/BoundryMap/maps` while leaving local files on disk.
- Files touched:
  - `.gitignore`
  - `scripts/BoundryMap/.gitignore`

## Why

- Root cause or objective:
  - Keep private BoundryMap map assets governed by the script directory that owns them, while ensuring generated map subfolders and files are ignored.
- Scope guardrails:
  - No build packaging behavior or Lua runtime behavior changed.

## Validation

- `git check-ignore -v scripts/BoundryMap/maps/<site>/<site>.bmp scripts/BoundryMap/maps/<site>/<site>.json scripts/BoundryMap/maps/<site>/<site>_z16_metadata.txt`
  - result: pass; all checked nested map files ignored by `scripts/BoundryMap/.gitignore:1:/maps/**`.
- `git ls-files scripts/BoundryMap/maps`
  - result: pass; no tracked files remain under `scripts/BoundryMap/maps`.
