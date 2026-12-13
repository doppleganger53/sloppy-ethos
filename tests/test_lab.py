"""Offline matrix contracts, plus an opt-in-by-cache real regression check."""

import json
import shutil
import subprocess

import pytest

from tools.sim.lab import __main__ as lab
from tools.sim.lab import runner

harness = lab.harness


def test_reviewed_matrix_covers_each_script_and_target():
    for project in lab.PROJECTS:
        for version in lab.PINNED:
            for radio in lab.RADIOS:
                references = lab.BASELINES / project / radio / version
                assert list(references.glob("*.png")), f"No reviewed captures at {references}"


def test_latest_refreshes_stable_tags_and_tracks_new_maintenance_releases(monkeypatch):
    feed = [
        {"tag_name": "suite3.0.0"},
        {"tag_name": "nightly26"},
        {"tag_name": "28.0.0", "draft": True},
        {"tag_name": "27.1.0", "prerelease": True},
        {"tag_name": "27.0.0-RC1"},
        {"tag_name": "../../unsafe"},
        {"tag_name": "1.6.6"},
        {"tag_name": "1.6.9"},
        {"tag_name": "26.2.1"},
        {"tag_name": "26.2.10"},
        {"tag_name": "26.2.2"},
        {"tag_name": "26.2.2"},
    ]
    monkeypatch.setattr(harness, "_http_json", lambda url: feed)
    targets = lab.latest_targets()
    assert [v for radio, v, ref in targets if radio == "X20RS-FCC"] == ["1.6.9", "26.2.2", "26.2.10"]
    assert ("X20PROAW-FCC", "1.6.9", "1.6.8") in targets
    assert ("X20RS-FCC", "26.2.10", "26.2.1") in targets
    feed.append({"tag_name": "27.0.0"})
    assert ("X20PROAW-FCC", "27.0.0", "26.2.1") in lab.latest_targets()


@pytest.mark.parametrize("feed", [[], {"message": "unavailable"}, [{"tag_name": "suite2.0.1"}]])
def test_failed_discovery_writes_actionable_error_report(monkeypatch, tmp_path, feed):
    monkeypatch.setattr(harness, "_http_json", lambda url: feed)
    output = tmp_path / "latest"
    assert lab.main(["--latest", "--output", str(output), "--project", "SensorList"]) == 1
    cells = json.loads((output / "results.json").read_text())["cells"]
    assert {c["radio"] for c in cells} == set(lab.RADIOS)
    assert all(c["status"] == "error" and c["message"] for c in cells)
    assert (output / "index.html").exists() and (output / "summary.md").exists()


@pytest.mark.parametrize(
    "args",
    [
        ["--project", "../private"],
        ["--target", "X20RS-FCC@../../private"],
        ["--target", "unknown@1.6.6"],
        ["--latest", "--offline"],
        ["--jobs", "0"],
        ["--latest", "--target", "X20RS-FCC@1.6.6"],
    ],
)
def test_invalid_options_refused_before_output_or_download(tmp_path, args):
    output = tmp_path / "new"
    with pytest.raises(SystemExit) as exc:
        lab.main([*args, "--output", str(output)])
    assert exc.value.code == 2
    assert not output.exists()


def test_report_directory_cannot_be_reused(tmp_path):
    existing = tmp_path / "index.html"
    existing.write_text("previous")
    with pytest.raises(SystemExit):
        lab.main(["--output", str(tmp_path)])
    assert existing.read_text() == "previous"


def test_report_cannot_write_into_baselines(tmp_path, monkeypatch):
    monkeypatch.setattr(lab, "BASELINES", tmp_path)
    with pytest.raises(SystemExit):
        lab.main(["--output", str(tmp_path / "SensorList")])
    assert not list(tmp_path.iterdir())


def test_offline_missing_runtime_cannot_pass_or_download(tmp_path, monkeypatch):
    monkeypatch.setattr(harness, "RADIOS_ROOT", tmp_path / "no-cache")
    monkeypatch.setattr(harness, "_http_json", lambda url: pytest.fail("unexpected request"))
    output = tmp_path / "report"
    assert lab.main(["--offline", "--target", "X20RS-FCC@1.6.6", "--output", str(output)]) == 1
    cells = json.loads((output / "results.json").read_text())["cells"]
    assert [c["project"] for c in cells] == lab.PROJECTS
    assert all(c["status"] == "error" and "not cached" in c["message"] for c in cells)


def test_matrix_provisions_once_deduplicates_and_continues_after_failure(tmp_path, monkeypatch):
    calls = []

    def provision(radio, region, version, no_download):
        calls.append((radio, version))
        return version

    def simulate(project, package, output, reference):
        if project == "SensorList":
            raise SystemExit("invalid manifest")
        return {
            "project": project,
            "radio": "X20RS-FCC",
            "version": package,
            "status": "pass",
            "checks": [],
            "images": [],
            "message": "ok",
        }

    monkeypatch.setattr(harness, "ensure_runtime", provision)
    monkeypatch.setattr(lab, "run_cell", simulate)
    output = tmp_path / "report"
    args = ["--target", "X20RS-FCC@26.1.2", "--project", "SensorList", "--project", "BoundryMap"]
    assert lab.main(args + args + ["--output", str(output)]) == 1
    cells = json.loads((output / "results.json").read_text())["cells"]
    assert calls == [("X20RS-FCC", "26.1.2")]
    assert [c["status"] for c in cells] == ["error", "pass"]
    assert cells[0]["message"] == "invalid manifest"


def test_map_fixture_replaces_private_inputs_only_in_scratch(tmp_path, monkeypatch):
    source = tmp_path / "scripts" / "BoundryMap"
    private = source / "assets" / "maps" / "private.bmp"
    private.parent.mkdir(parents=True)
    private.write_bytes(b"do not upload")
    (source / "main.lua").write_text("-- subject")
    (source / "main.luac").write_bytes(b"stale")
    shutil.copyfile(harness.REPO_ROOT / "scripts/BoundryMap/build.json", source / "build.json")
    monkeypatch.setattr(harness, "REPO_ROOT", tmp_path)
    runner.stage("BoundryMap", tmp_path / "scratch")
    staged = tmp_path / "scratch/persist/scripts/BoundryMap"
    assert {p.name for p in (staged / "assets/maps").iterdir()} == {"Grid.png", "Grid.json"}
    assert not (staged / "main.luac").exists()
    assert private.read_bytes() == b"do not upload"
    assert not (source / "lab.png").exists()


@pytest.mark.parametrize("failure", ["timeout", "no-json", "no-captures", "no-checks"])
def test_missing_evidence_never_green(tmp_path, monkeypatch, failure):
    package = harness.runtime_package_from_asset(harness.RadioTarget("X20RS", "FCC"), "1.6.6", {})

    def execute(command, cwd, stdout, stderr, timeout, check):
        stdout.write(b"started\n")
        if failure == "timeout":
            raise subprocess.TimeoutExpired(command, timeout)
        if failure != "no-json":
            result = {"started": True, "checks": [{"passed": True}], "captures": []}
            if failure == "no-checks":
                result.update(checks=[], captures=[{"name": "live", "boxes": []}])
                (cwd / "live.raw").write_bytes(b"\x00\x00\xff\xff" * (400 * 480))
            (cwd / "result.json").write_text(json.dumps(result))
        return subprocess.CompletedProcess(command, 0)

    monkeypatch.setattr(runner.subprocess, "run", execute)
    cell = runner.run_cell("SensorList", package, tmp_path, "1.6.6")
    assert cell["status"] == "error"
    assert (tmp_path / cell["log"]).read_bytes() == b"started\n"


@pytest.mark.parametrize("fault", ["behavior", "visual"])
def test_native_lab_detects_regressions_in_disposable_script(tmp_path, monkeypatch, fault):
    package = harness.find_cached_runtime(harness.RadioTarget("X20RS", "FCC"), "1.6.6")
    if not package or not shutil.which("node"):
        pytest.skip("Requires cached X20RS-FCC 1.6.6 WebSimulator and Node.js")
    stage = runner.stage

    def broken(project, scratch):
        stage(project, scratch)
        subject = scratch / "persist/scripts/SensorList/main.lua"
        source = subject.read_text(encoding="utf-8")
        if fault == "behavior":
            changed = source.replace("No sensors configured.", "Wrong state")
        else:
            changed = source.replace("drawText(columns[1].x, y,", "drawText(columns[1].x + 10, y,")
        assert changed != source
        subject.write_text(changed, encoding="utf-8")

    monkeypatch.setattr(runner, "stage", broken)
    cell = runner.run_cell("SensorList", package, tmp_path, package.version)
    assert cell["status"] == "fail", cell["message"]
    if fault == "behavior":
        assert cell["checks"][-1]["name"] == "Empty model"
        assert "Wrong state" in cell["checks"][-1]["actual"]
        assert cell["images"][-1]["name"] == "failure"
    else:
        assert all(c["passed"] for c in cell["checks"])
        assert [i["status"] for i in cell["images"]] == ["pass", "fail"]
        assert (tmp_path / cell["images"][-1]["diff"]).exists()
