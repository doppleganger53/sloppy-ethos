# Changelog

All notable changes to this project are documented in this file.

## [Unreleased]

## [SensorList v1.0.2] - 2026-12-13

### Fixed

- SensorList now finishes scanning an empty model and displays `No sensors configured.` instead of staying on `Scanning sensors...`.
- After you remove the last sensor, long-press the widget to rescan and clear the old rows.

### Verification

- Tested empty models, sensor discovery, live value updates and sorting on the X20RS-FCC and X20PROAW-FCC WebSimulators with ETHOS 1.6.6, 1.6.8, 26.1.2 and 26.2.1.
- Lua regression tests cover rescanning after sensor removal. Physical radio behavior has not been retested for this patch.

### Installation

Download `SensorList-1.0.2.zip`, import it into ETHOS Suite and sync the script to your radio.

## [1.1.0] - 2026-12-12

### Added

- Added the ETHOS compatibility lab for all five scripts on X20RS-FCC and
  X20PROAW-FCC across ETHOS 1.6.6, 1.6.8, 26.1.2 and 26.2.1. Run
  `python -m tools.sim.lab` to compare behavior and screenshots in isolated
  WebSimulators and review layout warnings, logs and pixel differences.
- Added GitHub Actions reports for relevant pull requests and main branch
  changes, plus weekly checks for new stable firmware.

### Fixed

- SensorList 1.0.2 finishes discovery on empty models and clears stale rows
  after the last sensor is removed and the list is refreshed.

## [BoundryMap v0.2.0] - 2026-07-17

### Added

- Introduced the first public installable release of `BoundryMap`, including GPS
  map display, learned home and aircraft positions, optional coordinates and
  2D/3D distance, touch-driven boundary drawing and deletion, per-map boundary
  sidecars, diagnostics, and configurable visual, audio, and haptic warnings.
- Added an optional selectable speed source and 1-to-10-second predictive
  boundary warning. Existing configurations retain the previous behavior when
  prediction is off.

### Changed

- Promoted the BoundryMap script artifact from development version `0.1.8` to
  public minor version `0.2.0` after the Issue #102 documentation and Ethos
  1.6.6 validation gate was completed.
- Kept live 3D distance text separate from the retained 2D ground-distance
  recovery text shown when GPS becomes stale.
- Kept the repository version at `1.0.3`; this entry tracks only the
  BoundryMap script artifact.

### Fixed

- Updated BoundryMap's reusable latitude/longitude query tables whenever the
  configured GPS source changes, including alternating widget instances,
  restored settings, and cleared sources.
- Stabilized touch controls for the Ethos 1.6.6 WebSimulator's end-only and
  duplicate touch-event sequences.

### Compatibility

- Validated the packaged script on Ethos 1.6.6 WebSimulator targets
  `X20RS-FCC` and `X20PROAW-FCC`.
- Ethos 26.1 compatibility work remains tracked in Issues #78, #79, and #80;
  this release does not claim Ethos 26.1 support.
- Built the public artifact from tracked repository content so private/local
  flying-site maps and generated boundary sidecars are not included.

### Testing

- `luac -p scripts/BoundryMap/main.lua`
- `python -m pytest scripts/BoundryMap/tests -q`
- `python -m pytest tests/test_docs_commands.py tests/test_docs_contracts.py tests/test_memory_catalog_sync.py -q`
- `python -m pytest -q`
- `python tools/sim/harness/run.py headless --suite tools/sim/harness/suites/BoundryMap-X20RS-FCC-1.6.6.json --no-download --timeout-ms 20000`
- `python tools/sim/harness/run.py headless --suite tools/sim/harness/suites/BoundryMap-X20PROAW-FCC-1.6.6.json --no-download --timeout-ms 20000`
- `python tools/build.py --project BoundryMap --dist`

## [SensorList v1.0.1] - 2026-03-09

### Changed

- Released the `SensorList` script artifact at `1.0.1`, anchored on Issue #14, adding an optional persisted `Display Value` column while preserving the default four-column layout when the option is disabled.
- Included the Issue #58 stabilization fix so visible value updates no longer use the unsafe `wakeup()` full-refresh path and instead refresh only the displayed row values without rebuilding the full sensor list.
- Issue #32 manual validation gate was already closed before release publication.
- Repository version remains `1.0.3`; this entry tracks the script-scoped release only.

### Testing

- `luac -p scripts/SensorList/main.lua`
- `python -m pytest tests/test_sensorlist_widget.py -q`
- `python -m pytest tests/test_docs_commands.py tests/test_docs_contracts.py -q`
- `python tools/build.py --project SensorList --dist`

## [1.0.3] - 2026-03-02

### Changed

- Narrowed the repo release asset policy so future repository releases attach only the consolidated bundle `dist/sloppy-ethos_scripts.zip`, not the individual script ZIP assets.

### Testing

- `python -m pytest tests/test_docs_commands.py tests/test_docs_contracts.py -q`
- `python tools/build.py --project SensorList --project ethos_events --dist`

## [1.0.2] - 2026-03-02

### Changed

- Documented Issue #42 repo release deliverables so GitHub repo releases explicitly include `dist/sloppy-ethos_scripts.zip` alongside single-script ZIP assets, including the build step `python tools/build.py --project SensorList --project ethos_events --dist`.
- Added `tools/write_release_notes.py` so repo and script releases can publish markdown release bodies from `CHANGELOG.md` via `--notes-file` instead of inline escaped note strings.
- Clarified that future script-scoped release-prep branches use `release/{ProjectName}-v{VERSION}` while repo releases continue to use `release/v{VERSION}`.

### Testing

- `python -m pytest tests/test_docs_commands.py tests/test_docs_contracts.py -q`
- `python -m pytest tests/test_build_py.py -q`

## [SensorList v1.0.0] - 2026-03-02

### Changed

- Released the `SensorList` script artifact at `1.0.0` by closing the remaining script release gate issues and promoting the `SensorList` package version from `0.1.1` to `1.0.0`.
- Captured the completed SensorList release scope:
  - Issue #8 sortable headers
  - Issue #9 conflict severity and refresh behavior
  - Issue #17 long-press refresh feedback stabilization
  - Issue #48 SubId display and conflict criteria improvements
  - Issue #32 manual validation gate closed
- Repository version remains `1.0.1`; this entry tracks the script-scoped release only.

### Testing

- `python tools/build.py --project SensorList --dist`
- `luac -p scripts/SensorList/main.lua`
- `python -m pytest tests/test_sensorlist_widget.py -q`
- `python -m pytest tests/test_docs_commands.py tests/test_docs_contracts.py -q`

## [1.0.1] - 2026-02-27

### Changed

- Closed Issue #39 with a clearer repo release-scope workflow and clarified that the release-conflating script gates are not blockers for repo-only work.
- Marked `v1.0.0` as a bad release and documented that `v1.0.1` supersedes it without touching script artifacts (`scripts/SensorList/VERSION` and `scripts/ethos_events/VERSION` remain at `0.1.1`).

### Testing

- `python -m pytest tests/test_docs_commands.py tests/test_docs_contracts.py -q`
- `python -m pytest tests/test_build_py.py -q`

## [1.0.0] - 2026-02-27

### Changed

- Root repository version bumped to `1.0.0` to close the Issue #16 memory/catalog milestone while leaving the `scripts/SensorList/VERSION` and `scripts/ethos_events/VERSION` artifacts at `0.1.1`.
- Documented the completed memory/catalog automation and focus taxonomy updates, plus the decision record from Issue #22 confirming that `tools/build.py` remains the canonical build/deploy workflow.

### Testing

- `python -m pytest tests/test_docs_commands.py tests/test_docs_contracts.py -q`
- `python -m pytest tests/test_build_py.py -q`

## [0.3.0] - 2026-02-26

### Changed

- Adopted a main-only branch strategy:
  - `main` is the only long-lived branch.
  - short-lived issue branch conventions are now explicit (`feature/`, `fix/`, `docs/`, `chore/`).
  - release-prep branches now use `release/v{VERSION}`.
- Updated repository workflow and contributor docs for the new branching/release model:
  - `AGENTS.md`
  - `docs/DEVELOPMENT.md`
  - `CONTRIBUTING.md`
  - `README.md`
- Updated issue/release prompt templates and open issue prompt defaults to align with `main` as the default target branch.
- Clarified release/version policy:
  - root `VERSION` is bumped on release branches.
  - script `VERSION` files remain independent and are bumped only when script artifacts/behavior change.
  - optional `-rc.N` prerelease usage is defined for release branch stabilization.

## [0.1.1] - 2026-02-23

### Added

- New `ethos_events` utility integration:
  - `src/scripts/ethos_events/main.lua` entrypoint and local wrapper files.
  - Deployable system-tool script path support via `src/scripts/tools/ethos_events.lua`.
  - Shared library export in `src/scripts/lib/ethos_events.lua`.
  - Ethos-compatible tool icon assets.
- New event tracer documentation in `src/scripts/ethos_events/README.md`.

### Changed

- `SensorList` touch handling now uses the verified Ethos touch event
  contract (`EVT_TOUCH` values `16640/16642/16641`).
- `SensorList` refresh behavior is manual-first:
  - refresh on widget create.
  - refresh on long-press interaction.
  - no periodic refresh polling in `wakeup()`.
- Documentation and docs-command tests updated for the new `ethos_events` commands and paths.

### Fixed

- Added fallback long-press detection on touch end when native
  `EVT_TOUCH_LONG` is unavailable.
- Resized and aligned the `ethos_events` icon to avoid Ethos loader failures.

## [0.1.0] - 2026-02-21

### Added

- Initial public release of `SensorList`.
- Fullscreen Ethos widget for sensor listing with sortable inspection workflow.
- Build and deploy tooling for simulator and install ZIP packaging.
