# Contributing

## Ways to contribute

You can experiment in your own copy for as long as you like. If you want to
share something, choose the route that fits.

For desktop model inspection, ETHOS decoding or telemetry log analysis,
open an issue in [RustyLogExplorer](https://github.com/doppleganger53/RustyLogExplorer/issues).
On-radio tools such as [SportIdRepair](scripts/SportIdRepair/README.md) stay here.

- **Suggest an idea.** Start a local draft using the [idea template](.github/ISSUE_TEMPLATE/enhancement.md). Describe what you want to see or do on the radio and how you would tell it worked. For example, “On my X20S, I want to see receiver voltage from across the bench. When the receiver is off, I'd expect a dash. I don't know my ETHOS version.”
- **Try a widget and report back.** Fill in the [radio test report](.github/ISSUE_TEMPLATE/radio_test.md) with the steps you tried and what you saw. Both a successful check and a surprise help. If you share it, paste the report on the issue or pull request where the test was requested. For a standalone observation, choose **Radio test** under **Issues → New issue**.
- **Share an implementation.** Start with the [code contribution workflow](#workflow). A pull request (PR) lets a maintainer review a change from your own copy of the project.

An assistant can help with any route. Ask “Draft this for me here so I can
review it.” The draft stays local. You decide whether to paste the idea into an
**Idea or enhancement** issue, submit a test report, or share your code.

## Workflow

1. Describe what should change and how to tell it worked. Check the live issue
   and related pull requests if available. A small fix can go directly to a PR.
2. Work on a [short-lived branch](docs/DEVELOPMENT.md#working-on-a-change).
   Keep your changes, tests and affected instructions together. Check the
   [versioning rules](docs/RELEASE.md#scope-and-versions) for installable changes.
3. Use the [validation matrix](AGENTS.md#validation-matrix). For a widget,
   try a realistic reading and a missing source. Keep private maps, backups,
   personal paths and local simulator settings out of the changes and reports.
   For a new script PR, [add a lab scenario and reviewed synthetic screenshots](tools/sim/lab/README.md#add-a-case-or-approve-a-change)
   for every pinned target. Personal previews can use the harness alone.
4. Draft the [PR description](.github/PULL_REQUEST_TEMPLATE.md). Include repeatable
   steps, what you observed, and anything that still needs simulator or radio testing.
5. When ready to share, push your branch to your fork. On GitHub choose
   **New pull request → compare across forks** with the project's `main` as
   base and your branch as head. Link related issues. Use `Closes #29` for a
   resolution or `Refs #29` for partial work. Leave the issue open during
   review. Let GitHub close resolved issues when the PR merges.

Maintainers handle review, merging and [publication](docs/RELEASE.md).
Only link script downloads after verifying the published asset.

## Reference checkouts

Keep sibling projects read-only unless an update is requested. Check the
license and credit the original source before reusing code, docs or assets.

## Bug Report Quality

Use the [bug report template](.github/ISSUE_TEMPLATE/bug_report.md) and the
`bug` label. Include the affected runtime and version. Sanitize diagnostics
and use GitHub uploads or stable raw links for screenshots.

## Commit Guidance

- Use concise, imperative commit messages.
- Include context in the body when behavior changes.
- Avoid mixing refactors and feature changes in the same commit when possible.

## Coding notes

See the [ETHOS runtime notes](docs/EthosPlatform.md) for callback safety,
instruction limits and simulator differences. Keep script tests with the script
and repository tooling tests under [tests](tests/).
