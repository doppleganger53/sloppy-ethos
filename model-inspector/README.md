# ETHOS Model Inspector

Open **ethos-model-inspector.exe** on Windows x64. The inspector reads model backups locally, compares decoded settings across files, and exports verified telemetry S.Port ID or sensor-management changes to a new `.bin` file.

All other decoded model sections are strictly **read-only** in the desktop UI and CLI. Settings that are already natively editable on the radio or in the ETHOS simulator (names, timers, curves, mixes, logic switches, variables, trims, RF, trainer, checklist, screens) intentionally have no write path here; see the [redundancy review](docs/REDUNDANCY_REVIEW.md) and [field capability matrix](docs/FIELD_CAPABILITY_MATRIX.md).

To try it with synthetic data, open `examples/throttle-after.bin` as the current model and compare `examples/throttle-before.bin` as the backup. The four throttle sensors keep Physical ID `03` and change Application ID from `6803` to `6802`. In the source checkout these files are under `fixtures/`.

## Open, compare and repair telemetry IDs

1. Choose **Open current model…** (Ctrl+O), then **Compare earlier backup…** (Ctrl+B). You can also launch the inspector with one current file or with two paths in **backup, current** order.
2. In **Differences**, read the **Earlier backup** and **Current model** values. Use Ctrl+F to filter by field name or value. In the throttle example, filtering for `6803` finds the four changed Application IDs. **Model settings** lets you browse the decoded current model and inspect a field's bytes.
3. Select a changed ID with a unique sensor match to repair it directly. **Show in Telemetry IDs** takes you to its slot in the current model. Enter the intended hexadecimal ID and choose **Stage change**.
4. Choose **Preview edits**, read the **Current** and **Proposed** values, then choose **Save copy…** and enter a new filename. The inspector verifies the saved copy. Choose **Validate in ETHOS…** for an optional firmware read-back.

Settings and differences follow the [FrSky Model Setup menu order](https://ethos-doc.frsky-rc.com/model-setup/overview/). File metadata and opaque regions appear after the radio's settings. All non-telemetry-ID rows display `Read only` (or `Opaque` / `Unresolved enum`) in **Model settings** for side-by-side inspection, byte views, and dependency analysis.

The ID shown by the backup is a comparison value. Choose repair values from your actual sensor configuration.

Use Tab to reach a result and the up and down arrows to move between rows. For an object with decoded dependencies, choose **Dependencies** or press Shift+F10 on its row. **Referenced by** shows what relies on the object. Select a link to follow it, **Back** to retrace it, or **Close** to return to the result.

## Manage telemetry sensors

Choose **Advanced tools…** for group editing, adding, copying or deleting sensors. This opens the classic Inspector in a separate window with the same files. Save or undo pending edits first. After saving a repair, Advanced tools opens the verified copy as the current model. You can also launch `ethos-model-inspector.exe --advanced` with the usual file arguments.

- In **Telemetry IDs**, choose **Add sensor…** to start with blank S.Port fields. The inspector uses firmware-captured defaults for the entered Application ID and Sub-ID. **Preview edits** lists the required fields for any incomplete row. For an example, use module `0`, band `1`, routing `0`, sub-ID `0`, Physical ID `05` and Application ID `6803` in `fixtures/layout-references.bin`.
- Select a row, choose **Copy**, then **Paste**. The new entry retains the source settings. Change a pasted S.Port entry's IDs before exporting if it duplicates another key. **Edit sensor…** is available only for incomplete staged drafts.
- To edit a servo group, Ctrl-click or Shift-click its S.Port rows with matching Physical and Application IDs. Enter the IDs once and choose **Stage change**. **Undo staged** clears the selected rows' ID edits together.
- **Copy** also accepts a matching group. **Paste** prompts for the copied group's IDs before adding the rows. Each copy retains its own Sub-ID, settings, and existing reference targets.
- Right-click a row in **Model settings** or **Telemetry IDs** and choose **Dependencies**. Select **References** or **Referenced by** to choose the direction, then expand the tree from the selected object. The tree omits links back to earlier objects in the same branch.
- Use Ctrl-click or Shift-click to select sensor rows and choose **Delete selected…**. Turn on **Cascade delete** to include direct and indirect dependents in the preview. If warnings remain, choose **Allow dependency warnings** to proceed. The inspector clears known references to removed objects in retained records. Unknown references may break. **Stage deletion** applies the displayed list. Cascaded widgets become empty slots in the same screen layout.
- **Save copy…** uses a new filename. Reopen the copy to review retained sensors and references. In the example fixture, deleting `telemetry.sensors[1]` cascades to `timers[0]` and its Value widget. The two other widgets continue to reference their original timers in the new slots.

The dependency tree covers decoded model sources and curve selectors. The delete preview reports references from fixed model settings and incomplete dependency coverage. The inspector verifies the resulting structure before staging a deletion. If staged edits leave duplicate S.Port keys, **Save copy…** shows the affected slots and lets you confirm the export. Blank entry creation covers S.Port identities with captured defaults. The inspector can copy and delete decoded calculated and DIY entries.

## Support

| Target | Supported workflow |
| --- | --- |
| Windows x64 | Native desktop browser, diff, telemetry ID staging and copy export |
| FrSky X20 Pro AW FCC, format `0.1.37` (ETHOS `1.6.8`) | Read-first inspection, diff, and dependency analysis across Plane, Glider, Helicopter, Multi and Other; offline repair of existing S.Port Physical/Application IDs and S.Port sensor management |
| Non-telemetry settings | Read-only decoding and byte inspection; edit natively in ETHOS or the simulator (see [redundancy review](docs/REDUNDANCY_REVIEW.md)) |
| Existing S.Port telemetry | Physical IDs `00–1B`. The inspector displays the verified Application ID range for the selected XACT sensor and displays each field's edit capability. |
| Optional simulator read-back | ETHOS `1.6.8` preserves `0.1.37`. Format compatibility focuses on `1.6.8` / `0.1.37` first before expanding to `26.x+`. |
| Other model boards or formats | The inspector reports the unsupported target when opening it |
| Physical radio | Hardware verification is pending |

Opaque sections are available in the byte inspector.

The bundled `examples/sensor-variants.bin` illustrates sensors with editable Physical IDs and read-only Application IDs.

## Optional firmware read-back

After exporting a copy, choose **Validate in ETHOS…** and select an extracted, supported X20 Pro AW FCC WebSimulator directory. This optional action requires Node.js and the matching FrSky JavaScript and WASM assets. The report shows the input and read-back formats, firmware diagnostics and detected changes. See the [format evidence](FORMAT.md) for pinned runtimes and conversion cases.

## Command line

The ZIP also includes **ethos-model.exe**. These examples inspect, compare a backup to a current file, and repair the Application ID of sensor slot 2. Slot numbers start at zero. `-` preserves the existing Physical ID.

```powershell
.\ethos-model.exe inspect current.bin
.\ethos-model.exe diff backup.bin current.bin --json
.\ethos-model.exe preview current.bin --set 2:-:6803
.\ethos-model.exe repair current.bin --output repaired.bin --set 2:-:6803
```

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
