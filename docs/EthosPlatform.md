# ETHOS runtime notes

For a [first widget](FIRST_WIDGET.md), agree on one visible result and what to
show when the source is missing. Match the radio and firmware to the FrSky
[release assets](https://github.com/FrSkyRC/ETHOS-Feedback-Community/releases)
and source revision. Record the tag, asset and revision for API claims.
The [26.1 baseline](ETHOS_26_1_COMPATIBILITY.md) covers one firmware line.

## Callbacks and sources

Register the widget with `system.registerWidget` in `init` and return
`{ init = init }`. Check callback names against the target's ETHOS Lua reference.
Don't assume OpenTX or EdgeTX callbacks such as `refresh` or `background` apply.
The examples below use [ETHOS 26.1.0](https://github.com/FrSkyRC/ETHOS-Feedback-Community/releases/download/26.1.0/lua-doc.zip)
at [revision 3c4b4cca](https://github.com/FrSkyRC/ETHOS-Feedback-Community/tree/3c4b4cca8997af28d00bba62ebbd05ee27fb2047).

- **Passive display.** Create instance state in `create` and draw in `paint`.
  For changing data, use `wakeup` to detect changes and call `lcd.invalidate()`.
  Omit `event` when no input is needed. Change a reading and verify the widget
  repaints without a tap or key press. See FrSky's [FLVSS widget](https://github.com/FrSkyRC/ETHOS-Feedback-Community/blob/26.1.0/lua/examples/widget-flvss/main.lua)
  and the [RX Voltage example](examples/rx-voltage/README.md).
- **Input.** In `event(widget, category, value, x, y)`, match both category
  and value. FrSky's [RSSI widget](https://github.com/FrSkyRC/ETHOS-Feedback-Community/blob/26.1.0/lua/examples/widget-rssi/main.lua)
  pairs `EVT_KEY` with `KEY_ENTER_LONG`. Return `true` for consumed events and
  `false` for unrelated input so ETHOS can handle it.
  For wheel input, focus the widget on the target radio and firmware. Check the
  events and visible response in both directions, then verify RTN/EXIT still works.
- **Sources.** Handle both Lua tables and userdata. Guard member lookup and
  invocation separately with `pcall`. A field in the simulator may be a method such as
  `source:subId()` on a radio. Handle missing callback arguments and surface
  unexpected failures in the log. See [SensorList](SensorList.md).
- **Callback budget.** Queue refreshes from touch handlers. Split discovery into bounded chunks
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
