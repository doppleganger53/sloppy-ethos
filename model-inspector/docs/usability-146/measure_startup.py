"""Measure fresh Windows launches until UI Automation exposes the throttle change."""

import argparse
import os
import statistics
import subprocess
from pathlib import Path
from time import perf_counter, sleep

import win32gui
import win32process
from pywinauto.uia_defines import IUIA


def visible_window(pid, title):
    matches = []

    def visit(hwnd, _):
        if (win32process.GetWindowThreadProcessId(hwnd)[1] == pid
                and win32gui.IsWindowVisible(hwnd)
                and win32gui.GetWindowText(hwnd) == title):
            matches.append(hwnd)

    win32gui.EnumWindows(visit, None)
    return next(iter(matches), None)


def sample(exe, title, pair, ui, conditions):
    system = Path(os.environ["SystemRoot"])
    env = dict(os.environ, PATH=os.pathsep.join(map(str, (system, system / "System32"))))
    start = perf_counter()
    with subprocess.Popen([exe, *pair], env=env) as process:
        hwnd = None
        try:
            while perf_counter() - start < 20:
                if process.poll() is not None:
                    raise RuntimeError(f"{exe.name} exited with {process.returncode}")
                hwnd = hwnd or visible_window(process.pid, title)
                if hwnd:
                    window = ui.iuia.ElementFromHandle(hwnd)
                    if all(window.FindFirst(ui.tree_scope["descendants"], c) for c in conditions):
                        return round((perf_counter() - start) * 1000)
                sleep(0.01)
            raise TimeoutError(f"{exe.name} did not expose the three expected names")
        finally:
            if hwnd and win32gui.IsWindow(hwnd):
                win32gui.PostMessage(hwnd, 0x0010, 0, 0)  # WM_CLOSE
            try:
                process.wait(timeout=3)
            except subprocess.TimeoutExpired:
                process.kill()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("native_exe", type=Path)
    parser.add_argument("egui_exe", type=Path)
    args = parser.parse_args()
    fixtures = Path(__file__).resolve().parents[2] / "fixtures"
    pair = [fixtures / f"throttle-{side}.bin" for side in ("before", "after")]
    apps = [(args.native_exe.resolve(), "ETHOS Model Inspector"),
            (args.egui_exe.resolve(), "ETHOS Differences (egui prototype)")]
    ui = IUIA()
    names = ["Throttle amps [slot 0].application_id", "6803", "6802"]
    conditions = [ui.iuia.CreatePropertyCondition(ui.UIA_dll.UIA_NamePropertyId, name)
                  for name in names]
    results = {title: [] for _, title in apps}
    for trial in range(6):
        for exe, title in (apps if trial % 2 == 0 else reversed(apps)):
            elapsed = sample(exe, title, pair, ui, conditions)
            if trial:
                results[title].append(elapsed)
    for title, times in results.items():
        print(f"{title}: {times} ms, median {statistics.median(times):g} ms")


if __name__ == "__main__":
    main()
