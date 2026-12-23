# Environment probes: how Wipeout HD loads `track.probes` and lights a hull from it

Binary: `PS3_GAME/USRDIR/EBOOT.BIN` from `hdfury-ps3-eu-dec.iso`, as
`/hdfury/EBOOT-ps3-hdfury-eu.elf` in Ghidra. The file's layout, the block format and the
measurements that decoded it are on [hd-probes.md](../../../formats/hd-probes.md); this page
is the executable's side, and what the live fragment programs do with the maps.

**Runtime-verified** on RPCS3 (Talon's Junction, Harimau and Assegai; Metropia, Feisar): the
maps a hull binds equal a blend of this file's probes to within 8-bit rounding
([hd-probes.md](../../../formats/hd-probes.md)). The function names below are static readings
(listing and decompile) and carry the scores the confidence rubric gives that.

## The names

| Address | Kind | Name | Confidence |
| --- | --- | --- | --- |
| `0x003c4d78` | function | `EnvProbes_LoadForTrack` | 82 |
| `0x003c1120` | function | `EnvProbes_ReadTables` | 85 |
| `0x003c3b30` | function | `EnvProbes_SubmitDecodeJob` | 65 |
| `0x003c4a70` | function | `EnvProbes_SubmitBlendJob` | 60 |
| `0x003c2488` | function | `EnvProbes_SampleLightColour` | 85 |
| `0x003c2598` | function | `EnvProbes_SampleLightGain` | 85 |
| `0x006d00b0` | function | `KdTree_FindNearest` | 78 |

## `EnvProbes_LoadForTrack` (`0x003c4d78`)

Called by `Pvs_LoadForTrack` (`0x003f5550`) once the `.pvs` has loaded
([visibility.md](visibility.md)). It copies the path built from `%s\%strack%s.probes`
(`0x007b3fa0`), opens it by a copy of that path first and by the original name after a
message if that fails, calls `EnvProbes_ReadTables`, and then:

- builds **eight pairs of textures** through `0x005aa3a0`, each pair a `128x64` and a
  `64x32` with the format word `0x500aae4` (the word the live units 5 and 4 carry), the pool
  of per-craft maps. Eight is `MAX_SHIPS`;
- builds the cell tree over the position table the way `Pvs_LoadForTrack` does over the
  `.pvs` cells: for every pair of entries (`count >> 1`) it forms a box (a min/max over the
  two positions) and calls `Pvs_BuildCellTree` (`0x006d1548`), twice (the body is the
  loop duplicated).

An earlier reading of this function ("`.probes` is a visibility structure that happens to
share a function with a probe pool", 75) was wrong: the structure it builds is a lookup over
the probe positions, and the file's bulk is the two image sets.

## `EnvProbes_ReadTables` (`0x003c1120`)

```text
read u32 count             -> *obj
read u32 stride            -> must be 0x10, else print an error and return 0
alloc  count * 16          -> obj+0x04    read: the position table   (f32 x y z z)
alloc  count * (128*64*3/4) = count * 6144 -> obj+0x08   (read second)
alloc  count * (64*32*3/4)  = count * 1536 -> obj+0x0c   (read FIRST)
alloc  count * 24          -> obj+0x10    read: 24 bytes a probe
alloc  count * 4           -> obj+0x14    read
alloc  count * 3           -> obj+0x18    read
```

`0x005fd5f8(w, h)` is `(w * h >> 4) * 12`, the byte size of a `w x h` image at 12 bytes per
4x4 block: `6144` for `128x64` and `1536` for `64x32`. The file order is therefore the
position table, the **64x32 irradiance images**, the **128x64 reflection images**, then the
three small arrays; the sum of the sizes closes the Talon's Junction file exactly (6,660,682
bytes), which is what pinned the layout. Confidence 85.

## The SPU wrappers (`0x003c3b30`, `0x003c4a70`)

Both build an SPU job (`0x00465138`/`0x004651c0`/`0x00465588` and submit through
`0x004688a0` on the job manager at `0x008b7780`), neither does arithmetic on the PPU:

- `0x003c3b30(w, h, src)` takes one input of `w * h * 3 / 4` bytes (`0x005fd5f8`) and one
  output of `w * h * 4`: a probe image **decoded to `RGBA8`**.
- `0x003c4a70(w, h, a, b, c, d)` takes four inputs of `w * h * 4` bytes and one output: the
  four decoded images **blended**, which is the four probes of a bilinear cell.

Their SPU programs were not read, so the block format and the weights come from the data,
not from them (confidence 60-65). Both sit in the probe class's vtable (`0x0088bec0`),
beside the table reader.

## What the hull's `IBL` programs do with the maps

Live microcode, `ps3-fp-live.py` on the draws of a Harimau rest frame
(`diffuse_with_specular_from_alpha_n`, program `0x747101`, `IBL` block 17 of the
`.rcsmaterial`; confidence 85 for the arithmetic, 90 that it is the variant the hull draws):

```text
n    = normalise(interpolated normal)
uv(d) = ( 0.25 + (d.x > 0 ? 0.5 + d.z / 4 : -d.z / 4),  0.5 - 0.5 d.y )       dual paraboloid
ibl   = tex(unit 4, uv(n))                                    64x32  paraboloidIblTex   0x872ed3bd
r     = reflect(-V, n)                                        V = normalised f[TC3], to the eye
refl  = tex(unit 5, uv(r))                                    128x64 paraboloidReflectionTex 0x9edd3243
light = 4 * ibl                         (MUL by the probe tint {4, 4, 4, 0}; .w a desaturation lerp, 0)
        + sunColour * N.L * shadow(units 2, 3) + f[TC1]      f[TC1] the SPU vertex light
out   = albedo.rgb * light
      + albedo.a * sunColour * (N.H)^300                      specular from alpha (existing)
      + 4 * refl * (albedo.a * 0.5)                           the reflection term, 0.5 = 0xab31c2b1
out   = fog(out) / 2
```

- **The probe tint `0x7480de6d` is `(4, 4, 4, 0)`** on Talon's Junction (Harimau) and on
  Metropia (Feisar, a 1,377-draw grid frame with eight craft: the two programs read,
  `0x748081` and `0x749041`, both `MUL H0.xyz, H2, {4, 4, 4, 0}` after the unit-4 fetch; 66
  programs there sample both units, two were read). It has no authored preimage; two circuits
  and two teams agree. **Not a constant**: in a Zone race the live program reads `(0.69804, 0.69804, 0.69804, 1.0)`
  (two frames of Zone mode, `hd-ship-materials.md`, "The Zone-mode hull"), and `.w` lerps the tinted probe towards its
  luma. `Scene_PrepareFrame` publishes a vec4 copied from `object+0x510` (`lvx` at `0x003ab100`, `stvx` to
  `block+0x7c40`, the table slot at `0x003ab5b0`); `(4, 4, 4, 0)` is stored at `object+0x510` at
  `0x003abb10`-`0x003abb28` when the byte at `r17` is 0. The other path (`0x003ad748`) is the Zone arm, where
  `Environment_UpdateStageBlend` writes twice the stage blend of `Track.Base Colour Highlight`, `.w` 1, at
  `0x003db260` (`(0.69804, 1.00392, 2.0, 1.0)` at `Sub Venom` on Vineta K; [zone-hull-light.md](zone-hull-light.md)).
- **The reflectivity `0.5` is material parameter `0xab31c2b1`** of the `.rcsmodel`'s material
  record (Harimau: `[0.5, 0, 0, 0]`), and the exponent `300` is `0x4232e459`; both are read
  from the material, not transcribed (`mesh::rcs::probe_lit`).
- The reflection is added **after** the albedo multiply and **before** the fog, gated by the
  livery's alpha: where the alpha says metal the hull shows the sky, which is the silver
  of the original's yellow panels.
- The unit-4 sampler's address word is `0x60730303` (gamma nibble `7`), but this project
  settled that the RSX multiplies raw bytes ([renderer.md](renderer.md), "Per-texture sRGB/`GAMMA`
  decode: settled negative") and the pixels agree: the probe enters raw, see
  [hd-ship-materials.md](../../../rendering/hd-ship-materials.md), "Finding 5".

## What the producer is not

**Corrected 2026-10-21 (`hd-one-pair-moa`): the same two names are the producer of the other map.** The engine's
`paraboloidReflectionTex` that scenery glass, water and floors read is one 512x256 target at `0xc4065380`, and it is
the circuit's `sky.gtf` resampled to a dual hemisphere map (four cold-boot reads, 0.008-0.014 rms against the cube's
raw bytes); it is written once at load, not in any frame caught, which is why the frame captures below found no draw
into it. The hull's 128x64 maps stay the `.probes` blend described here. See
[hd-track-tone.md](../../../rendering/hd-track-tone.md), "The reflection map is the sky". Confidence for the
producer's *program* stays unread (the law is fitted to the target's bytes, not read off its microcode).

`liveRsxPanXForm_CubemapToDualParaboloide_fp` and `liveRsxPanXForm_CubemapConvolve_fp` (names
in the executable) draw nothing in any frame caught: two Talon's Junction draw captures (601 and 471 draws) name
no probe address as a render target and issue no blit or transfer into one. They
read as the offline bake of the file (confidence 55). The maps change **every frame** under
thrust (distinct hashes at 17-40 ms) because the SPU blend moves with the craft, which is what
the earlier lane read as a runtime render.

## The scene light (2026-12-03, `particle-lighting`, confidence 88)

`RibbonEffects_SampleLighting` (`0x002a4280`, [rocket-trail.md](rocket-trail.md)) is the light a
rocket's ribbon and every `colour_mode` 3 particle instance take
([ship-destroy.md](ship-destroy.md), "`colour_mode` 3 is a blend toward the scene light"). Its
volume is **this file's tail**: the probe object `EnvProbes_LoadForTrack` fills, through the
global `*0x00d43cc4` (TOC slot `0x008b3060` of the function's TOC `0x008ad4d8`). The audio's
reverb sampler `0x0030b0c0` reads the same global.

**The tail, corrected.** `EnvProbes_ReadTables` stores the three small arrays at `obj+0x10`
(`24n`), `obj+0x14` (`4n`) and `obj+0x18` (`3n`), read in that order after the images. The `4n`
array is one big-endian `f32` per probe, a gain in `0..1`, and the `3n` array one `R, G, B` per
probe. Both probes of a section carry the same colour (all 28 files,
`probes_ground_truth.rs::light_records_are_gains_in_range`). [hd-probes.md](../../../formats/hd-probes.md)
had the colour as the first `3n` bytes; it is the last.

**The tree.** After the reads, `EnvProbes_LoadForTrack` builds one 32-byte element per section:
the midpoint of its pair, `(p[2k] + p[2k+1]) * 0.5` (`vaddfp` then `vmaddfp` by the splat at
`*0x008b77fc` = `0x007b1b90`, `0.5`), the section index `k` at `+0x14`, and calls
`Pvs_BuildCellTree` over them ([visibility.md](visibility.md)).

**The query, `KdTree_FindNearest` (`0x006d00b0`).** The kd-tree query `Pvs_NearestCell` also
calls. It recurses from the median element (`(lo + hi) / 2`). Its metric is the squared distance
over three lanes, `vmaddfp` then two `vsldoi`/`vaddfp` (the fourth lane never enters). It keeps a
best-`k` heap (`k = 1` here, `r8 = 1`) and descends the far side only when the plane distance
squared beats the best. The two samplers seed the best distance from `*0x8c3640 + 0x28` (module
TOC `0x008bd3c4`, slot `-0x5c08`), which reads `0x7f7fffff`, `FLT_MAX`: there is **no radius**.

**The samplers.** Both take `(obj, position, out)`, run the query on `obj+0x1c` and index with
the found element's `+0x14`:

```text
EnvProbes_SampleLightGain    0x003c2598   *out = *(f32 *)(obj+0x14 + k * 8)    the left probe's gain
EnvProbes_SampleLightColour  0x003c2488   b = obj+0x18 + k * 6                 the left probe's RGB
                                          *out = b[0] << 24 | b[1] << 16 | b[2] << 8 | 0xff
```

`k * 8` and `k * 6` are `2k * 4` and `2k * 3`: the section's left probe, `2k`.

**The law, `RibbonEffects_SampleLighting`** (TOC `0x008ad4d8`, constants at `0x008b3064` to
`0x008b3070`):

```text
s     = EnvProbes_SampleLightGain(pos)                      bl 0x006792e8 -> 0x003c2598
g     = s * 0.95 + 0.95                                     fmadds, *0x008b3064 = 0x3f733333
rgb   = EnvProbes_SampleLightColour(pos)                    bl 0x006792f8 -> 0x003c2488
v     = (R, G, B, 255) * 0x3b808081 * g * f1                 f1 = 1.0 from both callers
v     = max(min(v, 1.0), 0), lane 3 = 1.0                    0x002a43c0-0x002a43c8
L     = Colour_PackFloat4(v)                                 min 1, max 0, * 255, fctidz (truncate)
```

So `L = trunc(clamp(rgb * 0.003921569 * 0.95 * (1 + s), 0, 1) * 255)` per channel, alpha 255.
The clamp vector at `0x00ad7bc0` is filled with `1.0` by the static initialiser `0x002a3968`.

**Live check.** The five vertex colours of `WO_DAMAGE_MODERATE`'s `smoke`
([ship-destroy.md](ship-destroy.md), "Live samples of `L`") against the law on Talon's Junction:

| age | rival centre (dump's craft table) | instance, 5 back along forward | section | law `L` | live vertex |
| --- | --- | --- | --- | --- | --- |
| 0.34 s | (539.7, -21.7, -1.8) | (536.4, -22.3, -5.5) | 44 | (51, 75, 101) | (50, 74, 100) |
| 0.43 s | (545.5, -20.9, 4.7) | (542.2, -21.5, 0.9) | 45 | (37, 56, 76) | (36, 55, 75) |
| 0.51 s | (550.8, -20.3, 10.7) | (547.7, -20.9, 6.9) | 46 | (25, 45, 60) | (24, 44, 59) |
| 0.63 s | (557.9, -19.3, 18.9) | (554.9, -19.8, 15.0) | 47 | (23, 49, 67) | (22, 48, 66) |
| 0.71 s | (562.4, -18.4, 24.4) | (559.5, -18.9, 20.3) | 47 | (23, 49, 67) | (22, 48, 66) |

- **The position.** The ring dump's craft table puts the damaged rival's centre (the craft with
  shield 45) one section ahead at three of the five ages. A point 4 to 7 units back along its
  forward axis (`rows[2]`), where the engine and the smoke's locator sit, lands on the live
  section at all five; 5 is the value the test uses. The player's own position does not fit
  (0.51 s gives section 45). Not a breakpoint: the instance's `+0x130` was not read.
- **The colour.** Every channel of every sample is the law's value minus one. That step is not
  in the sample. A plain-walk particle shows it too: in the same ring dumps (the MILD and the
  MODERATE hit, `scripts/hd-particle-draws.py`), no vertex of any table-walked quad reaches `R = 255`, where the tables author
  `255`; every such vertex reads `254`. Their green and blue match no table entry either, so the
  dumps are consistent with a one-step drop in the vertex write for every HD particle but do not
  establish it: cause unread, open, not this lane's law. The tolerance was written after
  the disc-side law had been seen one off and before ours was run: **ours' light within 1 of the
  live vertex per channel**. Ours draws `L` itself, 1 above the live vertex on every channel (the
  vertex step is not modelled): inside
  the tolerance on all 15 channels.
- **Ours' anchor.** `oag_raceplay::damage_fx::anchor` puts the smoke at the `Engine Flare` locator
  plus 1.125 world units toward the nose ([particle-triggers.md](particle-triggers.md), "The
  smoke's anchor against a frame"): 2.6 (Feisar), 4.4 (Qirex) and 4.9 (Piranha) units aft of the
  centre. Aft 3.5 to 7 units hits the live section at all five ages, aft 2.5 to 3 at four (0.34 s
  lands on 45, `(37, 56, 76)`, 14 to 24 darker than live), aft 2 at three. The rival's team is not in
  the dump, and whether its craft table is the same frame as the particle update is unread (2.2
  units a frame at this speed), so this cannot tell ours' anchor from the original's. It weakly
  favours the anchor sitting further aft than Feisar's, which is the open Z sign in
  `damage_fx` taken the other way. Not decided here.
- **No section fits by chance.** The four section colours run `44 -> 47` in step with the rival's
  travel at about 12 units per section. The next section, 48, is `(28, 63, 88)`, which no
  sample shows.

Score: 88. The static read of every step, two independent call sites of the tree query
(`Pvs_NearestCell` and the samplers) and five live colours at the positions the capture gives.
It is short of 90 because the instance position is inferred from the craft table, not read at
`+0x130`, and because the kd-tree's tie order is not reproduced (ties are measure-zero).

**Read recipe for the open position** (raises it to 90+): RPCS3, breakpoint at `0x002821d4`
in `Psys_BuildUpdateContext` with `--rival-shield 60`, then read `r28`'s instance `+0x130` and
`ctx+0xb04` together.

**Wired.** `oag_vex::probes::Probes::scene_lights` precomputes `L` per section;
`oag_raceplay`'s view relights its `psys::Stage` from it after every advance
(`RaceView::advance_stage`), and `oag_fx::psys::Stage::relight` hands each lit instance the
light at its anchor. Ours samples per update at the instance's position, as the original does;
the white `oag_fx::psys::LIGHT` stays only on a race with no `.probes`. Pinned by
`probes_ground_truth.rs::the_scene_light_reproduces_the_live_damage_smoke` (the five samples
above), `probes::tests`, `psys::colour::tests::relight_*` and
`raceplay tests::damage_fx::the_moderate_smoke_is_drawn_in_the_scene_light_at_the_craft`.
HD's mode-3 effects: `WO_CANNON_SPARKS`, `WO_DAMAGE_MODERATE`, `WO_DEBRIS_SPARKS`,
`WO_MINE_EXPLO`, `WO_ROCKET_EXPLO`, `WO_ROCKET_EXPLO_TRACK`, `WO_ROCKET_FLARE`,
`WO_SHIP_DEATH_DAMAGE_PLUME`, `WO_SHIP_EXPLOSION` (`psys_ground_truth.rs` prints them). Every one
plays on the view's shared stage. The rocket's ribbon (`oag_fx::rocket_smoke`), the other
consumer of the same sample, takes it at the rocket on every push (`oag_raceplay::rocket_smoke`,
2026-12-03, `rocket-smoke-light`; `raceplay tests::rocket_smoke_light`, and the disc test
`hd_rocket_smoke_ground_truth::a_volley_lays_three_ribbons_that_age_out_after_the_rockets_in_the_scene_light`); paired in
[particle-fill.md](../../../rendering/particle-fill.md), "The ribbon's colour is the scene light".

**Lineage.** 2048: **checked, differs**. Its CPU emitter update has no light term and walks
the table forward; a job twin that does sample a light is not shown to run
([particle-colour.md](../vita-2048-eu-v104/particle-colour.md)). Its
`.probes` is another layout (1,112- and 88-byte records, [hd-probes.md](../../../formats/hd-probes.md),
"Cross-title"). Omega: **checked, differs**. Its emitter update has only the plain walk (75), and
it ships no `.probes` at all.
