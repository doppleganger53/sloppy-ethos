"""Exercise packaged egui sensor management, protected settings and verified file exports on Windows."""

import hashlib
import json
from pathlib import Path
import re
import subprocess
import tempfile
from urllib.parse import unquote, urlsplit

import win32gui

from egui_smoke import COMPARE, OPEN, SAVE, launch, packaged_paths, select_file_dialog, wait


def verify_bundled_evidence(package):
    docs = (
        package / "README.md",
        package / "FORMAT.md",
        package / "SCHEMA_CATALOG.md",
        package / "docs" / "REDUNDANCY_REVIEW.md",
        package / "docs" / "FIELD_CAPABILITY_MATRIX.md",
        package / "docs" / "DEPENDENCIES.md",
    )
    for guide in docs:
        assert guide.is_file(), f"Missing bundled doc: {guide.relative_to(package)}"
        for href in re.findall(r"\[[^\]\n]+\]\(([^)]+)\)", guide.read_text(encoding="utf-8")):
            link = urlsplit(href)
            if link.scheme or not link.path:
                continue
            target = (guide.parent / unquote(link.path)).resolve()
            if package in target.parents:
                assert target.is_file(), f"Broken link in {guide.name}: {href}"
    evidence = package / "fixtures"
    manifest = json.loads((evidence / "manifest.json").read_text(encoding="utf-8"))
    expected = {item["file"]: item["sha256"] for item in manifest["fixtures"]}
    actual = {p.name: hashlib.sha256(p.read_bytes()).hexdigest() for p in evidence.glob("*.bin")}
    assert actual == expected, "The portable fixture corpus differs from its provenance manifest"
    for script in [*evidence.glob("*.cjs"), *(package / "simulator").glob("*.cjs")]:
        for relative in re.findall(r"""\brequire\(\s*["'](\.{1,2}/[^"']+)["']\s*\)""", script.read_text(encoding="utf-8")):
            imported = (script.parent / relative).resolve()
            assert imported.is_relative_to(package) and imported.is_file(), f"Missing module for {script.name}: {relative}"


def check_build_paths(gui, cli):
    for program in (gui, cli):
        image = program.read_bytes().lower()
        # GNU import symbols can spell an absolute path with underscores.
        for home in (str(Path.home()), Path.home().as_posix(), re.sub(r"[^\w]", "_", str(Path.home()))):
            for encoding in ("utf-8", "utf-16-le"):
                assert home.lower().encode(encoding) not in image, f"{program.name} embeds the build account's home"

def inspect(cli, path, env):
    return json.loads(subprocess.check_output([cli, "inspect", path, "--json"], env=env))


def open_current(gui, path):
    gui.shortcut_dialog("^o", OPEN, path)
    gui.shown(path.name)


def enabled(gui, name):
    node = gui.find(name, control_type=gui.ui.UIA_dll.UIA_ButtonControlTypeId)
    return bool(node and node.CurrentIsEnabled)


def edit(gui, name):
    return wait(lambda: gui.find(name, control_type=gui.ui.UIA_dll.UIA_EditControlTypeId), f"{name!r} edit")


def value(gui, node):
    return node.GetCurrentPropertyValue(gui.ui.UIA_dll.UIA_ValueValuePropertyId)


def sensor(gui, slot):
    label = re.compile(rf"^Sensor: .*?\[{slot}\](?: • staged)?, Physical ID:")
    return wait(lambda: next((n for n in gui.names() if n and label.search(n)), None), f"sensor slot {slot}")


def clear_selection(gui):
    if enabled(gui, "Clear selection"):
        gui.press("Clear selection")


def choose_sensors(gui, *slots):
    clear_selection(gui)
    for slot in slots:
        gui.press(sensor(gui, slot), "{SPACE}")


def save(gui, output):
    gui.press("Save copy…")
    select_file_dialog(gui.win32, SAVE, output)
    gui.containing("Verified copy saved", output.name)


def read_only_field(gui, path):
    gui.set_text("Filter", path)
    row = gui.containing(f"Field: {path},", "Access: Read only")
    gui.press(row)
    assert not enabled(gui, "Stage change"), path
    return row


def compare_and_read_only(gui, cli, package, env):
    corpus = package / "fixtures"
    earlier, current = (corpus / f"mixed-telemetry-{side}.bin" for side in ("before", "after"))
    open_current(gui, current)
    gui.shortcut_dialog("^b", COMPARE, earlier)
    gui.set_text("Filter", "Bench")
    gui.shown("3 rows")
    expected = {
        ("Bench DIY [slot 0].order", "0", "1", "moved"),
        ("Bench DIY [slot 0].display_decimals", "1", "2", "changed"),
        ("Bench current [slot 1].order", "1", "0", "moved"),
    }
    differences = json.loads(subprocess.check_output([cli, "diff", earlier, current, "--json"], env=env))
    assert {(r["path"], r["before"], r["after"], r["kind"]) for r in differences["differences"]
            if r["section"] == "Telemetry"} == expected
    for field, old, new, kind in expected:
        gui.shown(f"Field: {field}, Earlier backup: {old}, Current model: {new}, Change: {kind.title()}")

    source = corpus / "rf-xjt-failsafe-hold.bin"
    open_current(gui, source)
    section = next((name for name in ("Section", "All sections") if gui.find(name, focusable=True)), None)
    assert section, [name for name in gui.names() if name and "section" in name.lower()]
    gui.press(section)
    menu_order = ["Edit model", "Flight modes", "Mixes", "Channels", "Timers", "Trims", "RF system", "Telemetry"]
    gui.shown("Flight modes")
    menu = gui.names()
    assert [name for name in menu if name in menu_order][:len(menu_order)] == menu_order
    gui.keys("{ESC}")
    for path in ("rf.modules[1].protocol", "rf.modules[1].failsafe_mode"):
        row = read_only_field(gui, path)
    assert "Stored value: Hold," in row
    gui.press("Inspect bytes")
    field = next(r for r in inspect(cli, source, env)["fields"] if r["path"] == path)
    start, end = field["range"]["start"], field["range"]["end"]
    raw = source.read_bytes()[start:end]
    gui.containing(f"File offset: {start:08X}", f"Hex bytes: {raw.hex(' ').upper()}")
    assert not enabled(gui, "Stage change")
    print("Mixed telemetry, read-only RF fields and source bytes passed.", flush=True)


def multirotor_and_restricted(gui, cli, package, scratch, env):
    source = package / "fixtures/category-multi-before.bin"
    open_current(gui, source)
    read_only_field(gui, "model.name")
    assert "Stored value: Multirotor," in read_only_field(gui, "model.type")
    gui.press("Manage sensors")
    gui.shown("4 rows")
    for slot in range(4):
        row = sensor(gui, slot)
        assert "Physical ID: 03, Application ID: 6803" in row
        choose_sensors(gui, slot)
        gui.edit_sensor_id(slot, "Application ID", "6802")
        if slot in (0, 3):
            gui.press("Preview edits")
            gui.shown("1 row" if slot == 0 else "4 rows")
            output = scratch / f"multirotor-{slot + 1}.bin"
            save(gui, output)
            if slot == 0:
                expected = scratch / "multirotor-cli.bin"
                subprocess.run([cli, "repair", source, "--output", expected, "--set", "0:-:6802"],
                               check=True, env=env, stdout=subprocess.DEVNULL)
                assert output.read_bytes() == expected.read_bytes()
                assert [s["application_id"] for s in inspect(cli, output, env)["sensors"]] == [0x6802] + [0x6803] * 3
                gui.press("Manage sensors")
            else:
                assert output.read_bytes() == (package / "fixtures/category-multi-after.bin").read_bytes()

    source = package / "examples/sensor-variants.bin"
    open_current(gui, source)
    gui.press("Manage sensors")
    choose_sensors(gui, 0)
    gui.press(gui.containing("Edit matching IDs for", "[0]"))
    assert edit(gui, "Physical ID (hex)").CurrentIsEnabled
    locked = edit(gui, "Application ID (hex)")
    assert not locked.CurrentIsEnabled and value(gui, locked) == "F108"
    gui.edit_sensor_id(0, "Physical ID", "04")
    gui.press("Preview edits")
    gui.shown("1 row")
    gui.containing("/ Physical ID,", "Current: 03, Proposed: 04, Slot: 0")
    output = scratch / "physical-only.bin"
    save(gui, output)
    expected = scratch / "physical-only-cli.bin"
    subprocess.run([cli, "repair", source, "--output", expected, "--set", "0:04:-"],
                   check=True, env=env, stdout=subprocess.DEVNULL)
    assert output.read_bytes() == expected.read_bytes()
    print("Multirotor and restricted-ID exports matched the firmware fixture and CLI.", flush=True)


DRAFT_FIELDS = ("Name", "Module", "Band", "Routing", "Sub-ID", "Physical ID (hex)", "Application ID (hex)")


def check_draft(gui):
    gui.press("Add sensor…")
    gui.shown("New S.Port sensor")
    assert all(value(gui, edit(gui, name)) == "" for name in DRAFT_FIELDS)
    gui.press("Cancel")
    gui.shown(sensor(gui, 1))
    assert not any(n and "Sensor: New sensor," in n for n in gui.names())
    gui.press("Add sensor…")
    gui.shown("New S.Port sensor")
    gui.set_text("Name", "Bench new")
    gui.press("Stage sensor")
    gui.press("Preview edits")
    gui.containing("Missing:", "Module", "Physical ID", "Application ID")
    assert not enabled(gui, "Save copy…")
    gui.press("Manage sensors")
    clear_selection(gui)
    draft = gui.containing("Sensor: Bench new,", "Incomplete")
    gui.press(draft, "{SPACE}")
    gui.press("Edit draft…")
    gui.shown("Edit sensor draft")
    assert value(gui, edit(gui, "Name")) == "Bench new"
    for name, entry in zip(DRAFT_FIELDS[1:], ("0", "1", "0", "0", "05", "6803")):
        gui.set_text(name, entry)
    gui.press("Stage sensor")
    gui.shown(sensor(gui, 2))


def confirm_warning(gui, yes):
    dialog = gui.win32.window(title="Save with telemetry warnings?", class_name="#32770")
    dialog.wait("visible", timeout=15)
    content = " ".join(c.window_text() for c in dialog.descendants() if c.class_name() == "Static")
    assert "uplicate" in content, content
    dialog.child_window(control_id=6 if yes else 7, class_name="Button").wrapper_object().post_message(0x00F5)
    dialog.wait_not("visible", timeout=15)


def duplicate_copy(gui, cli, scratch, env):
    choose_sensors(gui, 2)
    gui.press("Copy selected")
    gui.press("Paste sensors")
    gui.shown(sensor(gui, 3))
    gui.press("Health check")
    gui.shown("Defects: 1")
    gui.shown("Show telemetry.sensors[2].application_id")
    gui.press("Show telemetry.sensors[3].application_id")
    wait(lambda: "Bench new [3]" in gui.api.GetFocusedElement().CurrentName, "focus on conflicting sensor")
    gui.press("Preview edits")
    gui.press("Save copy…")
    confirm_warning(gui, False)
    assert not gui.win32.window(title=SAVE, class_name="#32770").exists(timeout=0.2)
    gui.press("Save copy…")
    confirm_warning(gui, True)
    duplicate = scratch / "duplicate-accepted.bin"
    select_file_dialog(gui.win32, SAVE, duplicate)
    gui.containing("Verified copy saved", duplicate.name)
    decoded = inspect(cli, duplicate, env)
    assert [s["name"] for s in decoded["sensors"][2:]] == ["Bench new", "Bench new"]
    assert decoded["sensors"][2]["physical_id"] == decoded["sensors"][3]["physical_id"] == 5
    gui.press("Manage sensors")


def resize_check(gui, expected):
    # The modal footer should remain in the client when the laptop window shrinks.
    for name in ("Stage deletion", "Cancel"):
        node = gui.shown(name)
        bounds = node.CurrentBoundingRectangle
        origin = win32gui.ClientToScreen(gui.hwnd, (0, 0))
        client = win32gui.GetClientRect(gui.hwnd)
        assert origin[0] <= bounds.left < bounds.right <= origin[0] + client[2], name
        assert origin[1] <= bounds.top < bounds.bottom <= origin[1] + client[3], name
    assert enabled(gui, "Stage deletion") == expected


def sensor_management(gui, cli, package, scratch, env, runtime, evidence):
    source = package / "fixtures/layout-references.bin"
    original = source.read_bytes()
    orig_fields = {r["path"]: r["value"] for r in inspect(cli, source, env)["fields"]}
    open_current(gui, source)
    read_only_field(gui, "timers[0].start_condition")
    gui.press("Dependencies")
    gui.shown("Repeated (telemetry.sensors[1])")
    gui.press("Referenced by")
    gui.shown("Value (screens[0].widgets[1])")
    gui.press("Close")
    gui.press("Manage sensors")
    check_draft(gui)
    duplicate_copy(gui, cli, scratch, env)
    for slot in (3, 2):
        choose_sensors(gui, slot)
        gui.edit_sensor_id(slot, "Physical ID", "06")
        gui.containing(f"Bench new [{slot}]", "Physical ID: 06")
    assert not enabled(gui, "Edit draft…")
    gui.press("Add sensor…")
    gui.shown("New S.Port sensor")
    gui.press("Stage sensor")
    gui.press("Preview edits")
    gui.containing("Missing: Name", "Physical ID")
    gui.press("Manage sensors")
    choose_sensors(gui, 1, 3)
    gui.press(gui.containing("Sensor: New sensor,", "Incomplete"), "{SPACE}")
    gui.press("Delete selected…")
    gui.shown("Review sensor deletion")
    gui.containing("timers[0] references telemetry.sensors[1]")
    assert not any(n and "duplicate S.Port key" in n for n in gui.names())
    wait(lambda: gui.api.GetFocusedElement().CurrentName == "Cancel", "safe default when deleting")
    gui.capture(evidence, "egui-advanced-delete-warning.png")
    resize_check(gui, False)
    gui.keys("{ESC}")
    wait(lambda: not gui.find("Review sensor deletion"), "Escape cancels deletion")
    gui.shown("3 checked for copy/delete")
    gui.press("Delete selected…")
    gui.shown("Review sensor deletion")
    gui.press("Allow dependency warnings", "{SPACE}")
    wait(lambda: enabled(gui, "Stage deletion"), "warning approval enables staging")
    gui.press("Allow dependency warnings", "{SPACE}")
    wait(lambda: not enabled(gui, "Stage deletion"), "cleared approval blocks staging")
    gui.press("Cascade delete", "{SPACE}")
    for group in ("Selected sensors (2)", "Selected drafts (1)", "Direct dependents to remove (1)",
                  "Indirect dependents to remove (1)"):
        gui.shown(group)
    gui.shown("Value (screens[0].widgets[1])")
    gui.shown("Ref timer (timers[0])")
    previous = win32gui.GetWindowRect(gui.hwnd)
    win32gui.MoveWindow(gui.hwnd, previous[0], previous[1], 900, 670, True)
    resize_check(gui, True)
    gui.capture(evidence, "egui-advanced-cascade.png")
    gui.press("Stage deletion")
    win32gui.MoveWindow(gui.hwnd, *previous[:2], previous[2] - previous[0], previous[3] - previous[1], True)
    gui.press("Preview edits")
    output = scratch / "sensor-management.bin"
    save(gui, output)
    result = inspect(cli, output, env)
    assert [(s["name"], s["physical_id"]) for s in result["sensors"]] == [("Repeated", 3), ("Bench new", 6)]
    fields = {r["path"]: r["value"] for r in result["fields"]}
    assert fields["screens[0].widgets[1].key"] == "None"
    assert fields["screens[0].widgets[2].source"] == "Timer 0" and fields["screens[0].widgets[3].source"] == "Timer 1"
    assert fields["timers.count"] == "2"
    assert [fields[f"timers[{i}].name"] for i in range(2)] == [orig_fields[f"timers[{i}].name"] for i in (1, 2)]
    assert source.read_bytes() == original
    if runtime:
        readback = scratch / "cascade-readback.bin"
        report = json.loads(subprocess.check_output(["node", package / "simulator/validate.cjs", runtime, output,
                                                     "--readback", readback], env=env))
        assert report["status"] == "ok" and report["resultFormat"] == "0.1.37", report
        checked = inspect(cli, readback, env)
        assert checked["sensors"] == result["sensors"]
        native_fields = {r["path"]: r["value"] for r in checked["fields"]}
        for field in ("timers.count", "timers[0].name", "timers[1].name", "screens[0].widgets[1].key",
                      "screens[0].widgets[2].source", "screens[0].widgets[3].source"):
            assert native_fields[field] == fields[field], field
    print("Drafts, duplicate warning decisions, cascade deletion and retained references passed.", flush=True)



def displayed_slots(gui):
    pattern = re.compile(r"^Sensor: .*?\[(\d+)\](?: • staged)?, Physical ID:")
    return [int(match[1]) for name in gui.names() if name and (match := pattern.search(name))]


def expect_slots(gui, expected):
    wait(lambda: displayed_slots(gui) == expected, f"{len(expected)} ordered sensor rows starting {expected[:8]}")


def focus_slot(gui, slot):
    label = re.compile(rf"^Sensor: .*?\[{slot}\](?: • staged)?, Physical ID:")
    return wait(lambda: label.search(gui.api.GetFocusedElement().CurrentName or ""), f"keyboard focus on slot {slot}")


def walk_all_sensors(gui, slots):
    # UIA exposes every row. Also traverse them with real keys and check that
    # the window scrolls the last focused checkbox into view.
    expect_slots(gui, slots)
    assert not gui.find("Previous") and not gui.find("Next")
    gui.focus(sensor(gui, slots[0]))
    gui.keys("{END}")
    focus_slot(gui, slots[-1])
    gui.keys("{HOME}")
    focus_slot(gui, slots[0])
    for slot in slots[1:]:
        gui.keys("{DOWN}")
        focus_slot(gui, slot)

    def last_in_window():
        bounds = gui.api.GetFocusedElement().CurrentBoundingRectangle
        left, top = win32gui.ClientToScreen(gui.hwnd, (0, 0))
        _, _, width, height = win32gui.GetClientRect(gui.hwnd)
        return left <= bounds.left < bounds.right <= left + width and top <= bounds.top < bounds.bottom <= top + height
    wait(last_in_window, f"last of {len(slots)} rows visible on screen")
    gui.keys("{HOME}")
    focus_slot(gui, slots[0])


def exercise_manager_table(gui, records, evidence):
    slots = [row["slot"] for row in records]
    walk_all_sensors(gui, slots)
    gui.keys("^f")
    wait(lambda: gui.api.GetFocusedElement().CurrentName == "Filter Sensor", "Ctrl+F focuses the sensor filter")
    cases = (
        ("Sensor", "probe680f", slots[-6:]),
        ("Physical ID", "0x04", []),
        ("Application ID", "0x680C", [r["slot"] for r in records if r["application_id"] == 0x680C]),
        ("Route / sub-ID", "sub 6", [r["slot"] for r in records if r["sub_id"] == 6]),
    )
    for column, query, expected in cases:
        gui.set_text(f"Filter {column}", query)
        expect_slots(gui, expected)
        gui.press("Clear filters")
        expect_slots(gui, slots)

    for column, key in (
        ("Sensor", lambda r: r["name"].lower()),
        ("Physical ID", lambda r: r["physical_id"]),
        ("Application ID", lambda r: r["application_id"]),
        ("Route / sub-ID", lambda r: (r["module"], r["band"], r["routing"], r["sub_id"])),
    ):
        for reverse in (False, True):
            gui.press(f"Sort by {column}")
            expect_slots(gui, [r["slot"] for r in sorted(records, key=key, reverse=reverse)])
        gui.press(f"Sort by {column}")
        expect_slots(gui, slots)

    choose_sensors(gui, 0, 95)
    gui.press("Sort by Route / sub-ID")
    gui.press("Sort by Route / sub-ID")
    for column, query in (("Sensor", "probe680"), ("Physical ID", "0x03"),
                          ("Application ID", "680F"), ("Route / sub-ID", "sub 6")):
        gui.set_text(f"Filter {column}", query)
    expect_slots(gui, [95])
    gui.containing("2 checked for copy/delete", "1 hidden by filter")
    gui.capture(evidence, "egui-manager-column-filters.png")
    gui.set_text("Filter Physical ID", "04")
    expect_slots(gui, [])
    gui.shown("No sensors match these filters.")
    gui.shown("Clear selection")
    gui.press("Clear filters")
    descending_routes = sorted(records, key=lambda r: (r["module"], r["band"], r["routing"], r["sub_id"]), reverse=True)
    expect_slots(gui, [r["slot"] for r in descending_routes])
    gui.press("Sort by Route / sub-ID")
    expect_slots(gui, slots)
    gui.shown("2 checked for copy/delete")
    clear_selection(gui)
    print("All 96 rows were reachable by keyboard. Four independent and intersecting filters and all three sort states passed.", flush=True)


def edit_sorted_row(gui, cli, source, scratch, env):
    gui.press("Sort by Sensor")
    gui.press("Sort by Sensor")
    gui.focus(sensor(gui, 0))
    gui.keys("{HOME}")
    focus_slot(gui, 95)
    gui.keys("{SPACE}")
    gui.shown("1 checked for copy/delete")
    gui.edit_sensor_id(95, "Physical ID", "04")
    gui.containing("Sensor: Probe680F6 [95]", "Physical ID: 04")
    gui.press("Preview edits")
    gui.shown("Field: Probe680F6 / Physical ID, Current: 03, Proposed: 04, Slot: 95")
    output = scratch / "sorted-first-row.bin"
    save(gui, output)
    expected = scratch / "sorted-first-row-cli.bin"
    subprocess.run([cli, "repair", source, "--output", expected, "--set", "95:04:-"],
                   check=True, env=env, stdout=subprocess.DEVNULL)
    assert output.read_bytes() == expected.read_bytes()
    open_current(gui, source)
    gui.press("Manage sensors")
    print("First visible row after descending sort edited true slot 95 and matched an independent CLI export.", flush=True)


def bulk_group(gui, cli, source, scratch, env, evidence):
    gui.shown("Add sensor…")  # --advanced entered this view directly with the requested model
    exercise_manager_table(gui, inspect(cli, source, env)["sensors"], evidence)
    edit_sorted_row(gui, cli, source, scratch, env)
    choose_sensors(gui, 0, 6)
    assert not gui.find("Stage group edit") and not enabled(gui, "Copy selected")
    gui.set_text("Filter Sensor", "6800")
    gui.containing("2 checked for copy/delete", "1 hidden by filter")
    gui.press(sensor(gui, 0), "{SPACE}")
    gui.containing("1 checked for copy/delete", "1 hidden by filter")
    gui.press("Copy selected")
    gui.set_text("Filter Route / sub-ID", "sub 0")
    gui.press("Edit matching IDs for Probe68000 [0]")
    gui.containing("Editing group", "6 matching sensors", "5 hidden by filter")
    gui.capture(evidence, "egui-hidden-id-group.png")
    gui.set_text("Physical ID (hex)", "04")
    gui.set_text("Application ID (hex)", "680F")
    gui.press("Stage group edit")
    gui.containing("1 checked for copy/delete", "1 hidden by filter")
    gui.set_text("Filter Route / sub-ID", "")
    for slot in range(6):
        assert "Physical ID: 04, Application ID: 680F" in sensor(gui, slot)
    gui.capture(evidence, "egui-advanced-group.png")
    previous = win32gui.GetWindowRect(gui.hwnd)
    win32gui.MoveWindow(gui.hwnd, previous[0], previous[1], 865, 640, True)
    gui.shown("Edit Application ID for sensor 0")
    gui.press("Sort by Application ID")
    gui.keys("^f")
    wait(lambda: gui.api.GetFocusedElement().CurrentName == "Filter Sensor", "compact Ctrl+F focuses first header filter")
    for column in ("Physical ID", "Application ID", "Route / sub-ID"):
        for name in (f"Sort by {column}", f"Filter {column}"):
            gui.keys("{TAB}")
            wait(lambda: gui.api.GetFocusedElement().CurrentName == name, f"compact Tab reaches {name}")
    gui.keys("sub 6")
    expect_slots(gui, [5])
    gui.containing("Editing group", "6 matching sensors", "5 hidden by filter")
    gui.capture(evidence, "egui-advanced-compact.png")
    gui.keys("^a{BACKSPACE}")
    expect_slots(gui, list(range(6)))
    gui.press("Sort by Application ID")
    gui.press("Sort by Application ID")
    win32gui.MoveWindow(gui.hwnd, *previous[:2], previous[2] - previous[0], previous[3] - previous[1], True)
    gui.press("Undo group IDs")
    gui.containing("1 checked for copy/delete", "1 hidden by filter")
    clear_selection(gui)
    gui.press("Select filtered")
    gui.shown("6 checked for copy/delete")
    gui.edit_sensor_id(0, "Physical ID", "04", commit=False, evidence=evidence)
    for slot in range(6):
        assert "Physical ID: 03, Application ID: 6800" in sensor(gui, slot)
    gui.press("Copy selected")
    gui.press("Paste sensors")
    gui.shown("Paste sensor group")
    assert value(gui, edit(gui, "Physical ID (hex)")) == "03"
    assert value(gui, edit(gui, "Application ID (hex)")) == "6800"
    gui.press("Cancel")
    gui.press("Paste sensors")
    gui.shown("Paste sensor group")
    gui.set_text("Physical ID (hex)", "04")
    gui.set_text("Application ID (hex)", "6810")
    gui.press("Paste group")
    gui.shown("Paste sensor group")
    gui.set_text("Application ID (hex)", "680F")
    gui.press("Paste group")
    gui.containing("Sensor group pasted")
    if enabled(gui, "Clear filters"):
        gui.press("Clear filters")
    walk_all_sensors(gui, list(range(102)))
    gui.press("Sort by Physical ID")
    expect_slots(gui, list(range(102)))
    gui.press("Sort by Physical ID")
    expect_slots(gui, list(range(96, 102)) + list(range(96)))
    gui.shown("6 checked for copy/delete")
    gui.press("Sort by Physical ID")
    gui.press("Preview edits")
    output = scratch / "bulk-xact.bin"
    save(gui, output)
    prior, new = inspect(cli, source, env)["sensors"], inspect(cli, output, env)["sensors"]
    assert len(prior) == 96 and len(new) == 102
    identity = ("name", "module", "band", "routing", "sub_id", "physical_id", "application_id")
    assert [tuple(s[k] for k in identity) for s in new[:96]] == [tuple(s[k] for k in identity) for s in prior]
    raw = output.read_bytes()
    for old, copy in zip(new[:6], new[96:]):
        assert [copy[k] for k in identity] == [old[k] for k in identity[:-2]] + [4, 0x680F]
        assert raw[old["range"]["start"] + 8:old["range"]["end"]] == raw[copy["range"]["start"] + 8:copy["range"]["end"]]
    # Return to the preview so the saved file's host-specific path stays out of the capture.
    gui.press("Preview edits")
    gui.press("Discard all staged edits…")
    gui.shown("Discard all staged edits?")
    wait(lambda: gui.api.GetFocusedElement().CurrentName == "Keep edits", "safe default on discard")
    gui.capture(evidence, "egui-advanced-discard.png")
    gui.press("Keep edits")
    gui.containing("Pasted telemetry sensor [96]")
    gui.press("Discard all staged edits…")
    gui.press("Discard edits")
    gui.shown("No staged edits. Select a telemetry sensor or a changed telemetry ID to stage a repair.")
    assert inspect(cli, output, env)["sensors"] == new
    print("Mixed selection blocked; six-row stage, undo, group paste and all 102 exported identities passed.", flush=True)


def main():
    package, examples, runtime, evidence, env = packaged_paths(__doc__)
    exe, cli = package / "ethos-model-inspector.exe", package / "ethos-model.exe"
    verify_bundled_evidence(package)
    check_build_paths(exe, cli)
    for name in ("throttle-before.bin", "throttle-after.bin"):
        inspect(cli, examples / name, env)
    assert subprocess.run([cli, "preview", examples / "throttle-after.bin", "--field", "model.name=Bench model"],
                          capture_output=True, env=env).returncode != 0
    source = package / "fixtures/xact-matrix.bin"
    with tempfile.TemporaryDirectory(prefix="ethos-management-smoke-") as directory:
        scratch = Path(directory)
        with launch(exe, scratch, env, ["--advanced", source]) as gui:
            bulk_group(gui, cli, source, scratch, env, evidence)
            sensor_management(gui, cli, package, scratch, env, runtime, evidence)
            compare_and_read_only(gui, cli, package, env)
            multirotor_and_restricted(gui, cli, package, scratch, env)
    print("Packaged egui advanced tools smoke passed.")


if __name__ == "__main__":
    main()
