# Moving from ETHOS Model Inspector to RustyLogExplorer

The standalone Windows Inspector and its CLI have retired.
[Download RustyLogExplorer](https://github.com/doppleganger53/RustyLogExplorer/releases/latest)
and choose **Models → Open model**. Select a loose `.bin` file or a model
inside a ZIP. Use **Compare backup** to see what changed.

| Task | Where to go |
| --- | --- |
| Trace a setting or investigate a warning | **Dependencies** and **Health check** |
| Search by S.Port ID or compare dated backups | **Find models** and **Backup history** |
| Edit supported sensors in a loose X20 Pro AW `0.1.37` model | **Manage sensors → Preview edits → Save copy**. Choose a new filename and verify it in ETHOS. ZIP members and history comparisons are read-only. |
| Repair a sensor on the transmitter | [SportIdRepair](../scripts/SportIdRepair/README.md) remains in this repository. |

See the [Model Explorer guide](https://github.com/doppleganger53/RustyLogExplorer/blob/main/README.md#model-explorer)
for supported formats. Send desktop, decoder and log requests to
[RustyLogExplorer issues](https://github.com/doppleganger53/RustyLogExplorer/issues).

## Historical Windows download and CLI

RustyLogExplorer provides interactive dependency browsing. It does not ship
`ethos-model.exe`. Keep the [historical CLI](https://github.com/doppleganger53/sloppy-ethos/blob/8272e8129a6848305845c37584cde3f63ed8ac7e/model-inspector/README.md#command-line)
for scripted copy repairs, batch health reports with exit codes, or full and
per-object graph exports in text or JSON. For example, run
`ethos-model.exe graph current.bin --json` for the whole model. The old
desktop app also offered **Export graph**.

- The [Windows x64 Actions artifact](https://github.com/doppleganger53/sloppy-ethos/actions/runs/48568183722/artifacts/16416980689)
  contains the portable ZIP with both executables. Sign in to GitHub to
  download it while available. It expires on March 10, 2027.
- There was no tagged Inspector release. After the artifact expires,
  [download the source snapshot](https://github.com/doppleganger53/sloppy-ethos/archive/8272e8129a6848305845c37584cde3f63ed8ac7e.zip)
  and follow the [build instructions at that revision](https://github.com/doppleganger53/sloppy-ethos/blob/8272e8129a6848305845c37584cde3f63ed8ac7e/model-inspector/README.md#build-and-verify-from-source).

## Migration evidence

[RustyLogExplorer PR #106](https://github.com/doppleganger53/RustyLogExplorer/pull/106)
completed [#91](https://github.com/doppleganger53/RustyLogExplorer/issues/91),
[#92](https://github.com/doppleganger53/RustyLogExplorer/issues/92) and
[#93](https://github.com/doppleganger53/RustyLogExplorer/issues/93).
The two decoders agreed on all 227 synthetic inputs, including four expected
rejections. [Windows checks](https://github.com/doppleganger53/RustyLogExplorer/actions/runs/49198591509/attempts/1)
also exercised the packaged Model Explorer. The [original roadmap](https://github.com/doppleganger53/sloppy-ethos/issues/145)
links to the remaining work in RustyLogExplorer.
