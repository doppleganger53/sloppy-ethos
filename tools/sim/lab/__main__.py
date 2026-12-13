"""Run the ETHOS compatibility lab with python -m tools.sim.lab."""

from __future__ import annotations

import argparse
import datetime as dt
import json
import re
import subprocess
import tempfile
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from tools.sim.harness import run as harness

from .report import write_report
from .runner import BASELINES, run_cell

# Each pin has a reviewed set of screenshots. Only these radios have a
# verified System Tools navigation path and display geometry.
RADIOS = ("X20RS-FCC", "X20PROAW-FCC")
PINNED = ("1.6.6", "1.6.8", "26.1.2", "26.2.1")
VERSION = re.compile(r"[0-9]+\.[0-9]+\.[0-9]+")
# Keep a project with baselines in the matrix even if its main.lua disappears.
PROJECTS = sorted(
    {p.parent.name for p in (harness.REPO_ROOT / "scripts").glob("*/main.lua")}
    | {p.name for p in BASELINES.glob("*") if p.is_dir()}
)


def version_key(value: str) -> tuple[int, ...]:
    return tuple(map(int, value.split(".")))


def latest_targets() -> list[tuple[str, str, str]]:
    """Always refresh the feed. Include new maintenance releases between major upgrades."""
    releases = harness._http_json(f"{harness.GITHUB_API}/repos/{harness.GITHUB_REPO}/releases?per_page=50")
    if not isinstance(releases, list) or not all(isinstance(item, dict) for item in releases):
        raise ValueError("Invalid FrSky release feed")
    versions = sorted(
        {
            item["tag_name"]
            for item in releases
            if not item.get("draft") and not item.get("prerelease") and VERSION.fullmatch(str(item.get("tag_name")))
        },
        key=version_key,
    )
    if not versions:
        raise ValueError("No stable ETHOS firmware in the FrSky release feed")
    pinned = [version_key(v) for v in PINNED]
    targets = []
    for version in versions:
        key = version_key(version)
        family = [v for v in pinned if v[:2] == key[:2]]
        if version != versions[-1] and key <= max(family or pinned):
            continue
        references = [v for v in PINNED if version_key(v) <= key]
        if references:
            targets.extend((radio, version, max(references, key=version_key)) for radio in RADIOS)
    if not targets:
        raise ValueError("No stable firmware with a compatible reference")
    return targets


def parse_target(value: str) -> tuple[str, str]:
    radio, _, version = value.partition("@")
    if radio not in RADIOS or not VERSION.fullmatch(version):
        raise argparse.ArgumentTypeError(f"Expected {' or '.join(RADIOS)} and @major.minor.patch")
    return radio, version


def error_cell(project, radio, version, message):
    return {
        "project": project,
        "radio": radio,
        "version": version,
        "status": "error",
        "message": str(message),
        "checks": [],
        "images": [],
    }


def run_matrix(projects, targets, output, offline, jobs):
    cells = []
    # Provision once per target, sequentially, so cells never race extraction.
    with ThreadPoolExecutor(max_workers=jobs) as pool:
        for radio, version, reference in targets:
            try:
                package = harness.ensure_runtime(radio, None, version, no_download=offline)
            except (harness.HarnessError, OSError, ValueError) as exc:
                cells.extend(error_cell(p, radio, version, exc) for p in projects)
                print(f"{radio} {version}: {exc}", flush=True)
                continue
            futures = {p: pool.submit(run_cell, p, package, output, reference) for p in projects}
            for project, future in futures.items():
                try:
                    cell = future.result()
                except (OSError, ValueError, KeyError, TypeError, subprocess.SubprocessError, SystemExit) as exc:
                    # build.py reports invalid install manifests via SystemExit.
                    cell = error_cell(project, radio, version, exc)
                cell["reference"] = reference
                cells.append(cell)
                print(f"{radio} {version} {project}: {cell['status']} - {cell['message']}", flush=True)
    return cells


def revision() -> str:
    try:
        return subprocess.check_output(
            ["git", "describe", "--always", "--dirty", "--exclude=*"],
            cwd=harness.REPO_ROOT,
            text=True,
            stderr=subprocess.DEVNULL,
        ).strip()
    except (OSError, subprocess.CalledProcessError):
        return "unknown"


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(
        prog="python -m tools.sim.lab", description="Test ETHOS scripts on isolated X20 WebSimulators."
    )
    parser.add_argument("--project", action="append", choices=PROJECTS, help="Repeat to select scripts. Default: all.")
    parser.add_argument(
        "--target",
        action="append",
        type=parse_target,
        metavar="RADIO@VERSION",
        help="Repeat to select releases, e.g. X20RS-FCC@26.1.2. Default: pinned matrix.",
    )
    parser.add_argument("--latest", action="store_true", help="Check new stable releases against existing pins.")
    parser.add_argument("--offline", action="store_true", help="Use only cached runtimes.")
    parser.add_argument("--output", type=Path, help="New report directory. Default: fresh folder under tools/sim/runs.")
    parser.add_argument("--jobs", type=int, choices=range(1, 6), default=2, help="Concurrent WebSimulator processes.")
    args = parser.parse_args(argv)
    if args.latest and (args.offline or args.target):
        parser.error("--latest requires live discovery and cannot be combined with --offline or --target")
    projects = list(dict.fromkeys(args.project or PROJECTS))
    if not projects or not all(re.fullmatch(r"[A-Za-z0-9_-]+", p) for p in projects):
        parser.error("Expected script directories named with letters, digits, hyphen or underscore")
    if args.output:
        output = args.output.resolve()
        if output.is_relative_to(BASELINES.resolve()):
            parser.error("Keep reports outside the reviewed baseline directory")
        try:
            output.mkdir(parents=True)
        except OSError as exc:
            parser.error(f"Choose a new report directory: {exc}")
    else:
        harness.RUNS_ROOT.mkdir(exist_ok=True, parents=True)
        output = Path(tempfile.mkdtemp(prefix="lab-", dir=harness.RUNS_ROOT))
    selected = args.target or [(r, v) for r in RADIOS for v in PINNED]
    targets = [(r, v, v) for r, v in dict.fromkeys(selected)]
    cells = []
    if args.latest:
        try:
            targets = latest_targets()
        except (harness.HarnessError, OSError, ValueError) as exc:
            cells = [error_cell(p, r, "latest", exc) for p in projects for r in RADIOS]
            targets = []
    if targets:
        cells = run_matrix(projects, targets, output, args.offline, args.jobs)
    report = {
        "revision": revision(),
        "generatedAt": dt.datetime.now(dt.timezone.utc).isoformat(timespec="seconds"),
        "cells": cells,
    }
    (output / "results.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    write_report(output, report)
    print(f"Report: {output / 'index.html'}")
    return 0 if cells and all(c["status"] == "pass" for c in cells) else 1


if __name__ == "__main__":
    raise SystemExit(main())
