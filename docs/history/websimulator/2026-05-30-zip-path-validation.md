# ZIP path validation

2026-05-30 · [Technical history](../README.md)

## What changed

- Added regression coverage in `tests/test_sim_harness.py` for unsafe
  WebSimulator archive members in `safe_extract_zip()`.
- The test covers parent-directory traversal and absolute-path member names,
  asserting the extractor raises a structured `HarnessError` before writing
  files outside the runtime extraction root.

## Why

- A post-merge critical review of PR #94 confirmed the runtime extractor guard
  exists, but flagged the missing regression coverage as a security-sensitive
  follow-up.

## Validation

- `python -m pytest tests/test_sim_harness.py -q`
  - result: pass (`27 passed`)
