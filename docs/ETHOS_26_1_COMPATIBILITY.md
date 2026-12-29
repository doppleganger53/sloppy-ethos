# Ethos 26.1 Compatibility Baseline

This document is the repository's working baseline for Ethos `26.1`
compatibility checks. It records the exact reference checkout, the simulator
targets to use for repeatable validation, and the currently known upgrade risks
across the repo.

## Reproduce the reference checkout

The [reference snapshot](https://github.com/FrSkyRC/ETHOS-Feedback-Community/tree/e9d7afb7519a24b72c9e333cc0cf6347337b9669/lua)
records the Lua examples used for this baseline. The `26.1` branch moves.
Use a fresh directory and the recorded commit to reproduce these observations
without changing any existing reference checkout.

```powershell
$revision = 'e9d7afb7519a24b72c9e333cc0cf6347337b9669'
$reference = Join-Path ([IO.Path]::GetTempPath()) ([guid]::NewGuid().ToString())
git init -q $reference
git -C $reference remote add origin https://github.com/FrSkyRC/ETHOS-Feedback-Community.git
git -C $reference fetch --depth=1 --filter=blob:none origin $revision
git -C $reference sparse-checkout set lua
git -C $reference switch --detach $revision
if ((git -C $reference rev-parse HEAD) -ne $revision) { throw 'Unexpected reference revision' }
Write-Output $reference
```

For a different firmware build, use that build's source revision and release
assets. Record both separately from this baseline.

## Release Assets

- The `26.1.0-RC1` GitHub release includes additional assets that are not part
  of the public repo checkout, including the
  [Lua documentation ZIP](https://github.com/FrSkyRC/ETHOS-Feedback-Community/releases/download/26.1.0-RC1/lua-doc.zip).
- For Ethos API compatibility work, check release assets in addition to the
  branch checkout whenever the repo examples do not expose a newly announced
  API.

## Validation Targets

- Reference API and example surface: the pinned checkout above.
- Simulator radios:
  `X20RS` primary, `X20S` secondary.
- Local simulator paths stay private in `tools/deploy.config.json`; only the
  radio keys belong in committed docs.
- Use the [isolated WebSimulator smoke](../tools/sim/harness/README.md) with
  the [SensorList X20RS-FCC suite](../tools/sim/harness/suites/SensorList-X20RS-FCC.json)
  or another supported target. A Suite deployment is a separate
  change to a named installation. See the [validation matrix](../AGENTS.md#validation-matrix).
- Treat simulator results as the default reproducible baseline, but require
  physical-radio confirmation for issues that depend on touch events, icon
  loading, or source-handle behavior that may diverge from the simulator.

## Observed 26.1 Reference Patterns

- Widget registration: `system.registerWidget(...)`
- System tools and background tasks:
  `system.registerSystemTool(...)`, `system.registerTask(...)`,
  `system.getMemoryUsage(...)`
- Form fields seen in reference examples:
  `form.addSensorField(...)`, `form.addSourceField(...)`,
  `form.addChoiceField(...)`, `form.addNumberField(...)`,
  `form.addTextButton(...)`, `form.addBitmapField(...)`,
  `form.addStaticText(...)`
  - `form.addBooleanField(...)` was not surfaced in the checked `26.1`
    examples, so keep it optional in local code and stubs.
- Bitmap loading patterns: `lcd.loadMask(...)`, `lcd.loadBitmap(...)`
- Sensor/source access patterns:
  `system.getSource(...)`, then `source:value(...)` or
  `source:stringValue(...)`
- The [SmartMapper probe results](https://github.com/doppleganger53/sloppy-ethos/issues/45#issuecomment-4413496187)
  confirmed that `system.getSources(categoryNumber)` accepts numeric categories
  in the ETHOS 26.1 simulator. Enumerating sources alone cannot establish which
  mixes and special functions use them.
- Touch constants and categories:
  `EVT_TOUCH*`, raw values `16640`, `16641`, `16642`
- Model surfaces confirmed during triage:
  `model.createMix(...)`, `model.name()`

## Compatibility Matrix

Run `python -m tools.sim.lab --target X20RS-FCC@26.1.2` for the current
[behavior and screenshot report](../tools/sim/lab/README.md). It covers
native sensor discovery, S.Port value updates, touch and switch inputs,
map drawing, the SmartMapper probe and the SportIdRepair form.

### API Surface Matrix

| Surface | Used by | 26.1 evidence | Smoke target | Notes |
| --- | --- | --- | --- | --- |
| `system.registerWidget` / widget callbacks | SensorList: yes; BoundryMap: yes; ethos_events: no; SmartMapper: no; FBus: no | `lua/templates/widget/main.lua`, `lua/examples/widget-rssi/main.lua`, `lua/examples/widget-sinus/main.lua` | `python -m pytest scripts/SensorList/tests -q`, isolated [SensorList X20RS-FCC suite](../tools/sim/harness/suites/SensorList-X20RS-FCC.json), `python -m pytest scripts/BoundryMap/tests -q` | callback set includes `create`, `configure`, `paint`, `wakeup`, `event`, `read`, `write`, `menu`, `persistent` |
| `system.registerSystemTool` / `lcd.loadMask` / `lcd.loadBitmap` | SensorList: no; BoundryMap: no; ethos_events: yes; SmartMapper: yes; FBus: no | `lua/tests/emergency-test/main.lua`, `lua/tests/latency-test/main.lua`, `lua/examples/bluetooth/main.lua`, `lua/examples/widget-lcddemo/main.lua` | `luac -p scripts/ethos_events/main.lua`, `python -m pytest scripts/SmartMapper/tests -q` | `ethos_events` probes events and touch logging; `SmartMapper` probes model and source APIs on `main` |
| `system.registerTask` / `system.getMemoryUsage` | SensorList: no; BoundryMap: no; ethos_events: no; SmartMapper: no; FBus: no | `lua/examples/task/main.lua`, `lua/examples/memstatus/main.lua` | reference-only until a task-based script lands | budget-sensitive helper APIs, no current local consumer |
| `system.getSource` / `system.getSources` / `system.getSensors` / `model.getSensors` | SensorList: yes; BoundryMap: yes; ethos_events: no; SmartMapper: yes; FBus: no | `lua/examples/widget-rssi/main.lua`, `lua/examples/widget-jet/main.lua`, `lua/examples/wizard/main.lua`; [verified numeric source enumeration](https://github.com/doppleganger53/sloppy-ethos/issues/45#issuecomment-4413496187) | `python -m pytest scripts/SensorList/tests -q`, `python -m pytest scripts/BoundryMap/tests -q`, `python -m pytest scripts/SmartMapper/tests -q` | `SensorList` also exercises method-vs-field drift; `BoundryMap` uses source-handle reads for GPS and altitude; `SmartMapper` records source enumeration behavior |
| `form.addSensorField` / `form.addSourceField` / `form.addChoiceField` / `form.addNumberField` / `form.addTextButton` / `form.addBitmapField` / `form.addStaticText` / `form.addBooleanField` | SensorList: yes; BoundryMap: yes; ethos_events: no; SmartMapper: no; FBus: no | `lua/examples/tool-form/main.lua`, `lua/examples/widget-jet/main.lua`, `lua/modules/crossfire/main.lua`, `lua/modules/elrs/main.lua` | `python -m pytest scripts/SensorList/tests -q`, `python -m pytest scripts/BoundryMap/tests -q` | BoundryMap verified the native Boolean control on X20RS-FCC 26.1.2. Its tests also exercise the Off/On choice fallback. |
| `EVT_TOUCH*` and raw touch values `16640`, `16641`, `16642` | SensorList: yes; BoundryMap: yes; ethos_events: yes; SmartMapper: no; FBus: no | `scripts/SensorList/main.lua`, `scripts/BoundryMap/main.lua`, `scripts/ethos_events/main.lua` | `python -m pytest scripts/SensorList/tests -q`, `python -m pytest scripts/BoundryMap/tests -q`, `luac -p scripts/ethos_events/main.lua` | local tests lock the raw-value mapping, while `ethos_events` remains the manual simulator probe |

### Workstream Matrix

| Area | Status | Current 26.1 risk | Validation target | Follow-up |
| --- | --- | --- | --- | --- |
| Shared Lua API stubs | Compatibility matrix established; the local stubs now track the 26.1 source-field surface and keep boolean fields optional. | Local Lua and Python test doubles can still drift on unexercised task and memory-budget APIs. | Extend repo tests and script-local harnesses before relying on the stubs for more compatibility work. | [#78](https://github.com/doppleganger53/sloppy-ethos/issues/78), [#79](https://github.com/doppleganger53/sloppy-ethos/issues/79), [#80](https://github.com/doppleganger53/sloppy-ethos/issues/80) |
| `SensorList` | Automated X20RS-FCC harness plus clean X20S-FCC 1.6.4 and 1.6.6 startup smokes completed | Existing defensive source discovery may still miss method-vs-field or table-vs-userdata drift on `26.1`; the prior X20S startup error did not reproduce after a clean current deploy. | Keep the X20RS-FCC suite as the repeatable baseline and rerun exact X20S-FCC versions when changing startup or source-discovery behavior. | [#82](https://github.com/doppleganger53/sloppy-ethos/issues/82) |
| `BoundryMap` | X20RS-FCC simulator verified | Native GPS option reads, saved toggles, sensor selectors, packaged maps, icons and sidecars were exercised on 26.1.2. The missing fifth sensor-field argument reproduced on 26.2.0. | See the [firmware verification record](history/boundrymap/2026-11-20-boundrymap-firmware-and-asset-checks.md) for the 1.6.8 and 26.x results. | [#78](https://github.com/doppleganger53/sloppy-ethos/issues/78), [#79](https://github.com/doppleganger53/sloppy-ethos/issues/79), [#80](https://github.com/doppleganger53/sloppy-ethos/issues/80) |
| `ethos_events` | Lab checks touch start, move and end on 26.1.2 | A full key and event inventory remains outside the touch scenario. | Inspect the lab's event log for codes and use an isolated GUI preview for additional inputs. | [#81](https://github.com/doppleganger53/sloppy-ethos/issues/81) |
| `SmartMapper` | API probe on `main`; mapping implementation in [PR #98](https://github.com/doppleganger53/sloppy-ethos/pull/98) | `system.getSources(categoryNumber)` provides the source/control inventory path; mix, trim, channel, input, and special-function assignment reads remain defensive because model read/enumeration support can vary by runtime/model. | Run `python -m pytest scripts/SmartMapper/tests -q` for the probe. Main has no named SmartMapper suite; the [X20RS-FCC suite on the PR revision](https://github.com/doppleganger53/sloppy-ethos/blob/06d7bf5c19d6d707a0dfe985d2b29322d8cc5c19/tools/sim/harness/suites/SmartMapper-X20RS-FCC.json) belongs to that implementation. For runtime probe output on main, open the system tool in an isolated GUI preview. | [#45](https://github.com/doppleganger53/sloppy-ethos/issues/45), [#87](https://github.com/doppleganger53/sloppy-ethos/issues/87) |
| `Arduino FBus` | Feasibility unresolved | The surviving remote branch appears prompt-only, and the `26.1` reference scan did not expose a proven widget pattern for this work. | Decide whether to revive or retire the branch after reviewing the telemetry use case against current Ethos surfaces. | [#84](https://github.com/doppleganger53/sloppy-ethos/issues/84) |

## Repo-Level Follow-Ups

- [#85](https://github.com/doppleganger53/sloppy-ethos/issues/85):
  reconcile stale branches before stacking more compatibility work onto old
  refs.
- [#86](https://github.com/doppleganger53/sloppy-ethos/issues/86):
  governance drift around PR `#65` was closed during the baseline triage; keep
  that closure linked because the compatibility backlog was created with that
  dependency in mind.
- [#87](https://github.com/doppleganger53/sloppy-ethos/issues/87):
  update the contributor-facing script inventory and public compatibility status
  without changing the published release-link policy.

## Related Existing Issues

- [#10](https://github.com/doppleganger53/sloppy-ethos/issues/10):
  `SensorList` acceptable conflict definitions.
