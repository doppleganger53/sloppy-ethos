# Session Notes 2026-12-06 - Issues #140 and #148 ETHOS model references

## Note Placement

- Artifact: `session`
- Scope: `ethos-platform`
- Concern: `implementation`

## What changed and why

The desktop dependency browser and health reports share the
[reference coverage matrix](../../../../../model-inspector/docs/DEPENDENCIES.md).
For format `0.1.37`, keep these distinctions when reusing the graph.

- Mix destinations and Channels widgets number CH1 as 1. Packed sources use slot 0. Fixed assignments have no packed source operand to rewrite.
- Stock throttle mixes can store trim member `65535`. Its meaning remains unverified. Treat it as unresolved.
- An absent row alone cannot establish a broken reference. Partial decoding can hide whole collections. External Lua and opaque settings can hide uses.

## Validation and follow-up

`cargo test --locked --workspace --all-targets` passed on Windows. The packaged
smoke tests traced sensor 1 through timer 0 to the Value widget and opened
rows from missing-reference and duplicate-key findings. Evidence is from
synthetic fixtures. Verify unknown encodings before extending edit support.

The existing Model Inspector entry in the current-state index still applies.
