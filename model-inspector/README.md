# ETHOS Model Inspector

Open **ethos-model-inspector.exe** on Windows x64. The inspector reads model backups locally, compares decoded settings across files, and exports verified telemetry S.Port ID or sensor-management changes to a new `.bin` file.

All other decoded model sections are strictly **read-only** in the desktop UI and CLI. Settings that are already natively editable on the radio or in the ETHOS simulator (names, timers, curves, mixes, logic switches, variables, trims, RF, trainer, checklist, screens) intentionally have no write path here; see the [redundancy review](docs/REDUNDANCY_REVIEW.md) and [field capability matrix](docs/FIELD_CAPABILITY_MATRIX.md).

To try it with synthetic data, open `examples/throttle-after.bin` as the current model and compare `examples/throttle-before.bin` as the backup. The four throttle sensors keep Physical ID `03` and change Application ID from `6803` to `6802`. In the source checkout these files are under `fixtures/`.

## Open, compare and repair telemetry IDs

1. Choose **Open current model…** (Ctrl+O), then **Compare earlier backup…** (Ctrl+B). You can also launch the inspector with one current file or with two paths in **backup, current** order.
2. In **Differences**, read the **Earlier backup** and **Current model** values. Use Ctrl+F to filter by field name or value. In the throttle example, filtering for `6803` finds the four changed Application IDs. **Model settings** lets you browse the decoded current model and inspect a field's bytes.
3. Select a changed ID with a unique sensor match to see its slot in the current model. Enter the intended hexadecimal ID and choose **Stage change**, or open the matched sensor in **Manage sensors**.
4. Choose **Preview edits**, read the **Current** and **Proposed** values, then choose **Save copy…** and enter a new filename. The inspector verifies the saved copy. Choose **Validate in ETHOS…** for an optional firmware read-back.

To open a model from a ZIP, choose the archive in either file picker, then
select the member to open. You can compare a ZIP member with a loose model or
with another ZIP member. The member path appears beside the archive name.
Archives are read directly. An archived current model opens in read-only mode.

Settings and differences follow the [FrSky Model Setup menu order](https://ethos-doc.frsky-rc.com/model-setup/overview/). File metadata and opaque regions appear after the radio's settings. All non-telemetry-ID rows display `Read only` (or `Opaque` / `Unresolved enum`) in **Model settings** for side-by-side inspection, byte views, and dependency analysis.

The ID shown by the backup is a comparison value. Choose repair values from your actual sensor configuration.

## Trace references and check model health

Use Tab to reach a result and the up and down arrows to move between rows. Choose **Dependencies** or press Shift+F10 on a row. **References** shows what that object uses. **Referenced by** shows what uses it. Follow a name and zero-based slot to see the next object. The referring field appears under each link. Switch direction at any step, use **Back** to retrace it or **Close** to return to the row. Following a link to an earlier step returns there.

Choose **Export graph…** to save the full current model dependency graph.
In **Dependencies**, choose **Export this object's graph…** to follow chains
into and out of the object currently shown. Exports reflect staged edits.
Choose text or JSON and save to a new file. Both formats include referring
fields, reference direction and coverage notes.

Choose **Health check** to check the current model, including staged edits. Incomplete sensor drafts are excluded. Use **Show** beside a finding to select its sensor or referring field. The check leaves the model unchanged. Run it again after staging a repair.

- A duplicate S.Port key means two or more sensor slots share the same module, band, routing, sub-ID, Physical ID and Application ID. The report lists every slot in the group.
- A missing reference identifies a field and a target outside a verified collection. RF enablement and other configuration preferences do not count as defects.
- **Coverage limits** identifies settings the inspector cannot fully trace. An object with no known incoming references may still be used on the radio or by external code. Treat unused-slot suggestions as informational.

See the [reference coverage matrix](docs/DEPENDENCIES.md) for supported relationships and limits.

## Browse dated model backups

1. Open **Backup history…** and choose the folder containing your dated backups. It scans loose files in `radio/models/` and its subfolders. Inside ZIPs, it reads models under `models/`, including `radio/models/`, directly into memory and skips scripts-only archives. Both `ETHOS_20260506-1430.zip` and `ETHOS_202605061430_A1B2.zip` sort by the date and time in the filename. Loose folders use year-first dates such as `2026-05-06`, `20260506`, or `2026/05/06`. Backups with the same date and time sort by path.
2. Choose a starting backup and model. The inspector follows the model across filenames, stored model names and telemetry key fingerprints. If it finds competing matches, choose the correct file under **Confirm model matches**. A missing or unresolved snapshot breaks the adjacent comparison.
3. Select a date pair to open **Differences** in read-only mode. Turn on **Show runtime changes** to include the model runtime counter. Backup sources stay untouched.

## Find models using an S.Port ID

1. Choose **Find S.Port ID…**, then choose **Choose models folder…**. One scan can include loose `.bin` models, `radio/models/` backup trees, and backup ZIPs. For a recognized backup, the scan skips `scripts/` and searches within `radio/` only under `radio/models/`. It also skips scripts-only ZIPs and leaves input files untouched.
2. Enter a hexadecimal **Physical ID** (`00–1B`), an **Application ID**, or both. Optionally narrow the list by **Module**, **Band**, **Routing (hex)**, or **Sub-ID** to tell similarly named sensors apart.
3. Review **Matched models** (with each matched slot, sensor name, Physical/Application IDs, route, sub-ID, unit, and edit access), **Unaffected models**, and **Unreadable or unsupported files** in separate lists.
4. Choose **Open model** or **Open slot N** on a matched entry. Editable loose X20 Pro AW models open in **Manage sensors** on that slot; X20RS and archived models open in read-only **Model settings**.

## Manage telemetry sensors

Choose **Manage sensors** to work on the open model. Its checkboxes, clipboard and edits stay in the same window as **Differences** and **Preview edits**. To start in this view directly, launch `ethos-model-inspector.exe --advanced` with a current file or the usual backup/current pair.

The whole sensor list opens in radio slot order. Click a column heading once to sort ascending, again for descending, and a third time to restore slot order. Type under **Sensor**, **Physical ID**, **Application ID** or **Route / sub-ID** to filter that column. Filters work together. For example, entering `03` under Physical ID and `6802` under Application ID shows the sensors matching both. Sorting and filtering keep checked sensors selected, including any hidden by a filter.

| To do this | Use these controls |
| --- | --- |
| Edit one ID | Click the Physical ID or Application ID value in the row. Type the new hexadecimal value and press Enter to stage it. Esc or leaving the cell cancels the edit. |
| Edit matching IDs | Click a sensor name. The editor highlights all S.Port sensors sharing its displayed Physical and Application IDs, including staged values. Review the group size and hidden count, enter either or both IDs, then choose **Stage group edit**. **Undo group IDs** removes pending ID edits for those sensors. |
| Choose sensors for copy or deletion | Use the checkboxes or **Select filtered**. These checks and the sensor clipboard stay independent of both ID editors. |
| Create or finish a sensor | Choose **Add sensor…**, enter its name and S.Port fields, then **Stage sensor**. You can stage an incomplete draft and finish it later with **Edit draft…**. **Preview edits** identifies the fields needed for export. |
| Duplicate sensors | Check a sensor or a group with matching IDs, choose **Copy selected**, then **Paste sensors**. For a group, enter the new Physical and Application IDs together. Each copy retains its settings and Sub-ID. |
| Remove sensors | Check the sensors and choose **Delete selected…**. The review lists the affected objects. **Cascade delete** includes direct and indirect dependents. Review any dependency warnings before choosing **Stage deletion**. |
| Review or start over | **Preview edits** shows what will be written to the copy. **Discard all staged edits…** restores the originally opened model in memory. **Save copy…** exports to a new filename. |

Group membership stays fixed while the editor is open, even if a new ID pair matches other sensors. Click a name again to calculate a new group. **Close group editor** keeps already staged edits.

For an addition to `fixtures/layout-references.bin`, try module `0`, band `1`, routing `0`, sub-ID `0`, Physical ID `05` and Application ID `6803`. The Inspector uses firmware-captured defaults for supported S.Port IDs. It can also copy and delete decoded calculated or DIY sensors.

To see a dependency before deleting anything, select a sensor in **Manage sensors**, choose **Dependencies** and follow **Referenced by**. In `layout-references.bin`, sensor 1 is used by timer 0, which has a Value widget. Cascading the deletion empties that widget's slot and preserves the other widgets' timer references. **Allow dependency warnings** is available when the preview reports unresolved risks. Unknown references can break.

After saving, reopen the copy to review its sensors and references. If edits leave duplicate S.Port keys, the Inspector shows the affected slots and asks for confirmation before export.

## Support

| Target | Supported workflow |
| --- | --- |
| Windows x64 | Native desktop browser, diff, telemetry ID staging and copy export |
| FrSky X20 Pro AW FCC, format `0.1.37` (ETHOS `1.6.8`) | Read-first inspection, diff, and dependency analysis across Plane, Glider, Helicopter, Multi and Other; offline repair of existing S.Port Physical/Application IDs and S.Port sensor management |
| FrSky X20RS, format `0.1.37` | Read-only inspection and backup comparison of decoded settings. The Inspector warns when a variant leaves part of a model opaque. |
| Non-telemetry settings | Read-only decoding and byte inspection; edit natively in ETHOS or the simulator (see [redundancy review](docs/REDUNDANCY_REVIEW.md)) |
| Existing S.Port telemetry | Physical IDs `00–1B`. The inspector displays the verified Application ID range for the selected XACT sensor and displays each field's edit capability. |
| Optional simulator read-back | ETHOS `1.6.8` preserves `0.1.37`. Format compatibility focuses on `1.6.8` / `0.1.37` first before expanding to `26.x+`. |
| Other model boards or formats, including versions older than `0.1.37` | The Inspector reports them as unsupported. Backup history lists them under **Backup warnings**. |
| Physical radio | Hardware verification is pending |

Opaque sections are available in the byte inspector.

The bundled `examples/sensor-variants.bin` illustrates sensors with editable Physical IDs and read-only Application IDs.

## Optional firmware read-back

After exporting a copy, choose **Validate in ETHOS…** and select an extracted, supported X20 Pro AW FCC WebSimulator directory. This optional action requires Node.js and the matching FrSky JavaScript and WASM assets. The report shows the input and read-back formats, firmware diagnostics and detected changes. See the [format evidence](FORMAT.md) for pinned runtimes and conversion cases.

## Command line

The ZIP also includes **ethos-model.exe**. These examples inspect, compare a backup to a current file, and repair the Application ID of sensor slot 2. Slot numbers start at zero. `-` preserves the existing Physical ID.

```powershell
.\ethos-model.exe inspect current.bin
.\ethos-model.exe graph current.bin
.\ethos-model.exe graph current.bin --target 'timers[0]' --json
.\ethos-model.exe health current.bin
.\ethos-model.exe health C:\Backups --json
.\ethos-model.exe diff backup.bin current.bin --json
.\ethos-model.exe timeline C:\Backups --model "My Glider" --json
.\ethos-model.exe fleet-find C:\Models --physical-id 03 --application-id 6803 --json
.\ethos-model.exe preview current.bin --set 2:-:6803
.\ethos-model.exe repair current.bin --output repaired.bin --set 2:-:6803
```

For `fleet-find`, supply `--physical-id`, `--application-id`, or both (and optional `--module`, `--band`, `--routing`, `--sub-id`) to list matched models and slots, unaffected models, and unreadable or unsupported files separately without modifying any input files.

For a timeline, `--model` also accepts a filename or a path to a specific backup file. Use a selector like `ETHOS_202605061430_A1B2.zip::radio/models/Glider/MyGlider.bin` to start from a particular ZIP member. JSON reports the archive as `path` and the file inside it as `archive_member`. Omit `--json` for a readable report. Use `--include-runtime` to include the runtime counter. When the report lists ambiguous candidates, pass the displayed `--select` value, for example `--select 1=0`. These zero-based indices identify a snapshot and one of its model files. Repeat the option to confirm additional dates.

### Dependency graph export

`graph` reads one model and writes the same decoded relationships used by the
desktop **Dependencies** view to standard output. The full export includes
decoded objects with no known links. Pass `--target` the exact object path shown
in the graph, including the zero-based slot when present. The export follows
chains of references into the target and chains out of it, even across cycles.
Each edge points from the referring object to the referenced object and shows
the field that stores the reference.

With `--json`, `target` is the selected path or `null` for a full export.
`nodes` have a `path` and readable `label`. Each entry in `edges` has a
`from` path, a `to` path, a `field` and a `status` of `resolved`, `missing`
or `unresolved`. See `coverage` in either output for model-wide limits and
the [reference coverage matrix](docs/DEPENDENCIES.md) for supported relationships.
An unknown target or unreadable model produces an error on standard error.

### Health reports

Pass a single `.bin` or a [dated backup root](#browse-dated-model-backups). Folder checks use the same loose-file and ZIP discovery rules as backup history. Each model is checked independently, including different versions of the same model.

With `--json`, a file report contains `defects`, `coverage` and `unused`. Each defect has a `kind`. A `duplicate_sport_key` includes `slots` and all six numeric key fields. A `missing_reference` includes `owner`, `field` and `target` paths. A folder report contains `models` (each with `date`, `model` and `report`) and scan `warnings`. A fatal read error goes to standard error.

| Exit code | Meaning for `health` |
| --- | --- |
| `0` | No defects found in decoded settings. Check `coverage` for limits. |
| `1` | Read or format error, no readable models, or an incomplete folder scan. Inspect available results and warnings. This takes precedence over `3`. |
| `2` | Invalid command arguments. |
| `3` | At least one confirmed defect. |

## Build and verify from source

Install a native Windows x64 Rust toolchain and run the following commands in `model-inspector/`. The default build and tests use the checked-in fixtures. The desktop package includes both executables, documentation, and the optional validation adapter.

```powershell
cargo fmt --all -- --check
cargo test --locked --workspace --all-targets
.\packaging\build.ps1
```

The package is created in Cargo's `target/package/` directory. To exercise the packaged Windows controls, extract the ZIP and run the following commands from `model-inspector/`, replacing `C:\scratch\inspector` with the extracted directory.

```powershell
python -m pip install pywinauto==0.6.9
python packaging/egui_smoke.py C:\scratch\inspector fixtures
python packaging/smoke.py C:\scratch\inspector fixtures
```

The first smoke test drives the packaged egui interface. The second covers the advanced sensor-management controls. Supply `--runtime C:\sim\X20PROAW-FCC-1.6.8` to test the optional validation button using a separately installed Node.js.

Desktop builds run in the dedicated **ETHOS model inspector** workflow. A tag of the form `ethos-model-inspector-v<VERSION>` prepares a draft desktop release after the package, portable codec and Windows package smoke jobs pass. A rerun can refresh an existing draft. If the release has already been published, its assets are preserved.
