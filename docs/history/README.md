# Technical history

These dated notes record implementation decisions, observed behavior and
test results from earlier revisions. Commands, file paths and follow-up items
reflect the date of each note. For current instructions, use the
[development guide](../DEVELOPMENT.md) and [release runbook](../RELEASE.md).

| Area | Topics |
| --- | --- |
| [ETHOS](ethos/) | Touch events, source enumeration and firmware API differences |
| [BoundryMap](boundrymap/) | [Firmware checks](boundrymap/2026-11-20-boundrymap-firmware-and-asset-checks.md), map assets, drawing and warnings |
| [SensorList](sensorlist/) | Source access, scan budgets, sorting, conflicts and live values |
| [Radio tools](radio-tools/) | ethos_events, SmartMapper and S.Port ID repair |
| [WebSimulator](websimulator/) | Runtime caching, rendering, staging and startup failures |
| [Build and tests](build-and-tests/) | Packaging, simulator deployment and test isolation |
| [Standalone Model Inspector history](https://github.com/doppleganger53/sloppy-ethos/tree/7b7b1e6303dde08e41e2d4405cd0c8e1530cd222/docs/history/model-inspector) | Format evidence, fixtures, dependencies and desktop design before [migration](../ETHOS_MODEL_INSPECTOR.md) |

See the [ETHOS runtime notes](../EthosPlatform.md) and
[SensorList guide](../SensorList.md) for current behavior. New decoder and Model
Explorer work belongs in [RustyLogExplorer](https://github.com/doppleganger53/RustyLogExplorer).
