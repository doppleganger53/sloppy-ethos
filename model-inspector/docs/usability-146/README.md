# Choosing a Windows UI for the ETHOS Model Inspector

**Use egui/eframe for the Inspector desktop UI.** The pilot preferred the egui presentation and found it easier to navigate and examine the data. The comparison prototype shows the direction of a change at both window widths. Carry its layout into the packaged backup-to-repair workflow. [Issue #146](https://github.com/doppleganger53/sloppy-ethos/issues/146)

The initial recommendation favored NWG because its verified repair workflows and existing Windows tests made it cheaper to improve. The pilot's feedback tipped the decision toward egui. The estimate for migration through packaged QA is 7–12 engineer-days. Keyboard access to individual results and correct screen-reader identification of their values are the main gaps in the prototype.

## The comparison task

Start from an empty window. Open `throttle-after.bin` as the current model, compare `throttle-before.bin` as its backup, and identify which Application ID changed and in which direction. Both are public, simulator-generated X20 Pro AW FCC fixtures from ETHOS 1.6.8 (format `0.1.37`). The answer is four S.Port sensors, from `6803` in the backup to `6802` in the current file. Their Physical ID stays `03`. A difference alone does not establish which ID belongs on the aircraft. [Fixtures and provenance](../../fixtures/manifest.json)

The packaged walkthrough also followed a telemetry sensor to its timer and screen widget, then previewed a one-sensor repair and verified the exported copy against the CLI. The challenger covers the two-file comparison. These were scripted observations on Windows 11 x64. A pilot's unaided completion time and a screen reader's spoken output remain to be tested. [Native task outcomes, keyboard trace and DPI captures](native-baseline.md) · [Run the egui prototype](../../prototypes/usability-egui/README.md)

## What the pilot sees

**Packaged Inspector.** The banner names Current first. In the table the first value belongs to Backup, and the heading that would identify it has zero height. The preview reuses that position for Current. At 125% Windows scaling the default package also clips the open, compare and search labels. In the laptop window the ID controls fit, but the route/sub-ID text ends in an ellipsis. [Staged repair preview](native-preview.png) · [Laptop window](native-telemetry-laptop.png)

![Packaged Differences at 125 percent scaling, with four telemetry changes and no headings over their values](native-differences-display.png)

**egui 0.38.0.** From an empty window, Ctrl+O and Ctrl+B opened the two system file dialogs. All four changed IDs appeared under **Telemetry**, above the file checksum. Ctrl+F reached an edit named **Filter changes**, and typing `6803` reduced the list from five results to four. At laptop width the prototype puts a file-role label beside each value. Three complete changes fit before scrolling. Keep those labels and the separate metadata group in the production egui view. [Laptop capture with keyboard focus](egui-differences-laptop.png)

![egui Differences at 125 percent scaling, with visible Earlier backup and Current model headings](egui-differences.png)

**Assistive access.** The packaged Inspector exposes each change as a Windows list item with child values, but the list has no accessible name and its search box is named **Physical ID (hex)**. In egui, Tab cycles through the two file buttons and the correctly named filter. AccessKit exposes the wide result cells as individual Text elements. A screen reader cannot obtain a table, row or header relationship from that tree, and Tab does not land on a result. A production port would need to supply and test those relationships. [Native UIA and focus trace](native-baseline.md#keyboard-and-accessible-names)

### Startup and offline footprint

The same probe launched both release executables against the throttle pair with only Windows system directories on the child process's PATH. Timing ran from process creation until UIA could find the first throttle field and both ID values. It polled every 10 ms, discarded a warm-up per executable and alternated launch order. Both showed the change in about a quarter of a second on this host. The samples overlap.

| Windows x64 build | Five warm-cache times (ms) | Median | Size on disk |
| --- | --- | ---: | ---: |
| Packaged NWG Inspector 0.1.0 | 229, 235, 214, 227, 238 | 229 ms | 2,412,544-byte GUI executable. Full offline ZIP with CLI, licenses, docs and fixtures is 2,555,667 bytes. |
| Read-only egui comparison prototype | 246, 230, 218, 225, 223 | 225 ms | 14,831,616-byte stripped executable. The build imports Windows OpenGL and UI Automation. |

Both binaries used the native GNU x64 Rust toolchain. The prototype used eframe's **glow** renderer and AccessKit. This test covers a working graphics driver on one Windows 11 machine. Cold start, other GPUs and full egui repair-workflow performance remain unmeasured.

To repeat from this directory, install the packaged smoke dependency (`pywinauto==0.6.9`) and supply the two built executables. The fixture paths are resolved from the checkout. [Timing probe](measure_startup.py)

```powershell
python measure_startup.py C:\scratch\inspector\ethos-model-inspector.exe ..\..\prototypes\usability-egui\target\release\inspector-usability-egui.exe
```

## Why prototype egui?

The selection criteria were a legible answer at laptop width, keyboard and assistive access to both values, and the cost of keeping the existing offline Windows ZIP usable. All four candidates were screened against the same two-file task. Only NWG and egui were executed.

| Candidate | From two backups to Differences | Keyboard, assistive technology and dense views | Windows delivery, smoke and maintenance |
| --- | --- | --- | --- |
| **Native Windows GUI (NWG)** | The file dialogs call the existing session. Its report-style list contains Field, Backup, Current and Change, with their headings hidden in the tested package. | Win32 supplies list and tree selection, keyboard behavior and UI Automation (UIA) proxies. The Inspector controls names, focus order and column sizing. | Ships today with no web runtime. Keep the ZIP, file dialogs and Win32 smoke selectors. The project owns its hand-positioned layout. Toolkit license is MIT. [NWG](https://github.com/gabdube/native-windows-gui) · [Windows control support](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-controlsupport) |
| **egui / eframe** | Rust calls the same codec directly. A prototype can try explicit file roles and reflow the same rows without changing the decoder. | AccessKit can expose controls through UIA. Built-in table support can render only visible rows. Column associations, focus, multiselection and a keyboard-operable dependency tree need implementation and testing. | Builds a native executable. The renderer adds graphics requirements. Existing HWND-based row and tree checks need semantic replacements. MIT or Apache-2.0. Selected as the lowest-cost way to test a different layout. [egui](https://github.com/emilk/egui) · [Accessibility](https://github.com/emilk/egui/blob/main/docs/accessibility.md) · [Table rows](https://docs.rs/egui_extras/latest/egui_extras/struct.TableBody.html) |
| **Tauri 2** | A local HTML view could pass the ordered paths to a Rust command and render its returned rows in a semantic table. CSS can reflow or scroll narrow columns. | HTML supplies headers and native focusable elements. A selectable dependency tree or treegrid needs explicit arrow-key movement, expansion and focus management. | Requires WebView2. With a missing runtime, the default bootstrapper needs internet. Tauri estimates roughly 127 MB extra for an offline installer. Budget for frontend/Rust integration and WebDriver smoke selectors. MIT or Apache-2.0. Screened out on offline deployment and migration cost. Startup unmeasured. [Architecture](https://v2.tauri.app/concept/architecture/) · [Windows packaging](https://v2.tauri.app/distribute/windows-installer/) · [WebDriver](https://v2.tauri.app/develop/tests/webdriver/) · [Treegrid keyboard pattern](https://www.w3.org/WAI/ARIA/apg/patterns/treegrid/) · [License](https://github.com/tauri-apps/tauri) |
| **Slint** | Bind the ordered Rust result model to a declarative `StandardTableView`. Its current-row support and layout constraints suit the comparison screen. | The Winit backend supports AccessKit. Selection semantics, header announcements and dependency tree interaction need tests. | Compiled UI can ship offline with a chosen renderer. Maintaining a second UI language and its Rust bindings, plus replacing HWND selectors, adds work across each existing view. The GPLv3 option suits the Inspector's GPL-3.0-only license. Screened out because the extra binding work buys no demonstrated advantage on this Windows flow. Startup unmeasured. [Table](https://docs.slint.dev/latest/docs/slint/reference/std-widgets/views/standardtableview/) · [AccessKit feature](https://docs.rs/crate/i-slint-backend-winit/1.19.0) · [Winit backend](https://docs.slint.dev/latest/docs/slint/guide/backends-and-renderers/backend_winit/) · [License options](https://slint.dev/get-started) |

### Estimated implementation effort

Planning ranges in engineer-days for one developer familiar with this codebase. They assume the existing decoder, writer, validation adapter and fixtures are reused.

| Choice | Estimated work through packaged QA | Main cost |
| --- | ---: | --- |
| Keep NWG | 2–4 days | Repair the comparison layout, labels, focus and dependency entry point. Extend existing smoke checks. |
| Migrate to egui | 7–12 days | Recreate selection, dialogs, dependency tree, staged edits and UIA checks. Verify graphics and ZIP behavior. |
| Migrate to Slint | 8–14 days | Bind existing session state into the UI model, port dialogs and tree navigation, and replace control tests. |
| Migrate to Tauri | 10–16 days | Add a Rust/frontend command boundary, port screens, cover keyboard behavior, and test offline WebView2 delivery. |

## egui delivery in #147

Start with the prototype's comparison view. Connect it to the Inspector's existing Rust session so a selected change can lead to its telemetry object, staged repair, preview and verified copy. Use the packaged NWG workflow and the CLI's output as references while porting the remaining views. [Inspector session](../../crates/ethos-model-inspector/src/session.rs) · [Packaged baseline](native-baseline.md)

| Priority | Pilot task and change | Packaged acceptance check |
| --- | --- | --- |
| 1 | **Read a change and preview a repair.** Retain the egui headings **Earlier backup** and **Current model**, the compact per-value labels and the separate File group. In the preview, label the values **Current** and **Proposed**. | At 96 and 120 DPI, identify `Throttle amps`, read `6803 → 6802`, stage `6802 → 6803` for slot 0 and save a new copy. Verify the exported bytes against the CLI and verify both input files against their originals. |
| 2 | **Follow a dependency or repair the selected sensor.** From a changed telemetry field, offer an action that selects its current object in Telemetry IDs. Enable it only when the existing match resolves uniquely. Provide a visible **Dependencies** action on supported rows. Handle the Menu key and Shift+F10 on the focused row. | On the throttle fixture, land on the matching current sensor. On `layout-references.bin`, use only the keyboard to follow sensor 1 to timer 0 and its Value widget. Restore focus to the selected row on close. Leave ambiguous, deleted and unresolved objects without a repair shortcut. |
| 3 | **Move through results by keyboard.** Retain Ctrl+O/B/F, give the results a visible focus stop, and support arrow keys to select a change. Expose each field, its file roles and values together through AccessKit in both layouts. | Use Tab and Shift+Tab through the flow. Query the packaged app through Windows UIA and verify which file owns each value in a selected row. Check the spoken result with a screen-reader user. |
| 4 | **Use the offline ZIP on a laptop.** Preserve compact reflow and access to full field names. Migrate HWND-specific result selectors in the smoke tests to egui's UIA names and roles. Keep the native file-dialog checks. | From the extracted ZIP, check long names, empty results, ambiguous matches and errors at both DPIs. Exercise dependency navigation, grouped edits, copy export and the optional simulator read-back from their normal entry points. |

**Regression to carry into the egui smoke test.** NWG 1.0.13 set `LVS_NOCOLUMNHEADER` during construction. The baseline had correct stored captions and a zero-height header at both tested DPIs. Reading the cell values alone missed that defect. Check the visible file-role labels as well as their accessible associations in the new build. [NWG implementation](https://docs.rs/native-windows-gui/1.0.13/src/native_windows_gui/controls/list_view.rs.html#985-990) · [Existing smoke checks](../../packaging/smoke.py)

**Folder discovery handoff.** The timeline owns directory scanning, chronology and confirmation of uncertain model matches. After the pilot confirms a pair, it should pass the earlier and current file paths into the same Differences flow. The explicit file pickers remain useful for testing and for backups outside a timeline. [Folder discovery #142](https://github.com/doppleganger53/sloppy-ethos/issues/142) · [Desktop delivery #147](https://github.com/doppleganger53/sloppy-ethos/issues/147)
