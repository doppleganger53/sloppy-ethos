"""Check live guidance offline. Examples that write or publish stay manual."""

import re
import shlex
from pathlib import Path
from urllib.parse import unquote, urlsplit

import pytest

from tests.helpers import REPO_ROOT
from tests.test_docs_commands import DOC_FILES, discover_commands


def markdown_links(text: str):
    return re.findall(r"\[([^\]]+)\]\(([^)]+)\)", text)


def check_links(path: Path):
    for label, target in markdown_links(path.read_text(encoding="utf-8")):
        url = urlsplit(target)
        if url.scheme == "mailto":
            continue
        if url.scheme:
            assert url.scheme == "https" and url.netloc, f"Invalid URL in {path}: {target}"
            continue
        destination = path.parent / unquote(url.path) if url.path else path
        assert destination.exists(), f"Broken link in {path}: [{label}]({target})"
        if url.fragment:
            headings = re.findall(r"^#{1,6}\s+(.+)$", destination.read_text(encoding="utf-8"), re.M)
            anchors = {re.sub(r"[^\w\- ]", "", h.lower()).replace(" ", "-") for h in headings}
            assert unquote(url.fragment) in anchors, f"Missing section in {path}: {target}"


# Historical commands describe old revisions. Only check their links.
@pytest.mark.parametrize("path", [*DOC_FILES, *sorted((REPO_ROOT / "docs/history").rglob("*.md"))])
def test_documented_links_and_anchors(path):
    check_links(path)


def test_missing_anchor_is_reported(tmp_path):
    page = tmp_path / "guide.md"
    page.write_text("# Valid heading\n[link](#missing)")
    with pytest.raises(AssertionError, match="missing"):
        check_links(page)


@pytest.mark.parametrize("path", DOC_FILES)
def test_concrete_file_references(path):
    text = path.read_text(encoding="utf-8")
    refs = re.findall(r"`([\w./-]+\.(?:md|py|ps1|lua|json|txt|toml)|VERSION)`", text)
    # Include paths embedded in commands and prose, excluding links to other revisions.
    refs += re.findall(
        r"(?<![\w/.-])(?:scripts|tools|tests|docs|requirements)/[\w./-]+\.(?:py|lua|ps1|json|toml|txt|md|cjs)\b",
        text,
    )
    for ref in set(refs):
        # The compatibility baseline also names examples in the upstream FrSky tree.
        if ref.startswith(("lua/", "dist/")):
            continue
        target = REPO_ROOT / ref
        if target.suffix == ".json" and target.with_suffix(".example.json").is_file():
            continue
        assert target.is_file(), f"Missing file in {path}: {ref}"


def check_targets(root: Path, command: str):
    args = shlex.split(command)
    if args[:3] == ["python", "-m", "pytest"]:
        for arg in args[3:]:
            if arg.startswith("-") or "{" in arg:
                continue
            path = root / arg.split("::", 1)[0]
            assert path.is_file() or (path.is_dir() and any(path.rglob("test_*.py"))), (
                f"Missing pytest target: {arg}"
            )
    for index, arg in enumerate(args):
        flag, sep, value = arg.partition("=")
        if flag not in {"--suite", "--project"}:
            continue
        if not sep:
            assert index + 1 < len(args), f"Missing {flag} argument: {command}"
            value = args[index + 1]
        if "{" in value:
            continue
        if flag == "--suite":
            assert (root / value).is_file(), f"Missing suite: {value}"
        else:
            # The first-widget walkthrough copies its sample into scripts/ before building.
            script = root / "scripts" / value / "main.lua"
            examples = (root / "docs/examples").glob("*/" + value + "/main.lua")
            assert script.is_file() or any(examples), f"Missing script project: {value}"


@pytest.mark.parametrize("command", discover_commands())
def test_documented_validation_targets_exist(command):
    check_targets(REPO_ROOT, command)


@pytest.mark.parametrize("command", [
    "python -m pytest existing/tests missing/tests -q",
    "python tools/sim/harness/run.py headless --suite missing.json",
    "python tools/sim/harness/run.py headless --suite=missing.json",
    "python tools/build.py --project missing --dist",
])
def test_missing_target_is_reported_offline(tmp_path, command):
    existing = tmp_path / "existing" / "tests"
    existing.mkdir(parents=True)
    (existing / "test_example.py").touch()
    with pytest.raises(AssertionError, match="missing"):
        check_targets(tmp_path, command)


def test_version_files_exist_and_are_nonempty():
    scripts = (REPO_ROOT / "scripts").iterdir()
    versions = [REPO_ROOT / "VERSION"] + [p / "VERSION" for p in scripts if p.is_dir()]
    for path in versions:
        assert path.read_text(encoding="utf-8").strip(), f"Empty version file: {path}"


def test_readme_download_links_identify_released_script_versions():
    readme = (REPO_ROOT / "README.md").read_text(encoding="utf-8")
    seen = set()
    for label, target in markdown_links(readme):
        match = re.fullmatch(r"Download (.+) \(v(\d+\.\d+\.\d+)\)", label)
        if not match and "/releases/download/" not in target and not urlsplit(target).path.endswith(".zip"):
            continue
        assert match, f"Expected a versioned script download label: {label}"
        project, released = match.groups()
        version_file = REPO_ROOT / "scripts" / project / "VERSION"
        current = version_file.read_text(encoding="utf-8").strip().split("-")[0]
        assert tuple(map(int, released.split("."))) <= tuple(map(int, current.split(".")))
        assert target == (
            f"https://github.com/doppleganger53/sloppy-ethos/releases/download/"
            f"{project}-v{released}/{project}-{released}.zip"
        )
        assert project not in seen, f"Duplicate published link for {project}"
        seen.add(project)
    assert seen, "At least one published single-script release must be linked."
