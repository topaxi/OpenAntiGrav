# 2048's hover: HD's four-point rig, and what `+0x260` measures

Program `/2048/eboot-vita-2048-eu-v104.elf` (v1.04). 2026-12-17, lane
`2048-landing-sound`. Static reading (disassembly; the decompiler's NEON output
was not trusted). Nothing was run on a Vita or Vita3K.

| Address | Name | Reading | Confidence |
| --- | --- | --- | --- |
| `0x811d0c4c` | `Craft_CastHoverProbes` | Virtual (vtable slot `0x81511f60`): copies the node's matrix into the body, casts the four probes and three more rays, then calls `0x811d0638` | 80 |
| `0x811d0638` | `Craft_StoreGroundHeight_q` | Stores the ground height at `body+0x260` (the rest of the routine is not read) | 65 |
| `0x811cde0a` | `Craft_HoverFourPoint` | The spring over the four probe records | 85 |
| `0x811d0f66` | `Craft_ConstructBody_q` | The body's constructor, which places the four probe points | 65 |

`body` is `*(ship + 0x5640)`.

## The ground height, `body+0x260`

`0x811d0c4c` copies the node's translation (`node+0x38`) to `body+0x240`
(`0x811d0ca4` to `0x811d0cd8`). It casts a ray from that point to the point
`10` units along the vector at `*(body+0x268) + 0x6e90` (`0x811d0dbc` to
`0x811d0e42`). The hit record is `body+0x478`, the flag `body+0x2b9`.
`0x811d0638` stores `|body+0x240 - hit point|`, or `10.0` with the flag clear
(`0x811d0638`, confidence 85).

So the height is measured from the craft's **centre**, not from a probe.
The ray's direction is a world vector that its readers negate and normalise as
"up" (`Craft_Update_q` `0x812cb74c`, `0x811cd702`, `0x811fcbc8`). Its writer is
not found, so "it is gravity, straight down" is inference (confidence 65).

## The probe points

`0x811d0f66` places four local points from the constants at `0x811d0ff4`,
`(±2.0, -1.5, ±6.0)`, each multiplied by the global at `0x8151fdd0`
(`0x811d10d6` to `0x811d1142`). The craft constructors write that global:
`0.75` at `0x811c8382`, and `0.75`, or `0.7` in mode `14` (Detonator), at
`0x811b8e9e` to `0x811b8eb6`. They write its reciprocal to `0x8151fdd4`
(`0x811b8fd4`, `0x811c8496`).

So the raced probes are `(±1.5, -1.125, ±4.5)`: **HD's own four**
([hover-four-point.md](../ps3-hdfury-eu/hover-four-point.md)) (confidence 88).

## The target and the spring

The target at `body+0x5ac` is the handling's ride height plus `body+0x88`, less
the slowdown timer capped at `4.0`, times `1 + 0.2 * body+0x52c` (the magnet
lock), times `0x8151fdd0` (`0x811cfc52` to `0x811cfdd4`). The grid clamp at
`body+0x5b0` sits between them. These are the terms of HD's `Craft_Update`
([hover-target.md](../ps3-hdfury-eu/hover-target.md)) (confidence 80).

`0x811cde0a` walks four records from `body+0x2c0` (stride `0x58`, flags
`body+0x2b4`), takes each probe's distance to its hit along `body+0x200`, and
scales by the two handling words at `+0x64` and `+0x6c` times
`(0.25 + 0.75 * body+0x570)` times **`0.15`**, the constant HD's four-point law
gives each probe (`0x811cde80` to `0x811cdeb2`; confidence 80).

## What this port does

2048 flies Pulse's two-point rig here (`hover_rig: None`,
`crates/2048/src/race.rs`). The loop above is 2048's own and is HD's, so that is
a known difference, **not wired**: it moves the simulation. Its ground height is what the
landing cue reads ([gearbox.md](gearbox.md#the-landing-cues)). Omega:
**not checkable here**, its hover loop was not read in this pass.
