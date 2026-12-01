# Model Inspector vs. the ETHOS simulator: what overlaps and what to build next

> [!NOTE]
> Originally written against `model-editor/` at `747f1f6` (PR `#136`, closing `#128`) with live headless runs of the pinned **X20 Pro AW FCC ETHOS 1.6.8 WebSimulator** (UI screenshots, Lua probes, and saved-file diffs) plus one unsaved Lua setter check on **X20RS 26.1.0-RC2**. **No physical radio was tested.** Following the audit, `model-editor/` was renamed to `model-inspector/` (`ethos-model-inspector`), redundant single-field write paths were removed, and the tool focuses on **ETHOS 1.6.8 (`0.1.37`)** first. For the full 75-field breakdown, see [FIELD_CAPABILITY_MATRIX.md](FIELD_CAPABILITY_MATRIX.md).

## 1. The main finding

Across all **75 editable paths** previously exposed by `ethos-model inspect --json`, headless testing in the ETHOS 1.6.8 WebSimulator showed:

- **72 of 75 fields are directly writable in native 1.6.8 menus.** Every output, timer, curve, flight mode, mix, logic switch, variable, trim, extra trim, trainer (including `trainer.channels[*].active_condition`), checklist, RF, and widget field has a native editor with built-in range checks and live feedback.
- **1 of 75 is native picker-only:** `model.bitmap` opens a dropdown of PNGs under `bitmaps/models/` (greyed out when none exist) and offers no free-text path entry.
- **2 of 75 are read-only in native UI:** `telemetry.sensors[*].physical_id` and `telemetry.sensors[*].application_id` are displayed greyed out on the Telemetry sensor screen. Delete-and-rediscover or recreate loses the sensor's name, unit/range settings, and every timer, widget, logic-switch, or variable reference to that slot.
- **22 of 75 are writable via the 1.6.8 Lua API:** `model.name`, `model.bitmap`, channels (`model.getChannel`), timers (`model.getTimer`), curves (`model.getCurve`, which was `nil` on `layout-references.bin` only because that model had 0 curves), and existing sensor names/IDs (`system.getSource({category=CATEGORY_TELEMETRY_SENSOR, member=n})`). No Lua config API exists for mixes, flight modes, logic switches, variables, trims, trainer, checklist, RF channel ranges (`rf.modules[*].enabled` read works via `m:enable()`, write had no effect), or screens.
- **0 of 75 are inspector-only:** every field the native UI blocks or constrains (`physical_id`, `application_id`, free-text `model.bitmap`) is writable via 1.6.8 Lua.

Apart from sensor IDs (and arbitrary bitmap paths), single-field writes duplicate work the firmware already performs across every board and format—whereas the Rust tool writes only **X20 Pro AW FCC, format `0.1.37` (ETHOS 1.6.8)**.

PR `#136` (`747f1f6`, closes `#128`) decoded the remaining `0.1.37` variants and enums, added [SCHEMA_CATALOG.md](../SCHEMA_CATALOG.md) and 28 fixtures, and marked opaque bytes and unresolved enums. Because it is **decode-only**, it strengthens "keep and grow the decoder/catalog" without adding any duplicate write surface. `SCHEMA_CATALOG.md` and opaque-region surfacing are capabilities the simulator cannot provide.

The simulator also has no way to diff model files, query cross-references, lint a folder of models, print a model sheet, or batch-edit across models. That gap—plus offline/bulk sensor ID repair and an on-radio Lua ID-repair complement—is the tool's real value.

## 2. Feature-by-feature comparison

| Original editor feature | Simulator / Lua 1.6.8 equivalent | Decision |
| --- | --- | --- |
| Single-field edits: name, outputs, trims, extra trims, flight modes, trainer, RF spans, checklist, chart/widget settings (`edit.rs`, `channel_edit.rs`, `trims.rs`, `trainer.rs`, `radio.rs`, `sections_after.rs` encoders) | **Native menus** (72/75 fields fully writable, with range checks and live UI) | **Removed** write paths; keep decoding |
| Model bitmap (`model.bitmap`) | **Native picker only** (dropdown from `bitmaps/models/`, greyed out when empty; no free-text path). Lua `model.bitmap(path)` writes arbitrary strings | **Removed** single-field write |
| Curve point editor (`point_editor.rs`, `curves::encode_points`) | **Native curve editor** with live graph; Lua `c:point` also writes (clamped ±100 Y, integer X) | **Removed** |
| Curve reordering with reference remap (`order.rs`, `curves.order`) | **Native `Move`** in Curves popup remaps mix selectors (verified) | **Removed** |
| Sensor reordering (`order.rs`, `telemetry.sensors.order`) | **Native `Move`** in Telemetry row popup; verified on `layout-references.bin` to swap slots and remap `timers[0].start_condition` | **Removed** (redundant) |
| Logic-switch and variable rate/action edits (`logic.rs`, `variables.rs` encoders, JSON value entry) | **Native menus** (all fields verified natively editable; no Lua config API) | **Removed** |
| Ordered timer audio actions | **Native timer menu** (and `t:audioActions` in Lua) | **Removed** |
| Changing one sensor's Physical/Application ID in place | **None in native UI** (ID is greyed out). **Feasible via 1.6.8 Lua** (`system.getSource` + `:physId()`/`:appId()` + `model.dirty()`), verified byte-exact on `throttle-before` → `throttle-after` (modulo runtime/CRC) and preserving timer references | **Kept (core)** in desktop/CLI tool for offline/diff-driven repair; **add on-radio Lua repair script** (§4) |
| Bulk ID repair of a servo group; repair driven by a backup diff (`stage_group`, CLI `--set`) | One sensor at a time in Lua; no native backup diff | **Kept** |
| Add an S.Port sensor with chosen IDs (`append_sensor`) | **Not in native UI** (Telemetry page offers only `Discover`, `Create DIY sensor`, `Create calculated sensor`). Available via Lua `model.createSensor` | **Kept** for offline S.Port telemetry authoring |
| Copy/paste sensors and groups **between models** (`copy_sensor`, `paste_sensor`) | **Partial only:** Telemetry sensors, Mixes, Vars, and Flight modes have **no `Copy` item** at all. Curves, Logic switches, and Timers offer `Copy`, and Curve `Paste` was verified to survive switching models onto an existing slot—one at a time without reference remapping | **Kept and generalise** (unique for sensors/mixes/vars/FMs, groups, empty targets, and dependency remap) |
| Cascade delete with a list of what will be affected (`preview_sensor_delete`) | **No warning in native UI:** deleting a timer-referenced sensor shows only *"Are you sure you want to remove this sensor?"* | **Kept** the preview and sensor cleanup |
| Dependency tree, "references" / "referenced by" (`dependencies.rs`) | Not available | **Kept and grow** |
| Typed diff of two files, grouped by menu (`compare.rs`, CLI `diff --json`) | Not available | **Kept (core)** |
| Format documentation & byte inspector ([SCHEMA_CATALOG.md](../SCHEMA_CATALOG.md), CLI `bytes`, opaque/unresolved markers) | Not available | **Kept** (for format research and safe decoding) |
| Headless CLI with JSON output | Simulator automation requires JS glue around Emscripten | **Kept (core)** |
| Search across names, values and paths | Not available | **Kept** |
| Validate in ETHOS (`ethos-model-validation`, `simulator/validate.cjs`) | Uses the simulator as an oracle | **Kept and extend** |
| Save a copy and confirm it by reopening | Not relevant | **Kept** for telemetry operations |
| Keep the same format (no `0.1.37` → `0.2.x` upgrade) | 26.x simulators convert; 1.6.8 simulator keeps `0.1.37` | Small advantage only; focus on 1.6.8 first |

## 3. Slim-down architecture

### 3.1 Read-first Model Inspector

**Read-first `model-inspector`.** The tool opens one model, two models, or (in upcoming work) a folder of models. It decodes, documents ([SCHEMA_CATALOG.md](../SCHEMA_CATALOG.md)), compares, queries, and reports. It writes only for telemetry operations the radio UI cannot do or does badly: offline/bulk/diff-driven S.Port ID repair, S.Port draft authoring, sensor/group copy-paste, and previewed cascade cleanup. Everything else stays on the radio, simulator, or lightweight on-radio Lua utilities.

```mermaid
flowchart LR
  subgraph Keep["Kept (core)"]
    codec["Decoder + SCHEMA_CATALOG + byte ranges"]
    diff["Typed diff"]
    deps["Dependency graph"]
    cli["CLI / JSON"]
    val["Simulator read-back"]
  end
  subgraph Narrow["Narrowed telemetry writes"]
    bulk["Single / bulk S.Port ID repair"]
    xfer["Sensor add & copy/paste"]
    clean["Previewed cascade delete"]
  end
  subgraph Drop["Removed write paths"]
    fields["Per-field editors (72 native-writable fields + bitmap)"]
    reorder["Sensor & curve reorder"]
    curves["Curve point editor"]
    lsvar["Logic switch & variable editors"]
  end
  codec --> diff --> deps
  codec --> Narrow
```

### 3.2 What was removed

| Area | Action |
| --- | --- |
| `channel_edit.rs`, `order.rs`, `point_editor.rs` | Deleted (native outputs, reorder, and curve editors cover all of these) |
| `encode_*` functions and `.writable(...)` markers in `curves.rs`, `logic.rs`, `variables.rs`, `trainer.rs`, `radio.rs`, `trims.rs`, `sections_after.rs`, `prefix.rs`, `legacy.rs` | Deleted write encoders; kept all `decode*` functions |
| `edit.rs` field staging, `FieldEdit`, `EditFormat`, CLI `--field` | Reduced to sensor-ID repair (`--set`) and copy/verify helpers |
| Desktop `stage_field`, `stage_points`, `point_field`, single-field Stage UI, existing-sensor rename | Deleted; **Model settings** is read-only |
| Matching flows in `packaging/smoke.py` and workflow/codec write tests | Deleted write assertions; kept all decode/round-trip assertions |
| Fixtures that exist to prove an edit limit (`*-min`, `*-max`, `chart-*`, `var-step-*`, etc.) | **Kept**; they still prove decoding |

## 4. New capabilities the simulator can't provide

Ranked by value to pilots against effort, focused on **ETHOS 1.6.8 (`0.1.37`) first**.

### Tier 1: low effort, builds on existing code (plus on-radio Lua)

1. **On-radio Lua S.Port ID-repair tool (new script in `sloppy-ethos`).** A small system tool using `system.getSource({category=CATEGORY_TELEMETRY_SENSOR, member=n})` + `:physId(v)`/`:appId(v)` + `model.dirty()` to swap Physical IDs or XACT Application IDs in place at the field without losing sensor names, units, or timer/widget/LS/variable references. Unlike the Rust tool, it works across boards and binary formats (`0.1.37` verified byte-exact in 1.6.8; setters also succeeded unsaved on X20RS 26.1.0-RC2), complementing desktop diff/lint/bulk workflows.
2. **Readable diffs in git (`textconv`).** Add `ethos-model text model.bin` (stable sorted YAML/text dump, one line per path) and a `.gitattributes` recipe (`*.bin diff=ethos`) so `git diff`, GitHub Desktop, and VS Code show readable model history.
3. **Backup timeline.** Point the tool at a folder of dated backups (Suite backups, SD copies) and emit a per-model changelog: *"2026-05-02: throttle sensor App ID 6803 → 6802, Timer 1 alarm 30 → 37"*.
4. **Model health check (lint).** Rules run on one model or a `models/` folder (JSON/SARIF output):
   - duplicate S.Port keys, or IDs outside the XACT range
   - orphan curves, variables, logic switches, or sensors
   - references to empty slots or widgets pointing at missing sources (since native sensor delete gives no warning)
   - failsafe reminder off, throttle checklist off, missing name/bitmap
   - duplicate model names across the folder
5. **Where-used report and graph export.** Promote `dependencies.rs` to `ethos-model deps --format mermaid|dot|json` and add a "Where is this used?" panel for every object type, not only sensors.

### Tier 2: medium effort, clearly beyond what the simulator offers

6. **Cross-model transfer with remapping.** Copy telemetry sensors, mixes, variables, flight modes (none of which have native `Copy`), or curves/logic switches/timers/screen layouts from model A into model B (or N models), remapping slot references and previewing conflicts.
7. **Bulk changes across a folder ("fleet edit").** Rename sensor X everywhere, swap a receiver's Physical ID across every model using it, or apply a standard checklist with preview → save-copy → reopen-check.
8. **Model sheet / printout.** Markdown, HTML, or PDF summary of mixes, curves (with plots), switches, timers, telemetry, and screens.
9. **Three-way merge.** Combine non-conflicting changes across backup, current, and a third copy, listing conflicts by menu path.
10. **SD-card dependency check and bundle.** Verify that referenced `model.bitmap`, timer audio files, and `FxTask`/`FxView` Lua scripts exist in an SD-card tree, and optionally bundle into a shareable ZIP.

### Tier 3: uses the simulator as an engine instead of copying it

11. **Behaviour diff.** Use `_setAnalogPosition` and switch inputs to sweep sticks/switches for backup vs. current models and compare channel outputs (*"CH3 at full right aileron with SA down: 72% → 81%"*). Headless probe confirmed that `system.getSource({category=CATEGORY_CHANNEL, member=n}):value()` is readable in 1.6.8 Lua, so a small staged Lua helper can log channel outputs cleanly.
12. **Decoding `0.2.x` formats through the simulator (deferred until 1.6.8 capabilities stabilize).** Run the matching 26.2+ simulator headless to extract model JSON and feed it into the read-only diff, lint, and dependency layers while native `0.2.x` decoding proceeds.
13. **Upgrade preview.** Convert models through a target simulator before a firmware update and report what the conversion normalises or drops.

## 5. Finalized decisions & hardware verification checklist

### Finalized decisions

- **Name:** `model-inspector` (`ethos-model-inspector` desktop crate/executable/release tag; `ethos-model` CLI).
- **Removed edits:** Total removal of redundant single-field write paths (no hidden developer write flag).
- **Target firmware:** Focus on **ETHOS 1.6.8 (`0.1.37`)** first; add 26.x+ support after the 1.6.8 inspector capabilities are stable.

### Observed vs. still needs physical hardware testing

- **Observed in this review (headless simulator only):**
  - Pinned **X20 Pro AW FCC 1.6.8 WebSimulator**: all 75 previously writable paths checked (72 native-writable, 1 picker-only, 2 greyed out; 22 Lua-writable); native telemetry `Move` preserves timer slot references; native sensor `Delete` gives no dependency warning; Curves `Copy`/`Paste` survives switching models onto an existing slot; `CATEGORY_CHANNEL:value()` reads live channel output; Lua in-place ID repair matches `throttle-after.bin` byte-for-byte (apart from runtime/CRC) and preserves timer references on `layout-references.bin`.
  - Unpinned **X20RS 26.1.0-RC2 WebSimulator**: `:appId()` and `:physId()` setters succeeded in Lua without saving to disk.
- **Still needs the pilot to try on physical hardware:**
  1. **Persist & telemetry check on real radio (1.6.8 and 26.x):** run a minimal Lua ID-repair script on a copied/throwaway model, power-cycle the radio, confirm the edited `physId`/`appId` values persist on disk (especially on 26.x, where saving was not tested) and still receive live S.Port telemetry from the physical receiver/servo.
  2. **26.x UI check on hardware:** confirm whether sensor IDs remain greyed out in 26.x native UI and whether native `Copy`/`Paste` behaves identically on the target radio.
