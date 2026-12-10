"""Exercise the packaged default Inspector through Windows UI Automation and real file dialogs."""

import argparse
from binascii import crc_hqx
from contextlib import contextmanager
import ctypes
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
from time import monotonic, sleep
from zipfile import ZIP_DEFLATED, ZipFile

# Use physical coordinates for the window-sized screenshot on a scaled display.
ctypes.windll.user32.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))

import win32gui
import win32process
from pywinauto import Application, keyboard
from pywinauto.uia_defines import IUIA
from comtypes import COMError


TITLE = "ETHOS Model Inspector"
OPEN = "Choose the current model"
COMPARE = "Choose the earlier backup to compare"
SAVE = "Save repaired model as a new file"
THROTTLE = "Field: Throttle amps [slot 0].application_id, Earlier backup: 6803, Current model: 6802, Change: Changed"
PREVIEW = "Field: Throttle amps / Application ID, Current: 6802, Proposed: 6803, Slot: 0"


def wait(read, description, timeout=20):
    deadline = monotonic() + timeout
    while True:
        try:
            value = read()
            if value:
                return value
        except COMError:
            # AccessKit can replace a control between layout and the property query.
            pass
        if monotonic() >= deadline:
            raise AssertionError(f"Timed out waiting for {description}")
        sleep(0.08)


def process_windows():
    found = []
    def collect(hwnd, _):
        if win32gui.IsWindowVisible(hwnd) and win32gui.GetWindowText(hwnd) == TITLE:
            found.append((win32process.GetWindowThreadProcessId(hwnd)[1], hwnd))
    win32gui.EnumWindows(collect, None)
    return found


def select_file_dialog(app, dialog_title, filename):
    dialog = app.window(title=dialog_title, class_name="#32770")
    dialog.wait("visible", timeout=15)
    try:
        # Windows exposes the filename in either the classic cmb13 host or the
        # DirectUI filename combo. Address/search edits are separate shell controls.
        def filename_edits():
            controls = []
            for edit in dialog.descendants(class_name="Edit"):
                parent = edit.parent()
                if edit.control_id() == 1152 and parent.handle == dialog.handle and edit.is_visible():
                    controls.append(edit)  # edt1 in the folder picker
                    continue
                host = parent.parent()
                classic = (edit.control_id(),host.class_name(),host.control_id()) == (1148,"ComboBoxEx32",1148)
                modern = (edit.control_id(),host.class_name()) == (1001,"FloatNotifySink")
                if edit.is_visible() and parent.class_name()=="ComboBox" and (classic or modern):
                    controls.append(edit)
            return controls
        edit = wait(lambda: next(iter(filename_edits()), None), "native filename control")
        edit.set_edit_text(str(filename))
        wait(lambda: edit.window_text() == str(filename), "filename control")
        dialog.child_window(control_id=1,class_name="Button").wrapper_object().post_message(0x00F5)
        dialog.wait_not("visible",timeout=15)
    except (RuntimeError, AssertionError) as exc:
        raise AssertionError(f"{dialog_title} could not select {filename}. {window_state(app)}") from exc


def window_state(app):
    details = []
    for window in app.windows(visible_only=True, enabled_only=False):
        controls = [(c.class_name(), c.control_id(), c.is_enabled(), c.window_text()[:240])
                    for c in window.descendants()
                    if c.is_visible() and c.class_name() in {"Static", "Edit", "Button"}]
        details.append((window.window_text(), controls))
    return f"Visible windows and controls (class, id, enabled, text): {details!r}"


class InspectorWindow:
    def __init__(self, process, hwnd):
        self.process = process
        self.hwnd = hwnd
        self.win32 = Application(backend="win32").connect(process=process.pid)
        self.win32.window(handle=hwnd).wrapper_object().set_focus()
        self.ui = IUIA()
        self.api = self.ui.iuia
        self.scope = self.ui.tree_scope["descendants"]

    def root(self):
        window = self.api.ElementFromHandle(self.hwnd)
        # AccessKit exposes an egui modal as a nested Window. Its row editors can
        # share names with controls in the underlying pane, which stays in UIA.
        modal = window.FindFirst(self.ui.tree_scope["children"], self.api.CreatePropertyCondition(
            self.ui.UIA_dll.UIA_ControlTypePropertyId, self.ui.UIA_dll.UIA_WindowControlTypeId))
        return modal or window

    def find(self, name, focusable=False, control_type=None):
        condition = self.api.CreatePropertyCondition(self.ui.UIA_dll.UIA_NamePropertyId, name)
        if control_type is not None:
            condition = self.api.CreateAndCondition(condition, self.api.CreatePropertyCondition(
                self.ui.UIA_dll.UIA_ControlTypePropertyId, control_type))
        if focusable:
            condition = self.api.CreateAndCondition(condition, self.api.CreatePropertyCondition(
                self.ui.UIA_dll.UIA_IsKeyboardFocusablePropertyId, True))
        return self.root().FindFirst(self.scope, condition)

    def names(self):
        prop = self.ui.UIA_dll.UIA_NamePropertyId
        cache = self.api.CreateCacheRequest()
        cache.AddProperty(prop)
        nodes = self.root().FindAllBuildCache(self.scope, self.api.CreateTrueCondition(), cache)
        return [nodes.GetElement(i).GetCachedPropertyValue(prop) for i in range(nodes.Length)]

    def shown(self, name):
        return wait(lambda: self.find(name), repr(name))

    def containing(self, *parts, timeout=20):
        return wait(lambda: next((n for n in self.names() if n and all(p in n for p in parts)), None),
                    repr(parts), timeout)

    def focus(self, name):
        def focus_current_control():
            if self.api.GetFocusedElement().CurrentName == name:
                return True
            node = self.find(name, focusable=True)
            if node and node.CurrentIsEnabled:
                # Changing selection can rebuild AccessKit nodes before the next frame.
                node.SetFocus()
            return False
        wait(focus_current_control, f"keyboard focus on {name!r}")

    def keys(self, sequence):
        hwnd = win32gui.GetForegroundWindow()
        assert win32process.GetWindowThreadProcessId(hwnd)[1] == self.process.pid, "Inspector lost desktop focus"
        keyboard.send_keys(sequence, pause=0.015, with_spaces=True)

    def press(self, name, key="{ENTER}"):
        self.focus(name)
        self.keys(key)

    def shortcut_dialog(self, shortcut, title, filename):
        self.keys(shortcut)
        select_file_dialog(self.win32, title, filename)

    def set_text(self, caption, value):
        self.focus(caption)
        self.keys("^a{BACKSPACE}" + value)

    def edit_sensor_id(self, slot, field, new_value, commit=True, evidence=None):
        name = f"{field} for sensor {slot}"
        self.press(f"Edit {name}")
        wait(lambda: self.api.GetFocusedElement().CurrentName == name, f"inline editor for {name}")
        self.keys(new_value)
        self.containing("Editing 1 sensor")
        self.capture(evidence, "egui-inline-id.png")
        self.keys("{ENTER}" if commit else "{ESC}")

    def capture(self, evidence, filename):
        if evidence is None:
            return
        from PIL import ImageGrab
        # Keep the image inside the foreground app's client area even if multiple monitors are present.
        assert win32gui.GetForegroundWindow() == self.hwnd
        sleep(0.2)
        left, top = win32gui.ClientToScreen(self.hwnd, (0, 0))
        _, _, width, height = win32gui.GetClientRect(self.hwnd)
        frame = ImageGrab.grab(bbox=(left, top, left + width, top + height), all_screens=True)
        assert frame.convert("L").getextrema()[0] < 120 and frame.convert("L").getextrema()[1] > 230
        frame.save(evidence / filename)
        dpi = ctypes.windll.user32.GetDpiForWindow(self.hwnd)
        print(f"{filename}: GetDpiForWindow={dpi}, {width} x {height} client pixels", flush=True)


@contextmanager
def launch(exe, scratch, env, paths=()):
    with subprocess.Popen([exe, *paths], cwd=scratch, env=env) as process:
        hwnd = None
        try:
            def window():
                if process.poll() is not None:
                    raise RuntimeError(f"Inspector exited before creating its window: {process.returncode}")
                return next((h for pid, h in process_windows() if pid == process.pid), None)
            hwnd = wait(window, "default Inspector window", 40)
            yield InspectorWindow(process, hwnd)
        finally:
            if hwnd and process.poll() is None and win32gui.IsWindow(hwnd):
                win32gui.PostMessage(hwnd, 0x0010, 0, 0)
            try:
                process.wait(timeout=3)
            except subprocess.TimeoutExpired:
                process.kill()


def repair_workflow(gui, package, before, after, scratch, runtime, evidence):
    originals = (before.read_bytes(), after.read_bytes())
    gui.shown("Open the current model, then choose its earlier backup to see what changed.")
    assert not gui.find("Telemetry IDs"), "The obsolete standalone IDs page is still present"
    assert not gui.find("Compare earlier backup…").CurrentIsEnabled
    gui.shortcut_dialog("^o", OPEN, after)
    gui.shown(after.name)
    gui.shortcut_dialog("^b", COMPARE, before)
    gui.shown(THROTTLE)
    for heading in ("Earlier backup", "Current model", "Telemetry", "File metadata"):
        node = gui.shown(heading)
        rect = node.CurrentBoundingRectangle
        assert rect.right > rect.left and rect.bottom > rect.top and not node.CurrentIsOffscreen, heading
    gui.keys("^f")
    wait(lambda: gui.api.GetFocusedElement().CurrentName == "Filter", "Ctrl+F focuses Filter")
    gui.keys("6803")
    gui.shown("4 rows")
    gui.keys("^a{BACKSPACE}nomatchingfield")
    gui.shown("No rows match this filter.")
    gui.keys("^a{BACKSPACE}")
    gui.shown("5 rows")
    gui.focus(THROTTLE)
    gui.keys("{TAB}")
    next_row = wait(lambda: gui.api.GetFocusedElement().CurrentName if
                    gui.api.GetFocusedElement().CurrentName != THROTTLE else None, "Tab leaves first result")
    gui.keys("+{TAB}")
    wait(lambda: gui.api.GetFocusedElement().CurrentName == THROTTLE, "Shift+Tab returns to first result")
    gui.capture(evidence, "egui-differences-display.png")
    gui.keys("{DOWN}")
    wait(lambda: gui.api.GetFocusedElement().CurrentName == next_row, "Down advances to next result")
    gui.keys("{UP}")
    wait(lambda: gui.api.GetFocusedElement().CurrentName == THROTTLE, "Up returns to first result")
    print(f"Forward and reverse Tab from first result: {next_row}", flush=True)
    gui.keys("{ENTER}")
    wait(lambda: gui.api.GetFocusedElement().CurrentName == "Application ID (hex)", "Enter focuses the selected ID")
    gui.capture(evidence, "egui-selected-repair.png")
    gui.set_text("Application ID (hex)", "6803")
    gui.press("Stage change")
    gui.containing("Staged edits: 1")
    gui.press("Manage sensors")
    gui.shown("Add sensor…")
    gui.shown(after.name)
    gui.shown(before.name)
    gui.containing("Sensor: Throttle amps [0]", "Physical ID: 03", "Application ID: 6803")
    gui.press("Preview edits")
    gui.shown(PREVIEW)
    gui.capture(evidence, "egui-preview.png")
    gui.press("Save copy…")
    exported = scratch / "desktop-repaired.bin"
    select_file_dialog(gui.win32, SAVE, exported)
    gui.containing("Verified copy saved", exported.name)
    cli = package / "ethos-model.exe"
    expected = scratch / "cli-repaired.bin"
    subprocess.run([cli, "repair", after, "--output", expected, "--set", "0:-:6803"],
                   check=True, stdout=subprocess.DEVNULL)
    assert exported.read_bytes() == expected.read_bytes()
    assert (before.read_bytes(), after.read_bytes()) == originals
    decoded = json.loads(subprocess.check_output([cli, "inspect", exported, "--json"]))
    assert decoded["sensors"][0]["application_id"] == 0x6803
    print("Default GUI staged, previewed and saved a verified copy identical to the CLI.", flush=True)
    if runtime:
        gui.press("Validate in ETHOS…")
        select_file_dialog(gui.win32, "Choose the extracted X20 Pro AW FCC simulator", runtime)
        result = gui.containing("0.1.37", timeout=80)
        assert "ok" in result.lower() or "converted" in result.lower(), result
        assert exported.read_bytes() == expected.read_bytes()
        gui.press("Close")
        print("Firmware result:", next(line for line in result.splitlines() if " -> " in line), flush=True)


def dependency_workflow(gui, package):
    gui.shortcut_dialog("^o", OPEN, package / "fixtures/layout-references.bin")
    gui.shown("layout-references.bin")
    gui.press("Manage sensors")
    sensor = gui.containing("Sensor: Repeated [1]", "Application ID:")
    gui.press("Edit matching IDs for Repeated [1]")
    gui.shown("0 checked for copy/delete")
    gui.focus(sensor)
    gui.keys("+{F10}")
    gui.press("Referenced by")
    gui.press("Ref timer (timers[0])")
    widget = "Value (screens[0].widgets[1])"
    gui.press(widget)
    gui.shown("No known references to this object.")
    gui.press("References")
    gui.shown("screens[0].widgets[1].source")
    gui.shown("Returns to an earlier step.")
    gui.press("Referenced by")
    gui.press("Back")
    gui.shown(widget)
    gui.press("Close")
    wait(lambda: gui.api.GetFocusedElement().CurrentName == sensor, "dependency modal returns focus to the selected row")
    gui.keys("{VK_APPS}")
    gui.shown("No known references from this object.")
    gui.press("Close")
    gui.press("Dependencies")
    gui.shown("No known references from this object.")
    gui.press("Close")
    print("Default GUI followed Repeated sensor 1 to timer 0 and its screen widget, then returned.", flush=True)


def archive_graph_workflow(gui, package, before, after, scratch):
    layout = package / "fixtures/layout-references.bin"
    path = scratch / "selected-backup.zip"
    earlier_member = "radio/models/earlier.bin"
    layout_member = "radio/models/nested/layout.bin"
    with ZipFile(path, "w", compression=ZIP_DEFLATED) as archive:
        archive.writestr(earlier_member, before.read_bytes())
        archive.writestr(layout_member, layout.read_bytes())
    original = path.read_bytes()

    def choose(label, title, source):
        gui.press(label)
        select_file_dialog(gui.win32, title, source)

    choose("Open current model…", OPEN, after)
    gui.shown(after.name)
    choose("Compare earlier backup…", COMPARE, path)
    gui.shown("Choose earlier backup from ZIP")
    gui.press(gui.containing(earlier_member))
    gui.press("Compare backup")
    gui.shown(f"{path.name} · {earlier_member}")
    gui.shown(THROTTLE)
    assert gui.find("Manage sensors").CurrentIsEnabled

    choose("Open current model…", OPEN, path)
    gui.shown("Choose current model from ZIP")
    gui.press("Cancel")
    gui.shown(THROTTLE)
    choose("Open current model…", OPEN, path)
    gui.press(gui.containing(layout_member))
    gui.press("Open model")
    gui.shown(f"{path.name} · {layout_member}")
    assert not gui.find("Manage sensors").CurrentIsEnabled
    choose("Compare earlier backup…", COMPARE, layout)
    gui.shown("No decoded differences.")

    def export(action, format_item, destination):
        gui.press(action)
        gui.press(format_item)
        select_file_dialog(gui.win32, "Save dependency graph", destination)
        result = gui.win32.window(title="Dependency graph export", class_name="#32770")
        result.wait("visible", timeout=15)
        assert destination.name in " ".join(c.window_text() for c in result.descendants())
        gui.keys("{ENTER}")
        result.wait_not("visible", timeout=15)

    cli = package / "ethos-model.exe"
    output = scratch / "current graph.json"
    export("Export graph…", "JSON (.json)…", output)
    assert json.loads(output.read_text(encoding="utf-8")) == json.loads(
        subprocess.check_output([cli, "graph", layout, "--json"])
    )

    gui.press("Model settings")
    gui.set_text("Filter", "start_condition")
    gui.press(gui.containing("Field: timers[0].start_condition,"))
    gui.press("Dependencies")
    gui.press("Repeated (telemetry.sensors[1])")
    output = scratch / "selected graph.txt"
    export("Export this object's graph…", "Text (.txt)…", output)
    expected = subprocess.check_output(
        [cli, "graph", layout, "--target", "telemetry.sensors[1]"], encoding="utf-8"
    )
    assert output.read_text(encoding="utf-8") == expected
    gui.press("Close")
    assert path.read_bytes() == original
    print("Direct ZIP current/backup selection and desktop full/filtered graph exports passed.", flush=True)


def health_workflow(gui, package, scratch, evidence):
    gui.press("Health check")
    gui.shown("Defects: 0")
    gui.press("Close")
    # Preserve the envelope and alter just the timer's telemetry member in a scratch copy.
    source = package / "fixtures/layout-references.bin"
    path = "timers[0].start_condition"
    cli = package / "ethos-model.exe"
    fields = json.loads(subprocess.check_output([cli, "inspect", source, "--json"]))["fields"]
    offset = next(f["range"]["start"] for f in fields if f["path"] == path)
    raw = bytearray(source.read_bytes())
    raw[offset + 2:offset + 4] = (2).to_bytes(2, "little")
    raw[14:16] = crc_hqx(raw[16:], 0).to_bytes(2, "little")
    broken = scratch / "missing-sensor.bin"
    broken.write_bytes(raw)
    gui.shortcut_dialog("^o", OPEN, broken)
    gui.shown(broken.name)
    gui.press("Health check")
    gui.shown("Defects: 1")
    gui.containing(path, "missing telemetry.sensors[2]")
    gui.capture(evidence, "egui-health.png")
    gui.press(f"Show {path}")
    wait(lambda: f"Field: {path}," in gui.api.GetFocusedElement().CurrentName, "focus on referring timer field")
    assert broken.read_bytes() == raw
    print("Health check located the missing sensor and selected the timer field.", flush=True)


def moved_sensor_workflow(gui, package, earlier, scratch):
    current = package / "fixtures/throttle-reordered.bin"
    gui.shortcut_dialog("^o", OPEN, current)
    gui.shown(current.name)
    gui.shortcut_dialog("^b", COMPARE, earlier)
    gui.press(gui.containing("Field: Throttle amps [slot 0].application_id", "Earlier backup: 6802", "Current model: 6803"))
    gui.press("Show in Manage sensors")
    target = gui.containing("Sensor: Throttle amps [1]", "Application ID: 6803")
    wait(lambda: gui.api.GetFocusedElement().CurrentName == target, "matched current slot 1 has focus")
    gui.shown("0 checked for copy/delete")
    gui.keys("{SPACE}")
    gui.shown("1 checked for copy/delete")
    gui.edit_sensor_id(1, "Application ID", "6802")
    gui.press("Preview edits")
    gui.shown("Field: Throttle amps / Application ID, Current: 6803, Proposed: 6802, Slot: 1")
    gui.press("Save copy…")
    output = scratch / "moved-repair.bin"
    select_file_dialog(gui.win32, SAVE, output)
    gui.containing("Verified copy saved", output.name)
    expected = scratch / "moved-cli.bin"
    subprocess.run([package / "ethos-model.exe", "repair", current, "--output", expected, "--set", "1:-:6802"],
                   check=True, stdout=subprocess.DEVNULL)
    assert expected.read_bytes() == output.read_bytes()
    print("Moved sensor matched backup slot 0 to current slot 1; saved bytes agree with CLI.", flush=True)


def ambiguous_workflow(gui, package, scratch):
    earlier = package / "fixtures/id-conflict.bin"
    current = scratch / "identical-labels-changed.bin"
    subprocess.run([package / "ethos-model.exe", "repair", earlier, "--output", current,
                    "--set", "0:-:6800", "--set", "1:-:6801"], check=True, stdout=subprocess.DEVNULL)
    gui.shortcut_dialog("^o", OPEN, current)
    gui.shown(current.name)
    gui.shortcut_dialog("^b", COMPARE, earlier)
    gui.press(gui.containing("Field: Twin", "Change: Ambiguous"))
    gui.containing("Several sensors match")
    assert not gui.find("Stage change")
    assert not gui.find("Show in Manage sensors")
    gui.shortcut_dialog("^b", COMPARE, current)
    gui.shown("No decoded differences.")
    invalid = scratch / "unsupported.bin"
    raw = bytearray(current.read_bytes())
    raw[5:8] = bytes([99, 1, 37])
    invalid.write_bytes(raw)
    gui.shortcut_dialog("^o", OPEN, invalid)
    gui.containing("99.1.37")
    gui.shown(current.name)
    print("Ambiguous matches, identical files and recovery from an unsupported file passed.", flush=True)


def history_workflow(gui, before, after, scratch):
    root = scratch / "season-backups"
    weekly = root / "weeklies"
    weekly.mkdir(parents=True)
    older, recent = before.read_bytes(), after.read_bytes()
    runtime = bytearray(recent)
    elapsed = int.from_bytes(recent[-4:], "little") ^ 1
    runtime[-4:] = elapsed.to_bytes(4, "little")
    runtime[14:16] = crc_hqx(runtime[16:], 0).to_bytes(2, "little")
    first_zip = weekly / "ETHOS_20260601-2004.zip"
    with ZipFile(first_zip, "w", compression=ZIP_DEFLATED) as archive:
        archive.writestr("models/older-candidate.bin", older)
        archive.writestr("models/spare-candidate.bin", older)
    loose = weekly / "2026-06-02/radio/models/airframe.bin"
    loose.parent.mkdir(parents=True)
    loose.write_bytes(recent)
    last_zip = weekly / "ETHOS_202606031019_7DD8.zip"
    with ZipFile(last_zip, "w", compression=ZIP_DEFLATED) as archive:
        archive.writestr("radio/models/airframe.bin", runtime)
    originals = {path: path.read_bytes() for path in root.rglob("*") if path.is_file()}

    gui.press("Backup history…")
    gui.press("Choose backups folder…")
    select_file_dialog(gui.win32, "Choose the root folder of your ETHOS backups", root)
    gui.shown("Confirm model matches")
    gui.containing("spare-candidate.bin")
    first_pair = "2026-06-01 20:04:00 → 2026-06-02"
    assert not gui.find(f"Open {first_pair}")
    gui.press(gui.containing("older-candidate.bin"))
    gui.press(f"Open {first_pair}")
    gui.press(THROTTLE)
    gui.shown(f"{first_zip.name} · models/older-candidate.bin")
    gui.shown(loose.name)
    gui.shown(f"Backup history · {first_pair} · Read only")
    assert not gui.find("Manage sensors").CurrentIsEnabled
    assert not gui.find("Stage change")
    assert not gui.find("Show in Manage sensors")
    gui.press("Dependencies")
    gui.shown("Referenced by")
    gui.press("Close")
    gui.press("Model settings")
    gui.set_text("Filter", "application_id")
    field = gui.containing("Field: telemetry.sensors[0].application_id", "Read only")
    gui.press(field)
    gui.shown("Read only")

    gui.press("Backup history…")
    gui.press("Open 2026-06-02 → 2026-06-03 10:19:00")
    gui.shown(f"{last_zip.name} · radio/models/airframe.bin")
    gui.shown("No decoded differences.")
    gui.press("Show runtime changes", "{SPACE}")
    gui.containing("Field: model.runtime", f"Current model: {elapsed}", "Change: Changed")
    gui.press("Show runtime changes", "{SPACE}")
    gui.shown("No decoded differences.")
    assert {path: path.read_bytes() for path in root.rglob("*") if path.is_file()} == originals
    print("Backup history confirmed an ambiguous ZIP member and compared archived and loose models without modifying any backup.", flush=True)


def fleet_search_workflow(gui, package, before, after, scratch):
    root = scratch / "fleet-mixed"
    (root / "nested").mkdir(parents=True)
    (root / "throttle-before.bin").write_bytes(before.read_bytes())
    (root / "throttle-after.bin").write_bytes(after.read_bytes())
    (root / "nested/layout-references.bin").write_bytes((package / "fixtures/layout-references.bin").read_bytes())
    (root / "id-conflict.bin").write_bytes((package / "fixtures/id-conflict.bin").read_bytes())
    (root / "default.bin").write_bytes((package / "fixtures/default.bin").read_bytes())

    x20rs = bytearray(before.read_bytes())
    x20rs[12:14] = (0x1581).to_bytes(2, "little")
    (root / "x20rs-before.bin").write_bytes(x20rs)

    old_format = bytearray(before.read_bytes())
    old_format[7] = 29
    (root / "old-format.bin").write_bytes(old_format)
    (root / "corrupt.bin").write_bytes(b"not a model")

    with ZipFile(root / "ETHOS_20260610-2004.zip", "w", compression=ZIP_DEFLATED) as archive:
        archive.writestr("models/archived-before.bin", before.read_bytes())
    with ZipFile(root / "scripts-only.zip", "w", compression=ZIP_DEFLATED) as archive:
        archive.writestr("SD/scripts/tool.bin", before.read_bytes())
    (root / "notes.txt").write_text("ignored text", encoding="utf-8")

    originals = {path: path.read_bytes() for path in root.rglob("*") if path.is_file()}

    gui.press("Find S.Port ID…")
    gui.press("Choose models folder…")
    select_file_dialog(gui.win32, "Choose the models folder to scan", root)
    gui.set_text("Physical ID (hex)", "03")
    gui.set_text("Application ID (hex)", "6803")
    gui.shown("Matched models (5)")
    gui.shown("Unaffected models (2)")
    gui.shown("Unreadable or unsupported files (2)")
    gui.containing("Slot [0] Throttle amps", "Phys 03", "App 6803", "module 0, band 1, route 00, sub 0", "[A]")
    gui.containing("Slot [0] Repeated", "Phys 03", "App 6803", "module 1, band 1, route 00, sub 2")
    gui.containing("Slot [1] Twin", "Phys 03", "App 6803")
    gui.containing("archived-before.bin")
    gui.containing("Archive · Read only")
    gui.containing("x20rs-before.bin")
    gui.containing("X20RS (1581) · Read only")
    gui.containing("throttle-after.bin", "4 S.Port sensors")
    gui.containing("default.bin", "0 S.Port sensors")
    gui.containing("[Unsupported] old-format.bin")
    gui.containing("[Unreadable] corrupt.bin")
    assert not any(n and ("scripts-only.zip" in n or "notes.txt" in n) for n in gui.names())

    gui.press(gui.containing("Open model", "throttle-before.bin"))
    gui.shown("Add sensor…")
    gui.shown("throttle-before.bin")
    gui.containing("Sensor: Throttle amps [0]", "Physical ID: 03", "Application ID: 6803")

    gui.press("Find S.Port ID…")
    gui.shown("Matched models (5)")
    gui.press(gui.containing("x20rs-before.bin", "slot 0", "Throttle amps"))
    gui.shown("This model opens in read-only mode.")
    assert not gui.find("Manage sensors").CurrentIsEnabled

    cli = package / "ethos-model.exe"
    report = json.loads(
        subprocess.check_output(
            [cli, "fleet-find", root, "--physical-id", "03", "--application-id", "6803", "--json"]
        )
    )
    assert len(report["matched"]) == 5
    assert len(report["unaffected"]) == 2
    assert len(report["unreadable"]) == 2
    assert {path: path.read_bytes() for path in root.rglob("*") if path.is_file()} == originals
    print("Fleet S.Port search matched models, separated unaffected and unreadable files, and opened targets without modifying inputs.", flush=True)


def read_only_board_workflow(gui, before, after, scratch):
    backups = []
    for source in (before, after):
        path = scratch / f"x20rs-{source.name}"
        model = bytearray(source.read_bytes())
        model[12:14] = (0x1581).to_bytes(2, "little")
        path.write_bytes(model)
        backups.append(path)
    earlier, current = backups
    gui.shortcut_dialog("^o", OPEN, current)
    gui.shown("This model opens in read-only mode.")
    assert not gui.find("Manage sensors").CurrentIsEnabled
    assert not gui.find("Preview edits").CurrentIsEnabled
    gui.shortcut_dialog("^b", COMPARE, earlier)
    gui.press(THROTTLE)
    assert not gui.find("Stage change")
    assert not gui.find("Show in Manage sensors")
    gui.focus(THROTTLE)
    gui.keys("+{F10}")
    gui.shown("Referenced by")
    gui.press("Close")
    print("Direct synthetic X20RS models retained comparison and dependency inspection in read-only mode.", flush=True)


def compare_sizes(exe, scratch, env, before, after, evidence):
    if evidence:
        with launch(exe, scratch, {**env, "__COMPAT_LAYER": "DPIUNAWARE"}, [before, after]) as normal:
            normal.shown(THROTTLE)
            assert ctypes.windll.user32.GetDpiForWindow(normal.hwnd) == 96
            normal.focus(THROTTLE)
            normal.capture(evidence, "egui-differences-96.png")
    with launch(exe, scratch, env, [before, after]) as small:
        small.shown(THROTTLE)
        scale = ctypes.windll.user32.GetDpiForWindow(small.hwnd) / 96
        win32gui.MoveWindow(small.hwnd, 96, 96, round(696 * scale), round(520 * scale), True)
        small.shown("Earlier backup: 6803")
        small.shown("Current model: 6802")
        small.focus(THROTTLE)
        small.capture(evidence, "egui-differences-laptop.png")
        long_name = scratch / (
            "North field practice - throttle current sensor - retained seasonal backup "
            "from the autumn flight log - before the bench review.bin")
        shutil.copyfile(before, long_name)
        small.shortcut_dialog("^b", COMPARE, long_name)
        small.shown(long_name.name)
        small.shown(THROTTLE)
        small.capture(evidence, "egui-long-filename.png")


def packaged_paths(description):
    parser = argparse.ArgumentParser(description=description)
    parser.add_argument("package", type=Path)
    parser.add_argument("fixtures", type=Path)
    parser.add_argument("--runtime", type=Path, help="Validate the saved copy with the pinned FrSky runtime and Node")
    parser.add_argument("--evidence", type=Path, help="Capture client PNGs on an interactive Windows desktop (Pillow)")
    args = parser.parse_args()
    package = args.package.resolve()
    examples = args.fixtures.resolve()
    runtime = args.runtime.resolve() if args.runtime else None
    evidence = args.evidence.resolve() if args.evidence else None
    if evidence:
        evidence.mkdir(parents=True, exist_ok=True)
    system = Path(os.environ["SystemRoot"])
    paths = [system / "System32", system]
    if runtime:
        node = shutil.which("node")
        if not node:
            raise RuntimeError("Optional runtime validation needs Node.js.")
        paths.append(Path(node).parent)
    env = dict(os.environ, PATH=os.pathsep.join(str(p) for p in paths))
    return package, examples, runtime, evidence, env


def main():
    package, examples, runtime, evidence, env = packaged_paths(__doc__)
    exe = package / "ethos-model-inspector.exe"
    before, after = (examples / f"throttle-{side}.bin" for side in ("before", "after"))
    with tempfile.TemporaryDirectory(prefix="ethos-147-smoke-") as directory:
        scratch = Path(directory)
        with launch(exe, scratch, env) as gui:
            repair_workflow(gui, package, before, after, scratch, runtime, evidence)
            dependency_workflow(gui, package)
            health_workflow(gui, package, scratch, evidence)
            moved_sensor_workflow(gui, package, after, scratch)
            ambiguous_workflow(gui, package, scratch)
            history_workflow(gui, before, after, scratch)
            fleet_search_workflow(gui, package, before, after, scratch)
            read_only_board_workflow(gui, before, after, scratch)
        with launch(exe, scratch, env) as gui:
            archive_graph_workflow(gui, package, before, after, scratch)
        compare_sizes(exe, scratch, env, before, after, evidence)
    print("Packaged default Inspector smoke passed.")


if __name__ == "__main__":
    main()
