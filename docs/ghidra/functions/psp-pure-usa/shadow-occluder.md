# Pure's circuit shadows: the same stencil volumes as Pulse, under other class ids

| | |
| --- | --- |
| **Binary** | `PSP_GAME/SYSDIR/BOOT.BIN` (Pure, PSP, UCUS-98612), image base `0x08804000`, Ghidra `/pure/BOOT-psp-pure-usa.BIN` |
| **Subsystem** | scene-graph shadow nodes |
| **Related** | [`psp-pulse-usa/shadow-occluder.md`](../psp-pulse-usa/shadow-occluder.md), [`psp-pulse-usa/shadow-wipe.md`](../psp-pulse-usa/shadow-wipe.md), [`shadows.md`](../../../rendering/shadows.md) ("A circuit's own shadows"), `crates/vex/src/track_shadow.rs`, `crates/mesh/src/mesh/track_shadow.rs` |

Read 2026-12-27. On Sol 2 a wide dark band lies across the road a third of the way round the lap. It
is the shadow of nine hulls the circuit's `.vex` authors, drawn as stencil volumes and one
full-screen black quad.

## The functions

| Address | Name | Confidence | What it does |
| --- | --- | ---: | --- |
| `0x0886ab18` | `DynamicShadowOccluder_RegisterClass` | 88 | Registers `Dynamic Shadow Occluder` with the literal class id `0x375` |
| `0x08869904` | `ShadowOccluder_Read` | 75 | The node's loader |
| `0x08869714` | `ShadowOccluder_Submit` | 84 | While shadows are enabled, queues the hull at key `0x46000000`, or `0x48000000` for a flagged one |
| `0x0886a0c4` | `Shadow_RenderOccluderVolume` | 86 | Extrudes the silhouette and draws the two stencil passes |
| `0x08867678` | `Shadow_DrawWipe` | 88 | The black quad over every pixel the stencil marked |
| `0x0887d394` | `Shadow_RegisterClass` | 88 | Registers `shadow` with the literal `0x37d` and writes the default direction |
| `0x0887d260` | `ShadowNode_Read` | 86 | Reads a `shadow` locator: the direction and the darkness |

## The law

1. **Direction.** `Shadow_RegisterClass` writes `(1, -10, 2)` normalised to `0x08b20340`
   (`0x3dc7dd06`, `0xbf79d448`, `0x3e47dd06`). `ShadowNode_Read` replaces it with the negated second
   row of the locator's world matrix, normalised.
2. **Darkness.** The locator's first payload float; `0.38` (`0x08a8f7d0`) without a locator.
   `0x08a8f7cc` counts live locators: incremented at `0x0887d1b8`, decremented at `0x0887d214`, and
   at zero both values are the defaults.
3. **Volume.** Each hull's silhouette is pushed `0.2` along the direction and extruded from there. A
   hull that belongs to no craft reaches to the nearest of five view planes it crosses, `1000` at
   most; a craft's reaches the craft's height plus `10`, over `-direction.y`. A hull of 256 faces or
   more is skipped.
4. **Quad.** Black, blended `FIX`/`FIX` with `trunc(darkness * 255)`, where the stencil passes `4`
   `GREATER`. The flagged hulls' quad (key `0x49000000`) uses half of that.
5. **Order.** The sort keys are `0x45` for the scene layer, `0x46` for the volumes, `0x47` for the
   quad and `0x4a` for the default layer. So the scene layer is darkened, and what is drawn after it
   (list B, the sky, the effects) is not.

Confidence **90**: the decompile gives the constants, and the running original's GE list shows them.

## Measured in one GE frame

Sol 2, a third of the way round, PPSSPP v1.20.4 (clutalpha build, software renderer),
`scripts/psp-ge-dump.py`:

- PRIMs 102 and 103 are the band's volume (world position far from the craft), 104 and 105 the craft's;
- PRIM 106 is the quad with `FIX` `86/255`: `trunc(0.34 * 255)`, and Sol 2's locator authors `0.34`;
- PRIM 107 is the second quad, `43/255`: half;
- PRIM 108 and everything after it is drawn undarkened.

Sebenco Climb's list reads `0x4c4c4c` (76, from `0.30`) and `0x262626` (38).

## Census

Class ids `0x375` and `0x37d` over every `.vex` of both discs, 222 files on the EU one: 130 hulls on
the USA disc and 133 on the EU disc, 4 locators on each.

| Circuit | Hulls | Moving | Darkness | Direction |
| --- | ---: | ---: | ---: | --- |
| Sol 2 | 9 | 0 | 0.34 | `(0.3118, -0.9059, 0.2865)` |
| Sebenco Climb | 5 | 0 | 0.30 | straight down |
| Citta Nuova | 10 | 0 | 0.38, no locator | default |
| Chenghou Project | 20 | 1, a train | 0.40 | `(0.0734, -0.9879, 0.1367)` |
| Modesto Heights | 2 | 1, the monorail | 0.38, no locator | default |
| Vineta K | 4 | 0 | 0.38, no locator | default |

The fourth locator (`00610` of the USA `Data.wad`, darkness 0.38, straight down) stands on a circuit with
no hull, so only the craft's own shadow reads it. The other hulls are craft and pickups. Asserted by
`crates/vex/tests/shadow_occluder_ground_truth.rs`.

An earlier sweep searched Pure for Pulse's ids (`0x3c3`, `0x3cb`) and read zero of both. Pure's numbers
follow its own table ([`pure-status.md`](../../../formats/pure-status.md)).

## The craft's hull

- **Vertex format.** `ShadowOccluder_Read` tests bit 4 of the word at `+0x24`. Clear, the vertices are 12 bytes,
  a position alone, and are expanded with `w = 1` on load; such a payload is short of `0x50 + 32n + 16m` by
  exactly `4m`. 20 craft hulls on the USA disc and 23 on the EU one are stored so, and no circuit's.
- **Which hulls.** `ShadowOccluder_Submit` queues every hull while shadows are enabled, with no test of whose craft
  it is. The flag at `+0x130` moves a hull to the second, half as dark quad.
- **Direction.** The world's: the transposed node matrix carries it into the hull's own space.
- **Reach.** `(parent height at +0x2b0 + 10) / -direction.y`. There is **no fade with height**; the darkness is
  the quad's alone.
- **Over a gap** the volume ends 10 units below the craft's height, so a lower road past that is not marked.

Confidence **86**, from the decompile, and the pictures of the craft's shadow on the tour's originals agree. What
`+0x2b0` holds for a craft in the air is not read. The 29 craft files author two hulls each, near and far; which
distance swaps them is not read either, and ours draws the near one. The largest is 116 faces over 112 vertices.

## Against Pulse

The volume renderer and the quad are Pulse's functions with the same constants. Pulse's own circuits
author hulls on four files (`00142`, `00144`, `00242` and `00244` of the USA `Data.wad`) and no locator.
**Checked, applies, not wired**: `Looks::circuit_shadow_hulls` is unread for Pulse, because no Pulse
frame that shows one has been looked at.

**2048 and Omega:** checked, differs. 2048 authors the class for three weapons and no circuit; Omega's
circuits are `.rcsmodel` and carry no `.vex` node.
