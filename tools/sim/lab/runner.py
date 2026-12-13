"""Stage real scripts with disposable fixtures and run one WebSimulator per cell."""

from __future__ import annotations

import json
import re
import shutil
import subprocess
import tempfile
from pathlib import Path

from PIL import Image, ImageDraw

from tools import build
from tools.sim.harness import run as harness

from .visual import annotate_layout, compare_frame

ROOT = Path(__file__).resolve().parent
BASELINES = ROOT / "baselines"


def stage(project: str, scratch: Path) -> None:
    # Do not send personal maps, stale bytecode or test scripts into the runtime.
    source = scratch / project
    shutil.copytree(
        harness.REPO_ROOT / "scripts" / project,
        source,
        ignore=shutil.ignore_patterns("maps", "tests", "docs", "*.luac"),
    )
    if project == "BoundryMap":
        maps = source / "assets" / "maps" / "lab"
        maps.mkdir(parents=True)
        grid = Image.new("RGB", (760, 400), "#183644")
        draw = ImageDraw.Draw(grid)
        for x in range(0, grid.width, 40):
            draw.line((x, 0, x, grid.height), fill="#335361")
        for y in range(0, grid.height, 40):
            draw.line((0, y, grid.width, y), fill="#335361")
        grid.save(maps / "Grid.png")
        (maps / "Grid.json").write_text(
            '{"topLat":10.002,"bottomLat":10.000,"leftLon":20.000,"rightLon":20.004}', encoding="utf-8"
        )
    if project in ("BoundryMap", "SensorList"):
        icon = Image.new("RGB", (100, 105), "white")
        ImageDraw.Draw(icon).rectangle((15, 15, 85, 90), outline="black", width=8)
        icon.save(source / "lab.png")
    spec = build.resolve_project_install_spec(source, project)
    build.stage_project_files(spec, scratch / "persist")


def run_cell(project: str, package: harness.RuntimePackage, output: Path, reference: str) -> dict:
    radio, version = package.target.key, package.version
    key = f"{project}/{radio}/{version}"
    log_path = output / key / "log.txt"
    log_path.parent.mkdir(parents=True)
    cell = {
        "project": project,
        "radio": radio,
        "version": version,
        "status": "error",
        "message": "",
        "checks": [],
        "images": [],
        "log": f"{key}/log.txt",
    }
    with tempfile.TemporaryDirectory(prefix="ethos-lab-") as directory:
        scratch = Path(directory)
        stage(project, scratch)
        command = ["node", str(ROOT / "worker.cjs"), str(package.runtime_js), project, package.target.radio, version]
        with log_path.open("wb") as log:
            try:
                proc = subprocess.run(
                    command, check=False, cwd=scratch, stdout=log, stderr=subprocess.STDOUT, timeout=30
                )
            except subprocess.TimeoutExpired:
                return {**cell, "message": "WebSimulator timed out after 30 seconds."}
        result_path = scratch / "result.json"
        if not result_path.exists():
            return {**cell, "message": f"Simulator exited without a result (exit {proc.returncode})."}
        result = json.loads(result_path.read_text(encoding="utf-8"))
        cell["checks"] = result["checks"]
        baselines = BASELINES / project / radio / reference
        # X20 system tools have a 66px title area. Margins are 8px on
        # 1.6 and 5px on 26.x. Use the size ETHOS gave the actual callback.
        crop = None
        if "window" in result:
            width, height = result["window"]
            left = (800 - width) // 2
            crop = (left, 66, left + width, 66 + height)
        for capture in result["captures"]:
            name = capture["name"]
            if not re.fullmatch(r"[a-z0-9_-]+", name):
                raise ValueError("Invalid capture name")
            image = compare_frame(
                (scratch / f"{name}.raw").read_bytes(),
                800,
                480,
                output=output,
                key=f"{key}/{name}",
                baseline=baselines / f"{name}.png",
                crop=crop,
            )
            annotate_layout(output, image, capture["boxes"])
            if name == "failure":
                image.update(status="fail", message="Diagnostic capture at the point of failure.")
            cell["images"].append(image)
        if result.get("error") or proc.returncode:
            status = "fail" if result.get("started") else "error"
            return {**cell, "status": status, "message": result.get("error") or f"Exit {proc.returncode}"}
        if not result.get("started") or not cell["checks"] or not cell["images"]:
            return {**cell, "message": "Missing behavior or visual evidence."}
        missing = {p.stem for p in baselines.glob("*.png")} - {i["name"] for i in cell["images"]}
        if missing:
            return {**cell, "message": "Missing captures: " + ", ".join(sorted(missing))}
        if not all(c["passed"] for c in cell["checks"]):
            return {**cell, "status": "fail", "message": "Behavior check failed."}
        for status in ("fail", "review"):
            for image in cell["images"]:
                if image["status"] == status:
                    return {**cell, "status": status, "message": image["message"]}
        return {**cell, "status": "pass", "message": "Behavior and visual checks passed."}
