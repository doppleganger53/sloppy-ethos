# Working on SensorList

Start with the [widget behavior](../scripts/SensorList/README.md) and
[callback and data flow](SensorList/SENSORLIST_ARCHITECTURE.md). The
[ETHOS runtime notes](EthosPlatform.md) cover source access and callback limits.

## What the colors mean

[SensorList](../scripts/SensorList/main.lua) groups rows only when all three
known values match exactly (`PhysID`, `AppID` and `SubID`). Rows with an unknown
ID remain visible but don't take part in grouping. **A list with no highlights
can still have a bus collision.**

On one S.Port chain, each physical node needs its own Physical ID. One node
can supply several readings with the same Physical ID. For example, one
variometer reports altitude and vertical speed under different Application IDs.
See [FrSky's telemetry manual](https://ethos-doc.frsky-rc.com/model-setup/telemetry/#smart-port-telemetry).

XACT servo telemetry uses Application IDs `6800` through `680F` (hex).
In [FrSky's two-servo FBUS example](https://ethos-doc.frsky-rc.com/programming-tutorials/how-to-section/#step-3-configure-the-physical-ids),
the first servo uses `0C/6800` and the second uses `0D/6801` (Physical ID /
Application ID). Each servo can produce several rows distinguished by SubID.
Changing only the Application ID would leave a shared physical address unresolved.

## Behavior to preserve

- Keep duplicate names and show SubID in both layouts.
- Keep sorting deterministic. Check header taps, touch drags, and the
  optional Value column with a changing reading and a missing value.
- Stage discovery across ticks. An empty model should finish scanning and
  show `No sensors configured.`. After removing the last sensor, long-press
  to rescan and check that stale rows disappear.

## Check a change

Run these from the repository root. The [lab](../tools/sim/lab/README.md)
scenario checks the empty state, discovery, sorting and a reading changing
from 5 V to 6 V on the selected WebSimulator.

```powershell
luac -p scripts/SensorList/main.lua
python -m pytest scripts/SensorList/tests -q
python -m tools.sim.lab --project SensorList --target X20RS-FCC@26.1.2
python tools/build.py --project SensorList --dist
```

Use the [isolated preview](../tools/sim/harness/README.md) to check a particular
widget size or interaction. A live [Suite deployment](DEVELOPMENT.md#configuring-simulator-path)
is a separate operation.
