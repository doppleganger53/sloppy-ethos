# ETHOS `0.1.37` Variant & Enum Catalog

Reference for ETHOS Model Inspector decoding of **FrSky X20 Pro AW FCC, model format `0.1.37`** (ETHOS `1.6.8`). The catalog also identifies verified **X20RS** fields in the same format. X20RS support is read-only, and unverified variants are reported as opaque.

- For binary offsets, fixture provenance, and regeneration commands, see [FORMAT.md](FORMAT.md).
- For CLI and desktop usage, see [README.md](README.md).

---

## Quick Navigation

| Section | What's inside |
| --- | --- |
| [File Header](#file-header) | Signature, format version, board discriminator |
| [Source Encodings & Categories](#source-encodings--categories) | Operand tags (`0x00`, `0x80–0x83`, `0x01–0x1D`) and all 21 named source categories |
| [Model Settings](#model-settings) | Airframe categories (`model.type`), option widths, helicopter swash type |
| [Flight Modes](#flight-modes) | Flight mode collection fields and cross-reference category |
| [Mixes](#mixes) | All 17 decoded mix keys, Free mix operations, and all 6 Free mix actions |
| [Channels (Outputs)](#channels-outputs) | Default vs Custom slots, toggles, and channel parameters |
| [Timers](#timers) | Direction modes, persistence modes, custom stop, and audio action variants |
| [Trims](#trims) | Step sizes (`0–6`), trim modes (`0–3`), audio toggle, and extra trims |
| [RF System](#rf-system) | Module types (`2–18`, `255`), per-module protocols, band layouts, and XJT failsafe modes |
| [Telemetry](#telemetry) | Sensor variants (`S.Port`, `Calculated`, `DIY`), all 7 calculated formulas, all 46 display units (`0–45`), S.Port catalog, and telemetry flags |
| [Checklist](#checklist) | Switch position encoding (`SA`), failsafe toggle, and throttle threshold |
| [Logic Switches](#logic-switches) | All 15 logic switch keys (`1–15`), timing/confirm fields, and switch input names |
| [Special Functions](#special-functions) | All 11 special function keys (`0–3`, `5–11`) and per-variant subfields |
| [Curves](#curves) | Curve types (`0–3`), function modes (`0–6`), and mix curve selectors |
| [Variables](#variables) | All 9 variable action operators (`0–8`) and Repurpose trim targeting |
| [Trainer](#trainer) | Roles (`Off`/`Master`/`Slave`), links (`0–3`), channel control modes, and analog destinations |
| [Lua References](#lua-references) | `lua.sources`, `lua.tasks`, and Lua widget 8-byte ASCII keys |
| [Screens & Widgets](#screens--widgets) | All 15 screen layouts (`0–14`), built-in widget types (`0–9`), and Value widget sources |
| [Opaque Regions & Unresolved Enums](#opaque-regions--unresolved-enums) | How CLI, desktop, and JSON mark unverified bytes and unknown enum values |

---

## File Header

| Field path | Raw value | Display label | Notes |
| --- | --- | --- | --- |
| `header.signature` | `46 52 53 4B` | `FRSK` | Required 4-byte ASCII signature |
| `header.marker` | `1` (`0x01`) | `1` | Observed model-header marker |
| `header.format` | `00 01 25` | `0.1.37` | Supported legacy format |
| `header.board` | `0x1381` (`4993`) | `X20 Pro AW (1381)` | Verified board discriminator |
| `header.board` | `0x1581` (`5505`) | `X20RS (1581)` | Read-only inspection and comparison |

---

## Source Encodings & Categories

Packed source operands are used throughout timers, mixes, channels, logic switches, variables, special functions, trainer, telemetry, and widgets.

### Operand Leading Tag

| Tag byte | Decoded `Value` type | Payload after tag | Meaning |
| --- | --- | --- | --- |
| `0x00` | `Absent` | 0 bytes | `None` (unassigned source) |
| `0x80` | `Integer(0)` | 0 bytes | Literal `0` |
| `0x81` | `Integer(i8)` | 1 byte (`i8`) | Signed 8-bit literal |
| `0x82` | `Integer(i16)` | 2 bytes (`i16` LE) | Signed 16-bit literal |
| `0x83` | `Integer(i32)` | 4 bytes (`i32` LE) | Signed 32-bit literal |
| `0x01–0x1D` | `Source { category, options, member }` | 3 bytes (`options: u8`, `member: u16` LE) | Typed model/radio source reference |

### Named Source Categories (`0x01–0x1D`)

| Category (Dec / Hex) | Display prefix | Dependency target |
| --- | --- | --- |
| `1` (`0x01`) | `Always on` (when `options=0, member=0`) | — |
| `8` (`0x08`) | `Analog` | — |
| `9` (`0x09`) | `Switch` | — |
| `10` (`0x0A`) | `Switch position` | — |
| `12` (`0x0C`) | `Function switch` | — |
| `13` (`0x0D`) | `Logic switch` | `logic_switches[member]` |
| `14` (`0x0E`) | `Trim` | `trims[member]` |
| `15` (`0x0F`) | `Trim position` | `trims[member]` |
| `16` (`0x10`) | `Output channel` | `channels[member]` |
| `17` (`0x11`) | `Variable` | `variables[member]` |
| `18` (`0x12`) | `Gyro` | — |
| `19` (`0x13`) | `Gyro switch` | — |
| `20` (`0x14`) | `Trainer` | — |
| `21` (`0x15`) | `Timer slot` | `timers[member]` |
| `22` (`0x16`) | `Telemetry slot` | `telemetry.sensors[member]` |
| `23` (`0x17`) | `Telemetry alive` | `telemetry.sensors[member]` |
| `24` (`0x18`) | `Flight mode` | `flight_modes[member]` |
| `25` (`0x19`) | `Flight value` | — |
| `26` (`0x1A`) | `System` | — |
| `27` (`0x1B`) | `System event` | — |
| `29` (`0x1D`) | `Lua source` | `lua.sources[member]` |
| Other `1..=29` | `Category N, member M, options O` | — |

---

## Model Settings

### Airframe Category (`model.type`)

| Raw | Display label | `model.airframe_options` width | Projected option fields |
| --- | --- | --- | --- |
| `0` | `Plane` | 9 bytes | — |
| `1` | `Glider` | 9 bytes | `model.flaps_count` (offset +4) |
| `2` | `Helicopter` | 6 bytes | `model.swash_type` (offset +3; `4` = `Three servos, 135 degrees`) |
| `3` | `Multirotor` | 8 bytes | — |
| `4` | `Other` | 4 bytes | — |

---

## Flight Modes

- Collection: `flight_modes[0..flight_modes.count]` (max 20)
- Fields: `active_condition` (source), `name` (editable up to 15 UTF-8 bytes), `audio` (text), `fade_in` (source), `fade_out` (source).
- Cross-references: referenced by source category `24` (`Flight mode`).

---

## Mixes

### Mix Keys (`mixes[i].key`, `u32` LE)

| Raw | Display label | Decoded structure |
| --- | --- | --- |
| `1` | `Free` | Full typed decoding: `channels`, `input`, `operation`, `inverted_outputs`, counted `actions` |
| `4` | `Ailerons` | Curve refs, `channels`, opaque `parameters` |
| `5` | `Elevators` | Curve refs, `channels`, opaque `parameters` |
| `6` | `Rudders` | Curve refs, `channels`, opaque `parameters` |
| `7` | `Flaps` | Curve refs, `channels`, `weights[*]`, `input`, opaque `parameters` |
| `8` | `Helicopter ailerons` | Curve refs, `channels`, `weight`, `rates[*]`, `trim`, opaque `parameters` |
| `9` | `Helicopter elevators` | Same as `8` |
| `10` | `Helicopter rudders` | Same as `8` |
| `11` | `Helicopter pitch` | Curve refs, `channels`, `weights[*]`, `input`, opaque `parameters` |
| `12` | `Multirotor aileron` | Same as `8` |
| `13` | `Multirotor elevator` | Same as `8` |
| `14` | `Multirotor rudder` | Same as `8` |
| `15` | `Bank` | Same as `11` |
| `16` | `Throttle` | Curve refs, `channels`, projected `cut.sticky` (`Off`/`On`), throttle cut/hold sources, opaque `parameters` |
| `17` | `Ailerons to flaps` | Same as `4` |
| `20` | `Butterfly` | Curve refs, `channels`, 7 source operands, opaque `parameters` |
| `22` | `Flaps to elevator` | Curve refs, `channels`, 3 source operands, opaque `parameters` |

### Free Mix Operation (`mixes[i].operation`)

| Raw | Display label |
| --- | --- |
| `0` | `Add` |
| `1` | `Multiply` |
| `2` | `Replace` |

### Free Mix Action Keys (`mixes[i].actions[j].key`)

| Raw | Display label | Decoded action fields |
| --- | --- | --- |
| `0` | `Curve` | `curve.default` (curve selector), `curve.rates[*].curve`, `curve.rates[*].condition` |
| `1` | `Weight` | `weight` (source; editable literal `-100..=100`), `rates[*].condition`, `rates[*].value` |
| `2` | `Differential` | `differential` (source) |
| `3` | `Offset` | `offset_active` (source), `offset_inactive` (source) |
| `4` | `Slow` | `slow_up` (source), `slow_down` (source) |
| `5` | `Trim` | `trim` (source; registers dependency on `trims[member]`) |

---

## Channels (Outputs)

Fixed 64 slots (`channels[0..64]`).

### Channel Slot Encoding (`channels[i].default`)

| Raw | Display label | Layout |
| --- | --- | --- |
| `0` | `Custom` | Full record: `invert` (`Off`/`On`), `offset_1`, `offset_2`, `limit_max` (`0..150%`), `limit_min` (`-150..0%`), `center` (`-100..100%`), opaque `parameters`, `name` |
| `1` | `Default` | Single-byte default marker; projects editable default fields (`name`, `invert`, `limit_min`, `limit_max`, `center`) |

---

## Timers

Collection: `timers[0..timers.count]` (max 8).

| Field | Raw | Display label | Notes |
| --- | --- | --- | --- |
| `timers[i].mode` | `0` / `1` | `Up` / `Down` | Editable (`Boolean`) |
| `timers[i].persistent` | `0` / `1` / `2` | `Off` / `On` / `Manual reset` | When `!= 0`, followed by `stored_value` (`i32` LE) |
| `timers[i].custom_stop` | `0` / `1` | `Off` / `On` | When `!= 0`, followed by `stop_condition` (source) |
| `timers[i].audio_actions[*].type` | `0` / `1` / `2` | `countdown_value` / `countdown_beep` / `play_file` | `play_file` adds `filename` (up to 31 bytes); each action has `start`, `step`, `haptic` |

---

## Trims

Physical trims (`trims[0..trims.count]`) and user-defined extra trims (`extra_trims[0..extra_trims.count]`, max 5). Extra trims append `name`, `trigger_up`, and `trigger_down`.

### Trim Step (`trims[i].step`, `extra_trims[i].step`)

| Raw | Enum label | Notes |
| --- | --- | --- |
| `0` | `Exponential` | Stored display value remains raw integer for `TrimStep` edit compatibility |
| `1` | `Extra fine` | |
| `2` | `Fine` | Editable via `TrimStep` |
| `3` | `Medium` | Editable via `TrimStep` |
| `4` | `Coarse` | |
| `5` | `Extra coarse` | |
| `6` | `Custom` | Uses `custom_step` byte |

### Trim Mode (`trims[i].mode`, `extra_trims[i].mode`)

| Raw | Display label | Trailing mode payload |
| --- | --- | --- |
| `0` | `Shared` | `default` (`i16` LE) |
| `1` | `Per flight mode` | `lines.count` (`u8`) + `lines[j].value` (`i16` LE) |
| `2` | `Custom` | `default` (`i16` LE) + `lines` count (`u16`) + `(condition, value, mode)` rows |
| `3` | `Off` | `default` (`i16` LE) |

- `play_audio`: `0` = `Off`, `1` = `On`.

---

## RF System

Header summary (`rf.module_types[0..2]`, `rf.model_ids[0..2]`) plus module records (`rf.modules[0..2]`).

### Module Types (`rf.module_types[i]`, `rf.modules[i].type`)

| Raw | Display label | Stored band indices | Supported protocols (`rf.modules[i].protocol`) |
| --- | --- | --- | --- |
| `255` | `Off` | — | Header `rf.module_types[i]` only (module disabled) |
| `2` | `XJT Lite` | `[0]` | `0` = `D16`, `1` = `D8`, `2` = `LR12` |
| `5` | `R9M Lite` | `[0]` | `0` = `FCC`, `1` = `EU`, `2` = `FLEX 868MHz`, `3` = `FLEX 915MHz` |
| `6` | `R9M Lite ACCESS` | `[0]` | `0` = `ACCESS` |
| `7` | `R9M Lite Pro ACCESS` | `[0]` | `0` = `ACCESS` |
| `10` | `Twin Lite Pro` | `[0, 2]` | `0` = `ACCESS`, `1` = `ACCST D16`, `2` = `ELRS`, `3` = `TW Mode` |
| `11` | `X20 Pro AW internal module` | `[0, 1, 2]` | `0` = `ACCESS/ACCST D16`, `1` = `TD Mode`, `2` = `TW Mode` |
| `12` | `X20RS internal module` | `[0, 1, 2]` | Raw protocol value, labels unresolved |
| `13` | `PPM` | `[0]` | Unresolved (`0` = default); editable `channel_range` (4–16 channels) |
| `18` | `SBUS` | `[0]` | Unresolved (`0` = default); editable `channel_range` (16 channels) |

### Additional RF Enums

- `rf.modules[i].enabled`: `0` = `Off`, `1` = `On` (internal slot 0 editable when consistent and receivers empty).
- `rf.modules[i].bands[b].enabled`: `0` = `Off`, `1` = `On` (present on multi-band modules `10`, `11`, and `12`).
- `rf.modules[i].failsafe_mode` (verified on **XJT Lite D16**, `type=2, protocol=0`; unresolved on other modules):
  - `0` = `Not set`, `1` = `Hold`, `2` = `Custom`, `3` = `No pulses`, `4` = `Receiver`.

---

## Telemetry

Collection: `telemetry.sensors[0..telemetry.sensors.count]`, followed by `telemetry.competition`, `telemetry.bluetooth`, and `telemetry.additional_flags`.

### Sensor Variants (`telemetry.sensors[i].variant`)

| Raw | Display label | Key & body layout |
| --- | --- | --- |
| `0` | `S.Port` | `module`, `band`, `routing`, `sub_id`, `physical_id` (`00–1B`, editable), `application_id` (editable for XACT `6800–680F`), opaque `parameters` (catalog suffix width) |
| `1` | `Calculated` | `formula` (`0–6`), opaque `key_reserved` (6 bytes), formula-specific typed fields below |
| `2` | `DIY` | `module`, `band`, `routing`, `sub_id`, `physical_id`, `application_id` (read-only), `lost_delay` (`u16` LE ms), opaque `parameters` (10 bytes) |

### Calculated Sensor Formulas (`telemetry.sensors[i].formula`)

| Raw | Display label | Decoded body fields |
| --- | --- | --- |
| `0` | `Consumption` | `source`, `persistent` (`Off`/`On`), optional `stored_value` (`i32` LE when `persistent == 1`) |
| `1` | `Distance` | `gps_source`, `altitude_source`, `persistent` (`Off`/`On`; `persistent != 0` rejected as unverified) |
| `2` | `Trip` | `source`, `persistent` (`Off`/`On`), optional `stored_value` (`i32` LE when `persistent == 1`) |
| `3` | `Multi LiPo` | `sources.count` (`u8`, `<= 4`), `sources[0..count]` |
| `4` | `Percent` | `source`, `invert` (`Off`/`On`) |
| `5` | `Power` | `voltage_source`, `current_source` |
| `6` | `Custom` | `first_source`, `operations.count` (`u16`), `operations[i].source`, `operations[i].operator` (`0` = `Add`, others unresolved) |

### Telemetry Display Units (`telemetry.sensors[i].display_unit`)

| Raw | Label | Raw | Label | Raw | Label | Raw | Label |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `0` | `None` | `12` | `ft` | `24` | `us` | `36` | `mL` |
| `1` | `mV` | `13` | `cm/s` | `25` | `ms` | `37` | `mL/min` |
| `2` | `V` | `14` | `m/s` | `26` | `s` | `38` | `mL/pulse` |
| `3` | `mA` | `15` | `m/min` | `27` | `min` | `39` | `RPM` |
| `4` | `A` | `16` | `ft/s` | `28` | `h` | `40` | `°/s` |
| `5` | `mAh` | `17` | `ft/min` | `29` | `dB` | `41` | `Pa` |
| `6` | `Ah` | `18` | `km/h` | `30` | `dBm` | `42` | `kPa` |
| `7` | `mW` | `19` | `mph` | `31` | `Hz` | `43` | `MPa` |
| `8` | `W` | `20` | `kt` | `32` | `MHz` | `44` | `bar` |
| `9` | `cm` | `21` | `°C` | `33` | `G` | `45` | `PSI` |
| `10` | `m` | `22` | `°F` | `34` | `°` | | |
| `11` | `km` | `23` | `%` | `35` | `rad` | | |

### Verified S.Port Suffix Catalog (`sport_catalog.rs`)

| Application ID (Hex) | Sub-ID(s) | Suffix bytes (after `reset_source`) | Application ID editable? |
| --- | --- | --- | --- |
| `6800–680F` (XACT) | `0, 4, 5, 6` | `2` | Yes (`6800–680F`) |
| `6800–680F` (XACT) | `1` | `10` | Yes (`6800–680F`) |
| `6800–680F` (XACT) | `2` | `6` | Yes (`6800–680F`) |
| `F101` | `0` / `1` | `18` / `2` | No (Physical ID only) |
| `F103`, `F108` (`0..=2`), `0DE0` (`0, 1`) | listed | `10` | No (Physical ID only) |
| `F010`, `F011`, `0100` | `0` | `3` | No (Physical ID only) |
| `F107`, `0E20`, `0DC0`, `0DF0` (`0`); `0D90`, `0DD0` (`1`); `0D80`, `0DA0`, `0DB0` (`0, 1`) | listed | `2` | No (Physical ID only) |

### Telemetry Global Flags

- `telemetry.competition`: `0` = `Off`, `1` = `On` (read-only).
- `telemetry.bluetooth`: `0` = `None`, `1` = `Telemetry` (read-only).

---

## Checklist

- `checklist.switches.sa` (bits `0..2` of `checklist.switches`, editable):
  - `0` = `No check`, `1` = `Up`, `2` = `Middle`, `3` = `Down`.
- `checklist.failsafe`: `0` = `Off`, `1` = `On` (editable).
- `checklist.throttle_value`: signed byte `-100..=100` (editable).

---

## Logic Switches

Collection: `logic_switches[0..logic_switches.count]` (max 100).

### Logic Switch Keys (`logic_switches[i].key`)

| Raw | Display label | Value operands | Extra fields / Editability |
| --- | --- | --- | --- |
| `1` | `Around` (`a~x`) | 2 (`[source, threshold]`) | Analog threshold editable (`-100..=100`) |
| `2` | `Equal` (`a=x`) | 2 (`[source, threshold]`) | Key editable (`2..=4`); analog threshold editable |
| `3` | `Greater` (`a>x`) | 2 (`[source, threshold]`) | Key editable (`2..=4`); analog threshold editable |
| `4` | `Less` (`a<x`) | 2 (`[source, threshold]`) | Key editable (`2..=4`); analog threshold editable |
| `5` | `\|a\|>x` | 2 (`[source, threshold]`) | Read-only |
| `6` | `\|a\|<x` | 2 (`[source, threshold]`) | Read-only |
| `7` | `Delta` | 2 (`[source, threshold]`) | Stores `check_interval` (`u8` tenths, right after `negative`) |
| `8` | `\|Delta\|` | 2 (`[source, threshold]`) | Stores `check_interval` (`u8` tenths, right after `negative`) |
| `9` | `Range` | 3 (`[source, min, max]`) | Read-only |
| `10` | `AND` | 2–9 switch inputs | Key editable (`10..=12`); input list editable |
| `11` | `OR` | 2–9 switch inputs | Key editable (`10..=12`); input list editable |
| `12` | `XOR` | 2–9 switch inputs | Key editable (`10..=12`); input list editable |
| `13` | `Timer` | 2 (`[on_time, off_time]` tenths) | Intervals editable (`0.1–175.0 s`) |
| `14` | `Sticky` | 2 switch inputs (`[set, reset]`) | Read-only |
| `15` | `Edge` | 3 (`[source, min_time, max_time]`) | Read-only |

### Common Logic Switch Fields

- `delay_on`, `delay_off`: `u16` LE tenths of a second (`0.0–60.0 s`, editable).
- `min_duration`, `max_duration`: `u16` LE tenths of a second (read-only).
- `negative`: `0` = `Off`, `1` = `On` (editable).
- `confirm_on`, `confirm_off`: `0` = `Off`, `1` = `On` (read-only).
- Switch input shorthands: `None`, `FS1`, and `SA`–`SN` with `Up` / `Middle` / `Down` (members `0..41`).

---

## Special Functions

Collection: `functions[0..functions.count]` (max 100). Every entry starts with `key`, tag `0x01`, `enabled` (`Off`/`On`), and `active_condition` (source).

### Special Function Keys (`functions[i].key`)

| Raw | Display label | Decoded variant payload |
| --- | --- | --- |
| `0` | `Reset` | `target` (source) |
| `1` | `Screenshot` | *(no extra payload bytes)* |
| `2` | `Set failsafe` | `module` (`0` = `Internal`, `1` = `External`) |
| `3` | `Play audio` | `reset_condition` (source), `mode` (`u8`), counted `elements` (`0` = audio label + 1B, `1` = source + 2B), opaque `timing` (8B) |
| `5` | `Play haptic` | `pattern` (`u8`), `strength` (`u8`), `select` (`u8`), opaque `timing` (8B) |
| `6` | `Write logs` | `write_sticks_and_pots`, `write_switches`, `write_logic_switches`, `write_channels` (`Off`/`On`), `write_interval` (`u8`) |
| `7` | `Play text` | `text` (length-prefixed text), opaque `timing` (8B) |
| `8` | `Go to screen` | `screen` (`u8`) |
| `9` | `Lock touchscreen` | *(no extra payload bytes)* |
| `10` | `Load model` | `path` (length-prefixed text), `confirmation` (`Off`/`On`) |
| `11` | `Play vario` | `source` (source), `range_min`, `range_max`, `center_min`, `center_max` (`i16` LE), `center_silent` (`Off`/`On`) |

---

## Curves

Collection: `curves[0..curves.count]` (max 50).

### Curve Types (`curves[i].type`)

| Raw | Display label | Type-specific fields |
| --- | --- | --- |
| `0` | `None` | *(no extra fields)* |
| `1` | `Expo` | `offset` (`-125.5..125.5%`), `exponent` (`-125..125`), `weight` (`-125..125`) |
| `2` | `Function` | `offset`, `function` (`0..=6`, editable) |
| `3` | `Custom` | `offset`, `points.count` (`2..=21`), `easy_mode` (`Off`/`On`), `smooth` (`Off`/`On`), `points[*]` |

### Curve Function Types (`curves[i].function`)

| Raw | `0` | `1` | `2` | `3` | `4` | `5` | `6` |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Label | `None` | `x>0` | `x<0` | `\|x\|` | `f>0` | `f<0` | `\|f\|` |

### Curve Selectors (in mixes/channels)

| Raw byte | Display | Payload |
| --- | --- | --- |
| `0` | `None` | 0 bytes |
| `1` | `Expo <value>` | Packed source operand (`exponent`, `-100..=100` editable) |
| `2..=51` | `Curve slot N` (`N = raw - 2`) | 0 bytes; registers dependency on `curves[N]` |

---

## Variables

Collection: `variables[0..variables.count]` (max 64). Each variable stores up to 9 conditional `rates` and up to 10 `actions`.

### Variable Action Operators (`variables[i].actions[j].function`)

| Raw | Display label | Operand layout |
| --- | --- | --- |
| `0` | `Assign` | `source` (literal `-2000..=2000` editable, or source) |
| `1` | `Add` | Same as `0` |
| `2` | `Subtract` | Same as `0` |
| `3` | `Multiply` | Same as `0` |
| `4` | `Divide` | Same as `0` |
| `5` | `Percent` | Same as `0` |
| `6` | `Min` | Same as `0` |
| `7` | `Max` | Same as `0` |
| `8` | `Repurpose` | `source` (`Trim N`, category `14`), `step` (`-1000..=1000` stored tenths) |

---

## Trainer

### Role (`trainer.mode`) & Link (`trainer.link`)

| Field | Raw | Display label | Notes |
| --- | --- | --- | --- |
| `trainer.mode` | `0` / `1` / `2` | `Off` / `Master` / `Slave` | Read-only; determines trailing body |
| `trainer.link` | `0` / `1` / `2` / `3` | `Cable` / `Bluetooth` / `External SBUS` / `External CPPM` | Editable when `mode != Off` |
| `trainer.channels[0..16].mode` (Master) | `0` / `1` / `2` | `Off` / `Add` / `Replace` | Editable |
| `trainer.channel_range` (Slave) | `start, count` | `CHfirst-CHlast` | Editable (`4–16` channels within `CH1–CH64`) |

### Verified Master Analog Destinations (`trainer.channels[i].destination`)

| Member | `0` | `1` | `2` | `3` | `4` | `5` | `6` | `7` | `8` | `9` | `10` |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Label | `Rudder` | `Elevator` | `Throttle` | `Aileron` | `Pot1` | `Pot2` | `Ext1` | `Ext2` | `Pot3` | `Slider left` | `Slider right` |

---

## Lua References

- `lua.sources[0..lua.sources.count]` and `lua.tasks[0..lua.tasks.count]`:
  - `key`: 8-byte NUL-padded ASCII key (e.g. `FxSrc`, `FxTask`).
  - `configuration`: `u16` LE `length` + opaque script-owned payload bytes.

---

## Screens & Widgets

Collection: `screens[0..screens.count]`, each with an 8-byte `layout` ID and counted `widgets`.

### Screen Layouts (`screens[i].layout`)

| Raw | Display label | Raw | Display label | Raw | Display label |
| --- | --- | --- | --- | --- | --- |
| `0` | `1+3 with trims` | `5` | `1+2+2` | `10` | `Full screen, borderless` |
| `1` | `2x2` | `6` | `3+1+1` | `11` | `3x1` |
| `2` | `3x2` | `7` | `Full screen` | `12` | `2x1 with trims` |
| `3` | `3x3` | `8` | `1x2` | `13` | `2x2 with trims` |
| `4` | `2+1` | `9` | `2x1` | `14` | `2x3 with trims` |

### Widget Keys (`screens[i].widgets[j].key`, 8 bytes)

| Byte 0 | Display label | Decoded widget payload |
| --- | --- | --- |
| `0` | `None` | Empty slot (0 bytes) |
| `1` | `Bitmap` | `bitmap_type` (`0` = `Model bitmap`), `file` (text) |
| `2` | `Value` | `source` (`None`, `Timer N`, or `Telemetry N`, editable), `title` (`Off`/`On`, editable) |
| `3` | `Timer logs` | `source`, `title` (`Off`/`On`, editable), `reversed_order` (`Off`/`On`) |
| `4` | `GPS map` | `source`, `min_latitude`, `max_latitude`, `min_longitude`, `max_longitude` (`i32` LE), `background` (text) |
| `5` | `LiPo` | `source`, `voltage_warning` (`u16` LE), `title` (`Off`/`On`, editable) |
| `6` | `Channels` | `vertical` (`Off`/`On`), `channels.count` (`<= 8`), `channels[0..8]` |
| `7` | `Line chart` | `source`, `pause_condition`, `interval` (`5–100` in 10 ms units, editable), `inverted` (`Off`/`On`, editable), `auto_range` (`Off`/`On`; when `Off`, includes `maximum` and `minimum` `i32` LE) |
| `8` | `<Lua widget key>` | Bytes `1..8` hold NUL-padded ASCII key (e.g. `FxView`), followed by `title` (`Off`/`On`, editable) and length-delimited opaque `configuration` |
| `9` | `Text` | `file` (text) |

---

## Opaque Regions & Unresolved Enums

Whenever the codec encounters unverified bytes or an enum value outside the confirmed tables above, it preserves the raw bytes and marks the field explicitly across all interfaces:

| Interface | Opaque region (`Value::Opaque`) | Unresolved enum (`Value::Enum { raw, label: None }`) |
| --- | --- | --- |
| Rust library (`ethos-model`) | `field.is_opaque() == true` | `field.is_unresolved_enum() == true` |
| CLI (`ethos-model inspect`) | Appends `[opaque]` after byte range | Appends `[unresolved enum]` after byte range |
| CLI (`ethos-model inspect --json`) | `"typed": { "type": "opaque" }` | `"typed": { "type": "enum", "stored": { "raw": N, "label": null } }` |
| Desktop (`ethos-model-inspector`) | Access column `Opaque`; help text notes unverified bytes | Access column `Unresolved enum`; help text shows `Stored enum N (unresolved)` |
| Diff (`compare`) | Reports byte-level offset & preview with `DiffKind::Opaque` | Reports stored value changes with `DiffKind::Changed` |
