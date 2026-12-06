from __future__ import annotations

from pathlib import Path

import pytest

from tests.helpers import REPO_ROOT


ISSUE_PROMPTS_DIR = REPO_ROOT / "deslopification" / "prompts" / "issues"
ISSUE_TEMPLATE_PATH = REPO_ROOT / "deslopification" / "prompts" / "templates" / "ISSUE_RESOLUTION_TEMPLATE.md"

ISSUE_PROMPTS = sorted(path for path in ISSUE_PROMPTS_DIR.glob("ISSUE-*.md"))


def _read(path: Path) -> str:
    return path.read_text(encoding="utf-8")


@pytest.mark.parametrize("path", ISSUE_PROMPTS)
def test_issue_prompts_do_not_default_to_main(path: Path):
    text = _read(path)
    assert "Target branch (default): `main`" not in text
    assert "Target branch (default):" in text


@pytest.mark.parametrize("path", [ISSUE_TEMPLATE_PATH, *ISSUE_PROMPTS])
def test_issue_preflight_examples_require_verified_target(path: Path):
    commands = [
        token for token in _read(path).split("`")
        if token.startswith("python tools/session_preflight.py --mode issue")
    ]
    assert commands
    assert all("--target-branch {TARGET_BRANCH}" in command for command in commands)


def test_issue_template_does_not_default_to_main():
    text = _read(ISSUE_TEMPLATE_PATH)
    assert "Target branch (default: `main`)" not in text
    assert "Target branch (default by issue kind, never `main`):" in text
