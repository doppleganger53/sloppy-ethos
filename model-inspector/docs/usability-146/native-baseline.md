# Packaged native Inspector walkthrough

**The four expected throttle ID changes appear immediately after comparison. The table hides the headings that tell a pilot which value belongs to the backup.** In the file banner, Current comes first. In Differences, Backup comes first. When the pilot stages a repair, the same table positions switch to Current and Proposed.

This was a scripted Windows usability walkthrough using synthetic models. The task outcomes below were observed through the packaged controls. No pilot or screen-reader user participated.

## Walkthrough

| Pilot task | Action and observed outcome | Where a pilot can get stuck |
| --- | --- | --- |
| Open a current model | From the empty app, **Open current…** accepted `examples/throttle-after.bin` and displayed 641 settings rows for a Plane. | The caption clips on the default 125% display. The initial Tab stop in the comparison view is Search, before either file action. |
| Compare a backup and find a change | **Compare backup…** accepted `examples/throttle-before.bin` and selected Differences. Four throttle sensors changed Application ID from `6803` to `6802`. Physical ID stayed `03`. A fifth row showed `header.crc`. | Both values and the CRC have the same visual treatment. There are no visible headings, and the CRC competes with the operational changes. |
| Follow a dependency | Opened `fixtures/layout-references.bin`, selected the second **Telemetry IDs** row and opened **Dependencies** from its right-click menu. **Referenced by** led from `Repeated (telemetry.sensors[1])` to `Ref timer (timers[0])`. Expanding that timer revealed `screens[0].widgets[1]`. | The action has no visible button. Neither Shift+F10 nor the Menu key opened the menu from the selected, focused row. The two direction choices matter because this sensor's outgoing References branch is empty. |
| Stage and preview | On the throttle pair, searched **Telemetry IDs** for `6802`, selected **Throttle amps [0]**, kept Physical ID `03`, entered Application ID `6803`, then chose **Stage change** and **Preview edits**. One row showed `Throttle amps / Application ID`, `6802`, `6803`, `0`. | The preview heading reads **Staged changes**. Neither the direction of the proposed edit nor the meaning of the trailing slot number is labelled on screen. |
| Save a copy | **Save copy…** exported a new 611-byte model. The packaged CLI reopened it and produced identical bytes with `repair --set 0:-:6803`. The package smoke verified both source files were unchanged. | The status line directs the pilot to **Save copy…** after staging. The pilot still has to interpret the unlabelled preview before approving that action. |

![Differences, with the first four rows showing throttle IDs and the last row showing the CRC, on the 125% Windows display](native-differences-display.png)

[Dependency tree for the selected telemetry sensor](native-dependency.png) · [Staged Application ID repair](native-preview.png)

## Keyboard and accessible names

- With no row selected in Differences, Tab from the main window reached **Search → navigation tree → table → Open current… → Compare backup… → Search**. From **Open current…** in the staged preview, Tab reached **Compare backup… → Preview edits → Save copy…** before returning to the search/tree/table group. Disabled controls were skipped.
- Windows UI Automation (UIA) exposed the difference rows as ListItems with child text for the field, backup value, current value and change kind. The list had an empty accessible name. The tree's name was the file banner. Search was announced to UIA as **Physical ID (hex)**.
- In Telemetry IDs, the Physical ID edit had an empty accessible name. The Application ID edit inherited the changing status hint **Application ID 6800–680F. Enter hexadecimal IDs.** These are UIA provider readings. Spoken output and braille navigation still need a human assistive-technology check.
- Win32 reported all four intended column names (`Field`, `Backup`, `Current`, `Change`). The list's style was `0x50814009`, including `LVS_NOCOLUMNHEADER`. The header control existed and reported a zero-height client rectangle at both DPIs. A direct on-screen capture independently confirmed the missing headings.

## DPI and laptop window

| Configuration | What was visible |
| --- | --- |
| 96-DPI application layout, 1060 × 660 logical client | The original package reported `GetDpiForWindow = 96`. Its **Open current…**, **Compare backup…** and **Search** labels were clipped. Table text was noticeably smaller than the navigation text. [Unscaled application pixels](native-differences-96.png) |
| Normal package launch on a physical 120-DPI display, 1325 × 825 client pixels | Windows enlarged the 96-DPI app by 125%. The same clipping appeared on screen, with soft-edged text. [Foreground client capture](native-differences-display.png) |
| Same package, process-only high-DPI compatibility override, 1325 × 825 client pixels | `__COMPAT_LAYER=HIGHDPIAWARE` produced `GetDpiForWindow = 120`. Toolbar text and Search fit and looked sharper. The table headings were still absent. [Foreground client capture](native-differences-120.png) |
| Small laptop window, 800 × 560 logical (1000 × 700 physical), 120 DPI | Selecting a sensor left **Stage change** and both ID fields visible. The route/sub-ID values ended in ellipses, the navigation tree acquired a horizontal scrollbar and longer labels clipped. The tree required vertical scrolling to reach Telemetry IDs. [Selected sensor at laptop size](native-telemetry-laptop.png) |

The 96-DPI capture is the application's unscaled drawing. Both physical screen captures used the same 2560 × 1600 panel at 125%. No second monitor at 100% was available. The compatibility override was scoped to a child process.

## Build, size and startup

Windows 11 Home x64 build 26300.9974, Rust 1.100.1 x86_64-pc-windows-gnu, Inspector 0.1.0, fixture format 0.1.37 for ETHOS 1.6.8 / X20 Pro AW FCC. The tested package was built from `9e9fca9`. The ZIP measured 2,555,667 bytes, including fixtures, CLI and documentation. The extracted GUI executable measured 2,412,544 bytes.

Five warm-cache starts took **499, 459, 442, 409 and 365 ms** (median **442 ms**) with the Win32 row reader used in the native walkthrough. One preliminary start was discarded. Each timed run launched a fresh packaged GUI with the earlier file followed by the current file. The clock started immediately before process creation and stopped when Win32 automation could read the first row's field and both values. The check polled every 10 ms. For startup comparisons across frameworks, use the [measurements taken with the same UI Automation reader](README.md#startup-and-offline-footprint).

To repeat the task checks, build and extract the Windows x64 ZIP and run the [packaged smoke commands](../../README.md#build-and-verify-from-source). The smoke passed without the optional simulator. It exercises the open/save dialogs, model comparison, telemetry edits, dependency traversal and byte agreement using the packaged CLI. For the size and accessibility checks, repeat the walkthrough at the client sizes above, inspect the native list/header and UIA tree, and use Tab, Shift+F10 and the Menu key with a selected row.
