# Developing ETHOS scripts

Work from the repository root. Start with the [validation matrix](../AGENTS.md#validation-matrix),
the affected script's README and [ETHOS runtime notes](EthosPlatform.md).
For versions, public ZIPs and publication see [Release](RELEASE.md).

## Prerequisites

- Use Python 3.9+ for the builder. CI uses Python 3.11 for tests and 3.12
  for the compatibility lab. Use Node.js 24 for the WebSimulator.
- Put Lua (`lua` and `luac`) and StyLua on PATH for Lua changes.
- Install the test dependencies in your Python environment with
  `python -m pip install -r requirements/dev.txt`.

## Working on a change

Read the live issue, comments and linked PR if one exists. Check the PR's head
repository and branch before resuming work, especially for forks. Use Git
history for previous decisions. Keep fixes and their tests together and update
instructions affected by the change.

Use a short-lived branch targeting `main`. A focused change can go straight to
a PR. Use an issue for triage, decisions or multi-PR work. Squash routine changes
and use a merge commit for release preparation or when history matters.

Keep reference checkouts read-only unless asked to update them. Before adapting
material, verify its license and record the source, revision and attribution.
Use [RustyLogExplorer](https://github.com/doppleganger53/RustyLogExplorer)
for telemetry logs, Model Explorer and new ETHOS decoder work. The
[standalone Inspector guide](../model-inspector/README.md) covers maintenance
during [retirement](https://github.com/doppleganger53/sloppy-ethos/issues/164).

## Core commands

Check each changed Lua file separately. For example, to check SportIdRepair
without rewriting it, run both commands from the repository root.

```powershell
luac -p scripts/SportIdRepair/main.lua
stylua --check --config-path tools/config/stylua.toml scripts/SportIdRepair/main.lua
```

Build a personal ZIP with one or more projects. Run `python tools/build.py --help`
for the complete option list.

```powershell
python tools/build.py --project SensorList --dist
python tools/build.py --project SensorList --project ethos_events --dist
```

## Running the Python tests

- Run all tooling and script tests with `python -m pytest -q`.
- For SensorList alone, run `python -m pytest scripts/SensorList/tests -q`.
  Keep its pytest wrappers and Lua fixtures in the script's own tests directory.
- For guidance changes, run
  `python -m pytest tests/test_docs_commands.py tests/test_docs_contracts.py -q`.
  Review manual examples without deploying, publishing or changing live data.
- For tools, select the relevant modules in [tests](../tests/). For example,
  run `python -m pytest tests/test_build_py.py tests/test_public_zip.py -q`
  when changing packaging. Test both success and refusal paths.

## Automated WebSimulator checks

Use the [harness](../tools/sim/harness/README.md) for startup or an interactive
preview. It stages projects in a new run directory by default. Give each
explicit `--persist-dir` a fresh, empty path. The `latest-26.1` alias prefers
a cached runtime. Use the harness's `download` command to refresh it.

```powershell
python tools/sim/harness/run.py headless --suite tools/sim/harness/suites/SensorList-X20RS-FCC.json
python -m tools.sim.lab --project SensorList --target X20RS-FCC@26.1.2
```

The first command checks startup. The second checks behavior and screenshots
for one target. Run `python -m tools.sim.lab` for the full [lab matrix](../tools/sim/lab/README.md).
Use the [26.1 baseline](ETHOS_26_1_COMPATIBILITY.md) for version-specific
evidence and the [SensorList guide](SensorList.md) for script-specific checks.
Keep cached runtimes, logs, screenshots and generated reports local.

## Configuring simulator path

Only for a requested update to a named ETHOS Suite profile, copy
`tools/deploy.config.example.json` to the ignored `tools/deploy.config.json`.
Set `ETHOS_SIM_PATHS` to an array of entries with `radio` and `path`.
Without `--sim-radio` the builder needs exactly one entry with `"default": true`.

Verify the destination in the config file first. The command
`python tools/build.py --project SensorList --deploy --sim-radio X20RS`
installs files directly. **`--clean` removes installed files and build
outputs.** Neither operation is needed for the WebSimulator. For stale Suite
behavior, check for cached compiled Lua and reset ETHOS Info between runs.

## Packaging behavior

[The builder](../tools/build.py) parses Lua with `luac -p`. A single project
uses its own VERSION file (or a local `--version` override) and produces
`dist/{ProjectName}-{version}.zip`. Repeated `--project` options produce
`dist/sloppy-ethos_scripts.zip`. Use `--out-dir` for a different destination.

A project manifest can declare explicit `radioFiles` and discover `assets`
with globs. ZIPs, deployment and cleanup use their radio-relative destinations.
[BoundryMap's manifest](../scripts/BoundryMap/build.json) picks up optional
private flying-site maps from `scripts/BoundryMap/assets/maps/`. Never share a
personal build that includes these files. Use [public ZIP preparation](RELEASE.md#prepare-a-public-zip)
for releases.

## Lua coverage in VS Code

Install Coverage Gutters. Run `luarocks install luacov` and
`luarocks install luacov-reporter-lcov`. Run
`lua -lluacov scripts/SensorList/tests/lua/test_sensorlist.lua` followed by
`luacov -r lcov`. The workspace reads reports in `coverage/lua/`.

See the [build tooling decision](decisions/ISSUE-022-doit-migration-evaluation.md)
for the choice of `tools/build.py`.
