# Release a script or repository bundle

Local preparation is offline. Push, merge, tag and publish only when authorized
for those actions. The [standalone Inspector](../model-inspector/README.md)
has a separate Windows release process.

## Scope and versions

| Scope | Version source | Release branch and tag examples | Public ZIP |
| --- | --- | --- | --- |
| One script | The script's VERSION file | `release/SensorList-v1.0.2` → `SensorList-v1.0.2` | `SensorList-1.0.2.zip` |
| Repository | Root `VERSION` | `release/v1.1.0` → `v1.1.0` | `sloppy-ethos_scripts.zip` (SensorList and ethos_events) |

- Bump the script version with changes to installable behavior or assets. Leave
  it alone for documentation or workflow changes. Preserve project name casing.
- Bump the root version only for repository release prep after scope is final.
  Use [SemVer](https://semver.org/) and add the matching entry to [CHANGELOG.md](../CHANGELOG.md).
- Optional candidates use `-rc.N` consistently on the versions in scope and
  tag. Publish with `--prerelease`. Remove the suffix and rebuild for final.

## Prepare a public ZIP

Use a trusted, committed revision. Run the [relevant checks](../AGENTS.md#validation-matrix)
and choose one example below from the root of that checkout. Adjust versions
to match the commit and use a new output directory each time.

```powershell
python tools/prepare_public_zip.py --ref HEAD --project SensorList --expect-version 1.0.2 --out-dir dist/review-script
python tools/write_release_notes.py --project SensorList --version 1.0.2 --output dist/review-script/notes.md
```

```powershell
python tools/prepare_public_zip.py --ref HEAD --bundle --expect-version 1.1.0 --out-dir dist/review-bundle
python tools/write_release_notes.py --version 1.1.0 --output dist/review-bundle/notes.md
```

The ZIP helper reads Git blobs, runs that commit's builder in a temporary
tree and rejects private maps, boundary sidecars and unexpected install paths.
The notes helper reads the checked-out changelog. Review the notes and the
receipt beside the ZIP for source commit, project versions, entry list, archive
name and SHA-256. **Stop here for a dry run.** Never publish a personal build.

## Check script gates

For a script release, record one of these decisions in the release PR.
If the decision is missing or conflicts with a listed gate, resolve it before tagging.

- **No gates** must be explicit in the reviewed PR. Skip the issue check in this case.
- **Blocking issues** must all be closed. Check every listed issue before tagging
  and again before publishing. An open issue or a failed lookup blocks release.

Use an authenticated GitHub CLI and name the release repository even for a PR
from a fork. Repeat `--script-gate-issue` for each issue. This example checks
the historical BoundryMap gate [#102](https://github.com/doppleganger53/sloppy-ethos/issues/102).

```powershell
python tools/check_script_gates.py --release-repo doppleganger53/sloppy-ethos --script-gate-issue 102
```

The command requires at least one issue and exits 0 only when all supplied
issues are closed. Compare its output with the PR list. Repository bundles
only inherit script gates explicitly in scope.

## Publish and verify

1. Verify GitHub authentication, release repository, fetch and push URLs, and
   PR head repository. Start from a clean release branch based on current
   `main`. Check for an existing remote tag and GitHub release. Stop on a
   collision or lookup failure.
2. Review the candidate and merge its PR into the release project's `main`.
   Use `gh pr view` with the explicit repository to confirm the merged state,
   base, reviewed head repository, branch and SHA. Record `headRefOid` for
   branch cleanup and `mergeCommit.oid` for the release.
   Fetch the release project's `main` and verify that the merge SHA is an ancestor
   with `git merge-base --is-ancestor`.
3. In a clean detached worktree at that exact merge SHA, repeat preparation
   and review the final receipt and notes. Compare the ZIP's SHA-256 to the
   receipt. [Check script gates](#check-script-gates), tag the verified SHA and push only that tag to the
   release remote. Verify the remote tag points to the same commit.
4. Recheck any listed gates. Publish only the audited ZIP with `gh release create`,
   specifying the release repository, `--verify-tag` and `--notes-file`.
   Verify the published tag, release status and asset. Use `gh release download`
   in a fresh directory and compare the downloaded SHA-256 with the receipt.
5. Record the URL, source SHA, checks and digest. Only after a match,
   update the [script download list](../README.md#download-latest-script-releases)
   for a published stable script.

For separately authorized branch cleanup, verify ownership. Set `$headRemote`
to the PR head repository's Git remote and `$headBranch` to its branch name.
Use the full reviewed `headRefOid` from step 2 as `$reviewedHeadSha`. The
explicit lease protects later pushes. If it fails, stop and review the new commits.

```powershell
$ref = "refs/heads/$headBranch"
git push "--force-with-lease=${ref}:$reviewedHeadSha" $headRemote ":${ref}"
```
