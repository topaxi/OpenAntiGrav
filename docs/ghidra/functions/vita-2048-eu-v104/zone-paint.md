# The functions behind a native Zone circuit's paint

`eboot.elf` (WipEout 2048, Vita, `PCSF00007` patch v1.04), image base `0x81000000`, Ghidra program
`/2048/eboot-vita-2048-eu-v104.elf`. Read statically 2026-12-16. What they add up to is on
[2048-zone-growing.md](../../../rendering/2048-zone-growing.md) and
[2048-zone-composite.md](../../../rendering/2048-zone-composite.md).

| Address | Name | Confidence | What it does |
| --- | --- | --- | --- |
| `0x81044a4a` | `Zone_BuildGrowingPalettes` | 88 | Called at the end of `Zone_UpdateStage`. Fills the scenery's and the road's 32-texel ramps for rest, pulse or wave |
| `0x81044662` | `Zone_BuildPulseRamp` | 85 | One ramp: the stage's paint at texels 0 and 31, up to the next stage's in the middle, by the pulse's strength |
| `0x8104473c` | `Zone_BuildWaveRamp` | 85 | One ramp: the new paint, four white texels (27 to 30), the old stage's at 31 |
| `0x81043b1c` | `Zone_LoadGrowingTextures` | 85 | Loads the thirteen `data/Tex/zone2048_GrowingTexture_NN.gxt` |
| `0x81030dde` | `Environment_LoadTrackProbes` | 82 | Builds `<circuit>\track<set>.probes`, or `trackZonek<set>.probes` (no such file ships) for the native Zone family, and allocates a probe slot |

`Zone_UpdateStage` (`0x81044cfc`) holds the clocks: the radius `0x816c6bc4` and its speed `0x8151c704` (100
units a second squared), the wave flag `0x816c6bcc`, the pulse flag `0x816c6bd0`, the energy `0x816c6bb8` and the bloom
gate `0x8151c70c`. It compares the shown stage with `hud+0x634` and the last pulse with `(hud+0x638) / 5`. In
a native event `+0x638` is the whole seconds into the zone.
