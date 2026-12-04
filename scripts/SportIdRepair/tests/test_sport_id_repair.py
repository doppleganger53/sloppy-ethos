from __future__ import annotations

import json
import os
import shutil
import subprocess
import zipfile
from pathlib import Path

import pytest

from tests.helpers import REPO_ROOT, run_command


def _lua_executable() -> str | None:
    return shutil.which("lua") or shutil.which("lua54") or shutil.which("lua53")


def _find_ethos_1_6_8_runtime() -> Path | None:
    candidates: list[Path] = []
    env_dir = os.environ.get("ETHOS_1_6_8_RUNTIME_DIR")
    if env_dir:
        candidates.append(Path(env_dir))
    rel = Path("tools/sim/radios/X20PROAW-FCC/1.6.8/X20PROAW-FCC-WebSimulator/runtime")
    candidates.append(REPO_ROOT / rel)

    common = subprocess.run(
        ["git", "rev-parse", "--git-common-dir"],
        cwd=REPO_ROOT,
        text=True,
        capture_output=True,
        check=False,
    )
    if common.returncode == 0 and common.stdout.strip():
        common_path = (REPO_ROOT / common.stdout.strip()).resolve()
        candidates.append(common_path.parent / rel)

    for candidate in candidates:
        if (candidate / "X20PROAW_FCC.js").is_file() and (candidate / "X20PROAW_FCC.wasm").is_file():
            return candidate
    return None


@pytest.mark.parametrize(
    ("which_map", "expected"),
    [
        ({"lua": "lua"}, "lua"),
        ({"lua54": "lua54"}, "lua54"),
        ({}, None),
    ],
)
def test_lua_executable_resolution(monkeypatch, which_map: dict[str, str], expected: str | None):
    monkeypatch.setattr(shutil, "which", lambda name: which_map.get(name))
    assert _lua_executable() == expected


def test_sport_id_repair_lua_unit_tests():
    lua = _lua_executable()
    if not lua:
        pytest.skip("Lua interpreter not installed in this environment.")

    script = Path(__file__).resolve().parent / "lua" / "test_sport_id_repair.lua"
    result = run_command([lua, str(script)], cwd=REPO_ROOT)
    assert result.returncode == 0, result.stdout + "\n" + result.stderr
    assert "sport_id_repair lua tests passed" in result.stdout.lower()


def test_sport_id_repair_dist_packaging(tmp_path: Path):
    if not shutil.which("luac"):
        pytest.skip("luac not installed in this environment.")

    result = run_command(
        ["python", "tools/build.py", "--project", "SportIdRepair", "--dist", "--out-dir", str(tmp_path)],
        cwd=REPO_ROOT,
    )
    assert result.returncode == 0, result.stdout + "\n" + result.stderr

    version = (REPO_ROOT / "scripts" / "SportIdRepair" / "VERSION").read_text(encoding="utf-8").strip()
    archive = tmp_path / f"SportIdRepair-{version}.zip"
    assert archive.is_file(), f"Missing packaged archive: {archive}"

    with zipfile.ZipFile(archive) as zf:
        names = set(zf.namelist())

    assert "scripts/SportIdRepair/main.lua" in names
    assert "scripts/SportIdRepair/sport_id_repair.png" in names
    assert "scripts/SportIdRepair/VERSION" in names
    assert "scripts/SportIdRepair/README.md" in names
    assert not any(name.startswith("scripts/SportIdRepair/tests/") for name in names)


def test_sport_id_repair_websim_1_6_8():
    node = shutil.which("node")
    if not node:
        pytest.skip("Node.js not installed in this environment.")

    runtime_dir = _find_ethos_1_6_8_runtime()
    if not runtime_dir:
        pytest.skip("ETHOS 1.6.8 X20PROAW-FCC WebSimulator runtime not cached locally.")

    script = Path(__file__).resolve().parent / "websim_1_6_8.cjs"
    result = run_command([node, str(script), "--runtime", str(runtime_dir)], cwd=REPO_ROOT)
    assert result.returncode == 0, result.stdout + "\n" + result.stderr
    payload = json.loads(result.stdout.strip().splitlines()[-1])
    assert payload["status"] == "pass"
    assert len(payload["cases"]) == 5
