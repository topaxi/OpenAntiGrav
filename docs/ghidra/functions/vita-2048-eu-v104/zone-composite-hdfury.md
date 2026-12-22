# The constant writers of 2048's HD-lineage Zone composite

Functions in `eboot.elf` (WipEout 2048, Vita, `PCSF00007` patch v1.04). Static reads; no run of the original.
The law they feed is on [2048-zone-composite.md](../../../rendering/2048-zone-composite.md), "The HD lineage's
composite".

| Address | Name | Evidence | Confidence |
| --- | --- | --- | ---: |
| `0x810386f8` | `PostFx_SetUvScaleOffset` | Copies a vec4 to `0x816af020`, the global bound as `uvScaleOffset` by the composite; called each frame at `0x8101cf02` with `0x815d30d8`, the registered setting `HDFuryUvScaleOffset` | 85 |
| `0x8103875c` | `PostFx_SetScreenTint` | Writes `0x816af060`, bound as `screenTintColour`; its one caller is a camera-sequence flash and fade (`0x8127c380`) | 80 |
| `0x81038780` | `PostFx_ResetScreenTint` | Puts `0x816af060` back to the default `0x816af050`, which `PostFx_RegisterPrograms` zeroes | 80 |
