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
85, static). Ours loads no probes for a `trackZone` circuit, and the hull's white and the cyan side cells then
come close to the original's. An HD Campaign Zone keeps its circuit's probes
([2048-zone-frame.md](2048-zone-frame.md)).

The flame needs nothing of its own: the composite turns it pink, as in the original.

## The HD lineage's composite (read, not wired)

A Zone race on an HD-lineage circuit (Vineta K) ends in another program, `wo_composite_zone_hdfury_fp` (#40):

```text
base = (1 - alpha.a) * main + alpha
out  = sqrt(base + w^2 * (main(second tap) * base - base) + tint) + BloomFactor * bloom
```

Ours keeps the ordinary composite there, whose vignette darkens the Zone sky's corners
(`2048-vita/zone-dlc-vineta-k-z5`: ours `(13, 13, 13)` against `(89, 89, 89)` at `(20, 10)`). `w`, `tint` and the second tap's source are unread; the next step is
the constant writers beside `0x810387b4`.

## Cost

See [2048-zone-growing.md](2048-zone-growing.md) for the surface. The composite replaces a program rather
than adding a pass: two more taps of the scene, no new target. Both together, on
Altima in Zone with `just bench-render`, median of three runs of 1,800 frames at render scale 100, RX 7800 XT
(2026-12-17, on a loaded machine, so the CPU figures are only noise):

| Size | GPU p50 before | after | GPU p99 before | after |
| --- | ---: | ---: | ---: | ---: |
| 1920x1080 | 0.32 ms | 0.35 ms | 0.47 ms | 0.44 ms |
| 3840x2160 | 0.51 ms | 0.61 ms | 0.68 ms | 0.80 ms |

## Omega

**Checked, applies, not wired.** Omega's executable carries `wo_composite_zone` and `zoneEdgeColour`. Its
`trackZone` circuits are not drawn by ours yet, and its programs are recompiled, so the arithmetic is to be
read there first.

## Reaching a native Zone event in Vita3K

Unfinished: no native event has been seen racing. The base campaign's Zone cards open once the event list gives the
card's event to the open node, and the card shows the circuit's native Zone picture. The load then stops at
56 %, its last file the circuit's `<name>_Profile.xml`, in seven of eight boots. The same stop is known from
Metro Park ([vita3k-capture.md](../reverse-engineering/vita3k-capture.md)). Forcing `GameMode_IsZoneFamily`
true in an HD cell instead (call sites `0x8102f9c0` and `0x81030e96`) stops at 75 %.
