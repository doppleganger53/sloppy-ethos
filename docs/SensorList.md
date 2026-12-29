# Working on SensorList

Start with the [widget behavior](../scripts/SensorList/README.md) and
[callback and data flow](SensorList/SENSORLIST_ARCHITECTURE.md). The
[ETHOS runtime notes](EthosPlatform.md) cover source access and callback limits.

## Behavior to preserve

- Keep sensors with duplicate names. Group conflicts by the combination of
  physical ID, application ID and SubID. Keep SubID visible in both layouts.
- Keep sorting deterministic. Check header taps, manual scrolling, and the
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
