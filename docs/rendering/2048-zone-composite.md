# 2048's Zone composite: the outlines, the bloom burst and the corner tint (2026-12-16)

On a native circuit 2048 ends a Zone frame in its own composite, `wo_composite_zone_fp`, in place of
`wo_composite_fp`. Read from the program in `/2048/eboot-vita-2048-eu-v104.elf` and its constant writers
(`0x815299c0`, `0x81526600`, `0x810387b4`). Confidence 88; the outline and its colour also show on the four Altima
pairs.

```text
strength = sum over r, g, b of |right - main| + |below - main|
edge     = clamp(strength * zoneEdgeColour - 0.1, 0, 1)
c        = main + edge + BloomFactor * bloom
out      = mix(c, c.gbr, ring^2)
```

- **The scene target holds display values.** The program applies no exposure, no tone curve and no square
  root, so the Zone surfaces write what is to be seen.
- `zoneEdgeColour` (`0x816af070`) is the stage's `Edge Colour`, cross-faded with the stage weight. It is
  unclamped: some stages author more than 1.
- `right` and `below` are one texel of a 960x544 frame away (`0.00104`, `0.00184` of the frame), so the line
  keeps its share of the picture at any resolution.
- `ring` is the mesh's third texture coordinate: 0 in the middle, 0.75 at the middle of an edge. Toward the
  corners red takes green's value, green blue's and blue red's.

## The bloom's gate (confidence 80)

`Bloom.Luminance Factor` weighs the pixel the bright pass reads. No shipped table authors a factor or a gate,
so `Zone_InitStageState` (`0x81044280`) leaves 0.5 and 0.75. In `Zone_UpdateStage` a stage step sets an energy of 1 and a pulse 0.5; each frame it loses 0.01 and the gate
goes 0.3 of the way to `0.75 * (1 - energy)`. The picture flares for about three seconds after a step and
half that after a pulse. The original steps this once per drawn frame; ours once per two ticks, the Vita's 30
frames a second.

## The hull's light

`FUN_81030dde` builds the probe file's name from `%s\%strackZonek%s.probes` (`0x81422b78`) in a race of the
native Zone family. The stray `k` names no file: all ten circuits ship `trackZone.probes`.
`LightProbes_AllocSlot` (`0x8102064c`) returns -1 and the craft draws without image-based light (confidence
85, static). Ours loads no probes for such a race. An HD or Fury Campaign Zone keeps its circuit's probes, on a native circuit too
([2048-zone-frame.md](2048-zone-frame.md)). The hull's own terms, and the sun and reflection it goes without, are in
[zone-hull.md](../ghidra/functions/vita-2048-eu-v104/zone-hull.md).

The flame needs nothing of its own: the composite turns it pink, as in the original.

## The HD lineage's composite (2026-12-22)

A Zone-family race on a circuit with no environment tree of its own ends in `wo_composite_zone_hdfury_fp`
(program `#40`, vertex `#10`). `PostFx_RenderChain` (`0x810387b4`) asks the two bytes that give such a circuit the
stage sky (`0x816a4d80` or `0x816a4d84` set, and `0x816a4d84` clear, at `0x810397be` and `0x8103a8cc`), so Zone,
Zone Battle and Detonator take it (confidence 90). Ours reads it from `ZoneFallback::composite`.

```text
base = (1 - alpha.a) * main + alpha
out  = sqrt(base + w^2 * (main(second tap) * base - base) + tint) + BloomFactor * bloom
second tap = (uv - 0.5) * uvScaleOffset.xy + 0.5
```

No exposure, no tone curve and no vignette. The scene target holds linear light.

| Constant | Value | Writer | Confidence |
| --- | --- | --- | ---: |
| `w` | the mesh's third coordinate, `0.75 * sqrt(1 + t^2)` along an edge, 0 at the centre | the 64-triangle fan written at `0x810399b8`..`0x81039c74`, the same one the native program draws | 90 |
| `w`'s factor | 1.0 (`bloomFactor.z`) | stores at `0x81039440`..`0x8103948c` | 88 |
| `uvScaleOffset.xy` | 1.005, 1.005 | the setting `HDFuryUvScaleOffset` (`0x815d30d8`, default at `0x81024af8`), set each frame by `PostFx_SetUvScaleOffset` | 88 |
| `screenTintColour` | 0 in a race | [zone-composite-hdfury.md](../ghidra/functions/vita-2048-eu-v104/zone-composite-hdfury.md) | 80 |
| `Bloom.Bloom Factor`, `Gate`, `Luminance` | 0.2, 0.1, (0.3, 0.59, 0.11) | `Environment_LoadHDFuryContent` (`0x81024ab4`, `0x81024ace`, `0x81024ae8`); no burst | 85 |

None of the 14 shipped `.effectSettings` files authors the UV scale or an HDFury bloom key, so the executable's
defaults stand. Zone stages do not move any of these.

### What it does to the frame

Against `2048-vita/zone-dlc-vineta-k-z5`, the sky at `(20, 10)` goes from 13 to 73 (original 89) and at `(100, 40)`
from 41 to 91 (106): the vignette was the dark corner. The claim that it reaches 89 is **false**: the scene value
that reaches the composite is `0.28` where the original's picture implies about `0.36`.

The walls and scenery now show their scene values, and they are too bright: at `(940, 10)` the scene target holds
`(1.15, 1.55, 0.0)` where the original's `(0.42, 0.55, 0.15)` implies the same three numbers (at a corner
`out` is close to `main`). The ordinary composite's exposure hid this. Turning our bloom off does not remove it.
The writer was the HD-lineage Zone surface (`crates/mesh-render/shaders/shade.wesl`, the authored path) on
HD's law. 2048's own takes half the stage ambient and no sun
([zone-surface-light.md](../ghidra/functions/vita-2048-eu-v104/zone-surface-light.md)); with that wired the
walls sit within two display levels of the original and `zone-vineta-k-z8` no longer clips. The numbers in
this section were measured before it.

Full-frame RMSE with the composite and the surface light (2026-12-22): dlc z5 0.289, z2 0.222, z3 0.223,
z6 0.327, z8 0.266, z12 0.252.

Full-frame RMSE before and after: dlc z5 0.315 to 0.342, z2 0.261 to 0.292, z3 0.255 to 0.244, z6 0.351 to
0.354, z8 0.299 to 0.272, z12 0.296 to 0.271. Native 2048 (`zone-altima` z0, z2, z5, z7), HD, Pulse and Pure
frames are pixel-identical.

## Cost

See [2048-zone-growing.md](2048-zone-growing.md) for the surface. The composite replaces a program rather
than adding a pass: two more taps of the scene, no new target. Both together, on
Altima in Zone with `just bench-render`, median of three runs of 1,800 frames at render scale 100, RX 7800 XT
(2026-12-17, on a loaded machine, so the CPU figures are only noise):

| Size | GPU p50 before | after | GPU p99 before | after |
| --- | ---: | ---: | ---: | ---: |
| 1920x1080 | 0.32 ms | 0.35 ms | 0.47 ms | 0.44 ms |
| 3840x2160 | 0.51 ms | 0.61 ms | 0.68 ms | 0.80 ms |

HD-lineage Zone on Vineta K (the HD composite's extra tap), median of three runs of 1,800 ticks at 1920x1080,
RX 7800 XT (2026-12-22, loaded machine): GPU p50 0.30 ms before and 0.31 after, p99 0.45 before and 0.44 after.

## Omega

**The HD lineage's composite: checked, applies, not wired.** Omega's executable
(`eboot-ps4-omega-eu-v107.bin`) carries `wo_composite_zone_hdfury_fp`, `_vp` and the setting
`HDFuryUvScaleOffset`. Its selection, arithmetic and constants are unread, so `oag_omega` gives no
`ZoneFallbackComposite`.

**The native program: checked, applies, not wired.** Omega's executable carries `wo_composite_zone` and `zoneEdgeColour`. Its
`trackZone` circuits are not drawn by ours yet, and its programs are recompiled, so the arithmetic is to be
read there first.

## Reaching a native Zone event in Vita3K

Unfinished: no native event has been seen racing. The base campaign's Zone cards open once the event list gives the
card's event to the open node, and the card shows the circuit's native Zone picture. The load then stops at
56 %, its last file the circuit's `<name>_Profile.xml`, in seven of eight boots. The same stop is known from
Metro Park ([vita3k-capture.md](../reverse-engineering/vita3k-capture.md)). Forcing `GameMode_IsZoneFamily`
true in an HD cell instead (call sites `0x8102f9c0` and `0x81030e96`) stops at 75 %.

Tried once more 2026-12-22 (EU v1.04, Vita3K `885f9168`, load average 15 to 40): both sites overwritten with
`movs r0,#1; nop` before the guest ran them, the HD Campaign's Zone cells renamed to `tower`
(`vita-2048-zone-run.py --rename tower`, private profile). The event card showed Tower's picture; after Play
the guest stopped answering taps (Play and close both), with the card still up and no load begun. One
attempt, and the forced patch may itself be what stopped the guest; the native Zone card was not retried.
No native Zone frame has been captured, so the fins and cubes are unjudged against one.
