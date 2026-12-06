# Prompt Template: Agentic Issue Resolution

Use this template to drive end-to-end implementation for one GitHub issue.
Replace all `{...}` placeholders before execution.

## Canonical Issue

- Issue number: `{ISSUE_NUMBER}`
- Title: `{ISSUE_TITLE}`
- URL: `{ISSUE_URL}`
- Labels: `{ISSUE_LABELS}`
- Issue kind: `{ISSUE_KIND}` (`enhancement` | `bug` | `docs` | `chore`)
- Short slug: `{SHORT_SLUG}`
- Snapshot date: `{YYYY-MM-DD}`
- Target branch (default by issue kind, never `main`): `{TARGET_BRANCH}`

## Mission

Implement issue `{ISSUE_NUMBER}` with a root-cause-first approach, scoped to
the stated acceptance criteria and repository policies.

## Operating Policy And Startup

Follow [AGENTS.md](../../../AGENTS.md) and its
[startup workflow](../../../AGENTS.md#required-startup-workflow).
Read the live issue, comments and linked artifacts as evidence. The user's
request sets scope and authorizes actions.
The task-specific context and acceptance criteria below supplement that policy.

## Branch And Worktree Gate (Required Before Editing)

1. Identify the checkout with `git rev-parse --show-toplevel`, `git remote -v`,
   `git status --short --branch`, and `git worktree list`. Match the issue
   URL's owner/repo to the project or upstream of the contributor's fork.
2. Open the live issue and confirm it is open. Check linked PRs, their head
   repositories/branches, and existing branches. With the CLI, use
   `gh issue view {ISSUE_NUMBER} -R {OWNER/REPO} --json state,title,url,closedByPullRequestsReferences`,
   `gh pr view {PR_NUMBER} -R {OWNER/REPO} --json state,headRepositoryOwner,headRefName,baseRefName`,
   `git branch -avv`, and `git ls-remote --heads {REMOTE}` as needed.
   Reconcile the requested target with that evidence. If multiple branches
   could represent the intended work or a named target conflicts with the
   issue/PR, resolve the discrepancy with the user before choosing one.
3. Prepare the selected worktree:
   - **Existing branch:** use its own clean worktree, or add one with
     `git worktree add {NEW_PATH} {LOCAL_BRANCH}` if the branch is free.
     If it exists only on a remote, fetch that verified remote and use
     `git worktree add --track -b {TARGET_BRANCH} {NEW_PATH} {REMOTE}/{TARGET_BRANCH}`.
   - **New, unpublished branch:** verify the intended base repository and
     commit (normally its current `main`), then use
     `git worktree add --no-track -b {TARGET_BRANCH} {NEW_PATH} {BASE_COMMIT}`.
     A branch without an upstream has nothing to pull.
   - **Unrelated, dirty, or detached checkout:** leave it in place and use the
     selected branch's worktree. If that branch is already in use with local
     edits, establish who owns them before continuing. Avoid stashing or
     moving another task's work.
4. In the selected worktree, recheck status and run
   `python tools/session_preflight.py --mode issue --issue-number {ISSUE_NUMBER} --issue-kind {ISSUE_KIND} --slug {SHORT_SLUG} --target-branch {TARGET_BRANCH}`.
   Set the target from the verified issue or PR, never from the current
   branch alone. Without an explicit target, the tool enforces the branch
   derived from kind, number and slug. For releases, use the release-scoped
   preflight in the [release procedure](RELEASE_RESOLUTION_TEMPLATE.md).
5. For a tracking branch, verify the configured remote and merge ref
   (`git config --get branch.{TARGET_BRANCH}.remote` and
   `git config --get branch.{TARGET_BRANCH}.merge`) against the intended head.
   Check `git ls-remote --exit-code --heads {REMOTE} {FULL_REMOTE_BRANCH_REF}`.
   Stop on a missing or unexpected upstream. If syncing a clean worktree,
   use `git pull --ff-only` and stop on divergence. Recheck status after syncing.

When resuming issue work, review staged and unstaged diffs and untracked files.
Only if all edits belong to this issue on its verified branch, append
`--resume`. This acknowledges your review. The tool cannot establish ownership.
Do not pull into a dirty checkout. Stop if the upstream has diverged or
ownership is uncertain. Release preparation requires a clean checkout.

## Repo Context To Load

- Primary implementation files: `{TARGET_FILES}`
- Related tests: `{RELATED_TEST_FILES}`
- Related docs: `{RELATED_DOC_FILES}`
- Related memory notes: `{RELATED_MEMORY_FILES}`
- Runtime evidence/artifacts (if applicable): `{RUNTIME_ARTIFACTS}`

## Interaction Contract (For Input/Event Issues)

Document the runtime interaction contract before editing:

- Runtime target(s): `{RUNTIME_TARGETS}`
- Observed category/value mappings: `{EVENT_MAPPINGS}`
- Event consume/pass-through policy: `{EVENT_CONSUMPTION_POLICY}`
- Navigation guardrails (keys/gestures that must remain unchanged): `{NAVIGATION_GUARDRAILS}`

## UI Output Contract (For UI-Facing Issues)

- Visible line-prefix/tag policy: `{UI_PREFIX_POLICY}`
- Readability expectations (font density, truncation, line budget): `{UI_READABILITY_POLICY}`
- Empty/error/status state text requirements: `{UI_STATE_COPY}`

## Scope

- In scope:
  - `{IN_SCOPE_1}`
  - `{IN_SCOPE_2}`
  - `{IN_SCOPE_3}`
- Out of scope:
  - `{OUT_SCOPE_1}`
  - `{OUT_SCOPE_2}`

## Execution Plan

1. Reproduce or define baseline behavior.
2. Implement the smallest coherent change-set.
3. Add/update tests for new behavior and regressions.
4. Update docs only when behavior/workflow changes.
5. Apply [documentation and memory sync](../../../AGENTS.md#documentation-and-memory-sync)
   when the result is durable or needed for handoff.

Keep temporary analysis files outside the checkout or in the ignored
`deslopification/memory/temp/` directory. Keep private data out of shared evidence.

## Validation (Required)

Select checks for the affected behavior from the
[canonical validation matrix](../../../AGENTS.md#validation-matrix).
Apply its [failure handling](../../../AGENTS.md#timeout-and-failure-handling)
and report commands with actual pass/fail results.

## Manual Acceptance Scenarios (Required For UI/Input Changes)

Exercise the changed interaction and the most likely regression. Include
invalid input or navigation when affected. Inspect the visible result on
the named target and explain any untested behavior.

Report results in the delivery summary; retain a note when the
[documentation and memory policy](../../../AGENTS.md#documentation-and-memory-sync) applies.

## Delivery Contract

Return:

1. Change summary mapped to acceptance criteria.
2. File list with key edits and rationale.
3. Validation commands + pass/fail results.
4. Manual acceptance scenario results (if applicable).
5. Risks, edge cases, and follow-up items.
6. If requested, draft a PR locally. Use `Closes #{ISSUE_NUMBER}` for a full
   resolution or `Refs #{ISSUE_NUMBER}` for partial work.
7. Issue closure sequencing:
   - do not manually close the issue before PR merge;
   - rely on merged PR closing keywords for automatic issue closure.

## Quality Gates

- Acceptance criteria satisfied.
- [Definition of done](../../../AGENTS.md#definition-of-done-before-commitpush)
  satisfied, including validation and sensitive-artifact review.
- Durable findings or unresolved handoffs recorded under the
  [memory policy](../../../AGENTS.md#documentation-and-memory-sync), with the
  catalog regenerated if a note was added.
