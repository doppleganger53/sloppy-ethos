# AGENTS.md

This checkout owns ETHOS scripts, build and simulator tooling, and the
standalone Model Inspector. A standalone checkout needs no parent workspace.
Desktop telemetry log analysis belongs to SloppyLogExplorer. Other log viewers
in EthosLua are references unless explicitly targeted.

## Required Startup Workflow

1. If starting in EthosLua, use its routing policy. Resolve the selected
   checkout with `git rev-parse --show-toplevel` and run repository commands
   there. Before editing, inspect `git status --short --branch`.
2. Apply the [branch gate](#session-branch-gate) for the requested work.
   Preserve unrelated edits. Keep sibling checkouts read-only unless the user
   targets them. Check license and record attribution before reusing material.
3. Identify the behavior to preserve or change. Diagnose the cause, including
   stale local state where relevant. Add compatibility code only for a verified
   requirement and document when it can be removed.

## Session Branch Gate

- **Research or review.** Use read-only checks. Historical issue numbers,
  archived prompts and comparisons do not authorize edits or trigger preflight.
- **Local edits or experiments.** Use a short-lived working branch by default.
  Honor an explicit request to edit on `main` without asking again.
- **Implementing an issue or its prompt.** Follow the
  [branch and worktree gate](deslopification/prompts/templates/ISSUE_RESOLUTION_TEMPLATE.md#branch-and-worktree-gate-required-before-editing).
  Verify the live issue, repository and PR head. Run issue preflight with
  `--target-branch` set to the independently verified target before editing.
  Never use `main`. Use `--resume` only for reviewed edits belonging to this issue.
- **Release work.** Use the procedure for the artifact below. Preparation is
  local. Push, merge, tag or publish only as authorized by the user.

## Validation Policy

Identify what could regress and run the smallest checks that demonstrate the
outcome. Inspect the affected callers, nearby tests and CI. Add coverage for
gaps. Combine the relevant rows for mixed work and run the full Python suite
for broad changes. Verify writes against disposable inputs and destinations.

### Validation Matrix

| Work | Required evidence |
| --- | --- |
| Guidance, documentation or prompts | Follow changed instructions as a reader. Check links, commands and relevant prompt safeguards with the [documentation checks](docs/DEVELOPMENT.md#running-the-python-tests). |
| ETHOS widget, script or runtime | Parse each changed Lua file with `luac -p`. Use StyLua in check mode for formatting. Run script-local tests and the matching [WebSimulator suite or preview](tools/sim/harness/README.md) for runtime behavior. |
| Model decoding, comparison, repair or desktop UI | Preserve original files and unsupported fields. Run the [Inspector workspace checks](model-inspector/README.md#build-and-verify-from-source) on representative fixtures. For Windows UI or packaging changes, build the ZIP and run both packaged smoke checks. |
| Build, simulator or workflow tools | Run the [tests for the affected operation](docs/DEVELOPMENT.md#running-the-python-tests). Exercise refused operations as well as successful ones when changing a safety check. |
| Packaging or release | Build the affected artifact and inspect its contents. For public artifacts, follow the source, validation and publication gates for that artifact. |

For pilot ideas, establish the desired behavior, radio and firmware. Verify
APIs against matching FrSky sources and release assets. Give the pilot
something to try with an expected result. Use isolated simulator state unless
asked to update a named installation. Claim radio behavior only from an
observation on the named hardware and firmware.

## Timeout And Failure Handling

Diagnose a stalled check before retrying. Increase the timeout if useful and
safe. Report the command, failure and coverage gap if it cannot finish.

## Release And Versioning Guardrails

- For scripts and repository bundles, follow the [versioning policy](docs/DEVELOPMENT.md#main-branch-release-and-versioning-policy)
  and [release procedure](deslopification/prompts/templates/RELEASE_RESOLUTION_TEMPLATE.md).
  Advertise only published releases in the README download list.
- The [Model Inspector](model-inspector/README.md#build-and-verify-from-source)
  has an independent Windows package and tag-triggered draft release.

## Documentation And Memory Sync

Update affected user-facing instructions and links with the change.
Consult the [current-state index](deslopification/memory/CURRENT_STATE.md)
or search the [catalog](deslopification/memory/CATALOG.md) only when prior
decisions or unresolved work matter. Verify dated claims against current evidence.
Preserve history. Use the [memory guide](deslopification/memory/README.md)
to record durable findings or handoffs and refresh the catalog.

## Definition Of Done (Before Commit/Push)

- Review the diff and checkout status for scope, generated files, secrets and
  private data. Flag any exposure.
- Report checks run, observed outcomes, target and gaps. If a pilot check
  remains, give the smallest next step and what to report back.
- For contributions, use the [branch and merge conventions](docs/DEVELOPMENT.md#branch-roles-and-naming)
  and [bug report guidance](CONTRIBUTING.md#bug-report-quality).
