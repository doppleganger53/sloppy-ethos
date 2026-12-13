# ETHOS compatibility lab

Run the scripts on FrSky WebSimulators and see which checks passed on each
radio and firmware combination. Every run writes an offline HTML report,
a Markdown table and machine-readable JSON.

## Run it

From the repository root, use Python 3.12 and Node.js 24 as in CI. With your
Python environment active, try one case first.

```powershell
python -m pip install -r requirements/dev.txt
python -m tools.sim.lab --project SensorList --target X20RS-FCC@26.1.2
```

Open the printed `index.html` path. Select **Pass** or **Fail** in the matrix
to see individual observations, the simulator log and full-size images.
For SensorList, expect an empty model, then a long press that discovers
`LabVolt`, a 5 V reading, a tap that sorts by name and an update to 6 V.

```powershell
python -m tools.sim.lab
python -m tools.sim.lab --offline --project SensorList
python -m tools.sim.lab --latest
```

- The default matrix uses X20RS-FCC and X20PROAW-FCC, each on 1.6.6,
  1.6.8, 26.1.2 and 26.2.1. Repeat `--project` or `--target` to
  narrow the run. An explicit target accepts a numeric release tag.
- The [harness](../harness/README.md) downloads missing WebSimulator ZIPs
  from [FrSky releases](https://github.com/FrSkyRC/ETHOS-Feedback-Community/releases)
  and caches them under `tools/sim/radios/`. Use `--offline` to refuse downloads.
- Reports go in a new folder under `tools/sim/runs/`. Use `--output` to name
  a new directory. Reduce parallelism with `--jobs 1` on slower machines.
- Exit 0 means every selected case passed. Exit 1 means at least one case
  needs attention. Invalid options or an existing output directory return 2.

## What the lab exercises

| Script | Observations |
| --- | --- |
| SensorList | Empty state, long-press discovery, live readings and header sorting. 1.6 uses a native DIY sensor. 26.x receives S.Port frames through the simulator. |
| BoundryMap | On a generated grid, select Draw, drag and save. Check the displayed line count and the endpoints in the saved JSON. Save also commits a pending draft when 1.6 omits the drag release. |
| SmartMapper | Check the API inventory, the saved probe report and tap-to-refresh. This covers the probe on this branch. |
| SportIdRepair | Create one S.Port sensor, check the form count and press Refresh. The separate [repair tests](../../../scripts/SportIdRepair/tests/) exercise edits. |
| ethos_events | Check the idle log, toggle throttling, observe touch codes and the displayed drag, then verify the simulator's SA switch change through a native source. |

Each case boots in a separate Node process with a fresh in-memory model.
The [runner](runner.py) uses the repository's install manifest logic on a
temporary copy. It excludes local maps, compiled Lua, docs and tests. The
[probe](probe.lua) observes registration, text draws and events. It registers
widgets normally and hosts their callbacks in a system tool so no configured
home screen is needed. It supplies the saved Display Value or grid setting
to the widget's own read callback. The tool window differs from a home-screen
zone. Check the actual widget picker, receiver and physical radio separately.
No Suite profile, deployment config or personal model is needed.

The screenshots are the tool content from the simulator's RGB565 canvas.
SmartMapper's clock and transient object addresses are normalized for
display only. Original values remain in its log. A **Pass** means the
behavior checks and every compared pixel matched. It covers only the
scenarios above. Text measurements for unaligned `lcd.drawText` calls can
flag clipping or overlap. Inspect the colored overlay before drawing a
conclusion. Font boxes include padding, and native form fields and aligned
draws have no such overlay. The initial captures include long SmartMapper
lines that run offscreen.

## Investigate a result

- **Fail** means an assertion, Lua execution or image comparison failed.
  Look for the first different expected and actual values. A visual diff
  marks changed pixels in pink. Reproduce with the exact target and project.
- **Review** means a baseline is missing. Inspect the captured PNG and
  ensure the expected behavior is visible. A run never approves its own output.
- **Error** means the lab could not finish a test. Check the log, package
  availability, runtime identity and Node installation. Workers have a
  30-second deadline. A changed firmware menu can require updating the
  coordinates in [worker.cjs](worker.cjs).

## CI and firmware monitoring

The [workflow](../../../.github/workflows/ethos-compatibility.yml) runs the
pinned matrix for relevant pull requests and pushes to main. The run summary
contains the compatibility table. Download and extract
`ethos-compatibility-report` for the HTML, logs, images and `<report>/results.json`.
Only the report directory is uploaded. The workflow has read-only repository
permissions.

Each Monday at 08:17 UTC, and on manual runs with **latest** selected,
the lab queries the 50 most recent upstream releases, excluding drafts,
prereleases and nonnumeric tags. It checks the highest stable version and
newer patches in tracked firmware lines as well as newer releases beyond
the current pins. Each radio uses its closest reviewed version at or below
the candidate as the visual reference. The report identifies cross-version
comparisons. Failed discovery and missing packages surface as errors.
Scheduled checks do not change pins or baselines.

## Add a case or approve a change

1. Each project with an entry point such as `scripts/SensorList/main.lua` needs a matching function in
   [scenarios.cjs](scenarios.cjs). Add native fixtures to the probe or
   runner as needed. Check an observable result after each interaction and
   name at least one stable capture. For widgets, extend the widget host
   selection and supply any saved settings.
2. Run the case twice on the intended target. Review the scripts, checks and
   screenshots before accepting a new baseline. Use synthetic data throughout.
3. Copy only the approved `<project>/<radio>/<version>/<capture>/actual.png`
   from the report to
   `tools/sim/lab/baselines/<project>/<radio>/<version>/<capture>.png`.
   For a new firmware pin, review all projects and add the target to
   [PINNED](__main__.py). Keep the old references for other targets.
4. Rerun the pinned matrix and `python -m pytest -q`. The offline tests
   also inject two faults into temporary SensorList copies when X20RS-FCC
   1.6.6 and Node are available. One changes text and one shifts pixels.

The initial references were captured from the scripts in this repository
using FrSky's [1.6.6](https://github.com/FrSkyRC/ETHOS-Feedback-Community/releases/tag/1.6.6),
[1.6.8](https://github.com/FrSkyRC/ETHOS-Feedback-Community/releases/tag/1.6.8),
[26.1.2](https://github.com/FrSkyRC/ETHOS-Feedback-Community/releases/tag/26.1.2)
and [26.2.1](https://github.com/FrSkyRC/ETHOS-Feedback-Community/releases/tag/26.2.1)
WebSimulator packages. The matching `lua-doc.zip` files document
`model.createSensor` and source methods. The X20 navigation sequence
follows the repository's [1.6.8 system tool test](../../../scripts/SportIdRepair/tests/websim_1_6_8.cjs).
