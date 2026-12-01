# ETHOS 1.6.8 Field Capability Matrix (`0.1.37` / X20 Pro AW FCC)

Every normalized field path previously exposed as editable by `ethos-model inspect --json` (75 paths total across all checked-in fixtures) checked against:
- **Native UI:** headless **X20 Pro AW FCC ETHOS 1.6.8 WebSimulator** UI screenshots and firmware-driven fixture captures ([`fixtures/cases.cjs`](../fixtures/cases.cjs) and companion fixture scripts).
- **Lua 1.6.8 API:** headless Lua API probes and Lua-driven fixture generators in [`fixtures/`](../fixtures/cases.cjs).
- **Scope note:** All observations come from the headless 1.6.8 WebSimulator (no physical radio was tested). Screenshot captures and Lua probe logs from the audit were recorded in local scratch storage during the redundancy review.

## Summary Tally (75 Previously Writable Paths)

| Category | Count | Fields |
| --- | ---: | --- |
| **Total audited paths** | **75** | All paths previously marked `editable` across checked-in fixtures |
| **Native UI visible (`Native view`)** | **75** | All 75 (`timers[*].start_value` only in Down mode; `alarm_value` in Up mode) |
| **Native UI fully writable** | **72** | Everything except sensor IDs and `model.bitmap` |
| **Native UI picker-only** | **1** | `model.bitmap` (selects from `bitmaps/models/*.png`; greyed out when empty; no free-text path) |
| **Native UI read-only (greyed out)** | **2** | `telemetry.sensors[*].application_id`, `telemetry.sensors[*].physical_id` |
| **Lua 1.6.8 config readable** | **23** | 5 channel, 7 curve, 2 model, 1 RF module (`enable`), 3 sensor, 5 timer (+ 2 partial order reads; live `system.getSource` readout exists for several other categories) |
| **Lua 1.6.8 config writable** | **22** | 5 channel, 7 curve (note: `c:point` clamps Y to ±100 and X to int), 2 model, 3 sensor, 5 timer (`m:enable(...)` did not change `rf.modules[*].enabled`) |
| **Inspector-only (neither native nor Lua writable)** | **0** | All 3 non-native-writable fields (`physical_id`, `application_id`, `model.bitmap`) can be written by 1.6.8 Lua |

---

## Field-by-Field Matrix

| Field path | Native view | Native write | Lua read | Lua write | Evidence |
| --- | --- | --- | --- | --- | --- |
| `channels[*].center` | Yes | Yes | `model.getChannel(i):center()` | `ch:center(v)` | `Channel2` edit screen; `cases.cjs` (`channel`, `output-limits`); Lua `CH0` probe |
| `channels[*].invert` | Yes | Yes | `model.getChannel(i):direction()` | `ch:direction(d)` | `Channel2` edit screen; `cases.cjs` (`channel`, `output-limits`); Lua `CH0` probe |
| `channels[*].limit_max` | Yes | Yes | `model.getChannel(i):max()` | `ch:max(v)` | `Channel2` edit screen; `cases.cjs` (`channel`, `output-limits`); Lua `CH0` probe |
| `channels[*].limit_min` | Yes | Yes | `model.getChannel(i):min()` | `ch:min(v)` | `Channel2` edit screen; `cases.cjs` (`channel`, `output-limits`); Lua `CH0` probe |
| `channels[*].name` | Yes | Yes | `model.getChannel(i):name()` | `ch:name(s)` | `Channel2` edit screen; `cases.cjs` (`channel`); Lua `CH0` probe |
| `checklist.failsafe` | Yes | Yes | No | No | `Checklist` screen; `cases.cjs` (`checklist-failsafe`); Lua `model` API probe |
| `checklist.switches.sa` | Yes | Yes | No | No | `Checklist` screen; `cases.cjs` (`checklist`, `checklist-sa-*`); Lua `model` API probe |
| `checklist.throttle_value` | Yes | Yes | No | No | `Checklist` screen; `trim-trainer.cjs` (`checklist-throttle-*`); Lua `model` API probe |
| `curves.order` | Yes | Yes (`Move`, remaps mixes) | Partial (`model.getCurve(i)` index) | No | `Curves` row popup; `curves.cjs` (`curve-library-moved*`); Lua `model` API probe |
| `curves[*].exponent` | Yes | Yes | `model.getCurve(i):exponent()` | `c:exponent(v)` | `Curve1` Expo edit screen; Lua curve probe; `curves.cjs` (`curve-expo`) |
| `curves[*].function` | Yes | Yes | `model.getCurve(i):functionType()` | `c:functionType(v)` | `Curve1` Function edit screen; Lua function curve probe; `curves.cjs` (`curve-functions`) |
| `curves[*].name` | Yes | Yes | `model.getCurve(i):name()` | `c:name(s)` | `Curve1` Custom/Expo/Function screens; Lua curve probe |
| `curves[*].offset` | Yes | Yes | `model.getCurve(i):offset()` | `c:offset(v)` | `Curve1` Custom/Expo/Function screens; Lua curve probe |
| `curves[*].points` | Yes | Yes | `c:pointsCount()`, `c:point(j)` | `c:pointsCount(n)`, `c:point(j,x,y)` (Y clamped ±100, X int) | `Curve1` Custom edit screen; Lua curve probe; `curves.cjs` (`curve-custom`, `curve-bounds`) |
| `curves[*].smooth` | Yes | Yes | `model.getCurve(i):smooth()` | `c:smooth(b)` | `Curve1` Custom edit screen; Lua curve probe; `curves.cjs` (`curve-smooth`) |
| `curves[*].weight` | Yes | Yes | `model.getCurve(i):weight()` | `c:weight(v)` | `Curve1` Expo edit screen; Lua curve probe; `curves.cjs` (`curve-expo`) |
| `extra_trims[*].name` | Yes | Yes | No (`CATEGORY_TRIM` live only) | No | `Trims` extra-trim form; `trim-trainer.cjs` (`extra-trim-name`) |
| `extra_trims[*].range` | Yes | Yes | No | No | `Trims` extra-trim form; `trim-trainer.cjs` (`extra-trim-range-*`) |
| `extra_trims[*].step` | Yes | Yes | No | No | `Trims` extra-trim form; `trim-trainer.cjs` (`extra-trim-medium`) |
| `extra_trims[*].trigger_down` | Yes | Yes | No | No | `Trims` extra-trim form; `trim-trainer.cjs` (`extra-trim-down`) |
| `extra_trims[*].trigger_up` | Yes | Yes | No | No | `Trims` extra-trim form; `trim-trainer.cjs` (`extra-trim-up`) |
| `flight_modes[*].name` | Yes | Yes | No (`CATEGORY_FLIGHT` live active FM only) | No | `Flight mode 1` edit screen; `Flight modes` list; Lua `CATEGORY_FLIGHT` probe |
| `logic_switches[*].delay_off` | Yes | Yes | No | No | `LS1` edit screen; `logic.cjs` (`logic-delay-off`); Lua `model` API probe |
| `logic_switches[*].delay_on` | Yes | Yes | No | No | `LS1` edit screen; `logic.cjs` (`logic-delay-on`); Lua `model` API probe |
| `logic_switches[*].key` | Yes | Yes | No | No | `LS1` edit screen; `logic.cjs`, `structures.cjs` (`logic-*`); Lua `model` API probe |
| `logic_switches[*].name` | Yes | Yes | `CATEGORY_LOGIC_SWITCH` `:name()` (live) | No (`setName` is a no-op) | `LS1` edit screen; Lua `CATEGORY_LOGIC_SWITCH` probe |
| `logic_switches[*].negative` | Yes | Yes | No | No | `LS1` edit screen; `logic.cjs` (`logic-inverted`); Lua `model` API probe |
| `logic_switches[*].values` | Yes | Yes | No | No | `LS1` edit screen; `logic.cjs` (`logic-*`); Lua `model` API probe |
| `logic_switches[*].values[*]` | Yes | Yes | No | No | `LS1` edit screen; `logic.cjs` (`logic-gt*`, `logic-and*`, `logic-timer*`) |
| `mixes[*].actions[*].curve.default` | Yes | Yes | No | No | `Free mix` Curve action screen; `curves.cjs` (`curve-referenced`, `curve-mix-inline`); Lua `model` API probe |
| `mixes[*].actions[*].curve.default.exponent` | Yes | Yes | No | No | `Free mix` Curve action screen; `curves.cjs` (`curve-mix-inline`); Lua `model` API probe |
| `mixes[*].actions[*].curve.rates[*].curve` | Yes | Yes | No | No | `Free mix` edit & Curve action screens; `curves.cjs` (`curve-mix-rate`); Lua `model` API probe |
| `mixes[*].actions[*].weight` | Yes | Yes | No | No | `Free mix` Weight action screen; `cases.cjs` (`free-mix`); Lua `model` API probe |
| `mixes[*].name` | Yes | Yes | No | No | `Free mix` edit screen; Lua `model` API probe |
| `model.bitmap` | Yes | Picker only (greyed if `bitmaps/models/` empty; no free text) | `model.bitmap()` | `model.bitmap(path)` | `Edit model` screen & `Picture` picker popup; `cases.cjs` (`bitmap-*`); Lua `model.bitmap()` probe |
| `model.name` | Yes | Yes | `model.name()` | `model.name(s)` | `Edit model` screen; `cases.cjs` (`name-short`, `name-long`); Lua `model.name()` probe |
| `rf.modules[*].channel_range` | Yes | Yes | No (`m:options()` empty for PPM) | No | `RF system` screen; `radio.cjs` (`rf-ppm-*`, `rf-sbus-last`); Lua `model.getModule()` probe |
| `rf.modules[*].enabled` | Yes | Yes | `model.getModule(i):enable()` | No (`m:enable(v)` did not change state) | `RF system` screen; `cases.cjs` (`rf`), `radio.cjs`; Lua `m:enable()` probe |
| `screens[*].widgets[*].auto_range` | Yes | Yes | No | No | `trim-trainer.cjs` (`chart-auto`, `chart-manual`); Lua `model` API probe |
| `screens[*].widgets[*].interval` | Yes | Yes | No | No | `trim-trainer.cjs` (`chart-period-min`, `chart-period-max`); Lua `model` API probe |
| `screens[*].widgets[*].inverted` | Yes | Yes | No | No | `trim-trainer.cjs` (`chart-inverted`); Lua `model` API probe |
| `screens[*].widgets[*].maximum` | Yes | Yes | No | No | `trim-trainer.cjs` (`chart-max-low`, `chart-max-step`); Lua `model` API probe |
| `screens[*].widgets[*].minimum` | Yes | Yes | No | No | `trim-trainer.cjs` (`chart-min-high`, `chart-min-step`); Lua `model` API probe |
| `screens[*].widgets[*].source` | Yes | Yes | No | No | `Widget` (Value) edit screen; `cases.cjs` (`widget-timer-source`); Lua `model` API probe |
| `screens[*].widgets[*].title` | Yes | Yes | No | No | `Widget` (Value) edit screen; `cases.cjs` (`widget-title`); Lua `model` API probe |
| `telemetry.sensors.order` | Yes | Yes (`Move`, remaps timer refs) | Partial (`CATEGORY_TELEMETRY_SENSOR` member order) | No | `Telemetry` row popup `Move`; `layout-references.bin` move read-back diff (`timers[0].start_condition` remapped) |
| `telemetry.sensors[*].application_id` | Yes | **No (greyed out)** | `src:appId()` | `src:appId(v)` + `model.dirty()` | `Telemetry sensor` edit screen (`ID` greyed); Lua `src:appId()` byte-exact diff against `throttle-after.bin` |
| `telemetry.sensors[*].name` | Yes | Yes | `src:name()` | `src:name(s)` | `Telemetry sensor` edit screen; Lua `src:name()` probe; `cases.cjs` (`throttle-*`) |
| `telemetry.sensors[*].physical_id` | Yes | **No (greyed out)** | `src:physId()` | `src:physId(v)` + `model.dirty()` | `Telemetry sensor` edit screen (`ID` greyed); Lua `src:physId()` on `layout-references.bin` keeping timer slot 1 ref |
| `timers[*].alarm_value` | Yes (Up mode) | Yes | `model.getTimer(i):alarm()` | `t:alarm(v)` | `Timer edit` (Up mode) screen; `cases.cjs` (`timer`, `timer-limits`); Lua `TIMER0` probe |
| `timers[*].audio_actions` | Yes | Yes | `model.getTimer(i):audioActions()` | `t:audioActions(tbl)` | `Timer edit` scrolled screen; `cases.cjs` (`timer-audio-*`); Lua `TIMER0` probe |
| `timers[*].mode` | Yes | Yes | `model.getTimer(i):direction()` | `t:direction(d)` | `Timer edit` (Up & Down) screens; `cases.cjs` (`timer`); Lua `TIMER0` probe |
| `timers[*].name` | Yes | Yes | `model.getTimer(i):name()` | `t:name(s)` | `Timer edit` (Up & Down) screens; `cases.cjs` (`timer`); Lua `TIMER0` probe |
| `timers[*].start_value` | Yes (Down mode) | Yes | `model.getTimer(i):start()` | `t:start(v)` | `Timer edit` (Down mode) screen; `cases.cjs` (`timer`, `timer-limits`); Lua `TIMER0` probe |
| `trainer.channel_range` | Yes | Yes | No | No | `Trainer` Slave screen; `trim-trainer.cjs` (`trainer-slave-*`); Lua `model` API probe |
| `trainer.channels[*].active_condition` | Yes | Yes | No | No | `Slave CH1` screen (`Active condition`); Lua `model` API probe |
| `trainer.channels[*].destination` | Yes | Yes | No | No | `Slave CH1` screen; `trim-trainer.cjs` (`trainer-master-destination`) |
| `trainer.channels[*].mode` | Yes | Yes | No | No | `Slave CH1` screen; `trim-trainer.cjs` (`trainer-master-channel-*`) |
| `trainer.channels[*].weight` | Yes | Yes | No | No | `Slave CH1` screen (`Percent`); `trim-trainer.cjs` (`trainer-master-weight-*`) |
| `trainer.condition` | Yes | Yes | No | No | `Trainer` Master scrolled screen (`Active condition`); `trim-trainer.cjs` (`trainer-master-condition`) |
| `trainer.link` | Yes | Yes | No | No | `Trainer` Master & Slave screens; `trim-trainer.cjs` (`trainer-*`) |
| `trims[*].range` | Yes | Yes | No | No | `trim-trainer.cjs` (`trim-range-min`, `trim-range-max`); Lua `model` API probe |
| `trims[*].step` | Yes | Yes | No | No | `Trims` screen (`Step`); `cases.cjs` (`trim`); Lua `model` API probe |
| `variables[*].actions` | Yes | Yes | No (no `CATEGORY_VAR*`) | No | `Var1` scrolled screen; `variables.cjs` (`var-action-*`); Lua `CATEGORY_*` dump |
| `variables[*].actions[*].condition` | Yes | Yes | No | No | `Var1` scrolled screen; `variables.cjs` (`var-action-switch`, `var-combined`) |
| `variables[*].actions[*].function` | Yes | Yes | No | No | `Var1` scrolled screen; `variables.cjs` (`var-assign`..`var-repurpose`) |
| `variables[*].actions[*].source` | Yes | Yes | No | No | `Var1` scrolled screen; `variables.cjs` (`var-action-switch`, `var-repurpose-elevator`) |
| `variables[*].actions[*].step` | Yes | Yes | No | No | `variables.cjs` (`var-repurpose-elevator`, `var-step-min`, `var-step-max`) |
| `variables[*].default` | Yes | Yes | No | No | `Var1` edit screen; `cases.cjs` (`variable`) |
| `variables[*].maximum` | Yes | Yes | No | No | `Var1` edit screen; `cases.cjs` (`variable`) |
| `variables[*].minimum` | Yes | Yes | No | No | `Var1` edit screen; `cases.cjs` (`variable`) |
| `variables[*].name` | Yes | Yes | No | No | `Var1` edit screen; Lua `model` API probe |
| `variables[*].rates` | Yes | Yes | No | No | `Var1` edit screen; `variables.cjs` (`var-rate-*`) |
| `variables[*].rates[*].condition` | Yes | Yes | No | No | `Var1` edit screen; `variables.cjs` (`var-rate-switch`) |
| `variables[*].rates[*].value` | Yes | Yes | No | No | `Var1` edit screen; `variables.cjs` (`var-rate-switch`) |
