# Dynamic rows and duplicate sensor names

2026-02-21 · [Technical history](../README.md)

## What Changed

- Removed hardcoded visible-row cap in `SensorList` and switched to dynamic rows based on window height.
- Removed duplicate-name filtering in fallback sensor discovery (`system.getSource` scan path), so sensors with identical names are now shown.

Recorded in commit `9c45844` (v0.1.0).
