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
    gui.press("Telemetry IDs")
    gui.shown("4 rows")
    for slot in range(4):
        row = sensor(gui, slot)
        assert "Physical ID: 03, Application ID: 6803" in row
        gui.press(row)
        gui.set_text("Application ID (hex)", "6802")
        gui.press("Stage change")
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
                gui.press("Telemetry IDs")
            else:
                assert output.read_bytes() == (package / "fixtures/category-multi-after.bin").read_bytes()

    source = package / "examples/sensor-variants.bin"
    open_current(gui, source)
    gui.press("Telemetry IDs")
    gui.press(sensor(gui, 0))
    assert edit(gui, "Physical ID (hex)").CurrentIsEnabled
    locked = edit(gui, "Application ID (hex)")
    assert not locked.CurrentIsEnabled and value(gui, locked) == "F108"
    gui.set_text("Physical ID (hex)", "04")
    gui.press("Stage change")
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
    gui.shown("screens[0].widgets[1]")
    gui.press("Close")
    gui.press("Manage sensors")
    check_draft(gui)
    duplicate_copy(gui, cli, scratch, env)
    for slot in (3, 2):
        choose_sensors(gui, slot)
        gui.set_text("Physical ID (hex)", "06")
        gui.press("Stage IDs")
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
    gui.shown("3 selected")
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
    gui.shown("screens[0].widgets[1]")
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


def bulk_group(gui, cli, source, scratch, env, evidence):
    gui.shown("Add sensor…")  # --advanced entered this view directly with the requested model
    choose_sensors(gui, 0)
    gui.press("Next")
    gui.press(sensor(gui, 33), "{SPACE}")
    gui.containing("2 selected", "1 on other pages")
    clear_selection(gui)
    gui.press("Previous")
    choose_sensors(gui, 0, 6)
    assert not enabled(gui, "Stage IDs") and not enabled(gui, "Copy selected")
    gui.set_text("Filter", "6800")
    gui.containing("2 selected", "1 hidden by filter")
    clear_selection(gui)
    gui.press("Select filtered")
    gui.shown("6 selected")
    gui.set_text("Physical ID (hex)", "04")
    gui.set_text("Application ID (hex)", "680F")
    gui.press("Stage IDs")
    for slot in range(6):
        assert "Physical ID: 04, Application ID: 680F" in sensor(gui, slot)
    gui.capture(evidence, "egui-advanced-group.png")
    previous = win32gui.GetWindowRect(gui.hwnd)
    win32gui.MoveWindow(gui.hwnd, previous[0], previous[1], 865, 640, True)
    gui.shown("Application ID: 680F")
    gui.capture(evidence, "egui-advanced-compact.png")
    win32gui.MoveWindow(gui.hwnd, *previous[:2], previous[2] - previous[0], previous[3] - previous[1], True)
    gui.press("Undo selected IDs")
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
