# The per-circuit `.EnvSettings` key registrar

Function in `eboot.elf` (WipEout 2048, Vita, `PCSF00007` patch v1.04), image
base `0x81000000`. **The name here is applied**, from [names.tsv](names.tsv).
Found while chasing why `oag_tables::envsettings`'s HD-keyed accessors
(`SUN_COLOUR`, `AMBIENT_COLOUR`) never resolve a light rig against a Wipeout
2048 `track.EnvSettings` - see
[`docs/formats/envsettings.md`](../../../formats/envsettings.md#wipeout-2048-authors-the-same-shape-under-different-key-names)
for the file-side half of this finding.

## `Environment_RegisterLightingSchema` - `0x810175fc`

**Confidence: 85**

A one-time (`DAT_815cb520`-guarded) registrar for one global `"EnvInfo"`
object (`FUN_812f8af6(&DAT_815cb528, "EnvInfo", 0)`): every key a
`track.EnvSettings` file can carry is bound, in the file's own key order, to a
fixed global address with a baked-in default matching the value a freshly
generated file would carry before an artist edits it. The helper it calls
per key (`FUN_812f9d30`/`FUN_812f9dac`/`FUN_812f9e66`/`FUN_812f9c74`/
`FUN_812f9e28`/`FUN_812f9d6e`/`FUN_812f9bfa`/`FUN_812f9ea4`, unnamed - shape
differs by value arity, not traced further) reads as a generic
"register a keyed field of this shape" primitive, the same role
`FwKeyedText_ParseEntry` plays for HD's own settings reader
(`docs/ghidra/functions/ps3-hdfury-eu/zone-effectsettings-loader.md`).

Evidence:

- **Exhaustive, in-order correspondence with the shipped files.** All 61 keys
  the function registers appear, in the same order, in every one of the 14
  `track.EnvSettings` files sampled (10 base circuits, 4 DLC1 circuits) -
  `data/art/published/environments/*/track.EnvSettings` and
  `data/art/published/DLC1/environments/*/track.EnvSettings`, read via
  `cargo run -p oag-assets --example psarc_cat`. No key in the function is
  absent from a file and no key in a file is absent from the function.
- **The tag string is unambiguous.** `"EnvInfo"` names exactly the concern
  this file's own key groups describe (`Lighting`, `Water`, `Debug.Track`,
  `Debug.Ships`).
- **`FrontendRoot_Construct` (`0x8106322a`) references the same key strings**
  and is already named and evidenced elsewhere
  (`docs/ghidra/functions/vita-2048-eu-v104/game-boot.md`) as a debug/tuning
  menu builder, not a second parser - recorded here so nobody re-derives that
  when the same strings turn up again from a different caller.

What holds this at 85 rather than higher: the per-key helper functions
(`FUN_812f9d30` etc.) are not individually named or fully typed, so the
*exact* storage width of a few fields (e.g. whether `"Lighting.Show sun
position"` is a real bool or a tri-state, given its trailing `2` argument
differs from every other bool's `0`) is read from the call shape rather than
from a decoded struct definition.

### `"Lighting.Billboard brightness"` (`+0x464`): the video atlas's vertex colour

Registered at `+0x464` with default 0.8 (`str.w r4,[r9,#0x464]` at `0x81017780`, key string
`0x81508ab4`). `FUN_81015bd6` reads it (`adds r0,r0,#0x464; vldr.32 s0,[r0]`), clamps
`trunc(v * 255)` to a byte and uses it as the colour of the quads that draw each movie frame into the
video-screen atlas ([2048-material-params.md](../../../formats/2048-material-params.md), "The video
screens' brightness"). Confidence 90.

### `"Lighting.Sun color"` is registered and its consumer is not settled

The function binds `"Lighting.Sun color"` to its own address
(`&DAT_815cb950`), separate from `"Lighting.Sun diffuse colour"`
(`&DAT_815d13f0`) and `"Lighting.Sun specular colour"` (`&DAT_815d1390`) - not
a parser alias, a genuinely distinct field. Two different addressing
conventions are in play for this registrar's fields, and they matter for
anyone chasing a consumer next:

- **`"Lighting.Constant ambient colour"`, both sun-direction keys and the two
  split sun-colour terms** (`&DAT_815d13xx` addresses) are read and written
  by absolute global address - confirmed directly: `FUN_8101bc7a` (the
  per-frame scene setup, unnamed, called every tick) both reads and writes
  `DAT_815d13e0`/`DAT_815d13f0` literally, and `get_xrefs_to` on those
  addresses finds real callers (`FUN_8101ef64`, `FUN_81019988`,
  `FUN_81019fc6`, `FUN_8101d068`, `FUN_8101cf42`, `FUN_81018792`) beyond the
  registrar itself.
- **`"Lighting.Sun color"` and most of the rest of the schema**
  (`&DAT_815cbXXX` addresses) are accessed at a fixed **displacement off
  `Environment_RegisterLightingSchema()`'s own return pointer**, not by
  absolute address - confirmed by `FUN_8101bc7a`'s own
  `*(float *)(iVar36 + 0x43c) * 0.017453292` reading `"Lighting.Sky
  rotation"` (`0x815cb964 - 0x815cb528 = 0x43c`, and degrees-to-radians is
  exactly `Sky rotation`'s documented unit). `get_xrefs_to` on
  `0x815cb950` (`"Sun color"`'s own address) finds only the registrar - which
  proves nothing either way for this addressing mode, the same trap
  `docs/ghidra/functions/ps3-hdfury-eu/zone-effectsettings-loader.md`
  records for a TOC-relative load on HD's binary.
- A displacement search (`search_instructions` for operand `0x428`, `Sun
  color`'s own offset) returned 275 raw matches project-wide, all noise on
  the two checked - one an unrelated struct at a different base address, one
  `FUN_81017e1a` re-writing the same default this registrar bakes in, not
  reading it. **Not exhaustive**: a proper answer needs the consumer traced
  from an actual `bl Environment_RegisterLightingSchema` call site's return
  register forward, not a literal-operand grep.
- **Corroborating, not proving, that it is unread**: across the 14 files
  sampled, five (`Anulpha_Pass`, `Chenghou_Project`, `bridge`, `park`, `sol`)
  carry the exact triple the registrar's own default initialises the field to
  (`~1.5, 1.294118, 1.0`) - the kind of value an artist leaves untouched on a
  field that does not visibly change the picture. The other nine vary the
  field per circuit, so it is at minimum *sometimes* edited, which argues
  against a build-time-dead field and for "read by something, just not found
  this pass."

Left open rather than guessed at, per `CLAUDE.md`'s rule against wiring a
plausible-looking key on a name match alone -
[`docs/formats/envsettings.md`](../../../formats/envsettings.md) and
[`crates/tables/src/envsettings.rs`](../../../../crates/tables/src/envsettings.rs)
both say so at the point a caller would otherwise reach for `"Sun color"`.

## Open

- The per-key registration helpers (`FUN_812f9d30`, `FUN_812f9dac`,
  `FUN_812f9e66`, `FUN_812f9c74`, `FUN_812f9e28`, `FUN_812f9d6e`,
  `FUN_812f9bfa`, `FUN_812f9ea4`) are unnamed. Naming them would pin down the
  exact storage shape (vec3 vs vec4, bool vs tri-state) the call-site
  argument counts above are inferred from.
- `"Lighting.Sun color"`'s consumer, or confirmation it has none - see above.
  Needs a callers-of-`Environment_RegisterLightingSchema` sweep that reads
  each caller's own use of its return value at displacement `0x428`, not a
  whole-binary literal scan.
- `"Lighting.Sun specular colour"`'s consumer is unlocated too, though its
  liveness (not its reader) is already settled by the same absolute-address
  xref evidence that settled `"Sun diffuse colour"`.

**2026-12-04 (`empire-climb`): `Sun color`'s consumer is the sun lens flare.** `LensFlare_Draw` (`0x8127ebde`) and
`LensFlare_DrawSunQuad` (`0x8127e658`) read `+0x428`; the flare's other keys are `+0x470` (`Physical Sun direction`) and
`+0x480`..`+0x490` ([`../ps4-omega-eu/lens-flare.md`](../ps4-omega-eu/lens-flare.md)). Confidence 85.

## Where the sun reaches a shader: the engine-parameter upload (2026-12-07, `ec-road`)

Read for the Empire Climb road (`fc16_phong_Alpha_normal_SpecPow`, the law and the pair's numbers are in
[2048-material-params.md](../../../formats/2048-material-params.md), "Empire Climb's road, `fc16_phong_Alpha_normal_SpecPow`").
This settles the "Sun specular colour's consumer" item above.

### `Render_RegisterEngineParams` - `0x8101d068`

**Confidence: 80**

Hashes the technique names (`"Ambient"`, `"Directional"`, `"DirectionalNovaTexture"`, `"ZoneTrack2048"`, ...) into
`DAT_815d15d0`.., then registers the engine's parameter table on `DAT_815cd380` with `FUN_812f3f8c(table, index, name,
...)`, one call per uniform a program may name: `0x9 constantAmbientColour`, `0xe liveLighting0direction`, `0xf
liveLighting0specular`, `0x10 liveLighting0diffuse`, `0x11 shadowLightDirection`, `0x12 shadowLightSpecularDiffuse`,
`0x1f novaScaleBiasPower`, ... up to `0x70 renderableIdx`. It ends by writing the lighting globals' defaults
(`DAT_815d1390` = `(0.504, 0.845, 0.890)`, ...), which the circuit's `.EnvSettings` overwrites. Evidence: the names are
literal strings at each call, and every name a 2048 GXP program declares as an engine-supplied uniform (`source 0xffff` in
the record before the program, [gxp.md](../../../formats/gxp.md), "Which instance entry a program's uniform takes") is one
of them.

### The fog table is `FogController`'s

`DAT_815202e4` points at a `FogController` object (its constructor `FUN_812125b0` passes the string
`Backend/World/FogController.cpp`), not at a table of circuit regions. From `+0xa8` it holds one `0x48`-byte entry per local view
(the constructor initialises two; `DAT_815192b4`, clamped to 0 from below, picks one for the upload):

| Offset | Content |
| --- | --- |
| `+0x00` | the current `fogColour` `float4` (the upload copies these 16 bytes, in `FUN_81018792` and `FUN_8101bc7a`) |
| `+0x10` | the colour the current blend started from |
| `+0x20` | pointer to the target: the default `0x815cbba8`, or `0x815cbbc8 + 0x10 * region` |
| `+0x24`, `+0x28` | the blend's transition distance (`0x81519598`, or `0x8151959c + 4 * region`) and what is left of it |
| `+0x2c` | the region the viewer is in, -1 for none |

`FUN_81212794` (the vtable's update, at `0x81512f64 + 0xc`) recomputes every entry each frame: `FUN_812126dc` tests the viewer's
position against the scene's region volumes (each a box, inside when all three local coordinates are in [-1, 1]; the volume names
the region index), a new region restarts the blend, and `+0x00` is interpolated from `+0x10` towards `*(+0x20)` by the distance
travelled. So a RAM poke of `+0x00` lasts no frame; poke the source. Evidence: the three decompiles, and live on Moa Therma's grid
([2048-material-params.md](../../../formats/2048-material-params.md), "Moa's live values"), where a poke of `0x815cbbb4` reaches
entry `+0x0c` on the next grab. Confidence 85 for the layout, 80 for the region test (read, never exercised: Moa has no region at
the grid). The functions are not renamed in Ghidra.

**Omega: checked, applies, not wired** (confidence 85, read, not run). Its update `0x013afb40` (vtable `0x0197fd90 + 0x18`,
object global `0x01a8a4b8`, allocated in `FUN_013c47f0` under the same source string) is the same law: entries from `+0x140` at
a `0x60` stride, region volumes tested the same way, default target `0x01eb2ca0`, overrides at `0x01eb2cb0 + 0x10 * region`,
distances at `0x019a7fe0 + 4 * region`. Ours draws the default only, on both titles.

### `Environment_UploadLightingParams` - `0x81018792`

**Confidence: 75**

Fills the table's lighting slots from the `EnvInfo` globals: `FUN_812ee0c0(params, slot, value)` with

| Slot | Uniform | Source | Key |
| --- | --- | --- | --- |
| `0xe` | `liveLighting0direction` | `DAT_815d13a0`, normalised (`vrsqrte`/`vrsqrts`) | `Lighting.Sun direction` |
| `0xf` | `liveLighting0specular` | `DAT_815d1390` | `Lighting.Sun specular colour` |
| `0x10` | `liveLighting0diffuse` | `DAT_815d13f0` | `Lighting.Sun diffuse colour` |
| `0x11` | `shadowLightDirection` | `DAT_815d13c0`, normalised | `Lighting.ShadowLight direction` |
| `0x12` | `shadowLightSpecularDiffuse` | `DAT_815d13d0`.xyz, `.w` = `DAT_815195f4` (`0x8101892c`), converted to four halves | `ShadowLight specular colour`, `ShadowLight diffuse nova scale` |
| `0x1f` | `novaScaleBiasPower` | `DAT_815d1400` | `Lighting.Nova prelit scale bias power` |
| `0x6c`..`0x6e` | `SkyBrightness`, `Refbrightness`, `ShipSpecularScale2048` | `EnvInfo` `+0x448`..`+0x450` | `Sky brightness`, `Ship reflect brightness`, `Ship specular power` |

Evidence: the six global addresses are the ones `Environment_RegisterLightingSchema` binds to those keys, and the slot
indices are `Render_RegisterEngineParams`'s names, so two independent tables agree on all nine slots. **Live, 2026-12-07**
(Vita3K at the Empire Climb grid, `/proc/<pid>/mem` reads and writes): the globals hold the file's values. Writing 0 to
`DAT_815195f4` brightens the sunlit road in the next frame (+19, +15, +10 levels). Writing 0 to `DAT_815d1390` does not change
it. So these globals feed the shader per frame through this upload, and nothing rewrites `DAT_815195f4` afterwards. Not shown:
that this function, rather than a second copier of the same globals, is the one doing it. The numbers are on the material page
above. `FUN_8101ef64`, the other reader of `DAT_815d1390`/`DAT_815d13a0`, is a screen-space path taking a 960x540 point, not a
track draw.

Values on Empire Climb (`tower/track.EnvSettings`): sun direction `(0, 0.574, 0.819)`, diffuse `(3.0, 1.729, 0.976)`,
specular `(2.0, 1.271, 0.322)`, nova `(1, 0, 1)`, `ShadowLight diffuse nova scale` 0.30. Ours feeds the same values
(`crates/raceplay/src/load/environment/light.rs`).

**Omega: checked, applies, not wired.** Omega's `fc16_phong_Alpha_normal_SpecPow.rcsmaterial` (`data00.psarc`) names the
same engine uniforms (`liveLighting0*`, `shadowLightSpecularDiffuse`, `novaScaleBiasPower`, `SpecPower`, plus
`shadowLightDirection`); Omega's own upload is not read.

## `Lighting.Nova prelit scale bias power` is four floats (2026-12-14, `2048-scenery-shading`)

**Confidence: 85** that the field is four floats and the lightmapped programs read its first three as
`novaScaleBiasPower` `(scale, bias, power)`.

- **The registrar's call.** `Environment_RegisterLightingSchema` registers the key (string `0x81508644`) at
  `0x81017954`..`0x8101795a` with `FUN_812f9ea4(schema, &DAT_815d1400, "Lighting.Nova prelit scale bias power", 0)`.
  `FUN_812f9ea4` calls `FUN_812f938a(schema, field, name, 4, 4, 8)`; the next key, `Lighting.ShadowLight direction`
  (`DAT_815d13c0`, a direction), goes through `FUN_812f9e66`, whose call is `FUN_812f938a(..., 4, 3, 8)`. The two
  helpers differ only in that count, so the fifth argument is the number of 4-byte floats: four for Nova, three for a
  direction.
- **The files agree.** Every 2048 `track.EnvSettings` that carries the key writes four numbers (`psarc.py cat` over
  `data.psarc`, `data1.psarc`, `data2.psarc`, `dlc1.psarc`, `dlc2.psarc` of `PCSF00007`: 41 files; 9 other
  `.EnvSettings` omit it). 18 of them are not the identity `1 0 1 0`, among them Moa Therma, Metropia and Sebenco Climb
  `1.0 0.2 1.0 0.0`, Talons Junction `1.0 0.1`, Anulpha Pass `1.1 0.0`, Vineta K `1.2 0.0`, Amphiseum
  `0.8 -0.2`, Modesto Heights `0.9 -0.1`.
- **The uniform reads three.** `Environment_UploadLightingParams` uploads `DAT_815d1400` to slot `0x1f`
  `novaScaleBiasPower`, which every lightmapped program declares with `comp=3`; `diffuse_normal_specular` #16 adds
  `sa0.y` (the bias) at word 20 and multiplies the lightmap by `sa0.x` (the scale) at word 23
  ([2048-material-params.md](../../../formats/2048-material-params.md), "Moa Therma's road"). The live read at the
  Empire Climb grid (above) found `(1, 0, 1)` at `0x815d1400` for a file line of `1 0 1 0`.

**Ours.** The reader took exactly three numbers and fell back to `(1, 0)` on every 2048 circuit, so the authored
scale and bias never reached a draw. `oag_raceplay`'s light staging now reads the first two of a four-number line
(`psp2_nova_scale_bias`). On the 2048 race pairs it was the per-circuit sign the scenery showed: mean grey
`amphiseum` 20.79 to 11.61, `moa-therma` 18.29 to 12.88, `metropia` 13.40 to 10.43, `sebenco-climb` 15.75 to 14.59,
`modesto-heights` 17.04 to 14.60, `talons-junction` 10.85 to 8.80, `dlc-vineta-k-speed-pad` 22.48 to 21.18,
`anulpha-pass` 13.07 to 13.17 (the only rise), the rest unchanged.

**Left open.** A negative bias (Amphiseum, Modesto) can now make a scene texel negative; the original's scene target
(`U2F10F10F10`, unsigned) clamps it on write, ours (`Rgba16Float`) keeps it until the composite clamps `main`. The bloom
gate sums four raw taps before its `Rgba8Unorm` target clamps, so a gate texel over a mix of negative and positive
scene texels differs from the original's; read as an edge effect, not measured.

**Omega: checked, differs.** Omega writes the key as three numbers (26 of the 26 `track.EnvSettings` that carry it in
`data00`..`data04.psarc`), which its `vec3` reader already takes.

## Which lightmapped program a circuit draw takes (2026-12-14, `2048-moa-wall-light`)

Read for Moa Therma's road and walls (`diffuse_normal_specular`, [2048-material-params.md](../../../formats/2048-material-params.md),
"Moa Therma's road is `diffuse_normal_specular` #16, the program-40 law"). The question was whether the race draws #14/#20 (the
`occlusionMap`/`shadowMap` permutations), #16 or #22 (the vertex-light permutation) per draw.

### The technique ladders: `g_nova_texture_techniques` - `0x815d1664`, `g_nova_texture_noshadow_techniques` - `0x815d1680`

**Confidence: 90** (names are literal strings hashed at each store).

`Render_RegisterEngineParams` (`0x8101d068`) fills two seven-word arrays with `~crc32(name)`, one per light-count slot 0 to 6:

| Array | Stores | Slots 0, 1, 2, 3, 4, 5, 6 |
| --- | --- | --- |
| `0x815d1664` | `0x8101d32c`.. (strings `0x8141ed30`..`0x8141ed9c`) | `DirectionalNovaTexture`, `VL1`, `VL2`, `VL4`, `VL4`, `VL6`, `VL6` |
| `0x815d1680` | `0x8101d39e`.. (strings `0x8141edb8`..`0x8141ee44`) | `DirectionalNovaTextureNoShadow`, `VL1`, `VL2`, `VL4`, `VL4`, `VL6`, `VL6` |

Slots 3 and 5 repeat the next name up (the same string is hashed twice, `0x8101d356`/`0x8101d360`): a draw with 3 or 5 lights runs
the 4- or 6-light program, which is the zero-light padding [engine-light.md](engine-light.md) reads in the per-draw selection.
The model-instance picker (`0x813c0638`, vtable `0x81509cf0`, used only by `ModelInstance_Setup_q`) has its own copy of the shadow
ladder at `0x816a19f0` and of the no-shadow one at `0x816a1a0c`, written at `0x8102de96` and `0x8102df08`.

### The pick: `TrackPass_FilterSubmesh` - `0x813b9670` ([refraction-pass.md](refraction-pass.md))

**Confidence: 80** (decompiled; the branch is read, the runtime value of the material word is not).

For an ordinary circuit draw (context kind 0 or 1, past the refraction filter), with `i = context+0xc` the light-count slot:

```text
submesh +0x14 bit 0x1 (vertex colour)      -> 0x815d1648[i]   DirectionalNovaVertex ladder
submesh +0x14 bit 0x2 (lightmapped):
    material +0x60 bit 0x1 set             -> 0x815d1664[i]   DirectionalNovaTexture{,VLn}          (#14 / #20)
    material +0x60 bit 0x1 clear           -> 0x815d1680[i]   DirectionalNovaTextureNoShadow{,VLn}  (#16 / #22)
neither                                    -> 0x815d15f4[i]   Directional ladder
```

`material` is the loaded `.rcsmaterial` resource (`mesh +0x0c`); its `+0x60` bit 0 is the bit that also picks
`ZoneDirectionalTrack` over `ZoneDirectional` in the Zone branch of the same function
([zone-environment-fallback.md](zone-environment-fallback.md), "The Track/Scene bit"), so it reads as "track surface".
The word is the mesh object's instance record's and bit 0 is a shape name containing `wohdtrack`
([quake.md](../ps3-hdfury-eu/quake.md), "Which chunks lift").

### The technique names to programs, on Moa Therma's `diffuse_normal_specular`

**Confidence: 85** (the file's `0x30`-byte record table, [ship-shadows.md](ship-shadows.md), "How a Vita `.rcsmaterial` names its
technique programs"; base `0x1620`, every fragment offset lands on a program start or `0x10` short of one). For each of the three
vertex-blend keys in the file (`0x68c22377`, `0x8d86bf26`, `0x298abea0`), the fragment programs are the same:

| Technique | Fragment | What it adds to #16 |
| --- | --- | --- |
| `DirectionalNovaTexture` | #14 | `lm.a` times the ship-shadow test (`shadowMap`, `occlusionMap`) |
| `DirectionalNovaTextureVL1/2/4/6` | #20 | the same, plus the vertex light |
| `DirectionalNovaTextureNoShadow` | #16 | nothing |
| `DirectionalNovaTextureNoShadowVL1/2/4/6` | #22 | the vertex light `pa0` before `* D^2` |
| `DirectionalNovaVertex`, `...VL*` | #12, #18 | the vertex-colour family |

So a track-bit draw runs the craft-shadow programs and a scenery draw does not, and either takes the vertex light only when the
per-draw selection keeps one or more lights. Ours draws program 40 with the craft shadow maps and the selected engine lights
already (`crates/mesh-render/shaders/shade.wesl`, the program-40 branch: `mask` carries the craft occlusion, `spu` the selected lights;
[ship-shadows.md](ship-shadows.md), [engine-light.md](engine-light.md), "The per-draw selection, wired"), so neither axis
of the permutation is missing from ours. What it means for Moa's picture is on the material page.

Omega: **checked, differs**. Omega's Moa Therma is HD's own circuit re-cooked with HD's `Diffuse_Normal_Specular` program
(the material page), which names no Nova technique; this read does not apply to it.

## `Lighting.Fog Alternate Color` has its consumer (2026-12-23, `vineta-k-2048`)

`g_fog_alternate_colour` (`0x815cbbb8`), four floats, is the `fogColour` of the track meshes named `wohdsecondaryfog`. Only
Vineta K's DLC1 settings author it non-zero. Evidence: [refraction-pass.md](refraction-pass.md), "The alternate fog".
