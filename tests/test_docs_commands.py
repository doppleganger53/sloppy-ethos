from __future__ import annotations

import re
import shlex
import sys

import pytest

from tests.helpers import REPO_ROOT, command_exists, run_command


DOC_FILES = [
    REPO_ROOT / "README.md",
    REPO_ROOT / "AGENTS.md",
    *sorted((REPO_ROOT / "docs").glob("*.md")),
    *sorted((REPO_ROOT / "docs" / "SensorList").glob("*.md")),
    *sorted((REPO_ROOT / "docs" / "examples").glob("*/README.md")),
    REPO_ROOT / "tools" / "sim" / "harness" / "README.md",
    REPO_ROOT / "tools" / "sim" / "lab" / "README.md",
    *sorted((REPO_ROOT / "scripts").glob("*/README.md")),
    REPO_ROOT / "CONTRIBUTING.md",
    REPO_ROOT / ".github" / "PULL_REQUEST_TEMPLATE.md",
]

# New examples get static checks only. Permit a reviewed Python invocation
# and read-only Lua commands with exactly one concrete script target.
STYLUA_CHECK = "stylua --check --config-path tools/config/stylua.toml"
LUA_FILE = r"scripts/(?:[\w-]+/)*[\w-]+\.lua"


def _extract_backtick_commands(text: str) -> list[str]:
    return [
        cmd.strip()
        for cmd in re.findall(r"`([^`\n]+)`", text)
        if cmd.strip().startswith(("python ", "luac ", "stylua ", "powershell "))
    ]


def _extract_fenced_commands(text: str) -> list[str]:
    commands: list[str] = []
    for block in re.findall(r"```(?:powershell|bash)?\n(.*?)```", text, flags=re.DOTALL):
        for line in block.splitlines():
            line = line.strip()
            if line.startswith(("python ", "luac ", "stylua ", "powershell ")):
                commands.append(line)
    return commands


def discover_commands(paths=DOC_FILES) -> list[str]:
    commands: list[str] = []
    for path in paths:
        text = path.read_text(encoding="utf-8")
        commands.extend(_extract_backtick_commands(text))
        commands.extend(_extract_fenced_commands(text))
    return sorted(set(commands))


def is_manual_command(command: str) -> bool:
    return not (
        command == "python tools/build.py --help"
        or re.fullmatch(rf"luac -p {LUA_FILE}", command)
        or re.fullmatch(rf"{re.escape(STYLUA_CHECK)} {LUA_FILE}", command)
    )


def test_documented_commands_discovered():
    commands = discover_commands()
    for tool in ("luac", "stylua"):
        assert any(cmd.startswith(tool + " ") and not is_manual_command(cmd) for cmd in commands), (
            f"Missing runnable {tool} check"
        )


def test_extract_backtick_commands_filters_supported_prefixes():
    text = "Run `python tools/build.py --project SensorList --dist` and `echo nope`."
    assert _extract_backtick_commands(text) == ["python tools/build.py --project SensorList --dist"]


def test_extract_fenced_commands_parses_supported_lines():
    text = "```powershell\npython tools/build.py --project SensorList --dist\nnot-a-command\n```"
    assert _extract_fenced_commands(text) == ["python tools/build.py --project SensorList --dist"]


@pytest.mark.parametrize("command", discover_commands())
def test_command_references_existing_scripts(command: str):
    args = shlex.split(command)
    if args[0] == "python" and args[1].endswith(".py") and "{" not in args[1]:
        assert (REPO_ROOT / args[1]).is_file(), f"Missing referenced script: {args[1]}"
    if args[0] in {"luac", "stylua"}:
        for path in args[1:]:
            if path.startswith("scripts/") and path.endswith(".lua") and "{" not in path:
                assert (REPO_ROOT / path).is_file(), f"Missing referenced script: {path}"
    if args[0] == "luac":
        assert args[1] == "-p", f"Use parse-only mode: {command}"
    if args[0] == "stylua":
        assert "--check" in args, f"Validation must not rewrite Lua: {command}"
        if "--config-path" in args:
            config = args[args.index("--config-path") + 1]
            assert (REPO_ROOT / config).is_file(), f"Missing StyLua config: {config}"


@pytest.mark.parametrize("command", [cmd for cmd in discover_commands() if not is_manual_command(cmd)])
def test_run_reviewed_command(command: str):
    args = command.split()
    if args[0] == "python":
        args[0] = sys.executable
    elif not command_exists(args[0]):
        pytest.skip(f"{args[0]} not installed in this environment.")
    result = run_command(args)
    assert result.returncode == 0, result.stdout + result.stderr


def test_documented_command_luac_skips_when_missing(monkeypatch):
    monkeypatch.setattr("tests.test_docs_commands.command_exists", lambda _name: False)
    with pytest.raises(pytest.skip.Exception):
        test_run_reviewed_command("luac -p scripts/SensorList/main.lua")


def test_reviewed_examples_are_runnable():
    assert not is_manual_command("python tools/build.py --help")
    assert not is_manual_command("luac -p scripts/SensorList/main.lua")
    assert not is_manual_command(f"{STYLUA_CHECK} scripts/SportIdRepair/main.lua")


@pytest.mark.skipif(not command_exists("stylua"), reason="StyLua is optional.")
def test_documented_stylua_checks_only_the_selected_file(tmp_path):
    target = tmp_path / "changed file.lua"
    other = tmp_path / "other.lua"
    args = [*STYLUA_CHECK.split(), str(target)]
    unformatted = b"local x=1\r\n"
    other.write_bytes(unformatted)
    for source, expected in [(b"local x = 1\r\n", 0), (unformatted, 1)]:
        target.write_bytes(source)
        result = run_command(args)
        assert result.returncode == expected, result.stdout + result.stderr
        assert target.read_bytes() == source
        assert other.read_bytes() == unformatted


@pytest.mark.parametrize(
    "command",
    [
        "luac -p",
        "luac scripts/SensorList/main.lua",
        "luac -p -o output scripts/SensorList/main.lua",
        "stylua scripts/SensorList/main.lua",
        f"{STYLUA_CHECK} scripts/SensorList/main.lua extra.lua",
        "python unknown.py --help",
        "python tools/build.py --help --out-dir scratch",
        "python -c 'print(1)'",
        "python tools/build.py --project WidgetX --dist",
        "python tools/build.py --project SensorList --deploy",
        "python tools/build.py --project SensorList --clean",
        "python tools/prepare_public_zip.py --bundle",
        "python -m tools.sim.lab",
        "python tools/sim/harness/run.py headless --project SensorList",
        "python -m pytest tests/test_any.py",
        "python -m pip install -r requirements/dev.txt",
        "powershell -File script.ps1",
    ],
)
def test_unreviewed_commands_stay_manual(command: str):
    assert is_manual_command(command)
