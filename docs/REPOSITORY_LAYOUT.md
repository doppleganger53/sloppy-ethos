# Repository Layout Guide

This document explains the purpose of the top-level folders and key root files in `sloppy-ethos`.

## Top-Level Directories

### `scripts/`

- Source for Ethos Lua projects.
- Current active script directories are:
  - `scripts/SensorList/` (released)
  - `scripts/BoundryMap/` (released)
  - `scripts/SmartMapper/` (open/in progress, unreleased)
  - `scripts/SportIdRepair/` (open/in progress, unreleased)
  - `scripts/ethos_events/` (released)
- `Arduino FBus` is deferred work (issue [#84](https://github.com/doppleganger53/sloppy-ethos/issues/84))
  and does not currently have a checked-in script directory.
- Each script project contains a local `VERSION` file used for single-script dist artifact versioning.
- Script-owned tests live under `scripts/{ProjectName}/tests/` and are discovered from the repo root by pytest.

### `tools/`

- Build, packaging, and deployment tooling.
- Key scripts:
  - `tools/build.py`: canonical cross-platform build/deploy entrypoint.
  - [Release tools](RELEASE.md) for gate issues, public ZIPs and release notes.
  - `tools/deploy.config.example.json`: template for local simulator-path config.
  - `tools/config/stylua.toml`: Lua formatting configuration for StyLua workflows.
  - [WebSimulator harness](../tools/sim/harness/README.md) for runtime downloads, startup checks and GUI previews.
  - [Compatibility lab](../tools/sim/lab/README.md) for automated behavior checks, screenshots and firmware reports.

### `requirements/`

- Python dependency manifests used by contributor and CI workflows.
- Key file:
  - `requirements/dev.txt`: Python test dependencies.

### `tests/`

- Automated validation for repository tooling and documentation contracts. Script-owned widget tests live under the owning script folder.
- Key areas:
  - `tests/test_build_py.py`: behavior tests for `tools/build.py`.
  - `tests/test_docs_commands.py`: verifies documented commands remain valid/safely marked manual.
  - `tests/test_docs_contracts.py`: checks links, command targets and script download URLs.

### `scripts/{ProjectName}/tests/`

- Script-local pytest wrappers and Lua harnesses for widget behavior.
- Examples:
  - `scripts/SensorList/tests/test_sensorlist_widget.py`
  - `scripts/SensorList/tests/lua/test_sensorlist.lua`
  - `scripts/BoundryMap/tests/test_boundrymap_widget.py`
  - `scripts/BoundryMap/tests/lua/test_boundrymap.lua`

### `docs/`

- Contributor/developer-facing documentation.
- [Development](DEVELOPMENT.md), [first widget](FIRST_WIDGET.md) and [releases](RELEASE.md).
- [ETHOS runtime notes](EthosPlatform.md) and [SensorList behavior](SensorList.md).
- Ethos `26.1` baseline:
  [docs/ETHOS_26_1_COMPATIBILITY.md](ETHOS_26_1_COMPATIBILITY.md).
- Legacy [standalone Inspector reference](ETHOS_MODEL_INSPECTOR.md). New model work belongs in [RustyLogExplorer](https://github.com/doppleganger53/RustyLogExplorer).
- SensorList architecture reference: `docs/SensorList/SENSORLIST_ARCHITECTURE.md`.
- This file (`docs/REPOSITORY_LAYOUT.md`) documents repository structure and root artifacts.

### `deslopification/`

The [frozen archive](../deslopification/memory/README.md) and historical
prompts preserve earlier decisions. Use live issues and PRs for current work.

## Root Artifacts

- `README.md`: user-facing entrypoint with quick-start and collaboration links.
- `CONTRIBUTING.md`: contributor workflow and coding guidance.
- `AGENTS.md`: coding-agent operating instructions for this repository.
- `TODO.md`: early ideas. Check [GitHub Issues](https://github.com/doppleganger53/sloppy-ethos/issues) for current status.
- `VERSION`: repository version source of truth.
- `LICENSE`: project license (GPLv3).
- `requirements/dev.txt`: Python test dependencies.
- `.editorconfig`: repository-wide formatting defaults.
- `.gitignore`: ignored local artifacts (dist output, local config, caches, virtualenv, etc.).
- `tools/config/stylua.toml`: Lua formatting configuration.
