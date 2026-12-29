# Working in sloppy-ethos

This repository owns ETHOS Lua scripts and widgets in `scripts/`, the builder
`tools/build.py` and the WebSimulator harness and compatibility lab in `tools/sim/`.
The standalone `model-inspector/` is retiring under [#164](https://github.com/doppleganger53/sloppy-ethos/issues/164).
Route new ETHOS decoder, Model Explorer and telemetry log work to
[RustyLogExplorer](https://github.com/doppleganger53/RustyLogExplorer).

## Start with the task

| Task | Start here |
| --- | --- |
| Turn a pilot's idea into a widget | [First widget](docs/FIRST_WIDGET.md) and [ETHOS runtime notes](docs/EthosPlatform.md) |
| Change SensorList | [Behavior and checks](docs/SensorList.md) |
| Build, test or deploy | [Development](docs/DEVELOPMENT.md) and the affected script's README |
| Prepare a script or bundle | [Versioning and release](docs/RELEASE.md) |

Check the Git root and working tree. Read the live issue and linked PR when
available. Use a working branch or worktree and preserve unrelated edits.
Don't commit directly to `main` unless explicitly requested. Keep work local
until authorized to push, open a PR, merge, tag or publish.

Store private maps in `scripts/BoundryMap/assets/maps/`. Keep these maps,
`tools/deploy.config.json`, local paths and personal model backups out of Git
and public artifacts. Treat sibling checkouts as read-only references.
Check licenses and credit reused material.

## Validation Matrix

Combine applicable rows. Run `python -m pytest -q` for broad changes.

| Work | Required evidence |
| --- | --- |
| Guidance or docs | Follow changed instructions and run the [documentation checks](docs/DEVELOPMENT.md#running-the-python-tests). |
| ETHOS Lua | Run `luac -p` and `stylua --check --config-path tools/config/stylua.toml` on each changed file, then script-local tests. Verify changed behavior with a [preview](tools/sim/harness/README.md) (`tools/sim/harness/run.py`) or the [lab](tools/sim/lab/README.md) (`python -m tools.sim.lab`). |
| New script PR | Add a [lab scenario and reviewed synthetic baselines](tools/sim/lab/README.md#add-a-case-or-approve-a-change) for every pinned target. |
| Legacy Inspector maintenance | Preserve originals and unsupported fields. Run [fixture tests](model-inspector/README.md#build-and-verify-from-source). For Windows UI or packaging changes, also build the ZIP and run both packaged smoke checks. |
| Build, simulator or workflow tools | Test affected operations, including refused writes and successful cases on disposable data. |
| Packaging or release | Inspect the ZIP, e.g. after `python tools/build.py --project SensorList --dist`. For public artifacts follow the [release runbook](docs/RELEASE.md). |

For pilot ideas, establish the desired behavior, radio and firmware. Verify APIs
against matching FrSky sources and release assets. Use isolated simulator state
unless asked to update a named installation. Give the pilot one check with an
expected result. Report the tested target, observations and gaps. Claim radio
behavior only from observations on that hardware and firmware.
