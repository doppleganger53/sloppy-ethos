from __future__ import annotations

from pathlib import Path

import pytest

from tools.sim.lab.report import write_report


def _cell(project="SensorList", radio="X20RS-FCC", version="26.1", status="pass", **extra):
    return {
        "project": project,
        "radio": radio,
        "version": version,
        "status": status,
        "message": "",
        "checks": [],
        "images": [],
        **extra,
    }


def _render(output: Path, *cells: dict) -> tuple[str, str]:
    write_report(output, {"revision": "abc123", "generatedAt": "2026-12-12T12:34:00Z", "cells": cells})
    return (output / "index.html").read_text(encoding="utf-8"), (output / "summary.md").read_text(encoding="utf-8")


def test_sparse_matrix_groups_by_radio_and_version_in_run_order(tmp_path):
    page, summary = _render(
        tmp_path / "new",
        _cell(),
        _cell("BoundryMap", version="26.2", status="review"),
        _cell("BoundryMap", status="fail"),
        _cell(radio="X18", status="error", message="Runtime unavailable"),
    )
    assert "| Project | X20RS-FCC 26.1 | X20RS-FCC 26.2 | X18 26.1 |" in summary
    assert "| SensorList | Pass | Not run | Error |" in summary
    assert "| BoundryMap | Fail | Review | Not run |" in summary
    assert "Runtime unavailable" in page and "Runtime unavailable" in summary
    for text in (page, summary):
        assert "WebSimulator only" in text and "abc123" in text
        assert "visual baseline" in text and "infrastructure" in text
        assert "2 Not run" in text
    for i, status in enumerate(("Pass", "Review", "Fail", "Error")):
        assert f'href="#cell-{i}">{status}</a>' in page
        assert f'id="cell-{i}"' in page
    assert page.count('href="#matrix"') == 4


def test_details_show_checks_and_link_only_available_evidence(tmp_path):
    page, summary = _render(
        tmp_path,
        _cell(
            status="fail",
            log=r"run 1\sim #1.log",
            checks=[{"name": "Flight mode", "expected": "Idle", "actual": "Active", "passed": False}],
            images=[
                {
                    "name": "Start",
                    "actual": "new.png",
                    "expected": "base.png",
                    "diff": "diff.png",
                    "status": "fail",
                    "message": "12 pixels changed",
                },
                {"name": "Finish", "actual": "end.png", "status": "review", "message": "No baseline"},
            ],
        ),
    )
    assert 'href="run%201/sim%20%231.log"' in page
    assert "Flight mode" in page and "<td>Idle</td><td>Active</td>" in page
    assert 'class="badge fail">Fail</span>' in page
    assert "12 pixels changed" in page and "No baseline" in page
    assert page.count("<img ") == 4
    for path in ("new.png", "base.png", "diff.png", "end.png"):
        assert f'src="{path}"' in page and f'href="{path}"' in page
    assert 'alt="Finish — Captured"' in page
    assert "Flight mode expected Idle" in summary and "got Active" in summary
    assert "12 pixels changed" not in summary


def test_layout_advisories_count_captures_and_link_each_cell_once(tmp_path):
    capture = {"name": "Home", "actual": "new.png", "status": "pass", "message": "Baseline matched."}
    page, summary = _render(
        tmp_path,
        _cell(
            images=[
                {**capture, "layout": "layout #1.png", "layoutMessage": "Label <clipped>"},
                {**capture, "name": "Setup", "layoutMessage": "Possible overlap"},
                {**capture, "name": "Details", "layoutMessage": ""},
            ]
        ),
        _cell("BoundryMap", images=[{**capture, "layoutMessage": "Check edges."}]),
    )
    assert 'src="layout%20%231.png"' in page and 'href="layout%20%231.png"' in page
    assert "Label &lt;clipped&gt;" in page and "Possible overlap" in page
    for i in (0, 1):
        assert page.count(f'href="#cell-{i}"') == 2  # Matrix plus advisory link.
    for text in (page, summary):
        assert "3 captures with layout advisories" in text
        assert "2 Pass" in text and "Layout issues can still exist" in text


def test_cross_version_reference_and_visual_failure_are_prominent_and_escaped(tmp_path):
    page, summary = _render(
        tmp_path,
        _cell(reference="26.1"),
        _cell(
            version="26.2",
            reference="26.1-RC1",
            status="fail",
            images=[
                {
                    "name": "Start",
                    "actual": "new.png",
                    "status": "fail",
                    "message": "13 pixels differ. [x](bad)\n@team",
                },
            ],
        ),
    )
    assert "<strong>Visual reference 26.1-RC1</strong>" in page
    assert "| Pass | Fail (**Visual reference 26.1-RC1**) |" in summary
    assert page.count("Visual reference") == summary.count("Visual reference") == 1
    assert "Start" in summary and "13 pixels differ." in summary
    assert "[x]" not in summary and "@team" not in summary


def test_untrusted_labels_remain_text_and_links_stay_local(tmp_path):
    attack = '<img src=x onerror="bad">|\n[link](https://example.org) @team www.example.org'
    page, summary = _render(
        tmp_path,
        _cell(
            attack,
            message=attack,
            log="javascript:alert(1)",
            images=[
                {
                    "name": attack,
                    "actual": r"..\file.png",
                    "expected": "//remote/image.png",
                    "diff": "https://remote/diff.png",
                    "status": "fail",
                    "message": attack,
                },
                {
                    "name": attack,
                    "actual": 'safe" name.png',
                    "expected": "C:/file.png",
                    "diff": "/outside.png",
                    "status": "review",
                    "message": attack,
                },
            ],
        ),
    )
    assert "&lt;img" in page and page.count("<img ") == 1
    assert 'src="safe%22%20name.png"' in page
    for bad in ("javascript:", "file.png", "remote/", "outside.png"):
        assert bad not in page
    for bad in ("<img", "[link]", "@team", "https://", "www.example.org"):
        assert bad not in summary
    assert "&#124;" in summary


def test_empty_report_does_not_claim_success(tmp_path):
    page, summary = _render(tmp_path)
    for text in (page, summary):
        assert "No simulator results" in text


def test_duplicate_result_cannot_silently_hide_a_failure(tmp_path):
    with pytest.raises(ValueError, match="Duplicate"):
        _render(tmp_path, _cell(status="fail"), _cell())
