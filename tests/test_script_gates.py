import json
import subprocess

import pytest

from tools import check_script_gates as gates


REPO = ["--release-repo", "upstream/widgets"]
ISSUE = ["--script-gate-issue", "32"]


@pytest.mark.parametrize("args", [
    [], REPO, ISSUE, ["--release-repo", "widgets", *ISSUE],
    [*REPO, "--script-gate-issue", "0"], [*REPO, "--script-gate-issue", "x"],
])
def test_requires_release_repo_and_valid_gate_numbers(args):
    with pytest.raises(SystemExit) as error:
        gates.main(args)
    assert error.value.code == 2


@pytest.mark.parametrize(("states", "expected"), [
    (["CLOSED", "CLOSED"], 0),
    (["OPEN", "CLOSED"], 2),
    (["CLOSED", "OPEN"], 2),
])
def test_checks_all_gates_in_release_repo_even_from_a_fork(monkeypatch, capsys, states, expected):
    monkeypatch.setenv("GH_REPO", "contributor/widgets")
    numbers = []

    def query(command, **kwargs):
        number = command[3]
        assert command == ["gh", "issue", "view", number, "--repo", "upstream/widgets", "--json", "state,url"]
        assert kwargs["check"]
        numbers.append(number)
        payload = {"state": states[len(numbers) - 1], "url": f"https://github.com/upstream/widgets/issues/{number}"}
        return subprocess.CompletedProcess(command, 0, json.dumps(payload))

    monkeypatch.setattr(gates.subprocess, "run", query)
    assert gates.main([*REPO, *ISSUE, "--script-gate-issue", "33"]) == expected
    assert numbers == ["32", "33"]
    output = capsys.readouterr().out
    for number, state in zip(numbers, states):
        assert f"upstream/widgets#{number} {state}" in output


@pytest.mark.parametrize("reply", [
    FileNotFoundError("gh"),
    subprocess.CalledProcessError(1, "gh", stderr="authentication failed"),
    subprocess.TimeoutExpired("gh", 30),
    "bad json", "null", "{}",
    '{"state":"UNKNOWN","url":"https://github.com/upstream/widgets/issues/32"}',
    '{"state":"CLOSED","url":"https://github.com/contributor/widgets/issues/32"}',
    '{"state":"CLOSED","url":"https://github.com/upstream/widgets/pull/32"}',
])
def test_unverified_issue_blocks_release(monkeypatch, capsys, reply):
    def query(command, **kwargs):
        if isinstance(reply, Exception):
            raise reply
        return subprocess.CompletedProcess(command, 0, reply)

    monkeypatch.setattr(gates.subprocess, "run", query)
    assert gates.main([*REPO, *ISSUE]) == 1
    assert "upstream/widgets#32" in capsys.readouterr().err
