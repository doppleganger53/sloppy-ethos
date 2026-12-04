# Session Notes 2026-12-04 - Issue #142 ETHOS ZIP Model History

## Note Placement

- Artifact: `session`
- Scope: `ethos-platform`
- Concern: `implementation`

## What changed

- The shared scanner accepts dated loose backups and ZIPs. It scans loose files only under `radio/models/` and recognizes model members under `models/` or `radio/models/` in ZIPs. It recognizes both Suite timestamp spellings and reopens selected members directly into memory for comparisons.
- X20RS `0.1.37` (board `0x1581`) is read-only. A stock 1.6.8 X20RS FCC save verified three band records for internal RF module type 12. See [model format evidence](../../../../../model-inspector/FORMAT.md#x20rs-read-only-comparison).

## Why

- Issue #142 needs the desktop and CLI to compare backups in their original archives. Retaining archive/member identity lets both entry points use the same scanner and decoder.

## Validation

- The CLI decoded changes from adjacent real ZIPs in both X20RS and X20 Pro AW libraries. The checks verified hashes of sampled archives and size and modification time for the scanned archive sets.
- The official ETHOS 1.6.8 X20RS FCC WebSimulator independently loaded and resaved three sampled X20RS models in memory. Two preserved their settings payload and one normalized it.

## Follow-up

- Extend decoder coverage using verified firmware fixtures for the RF, mix, timer and sensor variants reported as opaque in pilot archives. Older binary versions remain unsupported.

The current-state index already points to the model Inspector documentation.
