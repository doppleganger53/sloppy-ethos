# Model dependencies and health checks

This matrix covers the offline ETHOS 1.6.8 decoder for model format `0.1.37`.
**References** follows the settings stored on the selected object.
**Referenced by** follows those same links in reverse. Each link identifies
the referring field. Slots in square brackets start at zero. Names and
registration keys help identify objects but do not determine which ones match.

For example, open `fixtures/layout-references.bin`, select sensor slot 1 in
**Manage sensors**, open **Dependencies** and choose **Referenced by**.
Follow `timers[0]` and then `screens[0].widgets[1]`. The timer's
`start_condition` uses the sensor and the Value widget's `source` uses the
timer. Switch to **References** to follow the stored settings back. A cycle
can return to an earlier step in the trail.

## Relationship coverage

Packed sources can refer to logic switches (category 13), trims (14, 15),
output channels (16), variables (17), timers (21), telemetry slots (22, 23),
flight modes (24) and Lua source registrations (29). Curve selectors 2–51
point to curve slots 0–49. Inline Expo may itself use a source.

| Object | Outgoing links | Incoming links and limits |
| --- | --- | --- |
| Timers | Start, reset, custom stop and counting sources | Timer sources, including Value and Timer logs widgets |
| Curves | Source-valued offsets, Expo operands and point coordinates | Default and conditional mix selectors, custom output selectors |
| Logic switches | Inputs and active condition | Logic switch sources, including references from other switches |
| Variables | Default, limits, rates, action conditions and operands, including Repurpose trim targets | Variable sources |
| Flight modes | Active condition and fade operands | Flight mode sources and per-mode trim rows. Mix mode masks stay opaque. |
| Physical and extra trims | Custom conditions, per-mode rows and extra trim triggers | Trim sources and cross-trim assignments. Extra trim member numbering and the `65535` member found in stock throttle mixes are unresolved. |
| Output channels | Offset, limit and center sources, framed curve and source operands | Channel sources, mix destinations, Channels widgets and verified RF or trainer spans |
| Mixes | Active condition, inputs, actions, weights, rates, curve selectors and output assignments | No packed source identifies a mix directly. A destination link goes **from the mix to its output**. |
| Sensors | Reset source on each variant, calculated inputs and arithmetic operands | Telemetry value and alive sources. S.Port, DIY and calculated sensors share the same slot sequence. |
| Screens and widgets | Value, Timer logs, GPS map, LiPo and Line chart sources, including pause, and Channels widget assignments | Widget identity includes both screen and widget slot. Layout membership is not a reference. |
| Lua sources, tasks and widgets | External code and configuration blobs are opaque | A Lua source operand can identify a stored registration. A matching key alone does not establish a link to another object or prove a script is installed. |
| Special functions | Conditions, reset targets, audio element sources, vario source and identified failsafe module | Go to screen selector numbering is unverified. External files and other models are not opened. |
| RF, trainer and global trim settings | Racing, trainer and instant-trim conditions, trainer destinations and verified channel spans | Span links use the decoded external PPM/SBUS or trainer Slave range. RF enablement is a preference. |

Mix destinations and Channels widgets store **CH1 as 1**. The corresponding
slot is `channels[0]`. Zero is unassigned. Only the counted widget positions
are active. Packed channel sources already use slot indices.
Links describe stored settings, including disabled ones. They cannot tell
whether a condition ever fires or an output is used in flight.

## Interpreting findings

- **Missing** means the slot exceeds a decoded collection's bounds. An absent
  collection or a slot the decoder could not reach is **unresolved**. Lua
  source members without a matching registration also remain unresolved.
- **No known references** means the graph found no links in that direction.
  Health checks list unreferenced curves, logic switches, variables and timers
  as information only when the graph has no coverage notes. This is never a
  recommendation to delete an object.
- **Coverage notes** identify unsupported sections, unknown sources, Lua,
  external file references and opaque parameters. When the decoder knows an
  operand's framing inside a parameter block, the link uses the narrowest
  available field, sometimes the whole `.parameters` row. Opaque bytes are
  never scanned for plausible slot numbers.

Radio controls, trainer inputs, system events, external scripts and physical
equipment are outside the model slot inventory. Implicit behavior such as
logging a whole class of sources does not create individual slot links.
The [format evidence](../FORMAT.md) and [schema catalog](../SCHEMA_CATALOG.md)
describe the remaining opaque fields. See the [desktop and CLI guide](../README.md)
for health reports and exit codes.
