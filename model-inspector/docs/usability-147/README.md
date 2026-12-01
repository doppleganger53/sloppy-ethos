# Packaged Inspector comparison and repair

**A changed Application ID now leads directly to its repair.** The earlier build displayed two values without visible column captions and required a separate search in Telemetry IDs. The packaged egui view labels both file roles, puts the checksum under **File metadata**, and opens the matched sensor’s ID editor from the selected change. The pilot preferred egui during the framework review. This walkthrough tested the production executable from the Windows x64 ZIP with synthetic files. [Framework decision and baseline](../usability-146/README.md)

## Read and repair one change

| Task | Observed in the extracted ZIP |
| --- | --- |
| Open and compare | From an empty window, Ctrl+O opened `throttle-after.bin` as current and Ctrl+B opened `throttle-before.bin` as the earlier backup through the Windows file pickers. Four sensors changed Application ID from `6803` to `6802`. The fifth difference was the file checksum. Filtering on `6803` returned exactly four rows. |
| Find the right result by keyboard | Ctrl+F focused the edit named **Filter**. Tab and Shift+Tab moved between Throttle amps and Throttle volts. Down and Up moved the active result. The first row's Windows UI Automation name included its field, **Earlier backup: 6803**, **Current model: 6802** and **Change: Changed**. Enter focused **Application ID (hex)** for that result. |
| Preview and save | On Throttle amps, changed Application ID to `6803` and chose **Stage change**. **Preview edits** showed **Current** `6802`, **Proposed** `6803`, slot 0. The Windows save dialog wrote a new file. Its bytes matched a separate packaged CLI repair. Both source files stayed byte-identical. [Selected repair](egui-selected-repair.png) · [Prior preview](../usability-146/native-preview.png) · [Current preview](egui-preview.png) |
| Follow a moved sensor | Compared `throttle-after.bin` as the earlier backup against `throttle-reordered.bin` as current. **Show in Telemetry IDs** took the result labelled with earlier slot 0 to the focused **Throttle amps [1]** in the current file. Staging and saving a repair produced the same bytes as a packaged CLI edit of current slot 1. |
| Follow a dependency | In **Telemetry IDs** on `layout-references.bin`, Shift+F10 on **Repeated [1]** opened its dependencies. **Referenced by** led to `Ref timer (timers[0])` and then `screens[0].widgets[1]`. Back returned to the timer and Close restored keyboard focus to the selected sensor. The Menu key and the visible **Dependencies** button also opened the selected sensor. [Prior mouse-only entry point](../usability-146/native-baseline.md#keyboard-and-accessible-names) |
| Validate the saved copy | **Validate in ETHOS…** opened the Windows folder picker. The pinned X20 Pro AW FCC 1.6.8 JavaScript/WASM runtime loaded and resaved the disposable model with status `ok`, source and result format `0.1.37`. The exported file stayed byte-identical. |

## Before and after on the same fixtures

![The packaged Differences view shows navigation focus on Throttle amps, earlier and current values, and a separate file metadata group.](egui-differences-display.png)

| Configuration | Before | After |
| --- | --- | --- |
| 96-DPI application layout | File actions clipped. The list's header measured zero height. [Native 96 DPI](../usability-146/native-differences-96.png) | Both role headings, all four ID changes, file actions and the focus border fit in the wide client. [egui 96 DPI](egui-differences-96.png) |
| 120-DPI display at 125% | Windows scaled the native app. The file roles above the table remained invisible even with its high-DPI override. [Native default](../usability-146/native-differences-display.png) · [Native at 120 DPI](../usability-146/native-differences-120.png) | The default package reported 120 DPI. A separate header for **File metadata** distinguishes the checksum. Windows UI Automation reported visible positive-size bounds for the group names and file-role headers. [egui at 120 DPI](egui-differences-display.png) |
| Compact client | The native navigation tree and long route text needed horizontal scrolling or clipped. [Native laptop view](../usability-146/native-telemetry-laptop.png) | At 852 × 603 physical pixels, each field shows the earlier and current labels on their own lines. The focused row stays visible. A long backup filename wraps onto a second line. Reading lower rows requires scrolling. [Compact comparison](egui-differences-laptop.png) · [Long backup filename](egui-long-filename.png) |

Both 96- and 120-DPI captures used the same 2560 × 1600 Windows 11 display at 125%. The new 96-DPI image is a foreground capture of Windows scaling a 96-DPI child process (`__COMPAT_LAYER=DPIUNAWARE`). The new wide client measured 1250 × 850 physical pixels in both captures. The native 96-DPI baseline shows unscaled application pixels. A physical display set to 100% was unavailable.

## Ambiguity, errors and advanced tools

- The smoke generated a copy of the public `id-conflict.bin` fixture with two changed, indistinguishable **Twin** sensors. Selecting the **Ambiguous** result explained that their individual changes could not be assigned to a current sensor. Both the stage action and the jump to Telemetry IDs were absent.
- The empty app supplied an opening instruction and disabled Compare. Comparing a model with itself reported **No decoded differences**. A filter without a match reported **No rows match this filter**. Attempting to replace the open model with an unsupported `99.1.37` file displayed the format error and preserved the previous pair.
- **Advanced tools…** launched the packaged Win32 editor. Its existing smoke walked sensor add/copy/paste, bulk edits, cascading deletion, mixed and multirotor changes, read-only settings, dependencies, optional firmware validation and verified-copy export. [Advanced automation](../../packaging/smoke.py)

## Reproduce

Build and extract the package on Windows x64, then run both smoke commands from the [desktop build guide](../../README.md#build-and-verify-from-source). Both support `--runtime PATH` for the verified FrSky runtime and its separately installed Node.js. The [default UI smoke](../../packaging/egui_smoke.py) additionally accepts `--evidence DIRECTORY` to save client screenshots with Pillow 11.3 or later. Use a foreground Windows desktop for the keyboard and image checks.

A pilot session on the delivered build is still open. The remaining questions are whether a pilot can identify the change direction unaided, whether a screen reader speaks both file roles clearly, and whether the compact layout or the handoff to Advanced tools slows down a repair. The automation checked Windows UI Automation names, focus and resulting bytes. Hardware and spoken screen-reader output were outside this run.
