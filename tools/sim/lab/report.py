"""Write a self-contained WebSimulator matrix and a GitHub step summary."""

from __future__ import annotations

import re
from collections import Counter
from html import escape
from itertools import groupby
from pathlib import Path, PurePosixPath
from urllib.parse import quote

_LABEL = {"pass": "Pass", "fail": "Fail", "review": "Review", "error": "Error", "absent": "Not run"}
_SCOPE = "WebSimulator only. Physical radio behavior is unverified."
_KEY = (
    "Pass means behavior and visual baselines matched. Layout issues can still exist. "
    "Review means a visual baseline is missing. Error means the test infrastructure failed."
)

_STYLE = """
* { box-sizing: border-box }
body { margin: 0; background: #f3f6f9; color: #182e43; font: 1rem/1.5 system-ui, sans-serif }
main { max-width: 78rem; margin: auto; padding: clamp(1rem, 4vw, 3rem) }
header, .row, .totals { display: flex; align-items: center; justify-content: space-between; flex-wrap: wrap; gap: .7rem }
header { border-top: .35rem solid #00736b; padding: 1.5rem 0 }
h1, h2, h3, h4, p, figure { margin: 0; overflow-wrap: anywhere }
h1 { font-size: clamp(1.6rem, 4vw, 2.3rem); letter-spacing: -.035em }
h2 { font-size: 1.4rem }
h3 { font-size: 1.15rem }
h4 { margin-top: 1rem }
small, .meta, figcaption { color: #465e72; font-size: .9rem }
code, td, th, .meta { overflow-wrap: anywhere }
a { color: #005994; text-underline-offset: .18em }
a:focus-visible, [tabindex]:focus-visible { outline: 3px solid #005994; outline-offset: 2px }
.panel { background: white; padding: clamp(.8rem, 2vw, 1.5rem); border: 1px solid #d2dce6; border-radius: .7rem }
.totals { justify-content: flex-start; margin: 1rem 0 }
.advisory { background: #fff8df; border-left: .25rem solid #ae7600; padding: .6rem .8rem; margin: .8rem 0 }
summary { cursor: pointer; overflow-wrap: anywhere }
.findings { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(17rem, 100%), 1fr)); gap: .4rem; margin-top: .7rem; overflow-wrap: anywhere }
.badge { display: inline-block; font-weight: 650; font-size: .9rem; padding: .22rem .75rem; border-radius: 1rem; white-space: nowrap }
a.badge:hover { text-decoration-thickness: 3px }
.pass { background: #dbf4eb; color: #075940 }
.fail { background: #ffe2e1; color: #9b1723 }
.review { background: #fff0c7; color: #734800 }
.error { background: #eee6fc; color: #56308d }
.absent { background: #edf1f5; color: #475b70 }
.scroll { overflow-x: auto; margin: .8rem 0 }
table { border-collapse: collapse; width: 100%; font-size: .95rem }
th, td { text-align: left; padding: .65rem; border-bottom: 1px solid #dce4ec }
thead { background: #f3f6f9; color: #364f67 }
.matrix td, .matrix thead th { text-align: center }
.matrix th { min-width: 5.5rem }
.matrix th[scope="row"], .matrix th[rowspan] { text-align: left; position: sticky; left: 0; background: white; min-width: 8rem }
.matrix th[rowspan] { background: #f3f6f9 }
.matrix th[scope="colgroup"] { border-left: 1px solid #dce4ec; color: #075940 }
.checks thead th { white-space: nowrap }
.checks td { white-space: pre-wrap }
@media (max-width: 32rem) {
  .checks { font-size: .85rem }
  .checks th, .checks td { padding: .55rem .25rem }
  .checks .badge { font-size: inherit; padding: .2rem .4rem }
}
article { margin: 1rem 0; scroll-margin: 1rem }
article:target { border-color: #00736b; box-shadow: 0 0 0 2px #00736b }
article p { margin: .5rem 0; white-space: pre-wrap }
.images { display: grid; grid-template-columns: repeat(auto-fit, minmax(min(16rem, 100%), 1fr)); gap: 1rem; margin-bottom: 1rem }
img { display: block; width: 100%; height: auto; border: 1px solid #dce4ec }
figcaption { padding: .35rem 0; font-weight: 600 }
"""


def _html(value: object) -> str:
    return escape(str(value))


def _md(value: object) -> str:
    # Keep each field on one line and prevent GFM links, mentions and table delimiters.
    text = " ".join(str(value).split())
    return re.sub(r"[^\w .,·—-]|_|(?<=www)\.", lambda m: f"&#{ord(m[0])};", text, flags=re.IGNORECASE)


def _url(value: str | None) -> str:
    """Reject absolute paths, parent traversal and schemes, including Windows forms."""
    if not value:
        return ""
    path = PurePosixPath(value.replace("\\", "/"))
    if path.is_absolute() or ":" in value or any(part.rstrip() == ".." for part in path.parts):
        return ""
    return quote(path.as_posix())


def _badge(status: str, anchor: str = "", context: str = "") -> str:
    label = _LABEL[status]
    if anchor:
        return f'<a class="badge {status}" aria-label="{label} — {_html(context)}" href="#{anchor}">{label}</a>'
    return f'<span class="badge {status}">{label}</span>'


def _checks(checks: list[dict]) -> str:
    if not checks:
        return ""
    rows = "".join(
        f'<tr><th scope="row">{_html(c["name"])}</th><td>{_html(c["expected"])}</td>'
        f"<td>{_html(c['actual'])}</td><td>{_badge('pass' if c['passed'] else 'fail')}</td></tr>"
        for c in checks
    )
    return f"""<div class="scroll" tabindex="0"><table class="checks" aria-label="Checks">
<thead><tr><th scope="col">Check</th><th scope="col">Expected</th>
<th scope="col">Actual</th><th scope="col">Result</th></tr></thead><tbody>{rows}</tbody></table></div>"""


def _images(image: dict) -> str:
    name = _html(image["name"])
    figures = []
    for field, label in (
        ("expected", "Baseline"),
        ("actual", "Captured"),
        ("diff", "Difference"),
        ("layout", "Layout"),
    ):
        url = _url(image.get(field))
        if url:
            figures.append(
                f'<figure><figcaption>{label}</figcaption><a href="{url}">'
                f'<img src="{url}" loading="lazy" alt="{name} — {label}"></a></figure>'
            )
    advisory = ""
    if image.get("layoutMessage"):
        advisory = f'<p class="advisory">{_html(image["layoutMessage"])}</p>'
    return f"""<h4>{name} {_badge(image["status"])}</h4><p>{_html(image["message"])}</p>{advisory}
<div class="images">{"".join(figures)}</div>"""


def _reference(cell: dict) -> str:
    version = cell.get("reference")
    return f"Visual reference {version}" if version and version != cell["version"] else ""


def _detail(index: int, cell: dict) -> str:
    log = _url(cell.get("log"))
    link = f'<a href="{log}">Open log</a>' if log else ""
    reference = _reference(cell)
    note = f"<p><strong>{_html(reference)}</strong></p>" if reference else ""
    return f"""<article class="panel" id="cell-{index}">
<div class="row"><h3>{_html(cell["project"])} · {_html(cell["radio"])} · {_html(cell["version"])}</h3>
{_badge(cell["status"])}</div>{note}<p>{_html(cell["message"])}</p>
{_checks(cell["checks"])}
{"".join(_images(image) for image in cell["images"])}
<div class="row"><a href="#matrix">Back to matrix</a>{link}</div></article>"""


def _first_failure(cell: dict) -> str:
    if cell["status"] == "fail":
        for check in cell["checks"]:
            if not check["passed"]:
                return f"{check['name']} expected {check['expected']}, got {check['actual']}"
        for image in cell["images"]:
            if image["status"] == "fail" and image["name"] != "failure":
                return f"{image['name']} — {image['message']}"
    return cell["message"] or "See the run log."


def _overview(cells: list[dict], summary: list[str]) -> str:
    count, links, failures = 0, [], []
    affected = {}
    for i, cell in enumerate(cells):
        name = f"{cell['project']} · {cell['radio']} · {cell['version']}"
        findings = sum(bool(image.get("layoutMessage")) for image in cell["images"])
        if findings:
            count += findings
            affected[cell["project"]] = None
            links.append(f'<a href="#cell-{i}">{_html(name)}</a>')
        if cell["status"] in ("fail", "error"):
            message = " ".join(_first_failure(cell).split())
            if len(message) > 200:
                message = message[:199] + "…"
            failures.append(f"- **{_LABEL[cell['status']]}** · {_md(name)} — {_md(message)}")
    label = f"{count} {'capture' if count == 1 else 'captures'} with layout advisories"
    summary.extend(["", label, ""])
    if failures:
        summary.extend([*failures, ""])
    if links:
        return (
            f'<details class="advisory"><summary><strong>{label}</strong> · {_html(", ".join(affected))}</summary>'
            f'<div class="findings">{"".join(links)}</div></details>'
        )
    return f"<p>{label}</p>"


def write_report(output: Path, report: dict) -> None:
    """Render both views in the order supplied by the run configuration."""
    cells = report["cells"]
    projects = list(dict.fromkeys(c["project"] for c in cells))
    targets = list(dict.fromkeys((c["radio"], c["version"]) for c in cells))
    lookup = {(c["project"], (c["radio"], c["version"])): (i, c["status"]) for i, c in enumerate(cells)}
    if len(lookup) != len(cells):
        raise ValueError("Duplicate project, radio and version in the compatibility matrix")
    counts = Counter(c["status"] for c in cells)
    counts["absent"] = len(projects) * len(targets) - len(cells)
    totals = {s: f"{counts[s]} {label}" for s, label in _LABEL.items() if counts[s] or s != "absent"}
    revision, generated = report["revision"], report["generatedAt"]
    summary = [
        "## ETHOS compatibility lab",
        "",
        f"{_SCOPE} Revision {_md(revision)} · {_md(generated)}",
        "",
        " · ".join(totals.values()),
        "",
    ]
    matrix = "<p>No simulator results were recorded.</p>"
    if cells:
        groups = "".join(
            f'<th scope="colgroup" colspan="{len(list(group))}">{_html(radio)}</th>'
            for radio, group in groupby(targets, key=lambda target: target[0])
        )
        headings = "".join(f'<th scope="col">{_html(v)}</th>' for _, v in targets)
        summary.append("| Project | " + " | ".join(f"{_md(r)} {_md(v)}" for r, v in targets) + " |")
        summary.append("| --- |" + " ---: |" * len(targets))
        rows = []
        for project in projects:
            row, labels = [], [_md(project)]
            for target in targets:
                i, status = lookup.get((project, target), (None, "absent"))
                anchor = f"cell-{i}" if i is not None else ""
                context = f"{project} {target[0]} {target[1]}"
                row.append(f"<td>{_badge(status, anchor, context)}</td>")
                reference = _reference(cells[i]) if i is not None else ""
                labels.append(_LABEL[status] + (f" (**{_md(reference)}**)" if reference else ""))
            rows.append(f'<tr><th scope="row">{_html(project)}</th>{"".join(row)}</tr>')
            summary.append("| " + " | ".join(labels) + " |")
        matrix = f"""<div class="scroll" tabindex="0"><table class="matrix" aria-labelledby="matrix">
<thead><tr><th rowspan="2" scope="col">Project</th>{groups}</tr>
<tr>{headings}</tr></thead><tbody>{"".join(rows)}</tbody></table></div>"""
    else:
        summary.append("No simulator results were recorded.")
    overview = _overview(cells, summary)
    summary.extend([_KEY, "", "Open `index.html` in the downloaded report for checks, logs and images."])
    badges = "".join(f'<span class="badge {s}">{text}</span>' for s, text in totals.items())
    page = f"""<!doctype html>
<html lang="en"><head><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; img-src 'self' file:; style-src 'unsafe-inline'; base-uri 'none'">
<title>ETHOS compatibility lab</title><style>{_STYLE}</style></head>
<body><main><header><div><h1>ETHOS compatibility lab</h1><p>{_SCOPE}</p></div>
<div class="meta">Revision <code>{_html(revision)}</code><br>{_html(generated)}</div></header>
<section class="panel"><h2 id="matrix">Compatibility matrix</h2><div class="totals">{badges}</div>
{matrix}{overview}<small>{_KEY}</small></section>
{"".join(_detail(i, cell) for i, cell in enumerate(cells))}
</main></body></html>
"""
    output.mkdir(parents=True, exist_ok=True)
    (output / "index.html").write_text(page, encoding="utf-8")
    (output / "summary.md").write_text("\n".join(summary) + "\n", encoding="utf-8")
