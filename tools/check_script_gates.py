"""Verify the GitHub issues blocking a script release before tagging or publishing."""

import argparse
import json
import re
import subprocess
import sys


def issue_state(repo, number):
    result = subprocess.run(
        ["gh", "issue", "view", number, "--repo", repo, "--json", "state,url"],
        capture_output=True, encoding="utf-8", check=True, timeout=30,
    )
    issue = json.loads(result.stdout)
    expected = f"https://github.com/{repo}/issues/{number}"
    if not isinstance(issue, dict) or str(issue.get("url")).casefold() != expected.casefold():
        raise ValueError(f"Expected issue {expected}")
    if issue.get("state") not in ("OPEN", "CLOSED"):
        raise ValueError(f"Unknown issue state for {expected}")
    return issue["state"]


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--release-repo", required=True, metavar="OWNER/REPO",
                        help="GitHub project publishing the release, even when the PR is from a fork.")
    parser.add_argument("--script-gate-issue", required=True, action="append", metavar="NUMBER",
                        help="Repeat for each blocking issue.")
    args = parser.parse_args(argv)
    repo = args.release_repo
    if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9-]*/[A-Za-z0-9_][A-Za-z0-9_.-]*", repo):
        parser.error("Use --release-repo OWNER/REPO.")
    if not all(re.fullmatch(r"[1-9][0-9]*", n) for n in args.script_gate_issue):
        parser.error("Gate issues must be positive issue numbers.")

    blocked = False
    for number in args.script_gate_issue:
        try:
            state = issue_state(repo, number)
        except (OSError, subprocess.SubprocessError, ValueError) as exc:
            detail = getattr(exc, "stderr", None) or str(exc)
            print(f"Could not verify {repo}#{number}: {detail.strip()}", file=sys.stderr)
            return 1
        print(f"{repo}#{number} {state}")
        if state != "CLOSED":
            blocked = True
    return 2 if blocked else 0


if __name__ == "__main__":
    sys.exit(main())
