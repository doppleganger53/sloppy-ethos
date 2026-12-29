# ETHOS runtime notes

For a [first widget](FIRST_WIDGET.md), agree on one visible result and what to
show when the source is missing. Match the radio and firmware to the FrSky
[release assets](https://github.com/FrSkyRC/ETHOS-Feedback-Community/releases)
and source revision. Record the tag, asset and revision for API claims.
The [26.1 baseline](ETHOS_26_1_COMPATIBILITY.md) covers one firmware line.

## Callbacks and sources

- Register a widget with `system.registerWidget` in `init` and return
  `{ init = init }`. For a passive display, start with `create` and `paint`.
  Use `wakeup` to refresh changing data. See the [RX Voltage example](examples/rx-voltage/README.md).
- For input, verify the callback signature for the target. For example,
  FrSky's [26.1.0 RSSI widget](https://github.com/FrSkyRC/ETHOS-Feedback-Community/blob/26.1.0/lua/examples/widget-rssi/main.lua)
  checks both event category and value. Consume handled events and let
  unrelated input reach ETHOS. Try both with the widget focused.
- Guard both member lookup and invocation with `pcall` when probing sensor or
  source handles. A field in the simulator may be a method such as
  `source:subId()` on a radio. Handle missing callback arguments and surface
  unexpected failures in the log. See [SensorList](SensorList.md).
- Queue refreshes from touch handlers. Split discovery into bounded chunks
  across ticks to stay within the callback instruction budget. Cache results
  so painting a frame doesn't rescan all sources.

## WebSimulator differences

The [harness](../tools/sim/harness/README.md) checks startup and skips writing
defaults by default. The [lab worker](../tools/sim/lab/worker.cjs) needs a model.
Run normal factory initialization and verify the model mount before calling
`_writeDefaultSettingsAndModel()`. With `noInitialRun: true`, the mount was empty
and setup stalled on X20RS-FCC 26.1.2 and 26.2.1 and X20PROAW-FCC 26.2.1.
Keep a process deadline.

The [lab](../tools/sim/lab/README.md) injects S.Port frames from the host for
26.x targets. The Lua system tool can't call the macro-only injection function.
The 1.6 scenarios use a DIY sensor for readings. Check the rendered value or
saved state. Confirm touch mappings, icon dimensions and placement, and
source access on hardware when they matter to the pilot.
