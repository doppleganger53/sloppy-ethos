# sloppy-ethos

## Goal

`<human>`

What started as a simple experiment to play around with agentic AI coding for a little utility widget has morphed itself into an idea to start a community repo with a few main goals:

- Make some handy Ethos utilities
- Help those unfamiliar with lua to create useful scripts for themselves and others
- Spend more time flying than coding

So, if you're here to just grab a widget, script, or be amused by the slop - by all means enjoy yourself!

If you want to play around with finding repeatable, low-maintenance ways to efficiently generate decent scripts / utilities to make our RC hobbist lives easier, PRs are welcome :)

`</human>`

**[Make your first widget](docs/FIRST_WIDGET.md)** · **[Download an existing script](#download-latest-script-releases)**

**[Check radio and firmware compatibility](tools/sim/lab/README.md)** ·
View the matrix in the **ETHOS compatibility lab** run summary under Actions.
The downloadable report includes screenshots, expected and actual readings,
layout warnings and simulator logs.

Ethos Lua script workspace. Current active script directories include
`SensorList`, `BoundryMap`, `SmartMapper`, `SportIdRepair`, and `ethos_events`.

For desktop telemetry logs and model backups, [download RustyLogExplorer](https://github.com/doppleganger53/RustyLogExplorer/releases/latest)
and open **Models**. The standalone ETHOS Model Inspector has retired.
See the [migration guide](docs/ETHOS_MODEL_INSPECTOR.md) for historical
downloads, command-line tools and graph export.

## Script Inventory and 26.1 Compatibility Status

- `SensorList` (released): active and tracked in the published release list.
- `BoundryMap` (released): active and tracked in the published release list;
  release `0.2.0` is validated on Ethos 1.6.6.
- `SmartMapper` (unreleased): `main` includes the [API probe](scripts/SmartMapper/README.md).
  [PR #98](https://github.com/doppleganger53/sloppy-ethos/pull/98) proposes the mapping widget for [#45](https://github.com/doppleganger53/sloppy-ethos/issues/45).
- `SportIdRepair` (in progress): ETHOS `1.6.8` on-radio S.Port ID repair system tool for issue [#139](https://github.com/doppleganger53/sloppy-ethos/issues/139),
  verified on WebSimulator `1.6.8`, pending physical hardware check and not yet part of the published script release list.
- `ethos_events` (released): active utility script with a published release asset.
- `Arduino FBus` (deferred): feasibility remains unresolved under issue
  [#84](https://github.com/doppleganger53/sloppy-ethos/issues/84), with no checked-in script release target yet.

For contributor-facing compatibility context, see
[docs/ETHOS_26_1_COMPATIBILITY.md](docs/ETHOS_26_1_COMPATIBILITY.md) and
issue [#87](https://github.com/doppleganger53/sloppy-ethos/issues/87).

## Download Latest Script Releases

This section tracks currently published single-script GitHub release assets.
Unreleased scripts may exist under `scripts/` without appearing here yet.

- [Download SensorList (v1.0.2)](https://github.com/doppleganger53/sloppy-ethos/releases/download/SensorList-v1.0.2/SensorList-1.0.2.zip)
- [Download BoundryMap (v0.2.0)](https://github.com/doppleganger53/sloppy-ethos/releases/download/BoundryMap-v0.2.0/BoundryMap-0.2.0.zip)
- [Download ethos_events (v0.1.0)](https://github.com/doppleganger53/sloppy-ethos/releases/download/ethos_events-v0.1.0/ethos_events-0.1.0.zip)

SmartMapper is intentionally absent from this section until its first release
artifact is published.

## Quick Start

- Build an install ZIP from the repository folder:

```powershell
python tools/build.py --project SensorList --dist
python tools/build.py --project BoundryMap --dist
python tools/build.py --project SensorList --project ethos_events --dist
python tools/build.py --help
```

- To install, import the generated ZIP in ETHOS Suite and sync to your radio.
- Packaging leaves Suite and the radio alone. Before updating a named Suite
  installation, read the [deployment and cleanup warnings](docs/DEVELOPMENT.md#configuring-simulator-path).
  BoundryMap `--deploy` can erase existing maps and saved boundaries.
- Single-script package version is read from `scripts/{ProjectName}/VERSION`; ZIP name format is `dist/{ProjectName}-{version}.zip`.
- Multi-script dist bundles are an explicit naming exception and use the unversioned ZIP name: `dist/sloppy-ethos_scripts.zip`.
- Projects can optionally declare extra installable files or generic asset groups in a project-local build manifest; those files are packaged into the ZIP root and are also deployed/cleaned alongside `scripts/{ProjectName}`.
- BoundryMap map assets are local-only because flying-site maps can reveal private locations. Put private maps under `scripts/BoundryMap/assets/maps/`; [scripts/BoundryMap/build.json](scripts/BoundryMap/build.json) defines the asset globs and script-local destinations for map images and metadata.
- Root `VERSION` remains the repository version source of truth.

- Download and run the automated Ethos WebSimulator harness:

```powershell
python tools/sim/harness/run.py download --radio X20RS-FCC --ethos-version latest-26.1
$scratch = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
python tools/sim/harness/run.py headless --suite tools/sim/harness/suites/SensorList-X20RS-FCC.json --persist-dir "$scratch"
```

- The [WebSimulator harness](tools/sim/harness/README.md) also opens an isolated GUI.
  Read `persistDir` in its result to see where the scripts were staged.
- For behavior and screenshot checks across both X20 models, install the
  [lab prerequisites](tools/sim/lab/README.md#run-it) and run `python -m tools.sim.lab`.
- Use headless harness runs as the repeatable simulator layer between script-local Lua/pytest tests and manual Ethos Suite or physical-radio checks.

## Development

- [Make your first widget](docs/FIRST_WIDGET.md) with a coding assistant.
- [Set up your tools and run checks](docs/DEVELOPMENT.md) for Lua, Python,
  the simulator or packaging. See the [validation matrix](AGENTS.md#validation-matrix)
  to choose checks for a change.
- Look up [ETHOS runtime notes](docs/EthosPlatform.md), [SensorList behavior](docs/SensorList.md),
  [SensorList architecture](docs/SensorList/SENSORLIST_ARCHITECTURE.md) or the
  [repository layout](docs/REPOSITORY_LAYOUT.md).

## Releases

See the [release runbook](docs/RELEASE.md) for script and bundle versions,
public ZIP preparation and publication. Find published notes and assets in
[GitHub Releases](https://github.com/doppleganger53/sloppy-ethos/releases).

## Collaboration

- [Suggest an idea, report a radio test, or share an implementation](CONTRIBUTING.md#ways-to-contribute).
- See the [code of conduct](CODE_OF_CONDUCT.md) and [security policy](SECURITY.md).
- Track current work in [GitHub Issues](https://github.com/doppleganger53/sloppy-ethos/issues)
  and [pull requests](https://github.com/doppleganger53/sloppy-ethos/pulls).

## Troubleshooting

- `Required command 'luac' not found on PATH.`:
  install Lua tooling and verify `luac` resolves in your shell.
- `Simulator path not configured.`:
  configure `ETHOS_SIM_PATHS` in `tools/deploy.config.json` and set one default entry.
- For permission errors or stale simulator behavior, follow the
  [Suite troubleshooting steps](docs/DEVELOPMENT.md#configuring-simulator-path)
  before retrying deployment.
- WebSimulator harness reports `missing_runtime`:
  run `python tools/sim/harness/run.py download --radio X20RS-FCC --ethos-version latest-26.1`, then retry the headless command.

## Roadmap

### sloppy-ethos

- Track [SmartMapper](https://github.com/doppleganger53/sloppy-ethos/issues/45) for function assignments and unused switches.
- optimize agentic and human workflows in the repo

### SensorList

- Allow defining acceptable conflicts (for example, multiple values per device such as receivers or servos).

Roadmap implementation work is currently tracked in the following enhancement issues:

- [#10](https://github.com/doppleganger53/sloppy-ethos/issues/10) Acceptable conflict definition model.
