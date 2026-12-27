# `.rcsmaterial`: not one shader, a container of variants

**1,632 files, 104 MiB, and the thing that decides what a surface's *second*
texture is for.** A `.rcsmodel` material record names two `.gtf` paths - one at
`+0x58` and one at `+0x78` - and [rcsmodel.md](rcsmodel.md) has carried "one
slot, at least four uses: a normal map, an emissive map, a coverage mask and a
lightmap" since the record was read. This page is the first reading of the file
that decides which.

Read 2026-08-18 with [`scripts/ps3-sho.py`](../../scripts/ps3-sho.py), which is
where every number here comes from:

```sh
scripts/ps3-sho.py material data/images/hdfury-ps3-eu-dec.iso \
    /data/environments/talons_junction/materials/track_surface.rcsmaterial
scripts/ps3-sho.py materials data/images/hdfury-ps3-eu-dec.iso talons_junction
```

## The container

```text
+0x00  u32  variant count
+0x04  u32  offset of the variant table
+0x08  u32  offset of a table of word offsets into it
```

The variant table is **0x40 bytes per record**, and `count * 0x40` lands exactly
on the third word's table on the files measured. A record holds two hash-shaped
words, two small counts, and then `(offset, length)` pairs that point at `SHO`
blocks inside the same file.

**Confidence 70 on the container and 85 on what it implies.** The record's
fields are not all read - what the two leading hashes select is open - but the
count, the stride and the fact that a variant names its own programs are all
checked: `etched_glass_tech.rcsmaterial` declares 70 variants and carries 84
framed `SHO` blocks, 20 of them fragment programs.

## Why "one slot, four uses" could not be read before

**A material is twenty fragment programs, and they disagree about which texture
unit a sampler sits at.** `track_surface`'s twenty put `DiffuseTexture` at unit
0 twelve times and `NormalTexture` there four times; at unit 1 they put
`NormalTexture` nine times, `lightmap` three and `shadowMapTex` once.

So a single sampler table names roles but does not, on its own, say which role
belongs to slot 1 of *this* draw - that needs the variant the draw selects, and
**what selects a variant is unread**. A majority vote across variants is a vote,
not a reading, and this page does not dress one up as an answer.

## The sampler names, by preimage

The `SHO` sampler record is `(name hash, texture unit)` and the hash is
`~crc32` - see
[renderer.md](../ghidra/functions/ps3-hdfury-eu/renderer.md#the-name-hash-is-crc-32).
Sweeping candidates against the 125 distinct sampler hashes on the disc named
**38**:

| Group | Names |
| --- | --- |
| Slots by number | `Texture1` `Texture2` `Texture3` |
| Diffuse | `DiffuseTexture` `DiffuseTexture1` `diffuseTexture` `diffuseTexture1` `diffuseTexture2` `Diffuse` `diffuse` |
| Surface maps | `NormalTexture` `NormalTexture2` `NormalMap` `Normal` `SpecularTexture` `SpecMap` `Spec` |
| Light | **`lightmap`** `shadowMapTex` `EmissiveTexture` `Emissive` `emissive` `ReflectionMap` `EnvMap` `EnvMap1` |
| Coverage | `Alpha` `AlphaMask` `AlphaTexture` `BlendTexture` |
| Other | `Ramp` `RampTexture` `Noise` `Clouds` `Dirt` `Colour` `Colour1` `smokeTexture` `smokeTexture1` |

A name that lands on a 32-bit hash is a preimage rather than a resemblance, and
each also agrees in shape: every one of these carries a texture unit and no
constant register, which is what a sampler record is.

**`lightmap` is `0x37b5db58`, 1,669 uses**, and it is the one this project acts
on - see below.

## The lightmap is identified, and nothing else in the second slot is

Four independent signals agree, and the fourth has **no exceptions**:

1. The path sits under the circuit's own `lmaps/` directory.
2. The file name ends `-lmap.gtf`.
3. The material's shader names a sampler `lightmap`.
4. **Every chunk whose second texture is one of those declares a `lightmapUV`
   vertex attribute** - 76 of 76 on Talon's Junction, 128 of 128 on
   `amphiseum`, and **zero** chunks anywhere with an `lmaps/` second texture and
   no `lightmapUV`. The attribute name is the `.rcsmodel` vertex declaration's
   own, read separately and long before this page - see
   [rcsmodel.md](rcsmodel.md#the-names-and-they-are-mayas).

Signal 4 is the discriminator: it is a correspondence between two files that
were decoded independently, and a wrong reading of either would break it.

**What is *done* with a lightmap is an assumption and is stated as one.**
Multiplying it into the diffuse is the conventional reading and this project
applies it; nothing here reads the microcode that would confirm the operation,
and the load report says so per race.

### How much of the disc it covers

**3,584 chunks over 12 circuits, and 217 distinct atlases.** Not evenly, which
is why one circuit is not a measurement:

| Circuit | Lightmapped chunks | | Circuit | Lightmapped chunks |
| --- | ---: | --- | --- | ---: |
| `12_sol_2` | 638 | | `10_sebenco_climb` | 294 |
| `05_ubermall` | 501 | | `15_anulpha_pass` | 290 |
| `01_vineta_k` | 462 | | `04_chenghou_project` | 227 |
| `02_track` | 348 | | `03_track` | 208 |
| `tech_de_ra` | 311 | | `amphiseum` | 128 |
| `modesto_heights` | 101 | | **`talons_junction`** | **76** |

The four Zone circuits author **none**, and Talon's Junction - the circuit
`oag_hd::race::DEFAULTS` boots - has the fewest of any that do. On it the
change is 1,028 pixels of 1,175,040 at the starting grid; on `12_sol_2` it is
**35,693**, and the difference is visible as shading on the overhead structures
rather than flat grey. Measuring on the default circuit alone would have read
as "the feature does nothing".

**The other three uses stay unwired.** An emissive map, a normal map and a
coverage mask all need the variant selection above, and
`mageffect08_floor` is the case that shows why guessing would be wrong: its
second texture is `mag_emiss_talons.gtf`, which reads as emissive, while the
majority sampler at unit 1 across its twenty fragment programs is `Normal`.

## What this explains about the picture

**A surface can be painted with a gradient because a gradient is genuinely its
first texture.** `etched_glass_tech` names
`dds/dc_iridescent_gradient.gtf` - **512x16**, a ramp - at `+0x58` and
`dds/glass_etched_tech.gtf` - 1024x512, the etched pattern - at `+0x78`. Six
chunks and 4,208 triangles of Talon's Junction's glass walkways are painted
with the ramp, correctly decoded and correctly bound, because the pattern is in
the slot nothing samples. `mageffectloop` is the same pair the other way round.

So "the glass draws a gradient" is not a colour bug, a wrong texture or a
swizzle: it is the second slot, and closing it needs the variant selection.

**Read further 2026-08-24**: the variant selection is closed now, and it says
this material's picture is not in the second slot either - it is on a **third**
sampler unit that a `.rcsmodel` material has no room to name. See "Talon's
Junction's missing floor is a glass floor, and its coverage is the disc's own"
below, which also measures what those six chunks actually cover.

## What selects a variant: the key is read (2026-08-20)

**A variant is keyed by the two leading hashes of its own record, and both are
`~crc32` of a string the executable builds.**

    variant = the record whose ([0], [1]) == (hash(vertex class), hash(feature permutation))

`[0]` is the **vertex-processing class**. Four exist disc-wide and all four
preimage to NUL-terminated strings in `EBOOT.elf` at `0x7a3560`:

| Hash | Class | Variants | Materials |
| --- | --- | ---: | ---: |
| `0x7893d2ec` | `Static` | 17,333 | 631 |
| `0xd29c9ee2` | `StaticQuake` | 7,797 | 171 (381 disc-wide; drawn by `GpuVertex::quake`, [quake.md](../ghidra/functions/ps3-hdfury-eu/quake.md)) |
| `0xdd70bfd5` | `RigidBody` | 4,389 | 153 |
| `0xa9edfe7e` | `StaticUncompressed` | 1 | 1 |

Those four counts are `DATA00`'s; the disc-wide figures are in the note below.

`[1]` is the **feature permutation**, and its name is the concatenation of the
enabled feature tokens in one fixed order. The tokens are the twenty
NUL-terminated strings at `0x7a3460` -

```text
ShadowToAlpha HalfBright Sun ShadowMap FalseLight ZoneMode ZoneTrans
NoAlbedo SVC1 SVC0 IBL Ambient IleVertex IleLightmap
Spot0 Spot1 Spot2 Spot3 ZAlphaOnly AmbientShadow
```

- plus `SunOcclusionLightmap` and `SunOcclusionVertex` at `0x7a3588`.

**Confidence 96.** Every one of the **143 distinct `[1]` values across all
29,520 variants of the 693 materials in `DATA00.PSARC`** is reproduced exactly
by `~crc32` of such a concatenation - 100 %, no exceptions. (`DATA00` is where
that sweep ran; the whole disc carries **1,632 materials and 76,358 variants**
across seven archives, and `oag_rcs::rcsmaterial`'s ground-truth tests
confirm every *structural* claim at that larger scale - no class outside the
four, no repeated key in any file, no program offset carrying two different
content hashes. The per-class census disc-wide is `Static` 43,370,
`StaticQuake` 19,257, `RigidBody` 13,724, `StaticUncompressed` 7.) 143 independent 32-bit preimages is not
a resemblance. Three further checks make it self-consistent rather than lucky:
the pairwise token-precedence graph over all 143 names is **acyclic** (19
tokens, 86 edges), so one canonical order exists; the executable ships a built
name as a literal at `0x7a17d0` - `HalfBrightAmbientSunSpot0SVC0`, which is
variant #5 of `track_surface.rcsmaterial`; and `(h0, h1)` is unique within every
file, **29,520 of 29,520**, so the pair is a key and not a filter.

**`0x868f8229` is `SpuVertexColours`**, which closes the question
[renderer.md](../ghidra/functions/ps3-hdfury-eu/renderer.md) leaves open under
"The vertex-light constants are read": that attribute is a stream the SPU
writes, not one a `.rcsmodel` carries, which is why none declares it. `SVC0` -
what the disc's static geometry uses - means "no such stream".

### Which half the chunk decides

Confidence 75, deliberately lower: this is a correlation measured over the
assets plus a string table, and **no code that computes the key has been read**.
Counts are exact over all 29,520 variants.

| Implication | Holds | Exceptions |
| --- | ---: | --- |
| `IleLightmap` -> a `lightmapUV` attribute | 5,796 / 5,796 | none |
| `IleVertex` -> the colour set `0x1aaf7631` | 4,464 / 4,464 | none |
| `SVC1` -> `SpuVertexColours` | 13,026 / 13,026 | none |
| `ShadowToAlpha` -> the `shadowMapTex` sampler | 6,672 / 6,672 | none |
| `IleLightmap` -> a `lightmap` sampler | 5,548 / 5,796 | **248, unexplained** |

The converses hold with **named** rather than residual exceptions: a
`lightmapUV` without `IleLightmap` occurs on exactly 360 variants and every one
is the standalone permutation `SunOcclusionLightmap`; the colour set without
`IleVertex` on exactly 360, every one `SunOcclusionVertex`. The 248 residue is
12 emissive/billboard materials carrying a lightmapped permutation whose shader
never samples one.

So the **chunk-determined** axes are the ones the model file already answers -
`lightmapUV` -> `IleLightmap`, colour set -> `IleVertex`, neither -> `Ambient`,
and `SVC0` for anything the SPU does not write. The **frame-determined** axes
are `HalfBright` vs `ShadowToAlpha`, `Sun`, `ShadowMap`, `Spot0..3`,
`ZoneMode`/`ZoneTrans`, `IBL`, `NoAlbedo`, `FalseLight` and the four standalone
names.

**Two hypotheses are refuted, not merely unproven.** `track_surface` variants
**#7, #17 and #27** declare the identical attribute set
`{position, normal, tangent, Uv1, lightmapUV}` and differ only by
`ZoneMode`/`ZoneTrans`, so **no function of a chunk's declaration** - exact set,
best subset, or an attribute-input-mask compare - can pick a unique variant. Nor
is the key in the asset: `track.rcsmodel` contains none of the candidate hashes.

### The record, re-framed

```text
+0x00  u32  variant count        +0x04  u32  offset of the variant table
+0x08  u32  offset of a pointer-relocation list      +0x0c  u32  0
```

Each record is `0x40` bytes of sixteen big-endian `u32` (the last record's
trailing zeros are elided, so `tab2 == tab + count * 0x40 - 0x10` on 693/693):

```text
[0]  hash of the vertex class     [1]  hash of the feature permutation
[2]  vertex-side binding count    [3]  fragment-side binding count
[4]  vertex `SHO` offset          [5]  fragment `SHO` offset
[6]  its size                     [7]  its size
[8]  vertex program content hash  [9]  fragment program content hash
[10] u16 (slot, reg) table        [11] pointer into the file's name list
```

`[8]` is constant across every set of variants sharing a `[4]` (25,040 of
25,040) and `[9]` likewise across `[5]` (10,276 of 10,276) - they are content
hashes, which is why variants share blocks. `[11]` advances by exactly
`4 * ([2] + [3])` between records on 29,520 of 29,520, and `[10]`'s table holds
`2 * ([2] + [3])` u16 entries on 29,520 of 29,520, with `reg >= 0x8000` meaning
texture unit `reg & 0xff`. The table at `+0x08` is a **relocation list**, not an
index: a count followed by that many word offsets whose contents are file
offsets - on `track_surface`, `2 + 70 * 4` entries, the header's two pointers
plus each record's `+0x10, +0x14, +0x28, +0x2c`.

### One slot, one variant

**Every chunk sharing a material slot needs the same variant.** Measured over
all 123 `.rcsmodel` of `DATA00.PSARC` and the 3,566 material slots they use:
**zero** slots serve chunks whose chunk-determined keys differ.

That is an architectural fact rather than a curiosity. The chunk-to-material
map is many-to-one, so a slot *could* have had to be two things at once, and
`oag-render` binds one texture bind group per material slot rather than per
draw. Because it never does, a per-material variant selector can ride in that
bind group; if it ever did, the selector would have to move to the draw call.
`a_material_slot_never_needs_two_different_variants` holds the line.

### The permutation word is read, and so is the lit race pass (2026-08-20)

**The key's second half is a twelve-bit word of fields**, not one bit per
token, and `0x003f0ff8` is the whole accessor:

```text
3f0ff8: slwi 3,3,2 ; lwz 9,-21696(2) -> 0x00d3e220 ; lwzx 3,9,3 ; blr
```

so the permutation hash is literally `table[word]`. `0x003f1028` is the startup
loop that fills that table: it runs a mask from **0 to 4095**
(`cmpdi 7,28,4096` at `0x3f11d0`), builds each name, hashes it (`bl 0x5a2090`
then `not 3,3`) and stores it. The loop's own bit tests give the layout:

| Bits | Meaning |
| --- | --- |
| 0 | `Sun` |
| 1-2 | `Ambient` / `IleVertex` / `IleLightmap` / `IBL` |
| 3-4 | `Spot0` / `Spot1` / `Spot2` / `Spot3` |
| 5 | set `ShadowToAlpha`, clear `HalfBright` |
| 6 | `ShadowMap` |
| 7 | `FalseLight` |
| 8 | `ZoneMode` |
| 9 | `ZoneTrans` |
| 10 | `NoAlbedo` |
| 11 | set `SVC1`, clear `SVC0` |

`ZAlphaOnly`, `AmbientShadow`, `SunOcclusionLightmap` and `SunOcclusionVertex`
are **not in this word**: `0x003f1300` hashes each standalone into
`0x00d3e220 + 0x4a20`, past the `0x4000` bytes the table occupies.

**The concatenation order is now read too**, from the append sequence at
`0x3f111c`-`0x3f11bc`, and it agrees with the order derived a round earlier
from a precedence graph over the 143 names. Two derivations sharing no method
agreeing on one order is worth more than either alone.

**What an ordinary lit race pass sets: `Sun`, and nothing else it decides.**
The word is `1` - `HalfBright` and `SVC0` are the clear sides of bits 5 and 11
and `Spot0` is field zero - which names `HalfBrightAmbientSunSpot0SVC0`, the
one permutation the executable ships as a *string literal* rather than
building. Add the chunk half on top: `| 0b100` lightmapped, `| 0b010`
vertex-coloured. Confidence 95: `Job RenderTrackWithLights_zWriters`
(`0x408fa8`) and `_blended` (`0x4074e0`), reached through slot 3 of each job's
vtable, never write bits 5, 6 or 7; `ShadowToAlpha` belongs to the shadow
compositing pass (`li 9,32` at `0x405d48`) and `ShadowMap` only to the model
and ship path (`li 6,64` at `0x3ea58c`) - which is why no shipped variant pairs
`ShadowMap` with an `Ile*` token.

Checked against the disc: sweeping all 4096 words gives **4096 distinct
hashes, no collisions**, and of the **143** distinct permutation values across
every material, **138 come from the word and 5 from the standalone names,
leaving none unmatched** (`every_shipped_permutation_is_one_this_reading_can_build`).

**What that sweep does and does not prove.** It is *invariant under any
permutation of which bit means what*: if `name_for'(v) = name_for(pi(v))` for a
bijection `pi` on 0..4095, the generated name set - and so the hash set - is
unchanged. So the sweep is decisive about the **token vocabulary**, the **field
structure** (two two-bit selectors rather than four independent bits) and the
**concatenation order**, and contributes **nothing** about numeric bit
positions. Those rest on the loop's own bit tests and on four independent
agreements from the pass code, which is why the layout is recorded at
confidence **93** while the vocabulary and order sit at 97. And even at 97 it is
a *sufficiency* check: it proves every shipped name is generated, not that no
other generator would also generate them.

The practical consequence is that `LIT_RACE_PASS = 1` is a **code reading**, not
a disc measurement. A permuted layout would still reproduce all 143 names while
putting the lit race pass at a different word.

> **A retracted reading.** An earlier round of this page described a "pointer
> table" of 21 one-bit tokens at vaddr `0x8b7f08`. **There is no such table.**
> Those 24 consecutive words are a slice of the **TOC** at base `0x8bd3c4` -
> the token strings sit together in `.rodata` because they were declared
> together, so their TOC entries sit together too. The entry immediately before
> them points at `0x00d3e220` itself, and two entries after them are `time` and
> `viewProj`. The "empty string at bit 3" was the empty string the loop's
> *clear* chain loads for every optional token. A selector built on that order
> would have picked the wrong variant every time, and it shipped in
> `oag_rcs::rcsmaterial` for one commit before this read caught it.

### The frame's pass order

Thirteen job names in order at vaddr `0x7b1008`, with the run function of each
reached through slot 3 of its vtable:

```text
PrecomputeTrackFrameData | Preprocess Visibility Fence | RenderBillBoards
RenderModelShadowMaps | RenderSpotShadowMaps | RenderTrackReflect
RenderTrackRefract | RenderTrackWithLights_zWriters (0x408fa8)
RenderModelShadowsOnTrack (0x4053e0) | RenderModelAmbientShadowsOnTrack
RenderTrackWithLights_blended (0x4074e0) | RenderShips (0x6cdfc0: 0x3f0950 then 0x3ea368)
ClearTrackVisibilityFlags
```

Addresses quoted elsewhere as `0x7a1008`/`0x7a3460` are **file offsets**; load
addresses are `+0x10000`.

### The header declares its inputs - and does not name a lighting family

A `SHO` block's header carries its parameter and sampler tables, so what a
program is *fed* reads without decoding an instruction:
`oag_rcs::rcsmaterial::Declared` parses them, and the three tables abutting
exactly is its framing check.

**Splitting the lighting families on that was tried and does not work.**
Classifying each drawn chunk of Talon's Junction by its *resolved* variant's
fragment declaration - samples `lightmap` / takes `constantAmbientColour` /
neither - gives 322, 144 and **447**, and that third bucket is not a family.
Alongside the billboards and scanline screens it holds `track_wall` (22
chunks), `glasstest` (33), `simplefogdiffuse` (31) and `diffusewithalphachannel`
(29), which are ordinary lit surfaces.

The reason is structural: **a surface lit only by the interpolated per-vertex
term declares neither of those two, because both of its light sources are
interpolators rather than uniforms**, and an interpolator is not in the
declaration table. Telling a lit surface from an emissive one is the question
of whether `f[TC1]` reaches the albedo multiply, which is an instruction-level
fact. Treating the bucket as unlit would have drawn the track walls at full
albedo.

So `Declared` ships with `samples_lightmap` and `takes_constant_ambient`, which
are facts, and deliberately **no** `lighting()`, which would invite a caller to
believe the header can answer a question it cannot.

Note also that this per-*variant* reading is a different measurement from the
per-*material* taxonomy in the session reports: 322 prelit here against 535
there, because a material may declare a lightmap in some variants and not in
the one an ordinary lit pass binds. The 322 sits beside the 327 chunks that
declare a `lightmapUV`, which is the consistency check.

### The fragment microcode decodes in Rust (2026-08-20)

`oag_rcs::rcsmaterial::fragment` ports the decoder from
[`scripts/ps3-microcode.py`](../../scripts/ps3-microcode.py), which stays the
reference: that script established the container facts empirically, by scoring
every candidate ordering, and this reimplements the reading rather than
re-deriving it.

Three container facts it rests on, none guessable from the bytes:

- **A fragment dword is stored with its 16-bit halves swapped** - a word is
  `(u16 at +2) << 16 | (u16 at +0)`. Read as a plain big-endian `u32` the
  stream decodes to garbage.
- **An instruction whose source selects an inline constant is followed by that
  constant's 16 bytes**, so the stream advances 32 rather than 16 there.
- The code's byte length is at the program sub-header's `+0x00`, its offset at
  `+0x10`.

**Checked against the reference rather than only against itself.** On
`DATA00.PSARC`'s 693 materials the two agree on **10,276 of 10,276** fragment
blocks reaching a clean `END` at exactly their declared length, and on **330**
instructions carrying opcode `0x3e`. Diffing three real blocks instruction by
instruction - `track_surface` #7 and #9, and `detonator_ship_rich_iridescent`
#2 - gives identical opcode and destination sequences, differing only where the
reference prints its `op3B`/`op3D` placeholders and this leaves them unnamed.

Across all seven archives: **37,461 of 37,461 blocks clean, 1,920,588
instructions** (`every_fragment_program_on_the_disc_decodes_to_a_clean_end`).
That check is sharper than it looks - a wrong stride, a mis-detected inline
constant or a wrong end bit desynchronises the stream within a few
instructions, and the block then runs past its declared length instead of
stopping on an `END`.

**Exactly three opcodes in shipped code are outside nouveau's table**: `0x3b`
(86,664 uses), `0x3d` (28,634) and `0x3e` (1,155). They stay **unnamed** here
rather than guessed - `renderer.md` reads `0x3b`/`0x3d` as normalise/rsq
helpers from their position in the stream, which is a reading of a use rather
than of an opcode. A fourth appearing would mean the corpus grew or the stride
is wrong somewhere, and the test says so.

**A fourth, `0x3c`, is in Mesa's own `nvfx_shader.h`** - `LIT_EX2_NV40` -
confirmed against the primary source 2026-09-03, and now named in
`fragment.rs`. It occurs **zero** times in shipped code (checked disc-wide,
`crates/render/examples/hd_litex2_census.rs`), so it changes nothing here;
worth recording only because "exactly three opcodes outside nouveau's table"
and "a name this project has not yet ported" are different claims, and this
was briefly the latter for an opcode that was never the former. See
`renderer.md`'s "Ships have no Lambert diffuse either" for a second `op3B`
usage shape found while tracing the specular exponent's disputed values,
and why it does not move `op3B`/`NRM` past the same confidence-70 line this
page's own account of it already sits at.

**`0x3b` and `0x3d` cross that line 2026-09-25, off a different primary
source than `0x3c`'s.** Absent from Mesa's `nvfx_shader.h` as recorded above,
both are present in RPCS3's own `rpcs3/Emu/RSX/Program/Assembler/FPOpcodes.h`
(GPLv2, independently reverse-engineered against real hardware and shipping
games): `RSX_FP_OPCODE_DIVSQ = 0x3B` ("Divide by Square Root", `a / sqrt(b)`)
and `RSX_FP_OPCODE_FENCT = 0x3D` ("Fence T?" - RPCS3's own hedge on the exact
meaning). Both were checked disc-wide with a new census
(`crates/render/examples/hd_op3b_op3d_census.rs`, all seven archives, 1,632
`.rcsmaterial` files, 76,358 fragment blocks - the same corpus size
`rcsmaterial_ground_truth.rs` already establishes):

- **`0x3d`: 59,256 uses, every single one writing destination register 63** -
  the 6-bit destination field's all-ones value, and, independently checked by
  hand on a sample, with `nvfx_shader.h`'s own `NV40_FP_OP_OUT_NONE` bit (bit
  30 of the instruction's first dword) set. Zero counterexamples across the
  full sweep - an exact, disc-wide structural invariant, not a sampled rate.
  Whatever `0x3d`'s precise hardware semantics, it writes no real destination
  on this disc, which is what "fence" would predict and what a real
  arithmetic contributor to a shading result would not do. **Confidence 90**
  on "no data effect"; the rubric's top structural band, held just below
  "Established" because nothing here traces an actual synchronisation effect
  on real hardware or in RPCS3 itself, whose own name for the opcode is
  hedged.
- **`0x3b`: 183,623 uses, splitting into exactly the two shapes `renderer.md`'s
  "op3B" section already found irreconcilable under a dedicated-`NRM`
  reading** - `DP3(v, v) -> d; op3B(v, d)` (105,800 uses, different source
  registers - `v * rsqrt(d)`, i.e. normalize) and `op3B(x, x)` (38,284 uses,
  identical source register both operands, no preceding self-`DP3` - `x /
  sqrt(x) = sqrt(x)`, the standard single-instruction square-root idiom on
  hardware with no native `SQRT`). A generic two-operand `DIVSQ(a, b) = a /
  sqrt(b)` produces both from one formula; a dedicated `NRM` cannot produce
  the second at all, which is exactly the contradiction that kept `op3B`
  below the rename line. The remaining 39,539 uses take an `Input` or
  `Constant` operand rather than two plain registers - additional argument
  variety a generic arithmetic primitive is expected to have, not a
  counter-example to the shape above. **Confidence 84**: matches the primary
  source unhedged and is structurally uniform disc-wide across both shapes,
  capped below the 85+ band because nothing traces an actual computed value
  against a known-correct oracle (no live GPU trace).

Named in `fragment.rs` and `scripts/ps3-microcode.py`'s `FP_OPS`.
`docs/rendering/pads.md`'s "Wiring attempted and stopped" thread was blocked
on exactly this naming for its pad-glow specular scalar (which, traced by
hand, turns out to use only `0x3b`/`DIVSQ`, never `0x3d`) - see that page for
what this clears.

(Re-read 2026-10-12: that scalar is EXP2 fog, `docs/rendering/pads.md`
"Wired, 2026-10-05"; the naming of `0x3b` is unaffected.)

**`0x3e` is `FENCB`, named the same day off the same header**:
`RSX_FP_OPCODE_FENCB = 0x3E` ("Fence B?", hedged by RPCS3 like `FENCT`). The
same census, extended to it, finds **3,115 of 3,115** uses writing destination
register 63, the invariant `FENCT` rests on, with no counterexample. The raw
`SHO\x08` walk in `every_fragment_program_on_the_disc_decodes_to_a_clean_end`
counts 1,155 of them because it reaches fewer blocks (37,461 against the
census's 76,358 variant programs). **Confidence 90** on "writes no real
destination", for the same reasons as `FENCT`. **No opcode in shipped HD code
is unnamed any more**, and that test now asserts it.

**The rest of RPCS3's table is named too, off that header alone**: `0x2b`
`BEM`, `0x2c` `PKG`, `0x2d` `UPG`, `0x33` `TEXBEM`, `0x34` `TXPBEM`, `0x35`
`BEMLUM`, `0x37` `TIMESWTEX`, `0x38` `DP2`, `0x39` `NRM`. None occurs in
shipped HD code, so nothing here corroborates them and nothing depends on
them; they carry no confidence score, and their operand counts stay at the
reference decoder's default of two. `0x39` being RPCS3's `NRM` is one more
reason `0x3b` never was. `0x30` and `0x32` are in neither header and stay
unnamed.

### What the microcode does and does not settle

With the decoder there, the natural next question is whether a surface takes
the scene's light or is emissive - which the header could not answer. It has a
dataflow answer and **the dataflow does not settle it either**.

`Program::output_lit_by` is a forward taint over the register file, per
channel, with **taint blocked at a texture lookup**: a sampled value depends on
the texture's contents, not on the magnitude of the coordinate that addressed
it, so blocking there turns "did this interpolator reach the picture" into "was
it *combined* into it". That primitive is right, and checked against two blocks
read by hand - `track_surface` #8 and #9 both report `TC1`, their per-vertex
light, and **not** `TC4`, their albedo coordinate
(`the_lighting_dataflow_agrees_with_the_blocks_read_by_hand`).

**As a lit-versus-emissive classifier it still fails.** Taking "the output is
combined with some interpolator other than `FOGC`" over Talon's Junction's
drawn chunks gives 745 lit, 168 unlit - and the split is wrong at both ends.
`cf_billboard1` (53 chunks) and `scanlinebillboard` (49) come out **lit**,
because a billboard is modulated by an interpolated term too - a scroll or a
fade - which is not scene light. `track_wall` splits 11 lit against 22 unlit.

The reason is the same one that defeated the header, one level down: **which
interpolator carries scene light is a per-material fact**, not a property of
the program's shape. It is `f[TC1]` on `track_surface` and `f[TC0]` on
`bluemetal`, and no generic rule over the instruction stream distinguishes a
light term from any other interpolated modulation.

So two general rules have now been tried and rejected on evidence. What is left
is per-material work: read a material, name what each of its interpolators
carries, and record it - the way `track_surface` and
`detonator_ship_rich_iridescent` already are in
[renderer.md](../ghidra/functions/ps3-hdfury-eu/renderer.md). The decoder makes
that reading cheap; it does not make it automatic.

### Still open

- **The frame-determined half.** A renderer can pick the chunk-determined axes
  today; it cannot yet know which of `HalfBright`/`ShadowToAlpha`, `Sun`,
  `ShadowMap`, `Spot0..3` or the Zone pair an ordinary race pass sets. The
  anchor is surfaced: the `Job Render*` strings at `0x7a1048`-`0x7a1168`
  (`Job RenderTrackWithLights_zWriters`, `Job RenderModelShadowsOnTrack`,
  `Job RenderShips`, `Job RenderSpotShadowMaps`, ...). Reading which flags each
  job sets is what turns the 75 above into a read.
- **`StaticUncompressed` rests on seven occurrences disc-wide** (one in
  `DATA00`) plus its preimage, and is weaker than the other three classes.
- The 248 `IleLightmap`-without-a-`lightmap`-sampler variants.

## The cloud plate paints a solid sheet, and the microcode says why (2026-08-20)

**This is what a frame comparison read as "a solid wall is missing from Talon's
Junction".** It is not missing. A two-triangle cloud quad is painting an opaque
bright sheet in front of it.

Found by an **ID render** - every draw call tinted by its chunk index, the
resolve passed straight through with no exposure or gamma, and the pixels read
back. The huge white expanse filling the left of a start-line frame decodes to
chunks 182, 183 and 184, all `talons_junction/materials/clouds.rcsmaterial`,
2 to 60 triangles each. Dropping just those chunks restores the roadway's lane
markings and the trackside structures behind them, so nothing there was ever
unaddressed, unplaced or culled - it was covered.

**Why it paints solid.** `oag_render`'s PS3 path takes a blended surface's
coverage from its first texture's alpha channel. `clouds_new.gtf`'s alpha is
**255 everywhere** (measured per channel: `r`/`g`/`b` 156..255 mean 219,
`a` 255..255), so `SRC_ALPHA`/`ONE_MINUS_SRC_ALPHA` is a no-op and the quad
replaces what is behind it with a bright grey plate.

**What the disc actually does**, from the material's own fragment microcode
(`scripts/ps3-microcode.py fp-file clouds.rcsmaterial`; blocks #2 and #3 agree,
and #3 is the full lit-and-fogged one):

```text
@0x1f  TEX H4.xyz, R3.zwzz unit1     ; cloud mask.gtf -> RGB
@0x2e  TEX H3.x,   f[TC4].zwzz unit0 ; clouds_new.gtf -> one channel only
@0x30  MAD H2.xyz, H5, H4, H2        ; the mask is the COLOUR
@0x34  ADD H0.xyz, R0, H2
@0x35  MOV H0.w,   H3.xxxx END       ; the ALPHA is unit 0's .x
```

So the roles are **the opposite of the slot names**: unit 0 - the sampler named
`diffuse` (`0x515e298e`, per [renderer.md](../ghidra/functions/ps3-hdfury-eu/renderer.md))
carrying `clouds_new.gtf` - contributes **only its red channel, as alpha**, and
never its RGB; unit 1, `cloud mask.gtf`, is what supplies colour. The channel
statistics corroborate the direction: the "mask" is the one with a silhouette
in it (0..255, mean 58, **60 % of texels under 32**) while the "diffuse" is a
flat bright plate with no silhouette at all (156..255). A reader that assumes
"first texture is the picture, its alpha is the coverage" gets both halves
wrong on this material.

**Two consequences worth carrying.**

1. **A see-through material whose first texture has uniform alpha is a
   contradiction, and it is measurable.** Six of Talon's Junction's 21
   see-through materials looked to be in that state - `clouds`,
   `tunnel_fx_glass`, `dc_lightcone`, `etched_glass_tech`, `emissive_bloom` and
   `mageffectloop` - each apparently asking for a blend whose only alpha source
   is 1.0, and every one of them painting an opaque sheet.

   **Corrected 2026-08-24, and the count is no longer six.** That reading took
   the *alpha channel* of each first texture; the microcode takes a channel of
   its own choosing. `etched_glass_tech`'s output alpha is
   `dc_iridescent_gradient.gtf`'s **red** - `0..214`, mean ~33, half of it under
   8 - a real varying signal and the opposite of uniform, and it is now read
   that way (`slots::alpha_channel(0)`). See "Talon's Junction's missing floor
   is a glass floor" below, where that is measured end to end. `clouds` stays on
   the list with its reason changed rather than removed: its alpha is also unit
   0's red, and *that channel* is uniformly bright (`156..255`, 0 % under 128),
   so the sheet is authored. The remaining four have not been re-measured
   channel by channel, so the honest count today is **one confirmed authored
   (`clouds`), one refuted (`etched_glass_tech`), four unmeasured** - and the
   ratchet is that recount, not the original six. **One of the four is fixed as
   of 2026-08-24**: `dc_lightcone` takes its colour from its second texture
   now, off the sampler-hash reading below, and its cones draw as gradients
   rather than noise.
2. **This is the sixth role for the second slot**, after normal map, emissive
   map, coverage mask, lightmap and the glass family's facing ramp below - and
   the first one read end to end out of the microcode rather than inferred
   from a file name. It is also the one that most changes the picture.

**Implemented 2026-08-21, and one half of the prescription below did not land
as scoped.** `rcsmaterial::fragment::Program::output_texels` is the
classifier this section called buildable: a swizzle-aware forward taint
(`fragment.rs`'s doc comment) that answers, per output lane, which texture
unit and channel reaches it - honouring swizzles (the difference this section
is named for) and keeping `H`/`R` register files apart, both measured against
this same `clouds.rcsmaterial` block. `mesh::rcs::skin::roles` turns a
positive trace into `mesh::slots` bits per material (`ALBEDO_FROM_SECOND`,
`ALPHA_FROM_SECOND`, packed with the already-shipped `SECOND_IS_LIGHTMAP`),
carried per vertex and decoded in `mesh.wgsl`'s `fs_main`. Verified visually:
Talon's Junction's cloud plate now draws as a translucent wisp with the
roadway and trackside structures visible through it, where it used to paint
the opaque sheet described above; a sanity sweep of Wipeout Pulse and three
further HD circuits (Vineta K, Sol 2, Talon's Junction) at one tick each
showed no corruption from the change.

**Superseded on 2026-12-25** ("What shows through the glass floors"): the mask
is read on a second coordinate set. The 2026-08-20 wiring sampled it at the first
texture's own coordinate instead, which `mesh.wgsl` states plainly as an
approximation, not a reading: the cloud plate's own program builds both
units' coordinates from the same interpolator and a chunk in this role
declares no second coordinate set to use instead, but a material that tiles
its two textures at different scales would come out wrong under this rule -
visibly mismatched rather than misplaced, and not yet measured on any such
material. Only a *positive* trace is acted on, **per lane, independently for
colour and alpha** - a colour merge that comes out `Texel::Mixed` leaves the
albedo at the first texture untouched even when the alpha lane traces
cleanly. Checked directly on the glass family below: both
`glass_texture_customr`'s and `etched_glass_tech`'s colour merges come out
`Mixed` (unsurprising - their combine is the unresolved `DP3_SAT`/Fresnel
chain that section describes), so neither gets `ALBEDO_FROM_SECOND`; but
`etched_glass_tech`'s alpha traces to unit 0 channel 0, which *does* move its
alpha channel off the `slots::DEFAULT` assumption of channel 3 - a real
reading, not a guess, and not the glass family's "not solved" combine, which
is about colour. Normal map, emissive map and coverage mask - three of the
five other roles this slot plays - are still not selected by anything.

## The glass family's second slot: traced, not solved (2026-08-20)

**Why Talon's Junction's reflective glass and its crowd-filled tunnel tubes
render flat instead of tinted and populated.** Prompted by a side-by-side
against a real RPCS3 capture, which is a stronger prompt than a code-read
alone: the annotated frame showed the tube's glass as plain grey where the
reference shows green-tinted glass with a crowd visible through it.

**The second texture is real and unloaded, for four glass materials measured
this way.** `oag_rcs::rcsmodel::Material::second_texture` is populated on
`glass_texture_customr` (`j_tower_glass_r.gtf`), `etched_glass_tech`
(`glass_etched_tech.gtf`, matching "What this explains about the picture"
above), `tunnel_fx_glass` (`tunnel_fx_diffuse.gtf`) and `ds_booth_glass` (a
real `-lmap.gtf`, so `Material::lightmap()` does return it there). Only the
lightmap case is ever loaded: `mesh/rcs/skin.rs::skin` calls
`Material::lightmap()`, which answers `None` for all four **unless** the path
matches the `lmaps/`+`-lmap.gtf` pattern - so `j_tower_glass_r.gtf`,
`glass_etched_tech.gtf` and `tunnel_fx_diffuse.gtf` are never even read off
the disc today, let alone bound.

**The resolved variant - not a majority vote across all twenty - names the
sampler that wants it.** Using the same `Class::Static` /
`LIT_RACE_PASS`-keyed resolution `skin.rs::variants` already does, then
reading that one fragment block's own declaration
(`rcsmaterial::Declared::parse` at the resolved `Variant::fragment.offset`):
`glass_texture_customr`'s and `etched_glass_tech`'s resolved variants both
declare `unit 0 = 0x3bdc0403` (`Texture1`, the first `.gtf`) and
`unit 1 = 0x9edd3243` - unnamed, and the same hash `ds_booth_glass`'s
resolved variant declares at unit 2 alongside its lightmap at unit 1. So the
second slot's consumer is real and it is not the lightmap: this is the fifth
distinct role recorded for this slot family, after normal map, emissive map,
coverage mask and lightmap.

**The fragment program samples it through a computed coordinate, not a raw
vertex UV - traced instruction by instruction on `glass_texture_customr`'s
resolved block (`scripts/ps3-microcode.py fp-file`, block 5 at `0x2db0`).**
Unit 0 samples `f[TC5].zw` directly - an ordinary vertex UV, confirmed against
the paired vertex program (`vp-file`, same block index), which writes
`o[TC5].zw = v[2].xxxy` straight from an attribute. Unit 1 samples a register
built over roughly ten instructions from a saturated dot product
(`DP3_SAT R0.y, R3, R0.yzww`) and several `MAD`/`ADD` remaps, ending
`ADD R3.x, R0.wwww, {0.25, ...}` immediately before the `TEX ... unit1`. That
shape - a scalar coordinate built from a clamped dot product, offset by a
constant - is what a Fresnel-style facing term feeding a lookup looks like,
not what a diffuse UV does, and it would make `0x9edd3243` a real, if
unnamed, candidate for the `FacingRamp` input already listed as absent in
`HANDOVER.md`'s per-material row.

**What broke that read, and what a closer look found instead: `c[206]` is not
an engine input at all - it is a static zero, baked into the file, dead in
the combine.** `o[TC1].xyz` and `o[TC2].xyz` - both operands the fragment
block's early `DP3` chain reads - are written `MOV o[TCn].xyz, c[206].xxxx`,
which first read as a scene-wide uniform (a camera-relative direction, say)
the material declares nowhere. It is not one. `Rsx_UploadVertexConstants`
(`0x005c176c`, confidence 88, already named in
[renderer.md](../ghidra/functions/ps3-hdfury-eu/renderer.md)) is the same raw
constant-patch mechanism that page already established for HD's vertex-light
RGBE decode - a sliding, undeclared register carrying a literal baked at
export time, not a per-frame value. Read the same way here (validated first
against that page's own `c[464] = (255, 128, 0, 2)` / `c[463] = (1, 0, 0, 0)`
before trusting it on glass): `const[462]` (`c[206]` under the `+256` rule)
is `(0.0, 0.0, 0.0, 0.0)`, in both `glass_texture_customr`'s and
`etched_glass_tech`'s resolved blocks. And it is not merely inert: `f[TC2]` is
read a second time at `@0x21 MOV R1.xyz, f[TC2]`, overwriting `R1` with that
same zero, and `R1` is never written again before
`@0x50 ADD H0.xyz, R1, H0 END` - the block's own last instruction adds this
zero directly into the final colour. Confidence 90 on "dead", checked by
exhaustive register-flow tracing rather than by pattern alone.

**The `DP3_SAT` Fresnel-shaped term is real, on different and better-attested
operands.** `o[TC3].xyz = v[1].xyzx` is a genuine per-vertex attribute (the
world normal). The chain's other side, traced through `R1`'s `.w`-lane
assembly (`f[TC0].w`, `f[TC1].w`, `f[TC2].w`), resolves to camera position
minus world position - a real, per-vertex **view vector**, using `c[209]`
(camera position, already pinned in renderer.md's ship reading) rather than
`c[206]`. Confidence 70 on this reattribution: mechanical register tracing,
not the pattern-matching the original "Fresnel-shaped" read was.

**A finding that changes what the term even is: the patched light direction
and colour feed the coordinate build too, not only the classic `N.L` and
diffuse multiply.** Decoded the `patch fslot` to `const@slot` mapping this
page and renderer.md's "sun is real" section both left unresolved - a `u32`
entry count and offset table inside the block's own sub-header, each entry a
`u16` count of `u16` code-slot indices a parameter patches - and validated it
first against `diffuse_with_specular_from_alpha`'s already-published const
slots (`0x9`, `0x13`) before trusting it on glass. On
`glass_texture_customr`'s block: `directionalLight0DirectionWorldSpace`
patches **both** the expected `N.L`-shaped slot **and** the coordinate-build
`ADD` at `@0x13`; `directionalLight0Colour` patches **both** the Lambert
multiply **and** two slots deep in the final combine (`@0x44`, `@0x48`). A
worked numeric example (a head-on normal, view and light direction) saturates
the term to `1.0` rather than the low value a grazing-angle Fresnel term
should give there - a signal this is not a plain view-facing Fresnel lookup
but something closer to "brighten where both lit and facing", gated by the
same sun-occlusion mask the diffuse path already uses. Confidence ~55 on the
coordinate build as a whole: internally consistent and now traced on real
operands, but resting on one unconfirmed opcode (`op3B`, very likely `NRM` -
a G70 instruction one generation past the NV30/NV40 headers this project's
disassembler is built from, and already glossed as "normalize" in renderer.md's
own prose without the opcode table agreeing - see renderer.md for the
reasoning). `op3D`, seen only in `etched_glass_tech`, has no hypothesis at
all.

**One formula does not cover the family.** `etched_glass_tech`'s resolved
block diverges from `glass_texture_customr`'s in code, not only in patched
constants: a third sampler unit (`0x94b2b285`, plausibly the etched detail
layer its own name implies), two parameters neither shares, `op3D` where
`glass_texture_customr` has none, and a different ending - a separate alpha
write from the diffuse sample, against `glass_texture_customr`'s single
`ADD ... END` with alpha left untouched since the diffuse `TEX`. Both share
the "`c[206]` dead, twice over" finding independently; neither shares the
other's combine logic. The same caveat renderer.md's sun-diffuse reading
already carries for `track_surface`'s minority applies here at the level of
the whole glass family, not one exception inside it.

**Not the first time this shape has turned up.** `renderer.md`'s "Ships have
no Lambert diffuse either" reads `detonator_ship_rich_iridescent` carrying "a
view-driven colour dodge and burn... and an environment lookup on a third
sampler, neither of which is a light term and neither of which `oag-render`
implements" - stated flatly, deliberately, "and nothing here fakes it". The
glass family's second slot reads as the same category of gap on different
materials, not a new one, which is why it stays unfaked here too: **loading**
`second_texture` is now real (`mesh/rcs/skin.rs::skin`, 2026-08-20 -
`Report::second_texture_loaded`, 252 of Talon's Junction's materials), but
**wiring** it into the shader on a ~55-confidence combine, per material,
would still be inventing the picture more than reading it. Loaded and
unbound is the honest middle state between "not read at all" and "guessed
at".

**What would close it, and what probably would not.** More static reading is
not expected to move the last ~15-20 points of confidence efficiently: the
gap is one unconfirmed opcode feeding a coordinate whose exact curve this
page cannot verify without either an RPCS3 register-state watch at the
`TEX ... unit1` call, or another disc material that uses `op3B`/`op3D` in a
more decomposable context than glass's does. Two things below that ceiling
are worth doing regardless of whether the formula ever closes: the
`patch fslot` to `const@slot` decoder is a durable technique - it should be
promoted out of this page's evidence trail and into
[renderer.md](../ghidra/functions/ps3-hdfury-eu/renderer.md) itself, which
already has (see above); and per-material work on the glass family, should it
become worth wiring, has to be scoped like the sun-diffuse reading already
is - `glass_texture_customr` and `etched_glass_tech` are two materials, not
one reading.

## Talon's Junction's missing floor is a glass floor, and its coverage is the disc's own (2026-08-24)

**The report was "the floor is missing where the autopilot banks through the
loop; the frame shows the cloud plate's mottled grey instead of a road".** It
is neither missing geometry nor the cloud plate. The surface the craft rides on
at that point is `etched_glass_tech.rcsmaterial`, and it is drawn as an
iridescent stripe over a transparent gap because that is what the material's own
arithmetic asks for. Three separate candidates were measured out first, each
with the harness this change ships (`mesh::rcs::isolate`).

**Repro**, and every number below is from it:

```sh
cargo build --release -p oag-game
target/release/oag-game --race data/images/hdfury-ps3-eu-dec.iso \
    --autopilot --team feisar_c1 --ticks 295 --screenshot /tmp/t295.png
```

### What it is not

1. **Not the cloud plate.** `clouds_new.gtf`'s **red channel alone** - the
   channel the plate's own microcode writes to output alpha, and the one the
   combined `r`/`g`/`b` figure above does not answer for - is `156..255`, mean
   `218.6`, **0 % of texels under 128**
   (`crates/render/examples/hd_channel_stats.rs`). There is no silhouette in it,
   so the near-opaque wisp this renderer draws is the disc's numbers read
   correctly and there is no decode bug between
   `mesh::rcs::skin::roles` and `mesh.wgsl` to find. Confidence **90**.
2. **Not something the cloud plate hides.** `OAG_SKIP_MATERIAL=clouds` at that
   tick leaves the region blown-out white rather than a road - unlike the
   "cloud plate paints a solid sheet" case above, where dropping the plate
   restored lane markings. That white is the **sky cube's own haze below the
   horizon**: `OAG_ONLY_MATERIAL=__nothing__` renders exactly it, pixel for
   pixel, with no track in the frame at all. Confidence **95**.
3. **Not an over-bright road.** `OAG_OPAQUE_ONLY=1` - every chunk whose material
   asks for a blend dropped - shows **no opaque floor at all** under the craft
   at that pose. Nothing solid is being covered. Confidence **95**.

### What it is

Nearest draw call to the craft at tick 295 (`[327.2, -42.0, -158.2]`), measured
**point-to-triangle** rather than by nearest vertex, which on a long sparsely
tessellated ribbon reads very differently
(`OAG_NEAREST=1`):

| distance | list | texture |
| --- | --- | --- |
| **3.35** | blended | `dds/dc_iridescent_gradient.gtf` (642 tri) |
| 11.74 | opaque | `dds/track/ds_floor_cs.gtf`, `tunnel_fx_diffuse.gtf` |
| 24.05 | opaque | `dds/track/ds_wall_cs.gtf` |

The race's own telemetry puts the craft `3.28` above its ground on that tick, so
the `3.35` chunk is the surface it is riding. Its material is Talon's Junction
slot 417, `materials/etched_glass_tech.rcsmaterial`, blending
`SrcAlpha`/`OneMinusSrcAlpha` - so an alpha of zero is a **vanished floor**, not
an additive highlight that correctly contributes nothing.

**The coverage is authored, traced end to end.** The lit-race key resolves this
material to fragment block #7 at `0x5ef0`
(`scripts/ps3-microcode.py fp-file etched_glass_tech.rcsmaterial 7`):

```text
@0x19  TEX H2.xyz, -R2.wwww   unit2   ; sampler 0x94b2b285 - the base colour
@0x2b  TEX H6.x,   f[TC5].zwzz unit0  ; sampler 0x3bdc0403 = Texture1
@0x2c  ADD H4.xyz, H6.xxxx, H4        ; unit 0's red is added to the colour
@0x2f  TEX H7.xyz, R2.zwzz    unit1   ; sampler 0x9edd3243, a computed coord
@0x3d  MAD H4.xyz, H5, H4.wwww, H4    ; unit 1's tint, weighted by H6.x
@0x42  MOV H0.w,   H6.xxxx  END       ; the ALPHA is unit 0's red
```

Every step of that reaches this renderer intact:

- `Texture1` is `Material::texture`, so unit 0 **is** `dc_iridescent_gradient.gtf`.
- `f[TC5].zw` is `v[2].xy`, and the paired vertex program declares attribute
  `0x427214fc` at slot 2. The chunk's own vertex declaration names exactly four
  attributes - `position`, `normal`, **`Uv1` (`0x427214fc`)**, and the RGBE
  colour set - and `VertexDecl::diffuse_texcoord` picks `Uv1`. So `in.texcoord`
  in `mesh.wgsl` is the program's own coordinate, not an approximation.
- `roles()` reads the alpha lane as unit 0 channel 0 and packs
  `slots::alpha_channel(0)`; that is what the `MOV H0.w, H6.xxxx` says.

So the coverage this renderer computes is the material's own texture, at the
material's own coordinate, through the material's own channel. Sampled that way
across all six of the circuit's `etched_glass_tech` draws:

```text
alpha channel 0: 0..214 mean ~33, ~51 % of vertices under 8, ~80 % under 64
u -3.58..5.66   v 0.13..1.00   on a 512x16 texture
```

`dc_iridescent_gradient.gtf` is a **512x16 hue ramp** - rainbow across the left
~55 %, black across the right ~45 % - and the chunk's `u` tiles it about five
times along its length. The floor therefore paints as iridescent bands with
fully transparent gaps between them, which is what a top-down capture of just
those six chunks shows.

Two caveats on that histogram, because it is easy to over-read. It samples the
ramp **at each vertex's own UV**, so it is a per-vertex sample of a tiling ramp
and not an area-weighted coverage figure; what makes the conclusion an area
claim is the capture above, where the bands and the gaps between them are
visible directly. And the `v` span is immaterial - the ramp is constant down
its 16 rows.

**A reference capture arrived the same day and refutes the conclusion this
paragraph used to draw.** Everything measured above stands; what does not is
the inference that our frame is therefore about right. A capture of the
original at Talon's Junction's glass floor (`data/reference/hd-talons-glass/`,
supplied 2026-08-24 - `data/` is gitignored, so the file is not in the
repository and this is its only record) shows the drivable surface as a
**continuous, patterned, translucent sheet**: a fine square grid with white
boundary lines and chamfered hexagonal-mesh inset panels, laid in the plane of
the floor and following its perspective, with the city visible through it. That
pattern is `dds/glass_etched_tech.gtf` - the material's own **second** texture,
1024x512, and no other material on the circuit names it. Our frame at the same
kind of place is a thin iridescent sliver over empty sky
(`--pose 76.9,-46,148` with `OAG_ONLY_MATERIAL=etched_glass_tech`, against a
craft-to-surface distance of **1.19** units). So the picture is wrong, not
merely uncoloured, and "the coverage is authored" is **not** established.

**And the refutation lands on the microcode reading, not on the arithmetic.**
Every one of this material's **30 variants** declares `Texture1`
(`0x3bdc0403`) at unit 0, and across all 20 distinct fragment blocks the only
sampler ever read at a plain surface coordinate is that unit 0 - the 512x16
ramp. Unit 1 (`0x9edd3243`) is read at a reflection-vector coordinate
(`R2.zw`, built from `N`, `V` and `N*(V.N)` over ten instructions), unit 2
(`0x94b2b285`) at a scalar facing term, and the rest are projected screen-space
lookups. **No variant of this material can paint a grid at the surface's own
UV**, yet the original plainly does. Something in this project's chain from
"the model names two `.gtf`" to "the shader samples unit N" is wrong, and the
next section is where to look: the model record binds `glass_etched_tech.gtf`
to sampler `lightmap`, which no variant of this material declares at all.

The block survey below stands as recorded and is still the first thing to
re-check if the variant key is the wrong link: this material ships **twenty**
fragment blocks and they do not all end the same way.

| final alpha write | blocks |
| --- | --- |
| from a `TEX ... unit0` result, as #7 does | 0, 1, 2, 5, 6, 7, 10, 11, 12, 15, 16, 17 |
| `1 - TXP(f[TC0], 0x730df9ee)` - a **projected**, screen-space lookup | 8, 9, 13, 14, 18, 19 |
| the constant `1.0` | 3, 4 |

So "this floor's alpha comes from a texture" is a property of the row the
lit-race key resolves to, not of the material - `variants()`'s own doc calls
the pass half of that key "a single reading of an ordinary lit race". The six
`1 - TXP` rows are a poor candidate for the row we should have picked instead:
`0x730df9ee` is sampled through a projected screen coordinate on all six, which
is a depth-fade or refraction buffer the engine supplies rather than anything
an ordinary opaque race pass has. **And swapping rows would not fix the
picture anyway**, which is the useful part of having surveyed all twenty: not
one of them samples a second texture at a surface UV, so no choice of variant
produces the grid the reference shows. The wrong link is upstream of variant
selection.

**The colour is wrong too, and the reference says by how much.** The base
colour in the resolved block is `TEX H2.xyz, -R2.wwww unit2` - sampler
`0x94b2b285`, which no texture is bound to, because a `.rcsmodel` material
names two `.gtf` and this program samples three units. `roles()` correctly
leaves `ALBEDO_FROM_SECOND` clear (the colour merge is `Mixed`), so the albedo
falls back to unit 0 - the **lookup ramp**, not a picture. The original paints
`glass_etched_tech.gtf` there instead. Nothing here fakes that; see "The glass
family's second slot: traced, not solved" above, which reached the same
conclusion for the same family from the other direction.

**The reference gap this section originally recorded is closed**, and closing
it is what produced the refutation above: a capture of the original at this
circuit's glass floor arrived on 2026-08-24 and sits at
`data/reference/hd-talons-glass/talons-glass-floor.png`. `data/` is gitignored -
no game content may be committed, see [legal](../overview/legal.md) - so that
path is a note about a working copy, not a file a fresh checkout has. What it
shows is described above; anyone reproducing this needs their own capture of
the same place.

### The isolation harness this shipped

`mesh::rcs::isolate` is the technique the cloud-plate section used, kept rather
than rebuilt each time. Three environment variables, all off by default, all
matching a material's own path **or either `.gtf` path it names**, and all
counted in `Report::isolated` so a mutilated frame says so in the loader report:

| variable | effect |
| --- | --- |
| `OAG_SKIP_MATERIAL=clouds,glass` | drop the chunks that match |
| `OAG_ONLY_MATERIAL=track_surface` | keep only the chunks that match |
| `OAG_OPAQUE_ONLY=1` | drop every chunk the material asks to be blended |
| `OAG_TINT_MATERIALS=1` | paint every material a flat colour keyed by its slot |

**`OAG_TINT_MATERIALS` is the cheap half of an ID render**, added 2026-08-24
after the question "*what* is this pixel" came up three times and was answered
three times by guesswork. It replaces each material's picture with a 1x1 solid
colour from a golden-ratio walk round the hue wheel and draws the geometry
unlit, so the palette entry reaches the frame as itself and one sampled pixel
decodes to a material ordinal. It needs no pipeline of its own - the texture is
simply substituted - which is why it exists at all where a per-draw-call tint
would have been a pass, a shader entry point and a bind group. It found the
structure behind Talon's Junction's floating platforms in one frame:
`(79, 162, 235)` decodes to slot 441, `uv_anim_diffuse_alpha` /
`air_traffic_test_a_atoc.gtf`, the circuit's largest material at 66 chunks -
drawn, and so pale in an ordinary frame that it reads as sky.

Matching the texture and not only the material is what makes it usable on a
circuit: Talon's Junction names `track_surface.rcsmaterial` in fifteen slots
with a different `.gtf` in each, and the texture is the only thing that tells
those slots apart.

## A texture slot names its sampler, and the slot's ordinal is not its unit (2026-08-24)

**Found while asking why `etched_glass_tech`'s unit 1 and unit 2 are bound to
nothing, and it is bigger than that material.** Each `.gtf` path in a
`.rcsmodel` material record is followed eight bytes later by a **sampler name
hash**, and that hash - not the slot's position - is what a resolved shader
variant maps to a texture unit.

```text
material +0x58  u32  file offset of a .gtf path      +0x60  u32  its sampler hash
material +0x78  u32  a second .gtf path              +0x80  u32  its sampler hash
```

Read on `oag_rcs::rcsmodel::Material::texture_sampler` and
`second_texture_sampler`. Three things make it a sampler hash rather than a word
that happens to be there:

1. The values are the sampler-name preimages this page already recovered:
   `Texture1` (`0x3bdc0403`), `diffuse` (`0x515e298e`), `lightmap`
   (`0x37b5db58`).
2. **8,021 of the disc's 13,933 populated slots carry a hash the material's own
   lit-race variant declares as a sampler**, with a unit
   (`crates/render/examples/hd_sampler_bind.rs`, all 28 circuit models).
3. **Only 776 of those 8,021 - 9.7 % - land on the slot's own ordinal.** The
   first texture reaches unit 1 in 4,751 cases, unit 2 in 471, unit 3 in 36 and
   unit 4 in 24; the second texture reaches unit 2 in 1,685.

Talon's Junction's `track_surface` is the clearest single case: its first
texture (`ds_floor_cs.gtf`) carries `0x739a786e`, which its resolved variant
declares at **unit 1**, and its second (`ds_floor_n_rh.gtf`) carries `lightmap`,
declared at **unit 2**. Neither is where "first texture is unit 0, second is
unit 1" - the rule `mesh/rcs/skin.rs` and `mesh.wgsl` are both built on - would
put them.

**Confidence 80, and the counter-example is why it is not higher.** The cloud
plate's second slot carries `lightmap` too, its resolved variant declares no
`lightmap` sampler at all, and its microcode plainly samples `cloud mask.gtf` at
unit 1 - so either the record's word is authoring-time metadata a shipped
variant can override, or the variant resolution is matching the wrong row for
that material. 5,912 slots disc-wide fall in the same "declared by no sampler of
that variant" bucket, which is too many to wave through.

**One consequence lands on a claim this project already acts on.** "The
lightmap is identified" above rests on four signals, the third being that the
*material* declares a `lightmap` sampler. This word would sharpen that from the
material to the **slot**: it says which texture binds to it. The two do not
agree today - Talon's Junction carries `lightmap` in **151** second slots
against the **85** materials whose second texture is one of its
`lmaps/*-lmap.gtf`, and `etched_glass_tech`'s `glass_etched_tech.gtf` is one of
the extra 66. Signal 4's "no exceptions" is untouched (it pairs the `lmaps/`
path with the `lightmapUV` attribute, and neither is this word), but a
slot-level signal 3 would change answers, so it is named here rather than
folded in quietly.

### Corrected hours later: the hash belongs to a different path, and there is no "second slot" at all

**The pairing was off by one entry, and that single mistake is most of this
page's confusion.** A material record's texture information is not two
hardcoded slots at `+0x58` and `+0x78`. It is the material's own **input
table** - the one `oag_rcs::rcsmodel::material::parameters` has walked
since the flame's numbers were read - whose entries are `0x20` apart and shaped

```text
+0x00  u32  sampler or parameter name hash
+0x04  u32  kind: 0x8001 for a sampler, 0 for a parameter
+0x18  u32  the .gtf path (a sampler) or the value (a parameter)
```

So the hash sitting eight bytes *after* a path belongs to the **next** entry.
Pairing them that way put every texture on its neighbour's sampler.

**Three things settle the correct pairing, independently.**

1. **A normal-map decode.** Read correctly, `track_surface`'s
   `ds_floor_cs.gtf` binds `0x11cb4f74` at unit 0 and `ds_floor_n_rh.gtf`
   binds `0x739a786e` at unit 1 - and that variant's `TEX R4.xyz, R0 unit1`
   is followed twice by `MAD R4.w, R4.yyyy, {2,-1}`, which is a tangent-space
   normal unpack. The other pairing puts the *diffuse* through that decode.
2. **The reference frame.** `etched_glass_tech`'s `glass_etched_tech.gtf`
   binds `Texture1` at unit 0, sampled at `f[TC5].zw` - an ordinary vertex UV -
   so the etched grid paints in the plane of the floor, exactly as the capture
   shows, and `dc_iridescent_gradient.gtf` binds `0x94b2b285` at unit 2,
   sampled at the scalar `-R2.w`, which is what a 512x16 iridescence ramp is
   for. Talon's Junction's glass floor draws from this change.
3. **The cloud plate stops being an inversion.** `clouds_new.gtf` binds
   `0xfd669142` at unit 1 and supplies the colour; `cloud mask.gtf` binds
   `diffuse` at unit 0 and supplies the alpha from its red - `0..255`, mean
   58, 60 % of texels under 32, a real silhouette. **"The roles are the
   opposite of the slot names" above is therefore wrong**, and wrong for a
   reason worth keeping: it was a correct microcode trace laid over an
   off-by-one pairing. The mask is the mask and the diffuse is the diffuse.

### And there is no fixed number of texture slots

**Talon's Junction's 442 materials carry 1,291 sampler entries** - 1 material
with one, 181 with two, 150 with three, 74 with four, 35 with five, and
`tunnel_fx_glass` with **seven**. `Material::texture` and `second_texture` are
entries 0 and 1 of that table and nothing more; everything past them was
invisible to this project.

That retires "one slot, at least four uses" outright. The roles are not
overloaded - they are **separate entries whose hashes name them**, and
`tunnel_fx_glass` reads in order:

| hash | `.gtf` | role |
| --- | --- | --- |
| `0xeedee991` | `tunnel_fx_alpha.gtf` | coverage |
| `0x11cb4f74` | `tunnel_fx_diffuse.gtf` | diffuse |
| `0xfa79b1cd` | `tunnel_fx_emissive.gtf` | emissive |
| `0x173fbce2` | `lightstrip_emissive.gtf` | a second emissive |
| `0x20c3e476` | `tunnel_fx_spec.gtf` | specular |
| `0x994bbcf1` | `tunnel_fx_facingramp.gtf` | the facing ramp |
| `0x37b5db58` | (none supplied) | `lightmap` |

`0x20c3e476` lands on a `*_spec.gtf` on all 63 of its uses and `0x994bbcf1`
/ `0x35281c78` on a `*facing*ramp*.gtf` - so the **`FacingRamp` input
`HANDOVER.md` lists as absent is named, supplied and sitting in the file**,
and the lightmap is *declared* by 118 of the circuit's materials rather than
inferred from an `lmaps/` path on 85 of them.

**`oag_rcs::rcsmodel::material::samplers` reads the whole list now**;
`oag-render` still binds the first two, so the third onwards is read and not
drawn. Which of them a shader wants is no longer a guess - it is the hash,
against the resolved variant's own declaration.

### The renderer binds by role now, not by entry position - and the census says what that is worth

`mesh::rcs::skin::picks` chooses **which** of a material's sampler entries each
of this renderer's two bindings comes from: the entry whose declared sampler
the program's colour lane reaches, and the entry its alpha lane reaches.
Entries 0 and 1 remain the answer where nothing resolves, and a lightmapped
material keeps entry 1 regardless - the lightmap is the one role of that
binding this project has identified, and an alpha trace must not displace it.

**Measured before it was built, and the number is small on purpose to state**
(`crates/render/examples/hd_role_census.rs`, Talon's Junction's 302 drawn
materials): the colour lane never resolves past entry 0, and the alpha lane
resolves past entry 1 on **nine** materials. Everything else lands on an entry
this renderer already bound, or does not resolve at all. So this is plumbing:
it removes "first and second slot" as a concept from the renderer and makes
every later role reachable, and it is **not** what would change a frame.

**What would change a frame is the roles this shader does not implement**, and
they are all named and supplied in the same table: the specular map
(`0x20c3e476`, a `*_spec.gtf` on all 63 of its uses), the emissives, and the
facing ramp (`0x994bbcf1` / `0x35281c78`, always a `*facing*ramp*.gtf`). Each
needs its operation read out of the microcode before anything binds it - the
rule this project keeps: a role with no recovered shading stays unwired rather
than guessed.

**The clearest of those is Talon's Junction's glass floor, and its coordinate
is already traced.** `etched_glass_tech`'s `dc_iridescent_gradient.gtf` binds
`0x94b2b285` at unit 2, and block #7 samples it at a **scalar**:

```text
@0x01  op3B R2.xyz, f[TC3], R0     ; normalize(normal)
@0x11  op3B R1.xyz, R1, R0.wwww    ; normalize(view)
@0x12  DP3  R2.w, -R1, R2          ; dot(-V, N)
@0x19  TEX  H2.xyz, -R2.wwww unit2 ; sampled at dot(V, N)
```

So the iridescence is a **view-angle sheen**, not a light projected onto the
floor and not a pattern painted into it - which is what a 512x16 hue ramp is
for. This renderer still binds that ramp as the albedo and samples it at the
surface's own UV, so it reads as fixed bands welded to the road instead of a
sheen that slides with the camera. That is the next thing to fix here, and
unlike the rest of the family its combine is already traced.

### The lightmap is bound wherever it sits, not only when it is entry 1 (2026-08-24)

**A third of Talon's Junction's baked lighting was in a slot nothing looked
at.** `Material::lightmap` reads a path pattern - `lmaps/` and `-lmap.gtf` -
on the **second** entry alone, which was the only entry this project could see
when it was written. The file says it outright, and says it anywhere: the
`lightmap` sampler (`0x37b5db58`, a recovered preimage) is named by **275** of
the circuit's 442 materials, and this renderer bound the atlas for **85**.

`Material::lightmap_entry` finds it by hash, `skin::picks` gives it the second
binding wherever it sits, and `roles` keys `SECOND_IS_LIGHTMAP` off the same
answer. Talon's Junction goes 85 -> 275 lightmapped materials, amphiseum to
359, `12_sol_2` to 309.

**What it does to a frame, measured rather than asserted**, on the glass-floor
pose: 1.1 % of pixels move; the fraction clipped to white falls **22.65 % ->
21.57 %** and the fraction crushed to near-black rises **16.52 % -> 17.12 %**.
Both directions are the reading working - the prelit term adds light where the
atlas is bright, and `mask = baked.a * in.sun_mask` now takes the sun away
where the atlas says shadow, on 190 materials that previously kept full sun
because nothing was bound. Against a reference capture of the same circuit
(17.4 % clipped, 7.1 % dark) the clipped end moves toward the original and the
dark end away from it, which is the tone gap this page records elsewhere and
not this change's to close.

**It does not explain the black walls.** `track_wall` - 22 chunks, and the
single largest dark area of that frame at 12,363 sampled pixels of mean
luminance **12/255** - names a `lightmap` entry with **no path**, so nothing
changes for it. Its own texture is an ordinary mid-grey (`ds_wall_cs.gtf`,
channel means 89/99/112, 27 % of texels under 32), so the darkness is in the
lighting and not the art. That is open, and it is the largest single thing
between this renderer and the reference frame: the walls flanking the track
read as flat black silhouettes where the original has grey concrete, which is
what a report of "big structures missing" looks like from the player's seat.

### Three sampler roles identified by what they bind, and the glass floor stops painting a ramp

**A hash with no preimage can still be identified, by the files it binds
across the disc.** Sweeping every HD circuit's materials and reading each
bound `.gtf`'s own dimensions
(`crates/render/examples/hd_sampler_bind.rs`, `OAG_RAMPS=1`):

| Hash | Uses | Binds | Reading | Confidence |
| --- | ---: | --- | --- | ---: |
| `0x739a786e` | 20 | `ds_floor_n_rh`, `ds_pit_box_n`, `ds_wall_n` - nothing else | **normal map** | 88 |
| `0x20c3e476` | 64 | `blue_metal_spec`, `tunnel_fx_spec`, `tunnel_fx_lights_spec`, `tunnel_02_posts` | **specular map** | 85 |
| `0x35281c78` | 37 | `blue_metal_facing_ramp.gtf`, and nothing else | **facing ramp** | 88 |
| `0x994bbcf1` | 27 | `blue_metal_facing_ramp.gtf`, `tunnel_fx_facingramp.gtf` | **facing ramp** | 88 |
| `0x94b2b285` | 1 | `dc_iridescent_gradient.gtf` | **facing ramp** | 85 |
| `0x11cb4f74` | 94 | 16 ordinary art files | diffuse | 80 |

**Every** use of the three facing-ramp hashes binds a texture 32 texels or
less in one dimension, which is what a lookup addressed by a scalar looks
like and what a picture addressed by a UV does not. `0x739a786e` never binds
anything but a `*_n*.gtf`, which is the same fact the pairing correction above
rests on, reached from the other side. So **the `FacingRamp` input
`HANDOVER.md` lists as absent is named, supplied and countable**, and so are
the normal and specular maps.

**Acted on, narrowly.** `mesh::rcs::skin::NOT_A_PICTURE` lists those hashes
plus `lightmap`, and [`picks`] uses it for one thing only: where a material's
colour lane does not resolve, the albedo fallback takes the first entry that
is *not* one of these rather than entry 0 blindly. On `etched_glass_tech`
entry 0 **is** the iridescence ramp, so Talon's Junction's glass floor was
painting a 512x16 hue ramp at the road's own UV - the rainbow bands welded to
the surface. It now binds `glass_etched_tech.gtf`, the etched grid, and the
floor matches the reference capture: grid, white boundary lines, chamfered
hex-mesh panels, structure visible through it.

**Nothing samples these in their own role yet, and that is the rule rather
than an omission.** The facing ramp wants `dot(V, N)`, the normal map wants a
tangent frame, the specular map wants the exponent chain - and only the first
of those has its coordinate traced. `etched_glass_tech`'s block #7 computes it
outright:

```text
@0x01  op3B R2.xyz, f[TC3], R0     ; normalize(normal)
@0x11  op3B R1.xyz, R1, R0.wwww    ; normalize(eye - position)
@0x12  DP3  R2.w, -R1, R2          ; dot(-V, N)
@0x19  TEX  H2.xyz, -R2.wwww unit2 ; sampled at dot(V, N)
```

so the iridescence is a **view-angle sheen**, not light projected onto the
floor and not a pattern authored into it. Its combine is traced too -
`vertexLight * (ramp + c) + ramp`, plus the grid's red as an additive term and
a `paraboloidReflectionTex` tint weighted by that same red, with the grid's
**RGB never sampled at all** and its red the output alpha. That is the next
thing to implement here, and it is the only member of the glass family whose
arithmetic is read end to end.

### Five more sampler names, by preimage over the executable

Sweeping `EBOOT.elf`'s 9,097 identifier-shaped strings the way `zoneTexInner`
was found:

| Hash | Name |
| --- | --- |
| `0x9edd3243` | `paraboloidReflectionTex` |
| `0x730df9ee` | `shadowMapTex` |
| `0x9becc725` | `directionalLight0ShadowTex` |
| `0xa51b8b14` | `directionalLight0LightmapTex` |
| `0x52834137` / `0xcc090349` | `zoneTexOuterNearest` / `zoneTexOuter` |

`paraboloidReflectionTex` confirms the glass family's unit 1 from the other
side: the coordinate this page traced as "a scalar built from a clamped dot
product, offset by a constant" - `(R1.w + 0.25, -R1.z * 0.5 + 0.5)` - is a
**dual-paraboloid** reflection lookup, which is exactly that remap. It is an
engine-supplied probe, not one of the material's own `.gtf`, which is why no
`.rcsmodel` names it.

### Acted on 2026-08-24, additively, and it fixed the light cones

**`mesh::rcs::skin::units` reads the hash and `roles` uses it - but only ever
to *add* an identification, never to replace one.** Two measurements forced
that shape, and both are worth keeping because a strict rule looks obviously
right until you render it:

1. **Replacing the ordinal takes working surfaces away.** It moved 27 of
   Talon's Junction's 442 slots off `ALPHA_FROM_SECOND`, and the circuit's
   perforated trackside barrier - the one beside the blimp at tick 295 - lost
   its holes and washed out to a flat sheet. The cloud plate is the same
   hazard on paper: its second slot's hash is `lightmap`, its variant declares
   no `lightmap`, and its microcode samples the mask at unit 1 regardless.
2. **The second slot must never be the lightmap.** With the hash accepted but
   no guard, nine lightmapped slots gained `ALPHA_FROM_SECOND` and the same
   barrier washed out again - because a lightmap's alpha is the sun-occlusion
   mask (`mesh.wgsl` reads it as exactly that, `mask = baked.a * in.sun_mask`)
   and its RGB is a light term. Pointing coverage at it paints a shadow map as
   a stencil. `roles` now refuses both roles wherever `SECOND_IS_LIGHTMAP` is
   set.

With both rules in place the change is **strictly additive**: on Talon's
Junction four slots gain a second-slot role and none loses one, and the
tick-295 race frame is byte-identical. The gains are real where those surfaces
are on screen. `dc_lightcone` - one of the six materials the ratchet above
names - is the clearest: it painted `dc_gradient_noise.gtf`, and its cones
rendered as ragged noisy wisps; the hash puts its second texture
`dc_gradient_e.gtf` on the unit the program samples for colour, and they render
as the smooth teardrop falloffs a light cone is. Both circuits that author it
change the same way.

Swept for regressions on six circuit models: five move
by single-digit lit pixels and one (`01_vineta_k`) not at all; a full race
frame on `amphiseum` at tick 400 is byte-identical. **What it did not fix is
the glass floor**, and that was predicted rather than discovered: that
material's colour merge comes out `Texel::Mixed` and its alpha traces to
unit 0 either way, so no remapping of units can move it.

**What is still not rebound.** The hash is not yet used to *bind* a texture to
a unit the model record's slots do not already reach - `etched_glass_tech`'s
`glass_etched_tech.gtf` names sampler `lightmap`, which none of its 30 variants
declares, so the picture the reference shows still has no route into the
shader. That is the open half, and it is the one the glass floor waits on.

**The glass floor's contradiction is still where it has to be resolved.** The
section above shows the original painting `glass_etched_tech.gtf` in the plane
of the floor while no variant of that material samples any second texture at a
surface UV. The model record binds that `.gtf` to sampler `lightmap`, which
that material's variants never declare - so either this word is not the
binding it appears to be, or the variant rows being resolved are not the ones
the original runs. **That contradiction now has a picture to be tested
against**, which it did not before, and it is the reason to do this work next
rather than eventually: an implementation of the binding either makes the
reference's grid appear or it does not, and either answer settles the reading
in one frame.

## The vertex program says which way up a texture coordinate is (2026-08-24)

**Confidence 92.** [`oag_rcs::rcsmaterial::fragment`] traces what a program
does with the texels it samples. Its sibling `vertex` traces the varying it
samples *at*, and the one thing this project needed from it is that **HD's
circuit shaders do not agree on the orientation of `v`.**

`talons_junction/track_wall`'s lit race-pass variant opens

```text
 4  ADD o[TC6].y, -v[3].yyyy, c[206].yyyy
 5  MOV o[TC6].x, v[3].xxxx
```

- `v[3]` is the attribute the block itself declares as `Uv1`
  (`0x427214fc`), read from the vertex `SHO` block's attribute table.
- `c[206].y` is 1.0: instruction 9 of the same block is
  `MAD R0, v[2], c[206].xxxx, -c[206].yyyy` on the packed `tangent`, the
  standard `t * 2 - 1` unpack, which fixes `c[206]` as `(2.0, 1.0, ...)`.

So the coordinate reaching `f[TC6]` is `(Uv1.x, 1 - Uv1.y)`.

**Per material, and the census is what makes that a reading rather than a
guess.** Across Talon's Junction, `track_wall` flips in 18 of its 94 vertex
blocks and `track_surface` in **0 of 64**; of the 283 variants the circuit's
drawn slots resolve to, **exactly one** flips. `track_surface`'s coordinates
were always right, and a global flip would have broken them to fix the walls.

`Program::flips(hash)` answers it, and it is deliberately narrow: an
instruction counts only when it negates the named attribute's input register
**into an output texture coordinate**, using a source slot the opcode actually
reads. A negate into a temporary, into `o[POS]`, or parked in a slot that
`MUL` never looks at is not a flip - each is a test in
`crates/rcs/src/rcsmaterial/vertex/tests.rs`.

The renderer applies it on the CPU, once per vertex at build time, from
`mesh::Model::material_flip_v`. The orientation is a property of the material,
not of the pixel, so it never rides in the vertex's slot word and no shader
reads it.

What it moves is in [`rcsmodel.md`](rcsmodel.md#a-texture-coordinates-orientation-is-per-material-in-the-vertex-microcode),
with the six explanations that were measured and died before the microcode was
read.

## The lighting family is three-way, and the directional light is what makes it hold (2026-08-24)

**Confidence 88.** [`renderer.md`](../ghidra/functions/ps3-hdfury-eu/renderer.md)
records that splitting materials into lighting families on what their `SHO`
header *declares* was tried and refuted: keying on the lightmap sampler and
`constantAmbientColour` put **447 of Talon's Junction's 978 drawn chunks** in a
"neither" bucket alongside `track_wall` and `glasstest`, which are ordinary lit
surfaces.

**Asking about the directional light as well is what fixes that**, and it is
one extra question rather than a different idea. `track_wall` and `glasstest`
declare `directionalLight0DirectionWorldSpace` and `directionalLight0Colour`,
so under a three-way key they land in "sun only" - which is what they are - and
the "neither" bucket empties of everything except the surfaces that really are
fed no scene light.

| Fed | Talon's Junction | Anulpha Pass |
| --- | --- | --- |
| ambient + sun | 24 materials, 144 chunks | 58 materials, 179 chunks |
| sun only | 224 materials, 618 chunks | 218 materials, 827 chunks |
| **neither** | 35 materials, 151 chunks | 33 materials, 95 chunks |

**The confirmation is in the names, and it was not designed for.** The split is
made on declared parameters alone, and every material that falls into "neither"
on either circuit is a sign or a glow: `sign_emissive`, `sign_emissive_glow`,
`cf_glow_tube`, `cf_plasma_glow2`/`3`, `cf_startbeam_glow`,
`mr_uvanim_em_alpha`, `cf_uvanim_emssive_glowtint`, `nr_holobowlparallax`,
`nr_twinblend`, `cf_billboard1`, `scanlinebillboard`, `dc_lightcone`,
`loopmaterial`, `nr_scalinguvs`. Two independent circuits, no exceptions.

`oag_rcs::rcsmaterial::Declared::takes_directional_light` reads it, and
`mesh::slots::NO_AMBIENT`/`NO_SUN` carry the pair to the renderer.

### What is acted on, and what is not

**Only the emissive branch.** `mesh.wgsl` gives a surface fed no scene light an
`authored` of `1.0` and no specular, so its albedo is the picture exactly as
the microcode leaves it. Measured: 3.2 % of an Anulpha frame changes and 6.9 %
of a Talon's Junction one, 87 % and 62 % of it brighter.

**Dropping the ambient from the "sun only" family is not shipped**, though the
bit that would gate it is read. It was tried on 2026-08-24 and is a regression:
those materials declare `prelitBias` and `prelitScaleSpecular` and are lit by
the lightmap, and this renderer applies no bias term at all
(`prelit = scale * lightmap^power`, against the microcode's
`... - bias`). Removing their ambient before supplying what replaces it turned
Anulpha Pass from brown to black. The number that decides it is the overlap
between those 827 chunks and the ones that actually carry a lightmap, and that
has not been measured yet.

## A surface scrolls off an engine `time`, not off a keyframe block (2026-08-31)

**HD authors no texture-transform keyframe block at all**, and that is a
property of where the block lives rather than a gap in this reading. Pulse
stores one `0x40`-byte block per material *inside the mesh payload*
([vex.md](vex.md), "The texture-transform keyframe block"), and HD emptied that
payload out - a PS3 `Mesh` node is a bounding-box pair and a chunk hash
([rcsmodel.md](rcsmodel.md)). The animation moved into the shader.

**The mechanism, read at instruction level.** `uvanim_diffuse_emissive`'s lit
fragment block on Amphiseum, disassembled with `scripts/ps3-microcode.py`:

```text
@0x00  MOV R2.xy, f[TC3]
@0x01  MOV R0.w, {const}          [<- parameter 0x906b67ba]
@0x03  ADD R0.z, R2.yyyy, {const} [<- parameter 0x78256a45]
@0x05  MAD R0.w, R0.zzzz, {const}, R0  [<- parameter 0x78787596]
@0x07  TEX H0, f[TC3] unit0
@0x08  MOV R0.z, R2.xxxx
@0x0c  TEX H1.xyz, R0.zwzz unit1
@0x0d  MUL H1.xyz, H1, {const}    [<- parameter 0xe8bcd7f5]
@0x0f  MAD H0.xyz, H0.wwww, H1, H0
```

So unit 1 is sampled at `(u, (v + a) * b + time)` where `a` and `b` are the
material's own authored floats and `time` is engine-supplied, and its result
is **added** to the diffuse, gated by the diffuse alpha.

**That excerpt is block #2, the *unlit* variant, and it stops at the `MAD` -
which is what made the layer's position in the shade ambiguous for a year.**
Read block #3, the lit and fogged one, and the position is not ambiguous at
all:

```text
@0x1c  MAD H6.xyz, H1.wwww, {const}, H6   [<- 0x2dba643d]  ; ambient + ndl*sun
@0x1e  ADD H4.xyz, R2, H6                                  ; + prelit
@0x22  MUL H4.xyz, H0, H4                                  ; albedo * light
@0x23  MAD H0.xyz, H0.wwww, H1, H4                         ; + alpha * tinted glow
```

**The accumulate reads a value the light has already multiplied, so a glow is
not itself lit.** Block #4 (`MUL` at `0x23`, `MAD` at `0x25`) is the same pair
in the same order, and block #2's own `MUL H0.xyz, H0, H2` at `0x0b` puts its
one light term on the same side. Three variants, no exceptions; confidence 95,
the ordering being read rather than inferred. `mesh.wgsl` adds the layer after
its own light multiply on both of its paths for this reason - see
[renderer.md](../ghidra/functions/ps3-hdfury-eu/renderer.md), "The emissive
glow belongs on the lit path". On Talon's Junction's
`mt_uvanim_diffuse_emissive2` those floats are `a = 0` and `b = -1`, so the
emissive layer scrolls one texture unit per second in `-v`.

**`0x906b67ba` is `time`, by preimage**, which is what turns "a constant the
engine patches" into a clock. The same technique names 63 more; see below.

**How far it reaches**, from `crates/render/examples/hd_uv_time_census.rs`:
**310 of the disc's 1,186 `.rcsmaterial` declare `time`** in a fragment block,
and a circuit's own material table runs from 4 of Sol 2's 442 slots to 101 of
Modesto Heights' 859. `and_arrowmaterial`, `animating_traffic`,
`scanlinebillboard`, `hologram`, `nr_crowd_bustle` and `cf_startbeam_glow` are
among them - the same content classes Pulse animates through its keyframe
blocks.

**Wired 2026-08-31**, as `mesh::slots::ADD_SECOND` plus a per-material table.
This section previously ended "none of it is wired, and wiring the scroll
alone would change no pixel", which was right about the ordering: `mesh.wgsl`
*selects* between its two textures where this family **adds** one to the
other, so the layer had to come first and the clock rides in with it.

What decided it was a shape census rather than a name
(`scripts/hd_time_shapes.py`): **290 of 291** materials take `time` into a
texture coordinate and **2,230 of 2,305 blocks** combine the sample by
accumulate. The 35 materials that are not *purely* accumulate all mix
accumulating blocks with multiply-only ones - the pass dimension, which
`skin::variants` already resolves - and exactly one material on the disc,
`hd_waketrail`, is multiply-only throughout. That is one coherent change, not
the classifier problem that killed `output_lit_by`.

**What it reaches**, from `crates/render/examples/hd_emissive_reach.rs`, which
joins the three conditions the layer needs all of - the lit variant's program
accumulates, the second `.gtf` decoded, and it is not the baked atlas:

| | Count |
| --- | ---: |
| Slots declaring `time` across 16 circuits | 236 |
| Accumulating | 189 |
| With a decoded second texture | 222 |
| Not lightmapped | 169 |
| **Drawing the layer** | **119** |

On the built model that is **62,904 of Modesto Heights' 1,151,776 vertices**,
24,296 of Talon's Junction's and 17,448 of Anulpha Pass's -
`crates/mesh-render/tests/hd_emissive_glow_ground_truth.rs`, which also measures the
glow's own pixel contribution by rendering the same model with the bit cleared.

**One approximation is stated rather than hidden**: the program addresses unit
1 from `f[TC3]`, and whether the UV set feeding that interpolator is the one
this renderer carries as `texcoord` is unestablished - the same open question
`skin::roles` already has for the second texture's own sampling. Only `v`
moves, so a mismatch shows as a glow tiled wrongly rather than as a missing
one.

### The parameter names, by preimage

The sweep that named the samplers, pointed at the *parameter* table:
`crates/render/examples/hd_param_names.rs` hashes every identifier-shaped
string in `EBOOT.elf` and matches against the hashes the disc's `.rcsmodel`
material records carry. **64 of 300 land.** The `.rcsmaterial` files are no
help here and that is itself a finding: their own tables store the hashes and
never the strings, so 0 of 300 preimage against the whole shader corpus.

| Hash | Name | Uses | Where |
| --- | --- | ---: | --- |
| `0xea1dcc4c` | `uvScale` | 1,364 | `lambert`, `simpletextureuvoffsetscale`, everywhere |
| `0x1eb13436` | `uvOffset` | 1,364 | the same records, always paired with the above |
| `0xce5c4410` | `W_Cycle` | 338 | `weapon_pads` |
| `0x02ab9f07` | `Colour` | 156 | `mageffect08`, `speedup_material` |
| `0xab31c2b1` | `Refbrightness` | 97 | the glass family |
| `0xf0d90109` | `speed` | 79 | `uvanim_diffuse_emissive` and its five siblings |
| `0x31182e0d` | `Speed` | 66 | `animhexlights`, `hologram` |
| `0x336d2dcc` | `V_Offset` | 47 | `scrollingalpha`, `hd_muzzleflash` |
| `0x1028bf46` | `Transparency` | 16 | `glass_colour_spec_trans` |
| `0x8f2fe704` | `UV_offset` | 5 | `hd_plasmaring_glow` and the explosion glows |
| `0x743ea80b` | `fresnelBase` | 3 | `zoneship01` (the Zone ship's rim, [zone-hull-light.md](../ghidra/functions/ps3-hdfury-eu/zone-hull-light.md)) and two weapon glows; named by Omega's and 2048's clear copies of `zoneship01`, not by the `EBOOT.elf` sweep |

`uvScale`/`uvOffset` being the two commonest parameters on the disc, and always
appearing together and in equal number, looked like the static half of the same
story. **The values say otherwise, and this section used to claim otherwise.**
The operation is confirmed at instruction level -
`simpletextureandtexturealphauvoffsetscale`'s vertex block does
`MUL R1.xy, v[2].xy, c[207].xy` then `ADD R1.xy, R1.xy, c[208].xy`, with
`c[207]`/`c[208]` the two parameters (a vertex program's `c[N]` is register
`N + 256`), so it is `uv * uvScale + uvOffset` exactly as the names say. What is
*authored* is almost always nothing:

| | Records |
| --- | ---: |
| Carry the pair (4 archives swept) | 2,582 |
| **Of those, the identity** - scale `(1, 1)`, offset `(0, 0)` | **2,510** |
| Offset by a whole tile in `v`, a no-op under a repeat sampler | 21 |
| A genuine sub-tile offset | **~51**, every one on an `hd_adverts` billboard |

**`uvScale` is `(1, 1)` on every record on the disc** - all 42 distinct value
pairs have it - so the scale half is authored and never used. This page
previously said "the surfaces carrying one would tile wrongly first", and
`crates/render/examples/hd_uv_transform_census.rs` is what withdrew it: reading
these would move about fifty billboard surfaces, not a circuit.

## HD's vertex programs scroll the texture coordinate (2026-10-06, `hd-anim-textures`)

**The second place HD animates a texture, besides the fragment `time` of the
section above.** A material's lit vertex block copies the coordinate attribute
to the interpolator its fragment program samples with a multiply-add between
(`scripts/ps3-microcode.py vp-file`, `basic_uv_scroll` block 2 onwards; every
block that declares `time` was swept):

```text
MOV R0.w, c[207]                      ; one factor
MAD o[TC3].x, R0.w, c[208], v[2].x    ; other factor, plus the coordinate
MAD o[TC3].y, R0.w, c[206], v[2].y
```

One factor is `time` (`0x906b67ba`, register 463 in `basic_uv_scroll`), the
other a parameter the **material record authors** - `USpeed` `0x1abbe1f7` and
`VSpeed` `0x9c2f9359` there, so the law is `uv + time * rate` per axis and the
rate is the disc's own, not chosen. The fragment block samples its one material
texture at `f[TC3]` (`TC4`/`TC5` in the other variants, the same law) and the
lightmap at a different, packed interpolator, so the surface scrolls and its
bake does not. `basic_uv_scroll` on Tech de Ra authors `USpeed` 0.45, `VSpeed`
0: the orange emissive strips slide at 0.45 tiles a second.

**Census** (`crates/render/examples/hd_anim_family_census.rs`, 16 circuits, a
material counted once per circuit it appears on). The earlier `hd_uv_time_census`
looked at the fragment block only and so read `Speed`/`VSpeed`/`speed` materials
as time-less: **50 shaders declare `time` in a vertex block** (22 only there, 28
in both stages), and 32 of the 50 feed it through a multiply-add into an output
coordinate.

| Law | Shaders (materials on circuits) | Rate hash(es) |
| --- | --- | --- |
| `uv + time * (u, v)`, **wired** | `basic_uv_scroll` (3), `cf_uvanim_emssive` (17), `hologram` (11), `emissive_bloom` (11), `emissive_lights` (7), `uv_anim_diffuse_alpha` (3) | `USpeed`/`VSpeed`; `0x87d769dc`/`0x2481ef75`; `Speed`; `0x68292521` (v); `0x33d51367` |

**Admitted only on what was read**: the rate hash set above, a lit vertex block
that declares `time` and the hash, and a record that names exactly one texture
besides the lightmap. **76 materials across 12 circuits** (Tech de Ra 5,
Amphiseum 15, Modesto Heights 7, Talon's Junction 2, Vineta K 7, `02_track` 1,
`03_track` 7, Chenghou 2, Ubermall 11, Sebenco 1, Sol 2 1, Anulpha Pass 17; the
four Zone circuits 0), pinned per circuit by
`crates/mesh-render/tests/hd_vertex_scroll_ground_truth.rs`. They reach the renderer
as `mesh::AnimTrack::Scroll`, the track 2048's plain scroll already is, through
`mesh::rcs::vertex_scroll`. A rate of zero authors no track.

**Read, and still drawn still, each named**:

- `animhexlights`, `animlights` and `dc_hologramwithstatic2` are read and
  wired ("The hex lights", "The light strips", "The second hologram";
  `dc_hologramwithstatic` itself, hd-track-tone.md "The Amphiseum hologram board").
- `jd_uvanim_*`, `mr_waterfall`: two material textures (`cf_waterfall` is read
  and wired, "The waterfall").
  (`cf_uvanim_emssive_glowtint*`, `cf_uvanim_emssivealpha` and `mr_uvanim_em_*`
  name one material texture plus the lightmap, so they are wired; "The em and
  glowtint scrolls, checked".)
- `reflectplane_dc_seawater`: the rate is a **literal in the shader**, not a
  record parameter. Readable, not read here. (`cf_chenghou_sign`,
  `cf_chenghou_sign_2uv` and `sign_emissive_glow2uv` are read and wired, "The signs".) (`nr_twinblend`'s literal is read and wired, 2026-10-26: "`nr_twinblend`:
  two pictures, a scrolling wipe and bars" below.)
- `cf_startbeam_glow` (read and wired, "The start beam"),
  `cf_laserrail_cap`, `jd_landinglights`, `dc_flashingglow`,
  `cf_plasma_glow2`: the vertex block **adds `time` straight
  to a coordinate lane** (`ADD o[TC].lane, v[k].from, time`, negated on
  `cf_plasma_glow2`), so the rate is 1 and there is no multiply-add for the
  sweep to match. A scroll, not a colour drive; each needs its own fragment
  read ("The Anulpha tower's ribbons" below). `cf_plasma_glow2`'s,
  `cf_startbeam_glow`'s and `cf_laserrail_cap`'s ("The laser-rail caps" below,
  which scrolls `Uv2`) are read and wired.
- `loopmaterial`, `cf_constantcolourglow_ramp_*`: `time` is declared by the
  vertex block and only moved into a register; what it drives is unread.
- `nr_crowd_bustle` (33) reads `time` in its **vertex** block and is wired
  ("The crowd" below).
- Fragment-only `time`: `nr_billboardholographicscanlines`
  (35; read and wired for Amphiseum's inline-literal shape, renderer.md "Amphiseum's holographic billboards are drawn by their own combine"), `water`, `pipefx_v2`, the
  holograms: unread laws. `scanlinebillboard*` (the holographic billboard's fourth
  shape, `mesh::rcs::holo_billboard`) and both `uvdistortion_diff_vertexcol` families are
  read and wired ("The vertex-colour UV distortion").
- `weapon_pads` `W_Cycle` (231) is the pads' own thing; `scrollingalpha`
  `V_Offset` is on no circuit material (weapons and muzzle flash only).

**Pixels are small and that is the truth of the content, not of the wiring.**
At the whole-circuit camera of the ground-truth test the scroll paints 25
(Tech de Ra) and 13 (Anulpha Pass) pixels against the same model with the
tracks cleared; `orange_emissive` is a smooth strip texture, so a slide along
its length barely changes it. Amphiseum's 15 materials are hologram boards that
sit off the whole-circuit view (0 pixels there). A matched race camera on one
of them was tried and not framed (`--camera-pose` from the placed vertices put
the eye inside a wall); no frame of a scrolled hologram is in the evidence.

**Omega: checked, applies in name, not wired.** Omega carries `basic_uv_scroll`
and `scrollingalpha` with HD's `VSpeed`/`V_Offset` names
([omega-status.md](omega-status.md)), but its programs are GCN and unread, so
whether Omega's vertex stage computes `uv + time * rate` is not established.
**2048 and Omega: ported by name, 2026-10-06** - both author the same rate hashes
on the same shader names and play them through the same track, labelled inherited
(2048's vertex programs declare `time`; Omega's are unread). See
[2048-material-params.md](2048-material-params.md#inherited-from-hd-the-vertex-scroll-2026-10-06-psp2-scroll).

## The em and glowtint scrolls, checked (2026-12-23, `hd-scroll-rates`)

`cf_uvanim_emssive`, `_glowtint`, `_glowtint_alpha`, `_emssivealpha`,
`mr_uvanim_em_alpha` and `mr_uvanim_em_glow` play `AnimTrack::Scroll` through
`mesh::rcs::vertex_scroll` with the record's own rates. Read off every vertex
block that declares `time` in each of those materials on the circuits that ship
them (`scripts/ps3-microcode.py vp-file`): without exception
`u = uv.x + time * 0x87d769dc` and `v = uv.y + time * 0x2481ef75`, whatever
interpolator lanes the block packs them into, and no block negates `v`
(confidence 92). The built model's 44 drawn slots carry exactly the record pair,
none with a flipped `v`; the one record at `(0, 0)` (Ubermall 627) draws still.
The fragment blocks take one tap at those lanes. Two-clock captures of
slots 11 (Vineta K, `v` 1), 283 (`v` 0.066), 582 (`(0.6, 0.39)`) and 584 (`v`
0.5) on Anulpha Pass and 616 on Ubermall (`v` 1) move; Vineta K 772 sits at the
origin as a placed prop and was not framed. The sense against a running original
is not checked.

**Found, not fixed:** the `_glowtint` fragment block multiplies the sample by the
record's `0xe8bcd7f5` (cyan on Anulpha's streaks, `(0.27, 0.37, 0.72)` on slot
283) and this renderer does not apply it on a one-picture surface. It is colour,
not motion.

**2048 and Omega: `cf_uvanim_emssive*` ported** by name (`inherited_rate`, above).
`mr_uvanim_em_*` **differs on 2048**: it authors `U_offest_per_second` /
`V_offest_per_second` and is wired there
([2048-material-params.md](2048-material-params.md)). On Omega that path needs a
GXP program, so its GCN copies do not take it; whether Omega's records author
those names was not read.

**`scanlinebillboard*`, checked the same day.** Its clock is in the fragment
block. Talon's `@0x21a0` computes the layer `v` as
`S.y * LAYER_V - time * LAYER_SCROLL` (`0x08a111e3`) and offsets the second
scanline tap by `time * SCAN_DRIFT` (`0x0942573b`) on both axes plus the first
tap's green, which is what `mesh::rcs::holo_billboard` and `holo.wesl` play
(confidence 92). Talon's slots 396, 405, 421, 434, 435 and Tech de Ra's 432 and
434 move between two clocks; the other slots were not framed. 2048 is wired by
name and Omega is checked, applies, not wired
([2048-material-params.md](2048-material-params.md)).

## The light strips (2026-12-23, `hd-scroll-rates`)

Amphiseum's `animlights` (slots 596 and 603, 76 triangles, two lamp strips each
on the wall). Vertex block `@0x1200` writes `(Uv2.x + Speed * time, Uv2.y)` and
`(Uv1.x, Uv1.y)` into one interpolator (`Speed` `0x31182e0d`, 1.5 on both);
fragment block `@0x13d0` (90):

```text
out = fog(D(Uv1) G(Uv2.x + Speed time, Uv2.y)) / 2      alpha D.a
```

`D` is unit 0 (`dc_lightspage`), `G` unit 1 (`dc_gradient_d`); neither the
light rig nor a lightmap enters. It is the 2048 law
([2048-material-params.md](2048-material-params.md)), so `mesh::rcs::cap_scroll`
binds it as the same `AddKind::GradientCell` entry. The strips drew `D` alone,
steady white; they now flash warm then white with a period of `1 / 1.5` s. The
sense against a running original is not checked. Tests:
`hd_vertex_scroll_ground_truth::amphiseums_light_strips_bind_their_gradient_and_speed`
and `hd_cap_scroll_lit_path::the_light_strips_gradient_is_read_at_the_second_set_scrolled_along_u`.

**2048: ported** (already wired, `psp2::pair_scroll`). **Omega: ported**
(2026-12-23, `falls-2048-omega`; confidence 88, decoded GCN, no run). `animlights.rcsmaterial`
(`data08.psarc`, vertex `Shdr @0x2ec4`, pixel `@0x3444`, `cargo run -p oag-rcs --example
gcn_dump`) exports `Uv1` unchanged and `(Uv2.u + Speed * time, Uv2.v)`, and the pixel
program outputs `fog(D G)` with alpha `D.a`, no `/2` and no square: `D` is `Texture1Sampler`,
`G` `TextureGradientSampler`, `Speed` 1.5 as HD's. Admitted only where the file's programs
sample and multiply those two (`oag_rcs::gcn::two_taps`), then read by
`psp2::pair_scroll`'s own entry, drawn unlit. Before, the strips drew black; they now light
and flash. Test:
`omega_material_clock_ground_truth::omegas_strips_hologram_and_falls_move_at_their_own_rates`.

## The waterfall (2026-12-23, `hd-scroll-rates`)

`cf_waterfall` (Vineta K slot 783, 220 triangles: three narrow falls, blended
`SrcAlpha`/`OneMinusSrcAlpha`). Vertex block `@0x1300` writes
`o[TC3] = (u, v + time)` and `o[TC0].w, o[TC1].w = (u, v + time * R)` with `R`
the record's `0x2481ef75` (0.45166); fragment block `@0x14a0` (90):

```text
F = and_waterfoam_blend (unit 1) at (u, v + time)
S = martin_waterfallspray_alphablend (unit 0) at (u, v + R time)
out = fog(F.rgb) / 2        alpha = F.a * S.a
```

`v` grows with height on all three strips, so the foam falls. The law is not
2048's `mr_waterfall` (mode 48: a lit diffuse, an added foam and a separate
alpha picture), so it has its own entry, `Surface::TwoScroll` (mode 51,
`mesh::rcs::two_scroll`). Before, the slot drew the foam alone, still and at
its own alpha; with the spray's alpha multiplied in the falls are fainter. Their
level is still unchecked against the original (next section). Tests:
`hd_vertex_scroll_ground_truth::vinetas_waterfall_binds_its_two_fall_rates`
and `hd_cap_scroll_lit_path::the_waterfalls_foam_falls_and_takes_the_sprays_alpha`.

**2048: ported** (2026-12-23, `falls-2048-omega`; confidence 88, disassembled GXP, no
run). The DLC copy `DLC1/environments/Vineta_K/materials/cf_waterfall.rcsmaterial`: vertex
program 0 passes `Uv1` through (`scripts/vita-usse.py disasm ... 0`); fragment program 1's
secondary forms `time * V_offest_per_second`, its primary taps `Texture1diffuse1` at
`(u, v + time)`, then `Texture1diffuse` at `(u, v + time V_offest)`, outputs
`fog(F^2)` and alpha `F.a S.a`. `F^2` is 2048's decode of a tap; the fog's colour is the
usual uniform. HD's law, drawn unlit (`psp2::two_taps`, admitted by
`oag_rcs::gxp::taps_in_order`; the Zone permutations also tap their own lookups). Test:
`psp2_material_clock_ground_truth::the_dlc_vineta_k_falls_move_at_their_own_rates`.

**Omega: ported** (same lane; confidence 90, decoded GCN, no run). `cf_waterfall.rcsmaterial`
of `01_vineta_k/materials_dlc` (`data08.psarc`, pixel `@0x33a4`): `Texture1diffuse1Sampler`
at `(u, v + time)` gives colour and alpha, `Texture1diffuseSampler` alpha at
`(u, v + time V_offest_per_second)`, out `fog(F.rgb)` with alpha `F.a S.a`. The material
authors the same 0.45166 and the same hashes for both samplers as HD. `v` rises with height
on the strips (2.68 at y -89, 3.52 at y -63), so the foam falls. The `_1`/`_2` files are not
named by the model; the Zone permutations tap a third, zone lookup, and are not read.

### The falls were not framed on the original (2026-12-23, `hd-sign-brightness`)

No grab showed them unobstructed. Holding the craft off the track beside them (two or three
rigid-body writes, then a grab before the respawn fade) works, and our build shows slot 783 from the
camera 22 units along the reverse of its mean normal. Next attempt: a fresh race, so the grabs do not
run into the Time Trial's 9:59.9 limit as this one's did.

## The two lit waterfalls (2026-12-23, `hd-remaining-water`)

Read off the programs with `scripts/ps3-microcode.py`, confidence 85 (every rate and factor is in
the material or the microcode; no original frame of either fall in motion).

**`and_waterfall`** (Vineta K slot 792), vertex `@0x1640`, lit fragment `@0x1840` (the block after it
is its shadowed twin). The vertex block moves three coordinates:
`(u, v) + t * (0, BubbleU)`, `(u, v) + t * (0, BubbleV)`, both times the scale `191d3100`, and
`(u, v + t * BubbleSecondV)` (`87d769dc`, `2481ef75`, `71950466`; 1, 1, 0.7496, scale 1). All
three samplers bind `and_bubbles`. The fragment is
`rgb = fog(tex0(A) * tex2(B) * (ambient + sun * sat(N.L)) + tex1(C).a) / 2` and
`alpha = tex0(A).a * tex2(B).a * 1017e83c` (2.7892). Drawn as `Surface::BubbleFall`, mode 54.

**`mr_waterfall`** (Ubermall), vertex `@0x2660`, lit fragment `@0x2920`. Colour
`tex2(uv_c + t * (7d149b4d, de421de4)) * (vertex light + sun * sat(N.L) * sun mask)`, plus
`tex1(uv_h + t * (9422a805, 3b8be5cf)).a`, alpha `tex0(uv_a + t * (1e60d8ff, b1c99535)).w`.
`uv_c`, `uv_a`, `uv_h` are `Uv1`, attribute `0x3218e073` and `0xac7c75d0`; on slot 607 the three
coincide. Drawn as `Surface::Waterfall` (mode 48) over an `AnimTrack::Scroll` for the colour; the
colour rates of slots 607, 621 and 637 are `(0.008, 0.03416)`, `(0.00816, 0.058)` and
`(0, 0.06826)`. Mode 48 took its coverage from the diffuse's alpha instead of the fourth
picture's; fixed, which also changes 2048's `mr_waterfall`.

Tests: `hd_vertex_scroll_ground_truth` (`vinetas_bubble_fall_*`, `ubermalls_waterfalls_*`) and
`hd_cap_scroll_lit_path`.

**2048: `mr_waterfall` ported** (its DLC1 Ubermall already draws mode 48, so the alpha fix reaches
it).

**2048: `and_waterfall` ported** (confidence 80, disassembled GXP and frame tests, no race
frame). The base game and DLC1 ship it under `DLC1/environments/Vineta_K/materials/`. Fragment
programs 1 (ambient) and 3 (ambient plus `liveLighting0`, HD's lit sum) tap `Texture1diffuse1`,
`Texture1diffuse` and `emissive` in that order, all bound to `textures/and_bubbles.gxt`; the
material authors `U_offest_per_second` 1, `V_offest_per_second` 1, `uvoffset` 1,
`V_offest_per_second1` 0.7496 and `alphacontrol` 2.7890625, HD's numbers. It is admitted by
`oag_rcs::gxp::taps_in_order` (`psp2::two_taps`) and drawn as `Surface::BubbleFall`. The Zone
permutations tap two pictures and are not read. Tests: `psp2_two_taps_frames`
(`the_dlc_bubble_fall_changes_with_the_clock`, `the_base_games_bubble_fall_changes_with_the_clock`).

**A 2048 race shows `cf_waterfall` and not `and_waterfall`: read and wired, not drawn, cause
open.** The `cf_waterfall` strips are on screen from the eye at `c + 90 n` (`c`
`(763.5, -136.1, 342.5)`, `n` `(-0.51, 0.3, 0.8)`), with `--pose` at the eye. The `and_waterfall`
column at `(866, -84, 258)` is submitted from the eye `(866, -70, 300)` (148 draws, 12 triangles with
it isolated) and rasterises no pixel, before this change too. HD draws its column from that camera.
Ruled out, each by a scratch edit:

- geometry: the three `and_bubbles` columns are 12, 32 and 16 triangles (HD's slot 792 has 68), none
  of zero area, standing 30 to 70 units tall where the model places them;
- the fragment program, the blend state and the write mask: a forced colour from the blended or the
  opaque entry paints nothing, while the same probe paints HD's column;
- the depth test (compare `Always` on the scene and stepped pipelines), and back-face culling (the
  draw is two-sided);
- the vertex stage: forcing `clip.z` to the near plane, or remapping the vertices across the screen,
  paints nothing;
- visibility from that eye: the chunk passes the visibility set and the frustum.

The probes have controls: the same vertex remap throws `cf_waterfall` across the screen, and compare
`Never` in the same two places removes it. Not checked: whether any place on the track puts this
chunk in the original's visibility set, so it is not known that the original draws it.

What is left is the index and vertex data the pass binds for that draw. The mesh-render frame tests
do draw it.

**No column was seen on the original** (2026-12-23, Vita3K, DLC1 Vineta K, Feisar HD, body held by
`vita-2048-pair.py --place`; confidence 45 that it never draws one there, one boot per pose, two
off-road poses and two on the track). From `848,-100,300` and `866,-84,325` (off the road, looking
along the pose's heading) the chunk at `(866, -84, 258)` lies about 50 and 75 units away against
open sky and sea, and both frames show none; the two track poses (`784,-133.5,357`, `826,-124,294`)
show none, though the tunnel may hide it there. **Whether the original ever draws it is open:** at
the second pose our render behind the same far camera also draws a building, a red sign, a pale
plane and a post that the original leaves out, so the original may be leaving out the column for the
same reason (a held body off the road may hold a stale visibility section; not checked). Ours submits
the draw at these poses and paints nothing, unexplained. The other two column chunks (32 and 16
triangles) were not placed. Nothing changed.

**`cf_waterfall` against the original** (same boot set, pose `734,-115,395`, ours at the same camera
and scenery clock, both behind the far chase camera). On a strip of each fall, 92nd percentile minus
25th of the luminance per row, averaged over rows: left fall original 61 to 68 (six frames), ours 61
and 63; right fall original 81 to 89, ours 84 and 89; mean minus 25th 18 to 20 against 19, and 38
to 44 against 41 and 45. The backgrounds agree (25th percentile 26 to 28 against 24 and 25, and 59
to 67 against 59 and 64), so the fall draws at the original's level (confidence 80, one pose, one
circuit). Direction and speed: **not established**. A 0.1 s burst gave a downward shift
of 10 to 33 px a step on most steps at correlations of only 0.2 to 0.46, and the same method did not
resolve ours, so neither is compared (our rates are pinned by `psp2_material_clock_ground_truth`).
**2048 and Omega:** Omega's copy was not looked at here.

**Omega: `and_waterfall` checked, applies, not wired** on the file name and vertex inputs
(`data01`, `data05`, `data08`; its fragment program is unread); Omega ships no `mr_waterfall`.

**Ubermall's fall against the original** (2026-12-23, RPCS3, one frame): the craft held beside
slot 621 by rewriting its rigid body (`--pose=580,-125,0,270`), ours at the same pose with
`--anim-seconds` set to the grab's `flame_clock_s - 0.06`. The original's fall is grey with hard
streaks, not blue: the mean of a 110x230 patch of the fall is `(111, 113, 113)` there and
`(107, 109, 110)` in ours, and two wall patches agree within 2 levels. The patch mean moves between
96 and 113 across scroll phases, so the remaining 4 levels are not evidence of a missing term. The
one frame supports colour and level only: the streaks do not line up one for one (RMSE 0.11), so the
scroll's rate, direction and phase are unchecked against the original.

## The one-pair sign's colour, and the other still surfaces (2026-12-23, `hd-remaining-water`)

`cf_chenghou_sign`'s lit fragment block `@0x12a0` is `rgb = fog(f[TC0] * tex0) / 2` with
`fogColour` its only parameter, and its vertex block `@0x10e0` copies attribute `0x7493d450`
(`VertexColour1`) into `TC0`. So the sign is unlit, its picture times `VertexColour1`, which is
`(0, 1, 1)` on 2,381 vertex references and `(0, 0.45, 0.45)` on 553. Ours drew it emissive and
dropped the colour. `shade.wesl` now multiplies a factor-marked emissive chunk by its colour. No
other material on the HD circuits is both (census over every HD circuit; hulls and other titles
were not counted). In a race frame the change is invisible: painting that branch red turns the
letters black, so the picture carries no red for `(0, 1, 1)` to remove. Confidence 85, no original
frame. **2048: ported already** (its sign is unlit and tinted by the vertex colour,
`psp2_material_clock_ground_truth`). **Omega: checked, differs**: its models do not set
`vertex_colour_is_light`, so the colour is a tint there already; no frame was taken.

**`_glowtint`**: `cf_uvanim_emssive_glowtint` and `_alpha` (`@0x2420`, `@0x1530`) multiply their
tap by `GlowTint` (`0xe8bcd7f5 = ~crc32("GlowTint")`); `mesh::rcs::picture_tint` bakes it. Vineta
K's slot 11 is white. Of Anulpha's eight tinted slots the streak pictures already have no red, so
the change shows where red or green is low, on `auricom_background` most. **2048: ported** (confidence 85,
no original frame): its fragment program 1 (Anulpha Pass, `vita-usse.py disasm`) squares the tap
and multiplies it by `GlowTint`, and `psp2::bind` bakes the product into the picture in the squared
store (`byte * sqrt(tint)`). Anulpha Pass authors the tint on `and_bluestreak_glow_newalpha`,
`and_bluestreak_pulse`, `auricom_background` and both `auricom_stars`; the backdrop behind the stars
is where a race frame shows it. The picture is decoded again from its file for the bake, because a
race load hands every decoded picture to the GPU and leaves no texels
(`mesh::texture_offer`); a test that builds without an uploader cannot see that. Test:
`psp2_material_clock_ground_truth::anulphas_tinted_streaks_bind_their_picture_times_glow_tint`. **Omega: checked, applies, not wired**: the material names
`GlowTint`; its program is unread.

**Water** (`reflectplane_dc_seawater`, `water`, Vineta K's `water_test_2` and `water_noref`):
already bound under WATER `original` by `mesh::rcs::water`
([`water.md`](../rendering/water.md)). `hd_water_ground_truth` holds the binding per circuit
(`*_binds_its_taps`) and the movement in a two-clock frame (`*_moves`, Vineta K excepted: its
water draws stay black on the test's flat quad).
**2048 and Omega: ported** for their seas (their own readers, `mesh::rcs::psp2::water`,
[`water.md`](../rendering/water.md)); their DLC copies of Vineta K's `water_test_2` were not checked.

## The second hologram (2026-12-23, `hd-scroll-rates`)

`dc_hologramwithstatic2` (Amphiseum slot 340, 36 triangles, an advert board).
Vertex block `@0x1190` writes `(u + Speed * time, v)` and
`(u, v + R * time)`, with `Speed` `0x31182e0d` = 0.5 and `R` `0xb6573513` = 4.54
from the record; fragment block `@0x1380` (90):

```text
D = advert (unit 0) at (u + 0.5 time, v)
G = dc_gradient_horizontal (unit 1) at (u, v + 4.54 time)
out = fog(D + G) / 2
```

Played as `Surface::TwoScroll` with the sum switched on (mode 51,
`mesh::rcs::two_scroll`, which the waterfall shares). The taps are added after
decoding (chosen, not measured, as for the vertex-colour distortion). Before,
the board stood still. The sense against a running original is not checked.
Tests: `hd_vertex_scroll_ground_truth::amphiseums_second_hologram_scrolls_both_its_pictures`
and `hd_cap_scroll_lit_path::the_two_scroll_sum_moves_each_picture_along_its_own_axis`.

**2048: not shipped** (no `.rcsmaterial` of the name in its EU packages).
**Omega: ported** (2026-12-23, `falls-2048-omega`; confidence 90, decoded GCN, no run).
`dc_hologramwithstatic2.rcsmaterial` (`data08.psarc`, pixel `@0x32a4`): the program moves
the coordinates itself, `Texture1Sampler` at `(u + Speed time, v)` and
`TextureGradientSampler` at `(u, v + Speed2 time)`, out `fog(D + G)` with alpha 0, no
`/2`. `Speed` 0.5 and `Speed2` 4.54 are the material's own, HD's values. Test:
`omega_material_clock_ground_truth::omegas_strips_hologram_and_falls_move_at_their_own_rates`.

The real Omega and 2048 surfaces change between two clocks in
`psp2_two_taps_frames` (`oag-mesh-render`); without the wiring all four are red. The two
HD-lineage laws above need no new shader mode there.

## The vertex-colour UV distortion (2026-12-23, `hd-still-surfaces`)

Modesto Heights' six `uvdistortion_diff_vertexcol` materials (slots 464, 467, 472, 486,
527, 539; 5,175 triangles, 10 to 104 units from the racing line) run the sibling of the banner's
overlay with no logo. Read off fragment blocks `@0x1fb0`, `@0x52b0` (lightmapped) and
`@0x7070` (shadowed) of `modesto_heights/materials/uvdistortion_diff_vertexcol.rcsmaterial`
(`scripts/ps3-microcode.py fp-file`), with `uv` the diffuse pair, `t` the engine clock and
`D`, `S`, `tint` the record's `0xd0989794`, `0x2bdce348`, `0x961662ae` (90):

```text
warp = clouds(uv).a                              TEX unit0
c    = clouds(uv + t (1, 1) + D warp).rgb        ADD with `time`; MAD by `D`
d    = diffuse(uv S)
out  = fog(VertexColour1 (d.rgb light + c tint d.a)) / 2
```

`time` is added straight to both axes (1 tile a second). Slot 539 binds `dc_ag_gradanim` as
its unit 0 and authors `D = 0`. Wired in `mesh::rcs::uv_overlay`: diffuse as the albedo,
clouds on the third binding (the second stays the lightmap), one glow-table entry of
`Program::UvDistort`. The colour taps are decoded as the banner's are (chosen, not measured).
Before, the slots drew the cloud map as a flat grey surface. Test:
`hd_uv_overlay_ground_truth::modesto_vertex_colour_clouds_bind_on_every_forward_slot` and
`hd_uv_overlay_lit_path`. No original frame of these pipes exists.

**2048: differs.** It ships no plain `vertexcol` variant (only
`uvdistortion_diff_vertexcolplusoverlaybloom`, in `dlc2.psarc`). **Omega: checked, applies,
not wired**: `data02.psarc` ships `uvdistortion_diff_vertexcol{,_1,_2}`, GCN and unread.

## The signs (2026-12-23, `hd-still-surfaces`)

`cf_chenghou_sign` (Chenghou Project slot 488): its lit vertex block writes
`o[TC3].y = 0.2 time + v[2].y` (`MAD`, the literal through `R0.w`) and its fragment block is
one tap of one picture with fog, the start beam's shape, so it plays as
`AnimTrack::Scroll([0, 0.2])` (90).

`cf_chenghou_sign_2uv` (Chenghou 30, Sebenco Climb 342) and `sign_emissive_glow2uv`
(Modesto 224), fragment blocks `@0x1340` and `@0x14d0` (90):

```text
moving = Texture1(Uv1.x, Uv1.y + 0.2 time) * VertexColour1     unit 1
out    = fog(Texture2(Uv2) light + moving) / 2                  unit 0
```

`v[8]` is the packed `0x1aefe524`, `(Uv1, Uv2)`. On these letters `Uv1` is one point, so the
moving picture colours a whole letter at once and changes over time, and `Uv2` runs a
grid across them: an LED marquee. It is 2048's `pair_scroll` reading, here off HD's own
block through `fragment::Program::clock_scroll_v_rate`, and plays as
`Surface::CapScroll { weight: VertexColour }` with the pairs traded (`cap_scroll::route`,
called by both geometry passes). The start-grid compare pairs do not see
them; the level against the original is in "The signs against the original" below.

Tests: `hd_vertex_scroll_ground_truth` (`chenghous_one_pair_sign_*`,
`*_two_pair_sign_scrolls`) and `hd_cap_scroll_lit_path`.

**2048: checked, same law** (already wired there: `psp2::glow::vertex_clock` for
`cf_chenghou_sign` at 0.2, `psp2::pair_scroll` for the two-pair ones). **Omega: checked,
applies, not wired** (`data01.psarc` and `data02.psarc` ship the stems; GCN, unread).

### The signs against the original (2026-12-23, `hd-sign-brightness`)

RPCS3 0.0.44-20683, `Write Color Buffers` on, 1920x1080 at scale 100, two cold boots per circuit.
Racebox Time Trial, the craft placed by writing its rigid body and left at rest (Chenghou
`-249.9,27.9,485.3,86.3`, Sebenco `-163.1,17,207.2,83.4`, Modesto `-310.7,196,-254,14`), eight grabs
0.8 s apart, ours rendered at each grab's camera with `--anim-seconds` = the frame context clock
minus 0.06 s. The grey and coloured phases fall on the same letters on both sides. Frames:
`data/reference/hd-capture/{chenghou-sign-30,modesto-sign-224,sebenco-sign-342}-wcb-on-s100{,-boot2}/`.

**The colour set on these chunks is `VertexColour1`, not the per-vertex light (confidence 90).** HD's
colour lane is normally the program's added light `f[TC1]`, and the two-pair signs' lit picture read
it as that, adding about `1.0` of white light under the marquee. The live draw (Chenghou draw 104,
`scripts/hd-draw-dump.py`) runs

```text
out = fog((TC1 + ambient + sat(N.L) sun) * Texture2 + VertexColour1 * Texture1) / 2
```

with `ambient` `(0.808, 0.729, 0.604)`. Its vertex program takes `TC1` from an RGBE attribute
(`v[3].xyz * exp2(..v[3].w..)`) that no `.rcsmodel` declares (`rcsmodel::Mesh::vertex_light`'s doc).
In the original's own scene target (`0x01920000`, `...-scene-target/`) a cell reads 226 / 200 / 146
and a black grid line, the moving term alone, about 168 / 140 / 20: the linear difference
0.37 / 0.32 / 0.28 is `ambient / 2` = 0.40 / 0.36 / 0.30, so `TC1` is near zero there. Both sign
textures are sampled with sRGB decode on (`ADDRESS 0x60710101`), as ours are. `shade.wesl` now gives
an HD sign no vertex light; `hd_cap_scroll_lit_path` pins it.

Mean over eight frames, ours / original per channel:

| Box | Original RGB | Before | After |
| --- | --- | --- | --- |
| Chenghou letter `1340,232,1450,252` | 200 / 188 / 137 | 1.18 / 1.25 / 1.65 | 1.01 / 1.01 / 1.02 |
| Chenghou letter, boot 2 | 200 / 187 / 143 | 1.20 / 1.27 / 1.61 | 1.00 / 1.00 / 1.02 |
| Sebenco, moving-term mask | 75 / 104 / 132 | 1.22 / 1.14 / 1.13 | 0.95 / 0.99 / 1.04 |
| Sebenco, boot 2 | 75 / 103 / 130 | 1.29 / 1.16 / 1.11 | 1.03 / 1.02 / 1.02 |
| Modesto, moving-term mask | 115 / 113 / 113 | 1.18 / 1.18 / 1.17 | 1.11 / 1.09 / 1.06 |
| Modesto, boot 2 | 121 / 120 / 120 | 1.15 / 1.14 / 1.13 | 1.08 / 1.06 / 1.02 |

The Chenghou wall box agrees to 1 % before and after. Letter boxes under our race HUD, which sits
lower than the original's in these frames, are not comparable and are left out. The masks are the
pixels the moving term changes in our render, so some HUD falls inside them.

**Modesto's glow mask is the moving picture's alpha (confidence 90).** Its
`sign_emissive_glow2uv` block (`#3`, `0x14d0`) samples unit 1 (`sign_colour_glow`, scrolled) into
`H0` and keeps `H0.w`; Chenghou's and Sebenco's write `0`. The original's scene target alpha on
the MODESTO letters carries that picture's banded alpha, and the grid alpha of the lit picture
appears nowhere in it. Ours stamped the lit picture's alpha, the albedo after `cap_scroll` swaps a
sign's two pictures; it now reads the third binding (`mesh::rcs::glow`, pinned by
`hd_vertex_scroll_ground_truth` and the Modesto model digests). The box ratios above are with the
old mask. With the program's mask Modesto reads 1.18 / 1.17 / 1.12 and 1.16 / 1.14 / 1.08 (two
boots), and 1.06 / 1.05 / 1.03 and 1.03 / 1.02 / 0.99 with `--bloom off`.

**Open.** Modesto is 8 to 18 % over with the program's mask. The excess moves with our bloom, but
neither our mask's values against the original's scene-target alpha nor the two blooms were
compared, so which of them it is stays unread. In two of Sebenco's eight frames the original splits a letter into a yellow and a
grey part with a sharp horizontal edge where ours draws one mixed grey, so `Uv1` is not one point
per letter there as "The signs" says, or our tap is a mean.

**Who else has `VertexColour1` in that lane (census, 2026-12-23).** Over the HD circuits' `.rcsmodel`
files (both directions, DATA00 and DATA02), 17 families declare it as their colour set, the lane
our lit path adds as light (which of them our renderer draws down that path was not checked): `cf_tree`, `defuse_occulsion_vert_col_tint`, `tech_de_ra_rocks`,
`constantmaterial_vertalpha`, `and_diffuse_vertex_colour`, `vertxclr_simplespec`,
`uvdistortion_diff_vertexcol` and its two overlay forms, `dc_whiteplasticanim`, `cf_treetrunk`,
`tech_de_ra_rock_floor`, `and_rocktosand`, `water_test_2`, and the signs. Of the two-UV ones only
`and_rocktosand` and the signs appear. Whether a program takes the lane as light or as a tint was
read for the two two-pair signs and the two Tech De Ra rock materials ("Tech De Ra's rock is a
vertex-weighted blend"; the lane is a weight or a tint there, not a light); the rest were not. **The one-pair `cf_chenghou_sign`** takes it as a factor on the picture, "The one-pair sign's
colour" below.

**2048 (and its DLC copy of these circuits): checked, differs.** Its pair signs' colour lane is the
tint alone and its models do not set `vertex_colour_is_light`, so their lit picture still takes
white, and their mask is untouched. **Omega:** `cf_chenghou_sign` is not wired; its models do not
set the flag either.

## The hex lights (2026-12-23, `hd-still-surfaces`)

Amphiseum's `animhexlights` (slots 229, 325, 326, 329; 3,204 triangles, 27 to 58 units from
the racing line at the nearest). Vertex blocks `@0x1e60`, `@0x2880`, `@0x6cb0` write
`Uv2.x + Speed time` (`0x31182e0d`: 1.5 on 229 and 326, 0.5 on 325 and 329) beside `Uv2.y`
and `Uv1`; fragment blocks `@0x2030`, `@0x2a60` (lightmapped), `@0x6f60` run (90):

```text
out = fog(D(Uv1) (tintBase light + glow E(Uv2.x + Speed time, Uv2.y))) / 2
```

`D` is unit 0, `E` unit 1 (`dc_gradient_c`), `tintBase` `0xef18f362` and `glow` `0x7611a2d8`
(`(1, 1, 1)` on all four). Wired in `mesh::rcs::cap_scroll` as `Program::HexLights`. The
generic reading had added `E` at `Uv1`, which lit white rims on the pipe boards; they are
gone. Compare pair `hd/the-amphiseum`: mean grey 4.81 to 4.61, RMSE 0.053 to 0.051, edge
score unchanged at 0.42. Tests: `hd_vertex_scroll_ground_truth::
amphiseums_hex_lights_bind_their_tints_and_speed` and `hd_cap_scroll_lit_path`.

**2048: not shipped** (no `animhexlights` in its packages). **Omega: checked, applies, not
wired** (`data02.psarc` ships `AnimHexLights{,_1,_2}`, GCN, unread).

## The Anulpha tower's ribbons are a `time`-scrolled, noise-warped helix (2026-11-30, `anulpha-tower-anim`)

The tower on Anulpha Pass (axis x = -646.2, z = -183.4, y 18 to 90) showed
smooth blue double helices here and **crackling electric arcs that change every
frame** in the original. Measured against RPCS3 (build 0.0.43-20574, two cold
boots, Racebox Time Trial, craft parked at x -400 facing the tower, HUD byte
cleared). Frames, records and the side-by-side sheet:
`data/reference/hd-anulpha-tower/` (`sheet-boot1-seq2.png`: original, ours,
the law below; `motion-map.png`: per-pixel change over 2 s). They are on the
capture machine only: the private reference repository's allowlist ignores that
path.

### Every motion the tower shows

| Motion | Authored source | Rate | Ours | Confidence |
| --- | --- | --- | --- | --- |
| Ribbons crawl and change shape (two cylinders, radius 13.05 and 9.25, each drawn twice; slot 552, `cf_plasma_glow2`) | vertex program `time` | 1.000 texture units/s, period 1 s | drawn (2026-12-01, "Wired" below) | 92 |
| White rings spin | `Anim Transform` `Disk_0`, `_3`, `_6`, `_9` (rotation keys) | 360 degrees per 8.333 s (500 keys at 1/60 s) | drawn | 90 |
| White rings rise and fall | the same nodes' translation keys | per node, 8.333 s loop; y 19.6 to 46.0, 47.0 to 61.0, 57.0 to 84.0, 22.6 to 87.0 | drawn, in place at the same clock | 85 |
| Outline rings turn slightly against their ring | `Disk_2`, `_5`, `_8`, `_11` (children, rotation keys) | a few degrees | sampled with the parent | 75 (authored; not resolved in the frames) |
| One ring mesh (`Disk_12`) jitters 1.1 units in y | translation keys, 0.1667 s loop | 6 Hz | sampled | 70 (authored; the captures are too coarse to see it) |
| Central column, disc faces, metalwork | no `time` in any block of `cf_alpha4glow` (15 vertex, 21 fragment) or `diffuse_emissive_alpha` (30, 27), no node, no texture track | none | static, as the original's | 85 |

No `ParticleSystem` node is in this `.vex` at all, and the ten `wopoint` lights
beside the tower hang under static `Transform` nodes, so no particle or light
animation is authored there (90). `mt_additive_glow` and `_outline` (the rings,
slots 580 and 581) have no `time` in any block.

### The ribbon program, read

Vertex block #3 (`0x1170`, the variant the scene resolves; 5 of 15 vertex blocks
declare `time`, no fragment block does), fragment block #3 (`0x1300`):

```text
o[TC3].x = v[2].y - time          ; ADD, no multiply: rate 1
o[TC3].z = v[2].x
o[TC3].w = v[2].y * 0.3           ; literal
n        = tex(u, 0.3 v).a                 ; static
colour   = tex(u, v - time + n).rgb
         + sat(4 (N.V - 0.75)) * (0.0596313, 0.184326, 0.409912)
```

then fog, `/2`, alpha 1. `u`, `v` are the mesh's own coordinates (attribute
`0x427214fc`). The texture (`cf_plasma_01.gtf`, 256x256 DXT45) has two diagonal
streaks in RGB, which wrap into the two helices, and cloud noise in alpha: the
offset `n` runs over most of a whole tile, which is what breaks the helices into
arcs. The last term depends on the view, not on time.

The two cylinders author `v` in opposite directions over the 71.2 units of
height (radius 13.05: 0.895 at the bottom to -1.279 at the top; radius 9.25:
-0.002 to 1.452), so one pattern flows down at 32.7 units/s and the other up at
49.0 units/s (85, arithmetic on the authored coordinates).

`oag_rcs::rcsmaterial::vertex::Program::clock_rate` reads this block's `ADD`
(rate -1) beside the `MAD` shape, and `literal_product` the `0.3`.

### Checked against the running game

Predictions were written before the first capture. A temporary, uncommitted
shader that computed the formula above was rendered from each frame's own
pushbuffer camera at 20 clock offsets, rings left out (`OAG_SKIP_SLOT=580,581`),
and correlated against the original over the tower: blue minus red, clipped at
zero, less each pixel's 20th percentile (across frames for the original, across
offsets for ours).

Capture: cold boot, Racebox Time Trial on Anulpha Pass, START RACE; write the
player body's pose (`rpcs3_place.write_pose`: position -400, 17.5, -193,
forward -0.99855, -0.04505, 0.02955, up -0.0339, 0.9514, 0.306, speed 0) and 0
to `g_Hud+0x115` ([hud-start-gate](../ghidra/functions/ps3-hdfury-eu/hud-start-gate.md));
then `rpcs3-drive.py capture --shots 12 --interval 0.19 --press none` attached,
`OAG_CAPTURE_FLUSH=2`.

- **Boot 1**, ten frames over 18.5 s: best offset from the scenery clock
  **0.349 s, standard deviation 0.019**, drift 0.00075 per second. A wrong sign
  would move the best offset by twice the time between frames; a wrong rate
  would drift it. So the rate is 1.000 to about 0.2 %.
- **Boot 2**, three frames: best offset 0.10 on the 0.05 grid in all three
  (0.093 interpolated), against **0.075 predicted** from that boot's clocks.
- The prediction: `time` is the boot clock (`flame_clock_s` of the capture
  record), which led the scenery clock by 44.420 s on boot 1 and 40.146 s on
  boot 2. Offset and fraction differ by 0.071 s and 0.053 s, the picture lagging
  the clock read as the HUD's lap clock does (0.055 s, `rpcs3-hd-pair.py`).
  Confidence 85 for the clock.
- Rings: each original frame's ring pattern, on strips either side of the
  ribbons, matches ours at its own scenery clock for 9 of 12 frames (mean
  correlation 0.64, against 0.29 for the other frames' clocks); the other three
  match by eye.

### Wired (2026-12-01, `anulpha-ribbons-wire`)

Slots 552 and 583 are glow-table mode `PROGRAM_PLASMA_RIBBON`
(`oag_mesh::mesh::rcs::plasma_ribbon`). Admission is the shader name
`cf_plasma_glow2` with this fragment shape (one sampler read twice, the first
tap's alpha added into the second's coordinate) and the vertex `ADD`; the rate,
the noise scale, the view gate and the view triple are read off the blocks
(pinned by `hd_vertex_scroll_ground_truth`). The clock is `scene.time` (the
world clock, `--anim-seconds`), so our phase differs from the original's boot
clock, which a player cannot see.

**Not in a Zone race**: all eight Zone variants of the material (blocks #7-#14,
`HalfBrightZoneMode*` and `ZoneTrans*`) declare no `time` and do not sample the
ribbon picture (`ps3-sho.py variants`, `ps3-microcode.py`; 90), so the branch is
off on a Zone program. No original Zone frame of the tower was compared.

Checked live on RPCS3 (0.0.43-20574, one cold boot, same craft pose as above,
`OAG_CAPTURE_FLUSH=2`; the craft drifts down after about 4 s, so the pose is
rewritten before each sequence):

- **State**: the plasma draws blend `0x300`/`0x1` (`SRC_COLOR`/`ONE`, as we
  already did) and unit 0 carries gamma nibble 7 (`0x60710101`), so the sample
  is decoded and the view term is added in linear light.
- **Picture**: 8 frames rendered at each record's own camera with
  `--anim-seconds` set to the value nearest the scenery clock whose fraction is
  `flame_clock_s - 0.06` (rings then up to 0.36 s off). The smooth helices are
  gone and the arcs match shape for shape by eye; ours are brighter and crisper
  than the original's. The original's scene was 1300 px wide that boot
  (throttle level 31), which may account for it (not measured, 40).
- **Numbers**, tower crop, 5 frames, white ring pixels excluded: mean grey
  original 73.6, before 63.1, after 73.9; mean per-pixel grey error 35.1 before,
  25.1 after. Correlation of the high-passed blue-minus-red arc structure with
  the original's own frame 0.08 to 0.41, against -0.02 to 0.06 for the other
  frames' phases, and 0.08 to 0.18 for the still helix before (above ours on one
  frame, so the figure alone is weak there; our render sits 7 px right of the
  grab and was shifted).
- **The column's colour is the view term** (88): median RGB of a column strip,
  frame at lap clock 12.9 s: original 74/112/188, ours 70/121/201, ours with the
  view term zeroed 57/82/119. A second frame: 104/153/249, 99/154/255,
  83/104/187. The earlier test shader's shortfall is closed.

### Other `time` materials HD draws still

`cargo run -p oag-render --example hd_time_census -- data/images/hdfury-ps3-eu-dec.iso`
lists every drawn slot of the 16 circuits whose resolved blocks declare `time`:
586 slots, 91 material names. **176 slots, 56 names, have no texture track, no
clocked glow entry, no program mode and no clocked role bit** in our scene
(2026-12-01, with the crowd, the start beam and the laser-rail caps wired).
That is a static check: each row is a candidate, none rendered or compared
against the original. The largest by triangles, then the ones sharing the
ribbons' vertex shape (`time` added straight to a coordinate):

| Material | Slots / triangles | Where | Ribbons' vertex shape |
| --- | --- | --- | --- |
| `cf_constantcolourglow_ramp_02`, `_03` | 6 / 21,526 | Tech de Ra | yes, "The Tech De Ra gantry holograms" |
| `reflectplane_dc_seawateredging` | 4 / 6,513 | Vineta K, `03_track` | no |
| `cf_laserrail_cap` | 14 / 5,469 | Sebenco Climb, Sol 2 | **yes**, on `Uv2`; wired ("The laser-rail caps") |
| `cf_anulpha_glow` | 13 / 5,346 | Vineta K, Ubermall, Anulpha Pass | no (fragment) |
| `dc_flashingglow` | 1 / 630 | `03_track` | **yes** |
| `cf_startbeam_glow` | 18 / 614 | all 16 | **yes**, wired ("The start beam") |
| `cf_plasma_glow2` | 2 / 262 | Anulpha Pass (the tower, and slot 583) | **yes**, read above and wired |
| `cf_waterfall` | 1 / 220 | Vineta K | **yes** |
| `jd_landinglights` | 2 / 212 | Chenghou Project | **yes** |

The ribbons' wiring covers none of the others by itself: only `cf_plasma_glow2`
runs this fragment program. The shared part is the vertex reader.
`cf_plasma_glow` (`02_track`, Sol 2) and `cf_plasma_glow3` (Anulpha Pass slot
550) read `time` in the fragment program.

**2048 and Omega: checked, applies, not wired** (2026-12-01). 2048's DLC1
`Anulpha_Pass` and Omega's `15_anulpha_pass` both ship `cf_plasma_glow2`, and
both run HD's law.

- **Omega** (GCN pixel program `Shdr @0x3224` of
  `data01.psarc`'s copy, `cargo run -p oag-rcs --example gcn_dump`; 80): the
  tap at `(u, 0.3 v)` for alpha, the second at `v + n - time`, `sat(4 N.V - 3)`
  times (0.059632, 0.184296, 0.409982) added, fog lerp, alpha 1. The coordinate
  is computed per pixel, and no `/2` closes it.
- **2048** (GXP fragment program 1, `scripts/vita-usse.py disasm` and the
  literal records; 70, the listing's register operands are partly unread):
  the same two taps and `time` subtraction, `0.3`, `-3` and `4` in its
  literals, the view triple **doubled** (0.119, 0.369, 0.820 as half floats),
  and the sample squared (the Vita's gamma-2 decode) before the term is added.
  The term is then multiplied by a literal `0.5`, so the added colour is HD's; `cf_plasma_glow3` scrolls its second tap at
  `v + 0.5 t + n` and adds `(1 - N.V)` times its own tint (70).

Neither title is wired for these on the Vita-lineage side: a still, unlit picture did not score better on the Anulpha pairs
(`2048-material-params.md`, "The HD-lineage boards, walls and arcs that stayed dark"), and the law needs a shader mode.

### The crowd

Wired 2026-12-01 (`hd-crowd-bustle`). `nr_crowd_bustle`, 33 slots / 310,070
triangles on 10 circuits, all bound (`mesh::rcs::crowd_bustle`, glow-table mode
`PROGRAM_CROWD_BUSTLE`; per-circuit slot counts pinned by
`hd_vertex_scroll_ground_truth`). The law, from the six distinct block pairs
the circuits resolve (vertex `0x2530`, `0x23c0`, `0x29a0`, `0xa550`, `0x8d10`
and `0x8940`; confidence 90 after the live reads and pixel fit below):

```text
n      = tex0(uv * lodScale + 0.05 * time).g     ; unit 0, decoded on fetch
sprite = tex1(uv + n * noiseScale)               ; colour and alpha
```

`uv` is attribute `DiffuseUvs` (`0xb67dc4be`), `lodScale` (`0x18a719bf`, 0.04,
0.07 or 0.1) and `noiseScale` (`0xf139ff6d`, 0.005 to 0.02) are the material's
own parameters (names by CRC preimage), `0.05` is a literal of the vertex block
moved into a temporary before the clock multiplies it
(`vertex::Program::scrolled_product`), unit 0 is `crowdnoise.gtf` (64 x 64,
sampler `0x0379ee32`) and unit 1 the avatar atlas (`0x11cb4f74`). **The alpha
test sees the shifted texel**, so the cutout moves with the figure. The
depth-only variant (fragment `0x1750`) samples the same shifted coordinate, and
**the Zone variants bustle too** (fragment `0x33b0`: `time` and `lodScale` as
patched constants, the same `0.05` literal, noise on unit 2, sprite on unit 3),
unlike the tower's ribbons.

Live on RPCS3 (0.0.43-20574, one cold boot, Amphiseum Time Trial, one frame
dumped with `scripts/hd-draw-dump.py`, the draws named by
`scripts/rsx_fp_match.py` as `nr_crowd_bustle#5`):

- vertex constants of the crowd draws: `c[460] = (0, 0.05, 0, 0)` (the literal),
  `c[464] = 0.1` (the material's `lodScale`), `c[463] = 595.8` (`time`);
- both units' `SET_TEXTURE_ADDRESS` is `0x60710101`: wrap, gamma nibble 7, so
  the noise is **sRGB-decoded on fetch**. Omega's copy of the noise is sRGB-typed.

To repeat the read, from a `serve` sitting in a race:
`scripts/hd-draw-dump.py <dir> t1`, `scripts/rsx_fp_match.py <dir> t1 <dir
holding the extracted nr_crowd_bustle.rcsmaterial>` to name the crowd's draws,
then `scripts/rsx-draw-list.py <dir> t1 --from N --to N --samplers --const 460`
(also `--const 463` and `--const 464`).

**The phase, and the pixel check.** `time` is not the world clock our scene
uses (`c[463]` read 595.8 where the world clock was under 540). It runs on the
frame context clock, `flame_clock_s - 0.06` as the tower's ribbons found. Each
HD pair records that clock, so shifting our world clock to it predicts which
render should match the original's crowd, and the prediction was computed before
rendering. Mean absolute error against the original over the pixels the crowd
change moves. The shift added to the pair's `--world-clock-offset` is
`delta = (flame_clock_s - 0.06) - (offset + ticks / 60)`, taken mod 20 into
-10..10; re-render with `compare-rerender-ours.py`'s `rerender` on copies of
the pairs, one built before the change (the still column and the mask) and one
after:

| Circuit | Still crowd | World clock (as shipped) | Predicted phase | -0.5 s | +0.5 s | +5 / +10 / +15 s |
| --- | --- | --- | --- | --- | --- | --- |
| Amphiseum | 10.41 | 12.66 | **7.70** | 10.15 | 12.25 | 9.94 / 10.37 / 10.18 |
| Modesto Heights | 15.97 | 13.89 | **10.63** | 21.41 | 14.82 | 19.16 / 17.68 / 19.47 |
| Metropia | 8.99 | 10.59 | **4.19** | 7.74 | 7.85 | 9.66 / 9.39 / 9.10 |
| Moa Therma | 13.47 | 15.20 | **11.23** | 19.87 | 13.22 | 13.62 / 13.03 / 12.58 |
| Tech de Ra | 10.32 | 11.34 | **9.24** | 10.21 | 10.48 | 11.56 / 10.56 / 11.28 |

A 1 s sweep of the whole 20 s period on Amphiseum has no other value under 9.6.
With the noise sampled undecoded, the predicted phase scores 9.02, 15.27 and
7.10 on Amphiseum, Modesto and Metropia, against 7.70, 10.63 and 4.19 decoded.
This fits the shift, its direction, the decode and the rate against the
original's own pictures: at these clocks of about 100 to 120 s a rate 1 % off
is a phase error of over 1 s, and the table already misses at 0.5 s.

**The crowd stays on our world clock** (`scene.time`), as every other HD `time`
material does, so its phase differs from the original's boot-relative clock; a
player cannot see that. A pair's crowd pixels can therefore score worse than the
still crowd did (the "World clock" column), within the spread other phases
give. Re-rendering the 14 circuit pairs with builds from before and after, the
whole-frame rmse is identical to three decimals on all of them. The mean grey
error that moves, before to after: Amphiseum 4.74 to 4.79, Metropia 2.79 to
2.82, Moa Therma 2.62 to 2.64, Tech de Ra 4.02 to 4.03, Modesto Heights 3.96 to
3.93, Sebenco Climb 3.93 to 3.92.

A direct two-time capture was inconclusive: a frame series of the original at a
pinned craft pose showed no more motion in the crowd (0.8 px) than in static
structure, because the camera never held still. Motion over time is therefore
not shown by screen capture; the phase fit is the evidence.

Our `--anim-seconds` 0 and 5 now differ (Anulpha grid camera, crowd only: 623
pixels; the Amphiseum pair camera: 153,623), and a lit-path test
(`hd_crowd_bustle_lit_path`) pins the clock term, the decode, the 20 s period,
the moving cutout and the Zone case.

**2048 and Omega: ported** (2048 2026-12-21, Omega 2026-12-23;
[2048-material-params.md](2048-material-params.md), "The crowd"). What was first read:

- **Omega** ships `NR_crowd_bustle.rcsmaterial` (and `_1`, `_2`,
  `_normal_2` variants) with `crowdnoise.gnf` on its HD circuits. Its pixel
  program `Shdr @0x3fc4` of `15_anulpha_pass`'s `Crowd/NR_crowd_bustle`
  (`cargo run -p oag-rcs --example gcn_dump`; 85) computes
  `n = noise(uv * lodScale + 0.05 * time).g` and reads the sprite at
  `uv + n * noiseScale`, per pixel. The noise is BC7 sRGB.
- **2048** ships `fc08_Effects_Crowd.rcsmaterial` and `crowdnoise.gxt`. GXP
  fragment program 1 of the DLC1 `Chenghou_Project` copy (`vita-gxp.py dump`,
  `vita-usse.py disasm`; 70, operand registers partly unread, the one float
  literal is 0.05) reads `lodScale`, `time` and `noiseScale`: `uv * lodScale`
  plus a `time` product, the green **squared** (the Vita's gamma-2 decode),
  scaled by `noiseScale` and added to `uv` for the sprite, then a kill.

Neither draws it moving in ours.

## The laser-rail caps scroll their glow through the second UV set (2026-12-01, `hd-laserrail-cap`)

`cf_laserrail_cap` (14 slots / 5,469 triangles: Sebenco Climb 84 and 323, Sol 2
23, 31, 65, 132, 178, 200, 202, 246, 283, 300, 306 and 343). The resolved race
programs were read on both circuits (`scripts/ps3-microcode.py`; the variant
keys are from `scripts/ps3-sho.py variants`): Sebenco vertex `0x1770`/`0x1f70`
with fragment `0x18e0`/`0x2100`, Sol 2 `0x1cd0`/`0x24d0`/`0x8760` with fragment
`0x1e40`/`0x2660`/`0x8980` (the ambient, the lightmapped and the vertex-lit
variants). All agree:

```text
colour = D(uv1).rgb * light + D(uv1).a * E(uv2.x, uv2.y + time).rgb
```

then fog and `/2` like every `HalfBright` program. `D` is sampler `0x3bdc0403`,
`E` is `0xa2d555b9` (`cf_laserrail_grad.gtf` or `cf_laserrail_grad_red.gtf`), and
`light` is each variant's own lambert, ambient or lightmap term. The vertex
block writes `ADD o[TC1].w, v[8].wwww, c[time]` (the vertex-lit block writes it
into `o[TC3].y`), and `v[8]` is the packed attribute `0x1aefe524` = `(Uv1.xy,
Uv2.zw)`, so the rate is 1 texture unit per second and the coordinate is the
**second** UV set, not the first. Confidence 88 for the law, from the programs;
no frame of the original was compared.

The Zone variants run the timed vertex blocks with their own fragment programs
(`0x31c0`, `0x3a60`, ...), which do not sample `E` (their samplers are
`0x00e5b679`, `0x1f6f85a3`, `0xd5e000d1`), so a Zone race adds nothing (90).

### Wired

All 14 slots are glow-table mode `PROGRAM_CAP_SCROLL` (39,
`oag_mesh::mesh::rcs::cap_scroll`): `E` on the third binding, `Uv2` in the
chunk's second coordinate pair, the term added after the light and gated by the
diffuse alpha, the clock `scene.time` (`--anim-seconds`), so our phase differs
from the original's boot clock. Admission is the shader name, the fragment
`MAD D.wwww * E + D` and the vertex `ADD` on `Uv2.y`; the rate is read off the
block (`hd_vertex_scroll_ground_truth`, `hd_cap_scroll_lit_path`). The glow is
decoded like every colour unit; its gamma nibble was not read live (60).

It is not `PROGRAM_LIGHTMAPPED_SCROLL` (mode 32): that one scrolls a coordinate
built from the first UV set and admits lightmapped slots only, while the caps
scroll `Uv2` and ship ambient, lightmapped and vertex-lit programs.

**What was drawn before:** the lightmapped slots (Sebenco 84, Sol 2 23, 31,
200, 202, 246, 283, 300, 306) showed no glow at all. The ambient and vertex-lit
slots (Sebenco 323, Sol 2 65, 132, 178, 343) had the generic emissive add:
`E` at the **first** UV set, still.

**Picture** (`oag-game --race --track 'Data\Environments\10_Sebenco_Climb\track.vex'
--camera-pose=-194,26.5,-38,-0.73,-0.23,-0.64,0,1,0 --camera-fov 60 --ticks 30
--anim-seconds t`): the two emitter rings on each rail post were dark and
identical at t = 0 and 0.5 (0 pixels differ); they now light as concentric
rings in turn over the 1 s period (3,324 pixels differ between t = 0 and 0.5).
On Sol 2 the large round emitters and the tower lamps light the same way. **No
frame of the original was compared**: to check, cold-boot Racebox Time Trial on
Sebenco Climb, write the craft's pose beside the rail posts near
(-202, 22, -45) (`rpcs3_place.write_pose`, recipe as the ribbons' above),
capture a dozen frames 0.19 s apart, and render ours at each frame's camera and
`flame_clock_s` fraction. Predicted: each ring lights once a second.

**Other materials on the same fragment programs, still generic:** the shader
census (`docs/rendering/shader-census.md`) gives `cf_offset_animated_lights`,
`cf_blimplights_anim` and `jd_landinglights` the ambient cap program
(`e5a857af3daed20a`, 28 chunks), and `cf_offset_animated_lights` also the
lightmapped one (`47a6c4ed6fe8cdbe`, 4 chunks). Their vertex programs were not
read, so they are not admitted.

### 2048 and Omega: checked, applies, not wired

Both ship `cf_laserrail_cap` for Sebenco Climb and Sol 2.

- **Omega** (`data08.psarc`, Sebenco copy, ambient variant: vertex `Shdr
  @0x2e44`, pixel `@0x33a4`, `cargo run -p oag-rcs --example gcn_dump`; 80):
  the vertex program adds `time` to `Uv2.y` (`v_add_f32 v11, s1, v11`), and the
  pixel program computes `Texture1.rgb * ambient + Texture1.a *
  Texture2(Uv2 + (0, time))`. HD's law, and no `/2`.
- **2048** (`dlc1.psarc` Sebenco copy, GXP programs #2 and #3,
  `scripts/vita-usse.py disasm`; 70, interpolant-to-register pairing read from
  the listing): the vertex program adds `time` to `Uv2.y`, the fragment adds
  `Texture1.a * Texture2^2` to the lit `Texture1^2` (the Vita's gamma-2
  decode). The last instruction's scale constant is unread.

## The start beam scrolls one texture a second in `v` (2026-12-01, `hd-startbeam-glow`)

`cf_startbeam_glow`, the red laser over the start line: 18 slots, 614
triangles, on all 16 circuits (one slot each, three on Anulpha Pass; blend
`SRC_COLOR`/`ONE`). Read off the vertex and fragment blocks the scene resolves,
every circuit's, with `scripts/ps3-microcode.py` and `scripts/ps3-sho.py`, and
checked against two original frames (below).

**The ordinary race (confidence 92).** The vertex block adds `time` to `v` and
the fragment block is one tap of the one picture (sampler `0x3bdc0403`,
`cf_startline.gtf`), fogged:

```text
o[..].u = v[2].x
o[..].v = v[2].y + time               ; ADD, no multiply: rate 1
out     = lerp(fogColour, tex(u, v + time), fog) / 2,  alpha = tex.a
```

The destination lane differs by circuit, every one sampled as the second
coordinate: `TC1.w` on Vineta K, `02_track`, `03_track`, Chenghou, Ubermall,
Sebenco, Sol 2 and Anulpha Pass; `TC4.y` on Modesto Heights, Talon's Junction,
Tech de Ra and `zone_1` to `zone_4`; `TC5.w` on Amphiseum. The `TC4.y` and
`TC5.w` programs also add an interpolator to the fogged sample; the vertex
block fills it from a literal `(0, 0, 0, 0)`, so it adds nothing.
`time` is the engine clock in seconds, so the picture repeats every 1 s.

**A Zone race (confidence 85).** The material's `HalfBrightZoneMode*` variants
move the clock from the vertex block, which copies `uv` unchanged, into the
fragment block:

| Circuits | ZoneMode fragment | What a player sees |
| --- | --- | --- |
| 12 race circuits | `ADD R2.w, v, time` then `TEX H0.w`: only the picture's alpha is sampled; the colour is the Zone surface | the colour holds still (the blend ignores the alpha) |
| `zone_1` to `zone_4` | `ADD R3.y, v, time` then `TEX H6, R3`: the whole picture at `(u, v + time)`, with the Zone colour added where it is black | the beam scrolls as in an ordinary race |

**Wired** as an `AnimTrack::Scroll([0, 1])`, rate read off the block
(`oag_mesh::mesh::rcs::vertex_scroll`, the path the authored-rate scrolls
already take; no shader change). Admission is the shader name with the
fragment shape above: the same vertex `ADD` is shared by programs with unread
fragments (`cf_laserrail_cap`, `jd_landinglights`, `dc_flashingglow`,
`cf_waterfall`), and `cf_plasma_glow2` scrolls in its own fragment program.
`hd_vertex_scroll_ground_truth` pins every slot on every circuit.

- `hd_time_census` before and after: exactly the 18 beam rows gain a track; one
  other row (`jd_uvanim_emissivealphamultiply`, Sebenco) changes its track index
  only.
- Renders (1280x720, Anulpha Pass grid, only the beam's material,
  `OAG_ONLY_MATERIAL=startbeam`): `--anim-seconds` 0 against 1.0 differ in no
  pixel (the period), 0.25 against 0.5 in 8,395 pixels. The full frame shows
  the bright dashes travelling along the beam.
- Zone renders of the same: 0 pixels differ between 0.25 and 0.5 on Talon's
  Junction and Anulpha Pass, 1,650 to 4,964 pixels on `zone_1`, `zone_2` and
  `zone_4`, matching the table above.
- **Known small difference**: on the arenas the original samples its Zone
  textures at the unscrolled coordinate; our Zone path reads the animated one,
  so the Zone colour added in the beam's black texels slides with it.

**Checked against the original's frames** (the HD comparison pairs' RPCS3
grabs, `data/reference/compare-page/hd/`, each at the grid with the beam in
view and the frame clock `flame_clock_s` recorded). Predicted before measuring:
ours matches best at `--anim-seconds` fraction `frac(flame_clock_s - 0.06)`,
the ribbons' presented lag. Each pair's `ours.flags` were rendered at 20
fractions in steps of 0.05, and the high-passed brightness along the beam,
less its surroundings, correlated with the original's:

| Pair | `flame_clock_s` | Predicted | Best | r at best / median |
| --- | ---: | ---: | ---: | --- |
| `vineta-k` | 96.575 | 0.52 | 0.55 | 0.96 / 0.71 |
| `sebenco-climb` | 108.726 | 0.67 | 0.70 | 0.99 / 0.93 |
| `metropia` | 100.308 | 0.25 | no clear peak | 0.95 / 0.93 |

On the first two the bright segments match by eye, shape for shape, at the best
fraction. Two grabs with different clocks both land 0.025 s behind
`flame_clock_s` (within one grid step of the prediction), so the sign (`+time`),
the 1 texture unit/s and the boot clock hold (confidence 85 for the clock). A
negated `time` would put the two at 0.45 and 0.30. Metropia's floor behind the
beam dominates its profile and decides nothing.

Our clock is the scenery clock, not the original's boot clock, so a pair's
beam phase is arbitrary and its score moves only by that: over the 17 HD race
pairs re-rendered with and without the beam's track, the largest changes in
mean grey are +0.007 (`talons-assegai-c1`) and -0.006 (`modesto-heights`).

**2048 and Omega: checked, applies, not wired.** Their start-grid laser is
`fc01_effects_vscroll_emissive_alpha_glow` (above, "Omega and 2048 blend with
HD's own factors"), whose vertex programs run the same law:

- **2048** (Altima's copy, GXP vertex program 0, `scripts/vita-usse.py disasm`;
  75, the register naming is read through the disassembler's operand rules):
  the output `v` is `uv1.y + time`. `time` is `sa34`, its parameter's resource
  number; a `-` inside a listed swizzle is an unwritten lane, not a negation
  (a negated operand prints `-` before the register).
- **Omega** (Altima's copy in `omega-eu-patch/data08.psarc`, GCN vertex program
  `@0x2a44`, `cargo run -p oag-rcs --example gcn_dump`; 85):
  `v_add_f32 v9, s1, v9` with `s1` the `time` at constant dword 36 and `v9`
  `uv1.y`.

Ours draws both still: the material authors no rate parameter, and
`inherited_rate` matches authored rates only. Their Zone variants are unread.

## The ship hull's dark materials: a wrong colour-set match, not a wrong vertex class (2026-09-13)

**The diagnosed lead - `skin::variants()` always asking for `Class::Static`
- is refuted for this symptom, measured rather than assumed.**
`crates/render/examples/hd_ship_class_census.rs` walks every `/data/ships/
*/ship.vex` on the disc (37 files, 178 drawn materials) and asks, per
material, which `Class` the file's own table carries and which one the
ordinary lit-race key resolves through. Trying every `Class` instead of only
`Static` moves **zero** of the 78 materials `Static` misses: every ship
material's table carries an identical `Static` and `RigidBody` row at every
feature hash it ships, confirmed at the program level too -
`crates/render/examples/hd_class_fragment_share_check.rs` checked every
`.rcsmaterial` on the disc for a same-feature-hash pair across classes and
found the **fragment** block byte-identical in all 36,257 cross-class pairs
disc-wide (only the *vertex* program differs, and this project's own
position/normal decode does not run it - see `oag_rcs::rcsmodel::Mesh::
positions`). Confidence 92 (an exact arithmetic invariant across many real
files, per the confidence rubric's ceiling for that evidence class).

**The class hardcode is still a real, separate bug, just not this one's.** A
material whose table ships *only* `RigidBody` and no `Static` row at all
never resolves regardless of the fix above -
`data/fe/frontendscene/frontendscene_hd_atg.vex`'s
`basic_vertexemissive.rcsmaterial` (56 chunks) is exactly that case, a
front-end consumer of the same gap tracked separately under `HANDOVER.md`'s
open threads. `crates/mesh/src/mesh/rcs/skin.rs`'s `variants()` now tries
every `Class`
in `Class::ALL`'s order (`Static` first, since it is what most materials
ship), which resolves that one material and, per the paragraph above, changes
no ship's shading.

**The actual cause: `VertexDecl::vertex_colour()` shape-matched a ship's
`VertexColour1` attribute as HD's baked-light colour set.** Every one of the
78 misses wants the `IleVertex` feature (`Features::chunk_word` sees "this
chunk has a colour set" and asks for it), and no ship material on the disc
ships that permutation under any class - `hd_ship_class_census.rs` reports
this exactly, with the shipped feature hashes decoded to prove none of them
carry `IleVertex`. `vertex_colour()` matched by shape (four normalised bytes,
`RSX_UBYTE_NORM`, not named `tangent`) rather than by hash, and that shape
also fits `VertexColour1` (`0x7493d450`) - Maya's own name for a **distinct**
attribute from the `colorSet1`/unnamed-`0x1aaf7631` pair the shape rule was
written for. `crates/render/examples/hd_ship_vcol_dump.rs` found this by
dumping a ship chunk's full declaration; `hd_colour_attr_census.rs` then
swept all 643 `.rcsmodel` files disc-wide and found the population the
original rule's doc comment never saw, because it was measured over Talon's
Junction alone, which has no ship file to carry `VertexColour1`:

| Hash | Name | Chunk attributes disc-wide |
| --- | --- | ---: |
| `0x1aaf7631` | (unnamed) | 13,485 |
| `0x7493d450` | `VertexColour1` | **2,595** |
| `0xdbe5f417` | `tangent` | 5,535 |
| `0xce5cd9d9` | `colorSet1` | 484 |
| `0xed9a85ea` | (unnamed) | 18 |

`VertexColour1` also appears on 10 **track** files sharing the same Maya
authoring pipeline (`01_vineta_k`, `02_track`, `03_track`,
`04_chenghou_project`, `05_ubermall`, `10_sebenco_climb`, `amphiseum`,
`modesto_heights`, `tech_de_ra`, all four Zone circuits) - not on Talon's
Junction, Anulpha Pass or Sol 2, so this page's other disc-wide chunk counts
against those three circuits are unaffected. What `VertexColour1` actually
holds is unread; only that it is not the light term is established.

**Fixed by splitting the question in two, not by narrowing the one method -
the first draft narrowed it and broke a second, real consumer.**
`VertexDecl::vertex_colour()` is still the shape match (four normalised
bytes, not `tangent`) it always was, because
`oag_livery::flare::alpha_ramp` reads `VertexColour1` through exactly
this method (via `Mesh::vertex_light`) for a real and unrelated purpose: the
engine flame's own alpha ramp, `alpha = alpha_scale * (1 - f) *
VertexColour1.w`, per
[engine-flare.md](../ghidra/functions/ps3-hdfury-eu/engine-flare.md). A first
version of this fix narrowed `vertex_colour()` itself to the two colour-set
hashes and shipped green against every test run by hand - until `just
test-data`'s full ground-truth suite caught `hd_engine_flare_ground_truth
::the_flame_carries_an_opacity_ramp_in_its_vertex_alpha` failing with "the
flame's ramp spans 1 to 1, so it is not a ramp": the same physical attribute
is legitimately read for two different reasons, and narrowing the shared
method for one broke the other silently everywhere `just` alone would not
have shown it.

The actual fix is a new method, `VertexDecl::light_colour_set()`, matching
only the two hashes established to be the same colour-set attribute
(`0x1aaf7631`, `colorSet1`), which `Features::chunk_word`/`for_chunk` now
call instead of `vertex_colour()`. `vertex_colour()` itself is untouched, so
the flame ramp keeps reading `VertexColour1` exactly as it did.
`light_colour_set()` excludes it and the second unnamed `0xed9a85ea`
(population too small to identify, excluded on the same "positive reading
only" principle). Confidence 90: exact on the population that explains the
78 misses (`hd_ship_class_census.rs` reports 0 misses left disc-wide after
the fix, restated below), short of the top band because what `VertexColour1`
actually encodes for a *hull* material - as opposed to the flame, where it is
read - is still unread.

**Measured before/after**: disc-wide, 178 drawn ship materials, 535 drawn
chunks.

| | Materials resolved | Chunks covered |
| --- | ---: | ---: |
| Before | 100 of 178 | 234 of 535 |
| After | 178 of 178 | 535 of 535 |

In the running game (`--race --team feisar_c1`), `Data\Ships\feisar_c1\
Ship.vex` moves from "2 of 5 drawn material(s) resolved ... covering 3 of 12
chunk(s)" to "5 of 5 ... covering 12 of 12 chunk(s)", and every other team's
hull in the same frame reaches 100 % as well.

**What resolving buys, and what it does not - read off the newly-resolved
`diffuse_with_specular_from_alpha_n_vcol.rcsmaterial`'s microcode**
(`crates/render/examples/hd_ship_material_dump.rs`, `Ambient` key, `Static`
fragment `@0x3df0`). Its declaration does take `constantAmbientColour` and
both `directionalLight0*` parameters - so once resolved it is no longer
misclassified as emissive or ambient-only, and `mesh.wgsl`'s `NO_AMBIENT`/
`NO_SUN` bits (previously left unset by default, because they are only ever
set from a resolved declaration) are now the *read* answer instead of an
accidental default that happened to agree. **But the material's own name is
literal**: block `#49` is a third `TEX`, on **unit 2** -
`TEX H1.zw, R1.zzzz unit2` - which is the specular-from-alpha sample the
name promises, and `oag_render`'s `skin::picks`/`skin::roles` only ever bind
a colour and an alpha lane off units 0 and 1 (`docs/formats/rcsmaterial.md`,
"A texture slot names its sampler" above). So this material draws correctly
lit by the constant ambient and the sun now, but its own specular-from-alpha
term is not painted - a genuine, separate gap the fix does not close, not a
place the fix under-delivers. Confidence 80 on the microcode read (decoded
mechanically, one block, not cross-checked against a second material of the
same family). `specular_exponent()` reads `0.0` on this block, unpatched by
`SpecularPower` (not among the block's 8 declared parameters), so it falls to
`mesh::DEFAULT_SPECULAR_EXPONENT` - consistent with `docs/ghidra/functions/
ps3-hdfury-eu/renderer.md`'s "Ships have no Lambert diffuse either" bucket
for a real, unexplained `0.0`.

## Talon's Junction's magstrip floor was black because its material was never asked to resolve at all (2026-09-13)

**The player report was exact**: the flat-black road panel a few dozen units
ahead of `data/reference/hd-capture/talons-matched/03.png`'s camera is where a
magstrip section's own floor material sits, and it is a **second, distinct**
material from `etched_glass_tech` - `materials/mag_effect_loop_opaque.rcsmaterial`
(the base, opaque pass) painted under `materials/mageffectloop.rcsmaterial`
(a blended, `ALPHA_FROM_SECOND` glow on top), both naming
`mag_emiss_floor_seethru_talons.gtf` as their primary texture and
`dds/dc_iridescent_gradient.gtf` (the same ramp `etched_glass_tech` uses) as
their second.

**Identified by tint, confirmed by chunk-count.** `OAG_TINT_MATERIALS=1` at
the matched pose decodes the black region's pixel (`(255, 3, 74)`) to material
slot 330 at a squared error of 9.4 against a next-best candidate at 20.7 -
`mag_effect_loop_opaque`. `crates/render/examples/hd_slot_check.rs` on that
slot read **`no resolved variant`** and **`0 chunk(s)`**, even though a
752-triangle opaque draw calling itself out by that exact texture sits 0.98
units from the camera's forward ray (`OAG_NEAREST=1`).

**Why zero chunks: the chunk-counting pass never walks a chunk's extra
surfaces.** `oag_rcs::rcsmodel::Mesh::extra_surfaces` is a second (or later)
material painted over the *same* geometry as a chunk's own `.material` -
`Mesh::surfaces()` is `once(self).chain(extra_surfaces.iter())`, and
`mesh/rcs.rs`'s real emit loop already walks it ("Every surface, as the
world-space pass does"), which is how the 752-tri opaque draw reaches the
screen at all. But `mesh/rcs/skin.rs`'s `variants()` and `flips()` each built
their own `chunks_of`/`decl_of` map by iterating `model.meshes` directly -
only the *first* surface of every chunk - so a material that is exclusively
an extra surface (never a chunk's own top-level `.material`, which
`mag_effect_loop_opaque` is: `mageffectloop` is the chunk's primary surface,
`mag_effect_loop_opaque` its extra one) reads as zero chunks and falls into
`variants()`'s "declared and never drawn" branch, which skips resolving a
variant for it - not a permutation the resolver asked for and missed, one it
never asked for at all. `roles()`/`picks()` then answer for a slot with no
resolved variant exactly the way they do for a genuinely-unused one: `packed
= slots::DEFAULT`, `Pick::default()` (entries 0/1), no `ADD_SECOND` /
`NO_AMBIENT` / alpha-channel reading - none of the material's own microcode
runs.

**Fixed**: both maps now walk `model.meshes.iter().flat_map(rcsmodel::Mesh::surfaces)`
instead of `&model.meshes` (`crates/mesh/src/mesh/rcs/skin.rs`). This is a
resolver-counting fix, not a shading addition - it lets `variants()` attempt
the lookup it already knows how to do, using the class/feature fallback and
`Static`-first order this page's "What selects a variant" section already
established, for a slot that used to be skipped outright.

**Measured, not just built.** `mag_effect_loop_opaque` now resolves to
`fragment@0x6ae0`, decoding to `ADD_SECOND | NO_AMBIENT`, `alpha_channel=3`,
`material_index=1` into `Model::materials` - the second texture (the
iridescent ramp) is a tinted glow **added** to the albedo, un-ambient-lit,
still sun-lit. Disc-wide on this one circuit the fix moves Talon's Junction's
own report line from **286 of 302** drawn materials resolved (929 of 983
chunks) to **423 of 439** (1,759 of 1,813) - 137 more materials, because every
extra surface anywhere on the circuit was subject to the identical bug, not
only this one. A ship hull sample moved too (`feisar_c1/Ship.vex`: 12 of 12
chunks covered → 16 of 16) with `variants_unshipped` still 0 both times - the
bug existed on ships as well, it simply never left one of their materials
unresolved because no ship hull sampled happens to have an extra surface
whose material misses every fallback class.

**Screenshot verdict**: rendering `oag-game` at the matched frame `03` pose
before and after (`--camera-pose` from `03.json`'s own `render_with` line)
turns the panel from flat, uniform black into a textured surface with a
visible iridescent band where `ADD_SECOND`'s glow term is strong - closer to
the reference's continuous lit grey/white grid, but **not a match**: the
reference shows the whole panel lit, and this renders lit unevenly, still
dark over most of its area. That gap is not this bug. `mag_effect_loop_opaque`'s
resolved block (like `etched_glass_tech`'s own block #7, "Talon's Junction's
missing floor is a glass floor" above) is a five-sampler reflective combine -
units 0 through 4 - and this renderer's `skin::picks`/`skin::units` bind only
two of them (`first_unit`/`second_unit`). The other three - a specular-style
map at unit 3, the paraboloid-reflection-coordinate unit 2, a facing term at
unit 4 - are read by the fragment decoder and not routed to a texture bind,
the same "no route to draw it" gap this page already records for the glass
family under "The glass family's second slot: traced, not solved" and
"Talon's Junction's missing floor is a glass floor" above. **Not invented
here**: no stand-in was added for the unbound units - draw nothing for a role
nothing binds, per CLAUDE.md's rule.

**The falsifier, answered.** Does `mag_effect_loop_opaque` (or the same
extra-surface shape) draw correctly anywhere that is not a magstrip? Yes -
the fix is general, not magstrip-specific: the resolved-material count moved
on ship hulls too, which have no magstrip at all, so the *bug* is a plain
resolver gap and the *symptom* (black exactly at a magstrip) is this
particular circuit's own choice to author a magstrip floor as a two-surface
chunk (opaque base + blended overlay) rather than a coincidence with
`etched_glass_tech`'s separate, already-diagnosed glass-family gap. The two
are related only in that both bottom out in the same missing sampler
routing, not in cause.

**Collision class**: not checked directly this session - `docs/rendering/shadows.md`'s
`Floor`/`MagFloor` collision filter answers a physics query, not a draw-call
question, and the render-side identification above (tint plus chunk-level
geometry match, 0.98 units from the camera's own forward ray) already pins
the chunk without it. Left for whoever routes the remaining sampler units, if
it turns out to matter which collision class the same chunk carries.

**Confidence 95** on the root cause and the fix (read directly in
`crates/mesh/src/mesh/rcs/skin.rs`, confirmed by `hd_slot_check`'s
before/after and by the disc-wide report-line count change, gated by
`just`/`just test-data` both green - 3,452 and 4,242 tests, 0 failures,
`hd_ship_hull_material_ground_truth` and
`a_material_slot_never_needs_two_different_variants` both still pass). **Not
95+**: this is a code-level finding about this project's own renderer, not an
RE claim the confidence rubric's runtime-trace ceiling is written for, and
the remaining sampler-routing gap was not itself re-measured against RPCS3
pixel-for-pixel this session.

## A trackside wall panel drew solid black because its picture was its glow decal (2026-09-13)

**Amphiseum's two angled trackside wall panels either side of the road drew
flat black, at every position along the circuit that draws them.** Unlike
Talon's Junction's magstrip floor above, this is not a resolver miss: the
matched-camera pose's own load report already read **641 of 641 drawn
material(s) resolved** for this circuit before this fix, and still does
after it (640 of 640 building `track.vex` alone through `scene_from`, which
does not also walk the speedup/weapon-pad passes the race's own report
line does) - so "is it resolved at all" was never the question here.

**Identified by tint, the same way the magstrip floor was.**
`OAG_TINT_MATERIALS=1` at the matched pose (`data/reference/hd-capture/
amphiseum-matched/00.json`) decodes both panels' flat colour to
`materials/track_wall.rcsmaterial` (slot 549 of `track.vex`'s 641, hue
distance 1 against the next-best candidate). `OAG_ALBEDO_ONLY=1` reads the
same solid black - which for most materials would say "the art itself is
dark" (the technique `rcsmaterial.md`'s per-material probe section already
established), but is a **false read for a lightmapped material specifically**:
`OAG_ALBEDO_ONLY` clears `GpuVertex::lit`, which takes `mesh.wgsl`'s
"prelit" stand-in path and skips the lightmap/sun/ambient sum entirely, so a
lightmapped surface's *unlit* diffuse tells you nothing about its *lit*
appearance. `OAG_SKIP_MATERIAL=track_wall.rcsmaterial` and
`OAG_ONLY_MATERIAL=track_wall.rcsmaterial` were the deciding pair instead:
skipping it removes exactly the two panels (nothing else moves), and
isolating it alone reproduces the same solid black shape end to end - so the
geometry is real, resolved, and lit, and the picture itself is wrong.

**The material's own sampler table names four entries, and the renderer was
reading the wrong one.** `oag_rcs::rcsmodel::Material::samplers` for slot 549
is, in file order:

| Entry | Sampler hash | Name (preimage) | Bound `.gtf` |
| --- | --- | --- | --- |
| 0 | `0xb1f2a176` | `EmissiveTexture` | `track_wall_emissive.gtf` - **95%+ solid `(0,0,0)`** off a 50-point grid sample, one small hexagonal highlight |
| 1 | `0x3bdc0403` | `Texture1` | `ds_wall01_cs.gtf` - the panel's real diffuse+specular, a detailed grey structural texture |
| 2 | `0xa2d555b9` | `Texture2` | `ds_wall01_rh_n.gtf` - a tangent-space normal map |
| 3 | `0x37b5db58` | `lightmap` | this circuit's own baked-lighting atlas |

`mesh::rcs::skin::picks`'s lightmap branch - the one that runs for any
material `Material::lightmap_entry()` finds a lightmap on, which this one is
- does not read the microcode at all: it picks the surface's albedo as
"whichever entry is first, by position, that is not in `NOT_A_PICTURE`".
Nothing excluded `EmissiveTexture` before this fix, so entry 0 won by being
first, even though the material's *own* sampler name says outright that it
is a glow, not a picture, and entry 1's name says outright that it is. The
lightmap/ambient/sun sum this renderer computes for the slot was correct the
whole time; it was multiplying a near-solid-black decal into it instead of
the panel's real diffuse.

**Fixed by excluding the hash, the same way the glass family's ramps and
normal maps already are.** `EmissiveTexture` joins
`crates/mesh/src/mesh/rcs/skin.rs`'s `NOT_A_PICTURE` list - it is one of
the 38 preimages this page's own "sampler names, by preimage" table above
already carries, grouped there under "Light" beside `lightmap` and
`shadowMapTex`, and a disc-wide binding census
(`crates/render/examples/hd_emissive_texture_bind_census.rs`) agrees with
the name independently: swept over all seven archives, every one of its 71
distinct bound paths reads as a glow, an advert or a gradient by its own
file name - `*_emissive.gtf`, `*_e.gtf`, `advert_*.gtf`, `dc_grad*.gtf` -
never a plain diffuse. The exclusion only matters when a *better* entry
exists later in the table to fall through to: a material where
`EmissiveTexture` is the only populated entry is unaffected, because
`position` finds nothing past it and `unwrap_or` still answers entry 0.

**How much of the disc this shape covers**: exactly **25 lightmapped
material slots disc-wide** name `EmissiveTexture` positionally first with a
better entry after it
(`crates/render/examples/hd_emissive_first_census.rs`, swept over all seven
archives and 8,129 lightmapped materials) - all 25 on Amphiseum's own
`track.rcsmodel` and `track_reversed.rcsmodel`, split across the two files.
No other circuit's own `track_wall.rcsmaterial` (or any other lightmapped
material) authors its sampler table in this order, which is why this bug
never showed on Talon's Junction: that circuit's own `track_wall.rcsmaterial`
had a different, already-documented bug instead (the coordinate-flip case
`skin.rs`'s `flips` doc comment carries), on a file authored differently by
the same artist team.

**Measured before/after** at the matched pose (`scripts/hd-frame-compare.py
--pair-dir data/reference/hd-capture/amphiseum-matched --pose 00` renders;
before/after crop means are a direct pixel mean over the panel's own screen
rectangle, not the script's own road/sky/distant-geometry boxes, which
straddle other content too):

| Panel | Reference | Before | After |
| --- | ---: | ---: | ---: |
| Right (x∈[980,1250], y∈[380,550]) | 0.470 mean luma | 0.062 | **0.458** |
| Left (x∈[30,300], y∈[380,550]) | 0.165 mean luma | 0.274 | 0.292 |

The right panel goes from a 0.41-point gap to a 0.01-point one - solid black
to a close match. The left panel barely moves and stays brighter than the
reference; that box sits closer to the crowd stands
(`materials/nr_crowd_bustle.rcsmaterial`, a different material entirely,
already over-bright in both the before and after render) and to this
circuit's own overall darkness gap the "matched-camera comparison" section
of `renderer.md` tracks separately (+0.04 to +0.19 across Amphiseum's own
whole-frame regions) - neither of which this fix touches or claims to.
Talon's Junction pose 00 is unmoved: its own `track_wall.rcsmaterial` never
matches the `EmissiveTexture`-first shape, so `hd-frame-compare.py --pose 00`
on `talons-matched` reads the same numbers this fix started from.

**Confidence 92** on the cause and the fix (an exact sampler-table read
against a 38-preimage table already at confidence 90+, a disc-wide binding
census with zero counter-examples, and a before/after screenshot at the
matched pose) - short of the top band because the *why* a material author
would order the table this way on exactly one circuit's `track_wall`
remains unread; the *what* is not in question. Pinned by
`hd_amphiseum_wall_material_ground_truth.rs`
(`every_track_wall_slot_binds_its_own_diffuse_not_its_glow_decal`), confirmed
to fail against the pre-fix code.

**What is still open on these two panels**: the colour is closer, not
identical - ours reads a flat grey where the reference reads a brighter,
more saturated cyan/white, the same direction (not magnitude) as the
circuit-wide darkness gap `renderer.md` already tracks as a separate,
unresolved thread. Nothing here touches that thread's own candidates.

**The crowd stands are a different material, over-bright in both the before
and after render, and not this fix's to close.** Amphiseum's stands draw
through `materials/nr_crowd_bustle.rcsmaterial` (a cutout list, sampling
`hd_textures/crowd/crowd_avatars_22x4.gtf`, a tiled crowd-figure sprite
sheet) - not `EmissiveTexture`, not lightmapped, not touched by this fix
at all. A crop over the stands region at the matched pose reads **0.42-0.46
mean luma both before and after** against the reference's **0.18-0.19** -
the *opposite* direction from the panel bug (too bright, not too dark), and
consistent with the pair-level "Amphiseum reads +0.04..+0.19 brighter
overall" reading already recorded as the circuit's own general darkness/
brightness gap, not a symptom this material's own microcode was read for.

## A ship hull's own normal map stopped glowing as an additive layer (2026-09-13)

**`mesh::rcs::emissive::emissive` treated any material whose fragment program
structurally accumulates hardware unit 1 as a glow, whatever texture
`Pick::aux` actually loaded there.** On a ship hull that texture is
routinely the ship's own normal map - its tangent-space unpack (`MAD dst,
src.<component>, 2.0, -1.0`) trips the same self-referencing `MAD`/`ADD`
register-reuse shape a real additive glow has, feeding ordinary Blinn-Phong
lighting arithmetic rather than an accumulate. See
[hd-ship-materials.md](../rendering/hd-ship-materials.md), "Finding 1,
resolved", for the full mechanism, the disc-wide before/after counts, the
guard test and the player-eye screenshots - not repeated here.

**The one thing worth restating on this page**: the fix reads the role of
the sampler `Pick::aux` *actually* resolved to
(`material.samplers[pick.aux].0`), not of whatever a `Declared`
cross-reference says sits at hardware unit 1 independently of `Pick::aux`.
The two disagree on `tunnel_fx_noalpha` - it declares `SpecularTexture` at
unit 1 and its own `EmissiveTexture` at unit 2, while `Pick::aux` (no
lightmap, an untraced alpha lane) resolves to the emissive one, the texture
this material genuinely glows with. Asking about hardware unit 1 there would
have refused a real, working glow - measured before landing, not assumed.
Confidence 90.

## The glass floor's routing question is settled, and it was neither open hypothesis (2026-09-17, `lane-hd-glass`)

**Read directly off the disc, not inferred.** `hd_glass_sheen_census.rs --params etched_glass_tech` against
`talons_junction/track.vex` gives `etched_glass_tech.rcsmaterial`'s own sampler table in table order:

```text
0x94b2b285 (no preimage, the facing ramp) -> dc_iridescent_gradient.gtf
0x3bdc0403 (Texture1)                     -> glass_etched_tech.gtf   (the etched grid)
0x37b5db58 (lightmap)                     -> None
```

and the resolved lit-race variant (`fragment@0x5ef0`, `StaticQuake` class, feature `0x56c94426`) declares
exactly `0x3bdc0403@unit0`, `0x94b2b285@unit2`, `0x9edd3243@unit1` (`paraboloidReflectionTex`) - both real
textures, at the exact units block #7's traced microcode samples them ("Talon's Junction's missing floor is a
glass floor" above, `@0x2b`/`@0x19`).

**The grid binds `Texture1`, never `lightmap`.** Two sections above ("A texture slot names its sampler" at
line ~1292 and "Acted on 2026-08-24, additively") state that `glass_etched_tech.gtf` names sampler `lightmap`,
which no variant declares - that claim is **stale**, superseded the same day by "Corrected hours later"'s
pairing fix a few sections earlier on this same page, and was never updated to match it. Left as written there
rather than edited, per this project's own rule that a correction is a new dated section, not a silent rewrite;
this section is that correction. The `lightmap`-hash entry is real, but it is the material's **third** sampler
entry and carries no path (`None`) - an ordinary "left at whatever the engine binds" entry, per
`oag_rcs::rcsmodel::Material::samplers`'s own doc, not a binding for the grid at all. A pre-correction
off-by-one pairing is what put the grid's path beside that empty entry's hash in the earlier reading.

**So neither hypothesis the open routing question stood on holds.** The
record's word is exactly the binding it appears to be (`Texture1`, not `lightmap`), and the variant this
project resolves is the right one - it already declares both of the material's real samplers, at the units the
traced microcode reads them from. Confidence **95**: read directly off the shipped record and the shipped
variant, on the same terms "Talon's Junction's magstrip floor was black" above claims that number for - a
code-level finding about this project's own renderer, not an RE claim the confidence rubric's runtime-trace
ceiling is written for.

**The real gap was downstream, in `mesh::rcs::skin::picks`, and it is a `Pick` collision, not a hash
mismatch.** This material's colour lane traces to more than one unit (`Texel::Mixed`), so the load-time albedo
fallback (`NOT_A_PICTURE`, above) picked the grid - the one entry not on that list - for **both** of this
renderer's bindings: the alpha lane also resolves to the grid's own unit, so `aux` collapsed onto `albedo`
(`.filter(|&i| i != albedo)` clears it, then `.or(default.aux)` puts it right back on the same entry), and the
ramp - the material's own primary `Material::texture` - was never bound to anything. `crates/mesh/src/mesh/rcs/glass_sheen.rs`
is the fix: a fact-based classifier (exactly `{Texture1, one facing-ramp hash, paraboloidReflectionTex}`
declared, colour `Mixed`, alpha at `Texture1`'s own unit - none of it a material name) that routes `picks()` to
`albedo = ` the ramp entry, `aux = ` the grid entry instead, ahead of the generic fallback. Swept disc-wide
(`hd_glass_sheen_census.rs`, all four PS3 archives): **6 materials, 15 chunks**, three circuits -
`etched_glass_tech.rcsmaterial` (Talon's Junction, `tech_de_ra`) and its sibling `etched_glass.rcsmaterial`
(`modesto_heights`), every one keyed on the same ramp hash (`0x94b2b285`) - the other two facing-ramp hashes
never co-occur with `Texture1` and `paraboloidReflectionTex` in one declared set, so the classifier does not
pull in the unrelated `blue_metal` family.

**`mag_effect_loop_opaque.rcsmaterial` does not classify, and that is correct, not a miss.** Its own resolved
block (`fragment@0x6ae0`) declares five units - a fourth real texture (`ds_mag_wave_c.gtf`, unit 3), the grid
and the ramp on *different* units than here (grid at unit 1, ramp at unit 4), a fog-idiom wrapper
(`EX2_SAT` against a `1.44269`-scaled term - the shape `scripts/ps3-microcode.py`'s own docstring names), and
an alpha lane this project's decoder reads as `Texel::Untraced` rather than a resolved unit. "The same
five-sampler reflective combine as `etched_glass_tech`'s" (this page's 2026-09-13 section, above) is true only
as a family resemblance - close enough to place the routing gap there, not close enough to reproduce it.
Drawing it from `etched_glass_tech`'s own traced combine would be inventing a program this project has not
read, which `CLAUDE.md` rules out; `glass_sheen::classify` does not match it, and it is left classified as "a
different combine" but undrawn. `docs/formats/rcsmaterial.md`'s own line ~710 read `op3D` as seen only in
`etched_glass_tech`; `mag_effect_loop_opaque`'s block #7 carries it twice more (`@0x43`, `@0x60`, both writing
the discard register `R63`), a free correction found while tracing it for this comparison.

**Verified as a player would, and it is strictly additive.** `oag-game`'s recovered camera at
`data/reference/hd-capture/talons-matched/03.json` frames the *magstrip* panel, not this material (confirmed
2026-09-13, above) - rendering that exact pose before and after this change is **byte-identical**
(`frame03-before.png`/`frame03-after.png` under `data/reference/hd-capture/talons-glass-lane/`, gitignored;
1,175,040 of 1,175,040 pixels equal). Rendering that pose with only `etched_glass_tech` drawn
(the pose this page's "Talon's Junction's missing floor is a glass floor" section already used) shows the same
six chunks - the material's alpha, and therefore its screen coverage, is byte-for-byte unchanged (`grid.r` was
already the alpha before this change, reached through `ALBEDO_FROM_SECOND`'s absence rather than
`ALPHA_FROM_SECOND`'s presence, the same value through a different path) - only their colour moves, from the
flat grid picture to the traced sheen: `vertexLight * ramp + ramp`, plus the grid's red as an additive term and
the output alpha, reproducing visible iridescent colour variation across the ramp's own hue range rather than a
flat picture.

**Three things this pass leaves out, all named rather than guessed shut.**

1. **The per-material constant `c`** (`ADD H4.xyz, H2, {c}` in block #7 - parameter `0x512f8e65`, no preimage).
   Read off the model's own parameter table: `[0.26562, 0.26562, 0.26562, 0]` on `etched_glass_tech` - real and
   non-zero, not a no-op to drop silently. `ramp` stands in for `ramp + c` in `mesh.wgsl`'s combine. Not wired
   this pass: it needs the same per-material plumbing `GpuVertex::specular_exponent` already has (a vertex
   field, a `vertex_attr_array!` slot, threading through `MaterialSetup`), and `mesh.rs`/`mesh/rcs/skin.rs`/
   `mesh_render.rs` had 10, 59 and 88 lines of headroom respectively under `scripts/check-file-size.py`'s
   1,000-line cap - not enough to add a fourth per-material float in the same change as the routing fix without
   a further split none of those files' own shape suggested cleanly. Next action: add the field the same way
   `specular_exponent` did (patch-checked against this parameter's hash via `Program::patches`), then read it
   in the combine in place of the bare `ramp`.
2. **`vertexLight`'s exact composition is not fully reproduced.** Traced, it is
   `f[TC0] + f[TC1] + f[TC5].x * (sun.colour * N.L)` - the third summand is read outright (`@0x02`/`@0x05`:
   `DP3_SAT` against the sun direction, `MUL` by the sun colour, exactly `scene.light.sun * ndl` this file
   already computes as `sun_diffuse`) and wired as such, weighted by `in.texcoord.x` (`f[TC5].zw` is already
   established as `in.texcoord`, line 830 above, making `f[TC5].x` the same attribute's first component).
   `f[TC0]` and `f[TC1]` are a stated approximation, not a reading: both stand in as `in.colour.rgb`, the one
   per-vertex light term this project already decodes for every HD material - on the same terms this file's
   own second-texture coordinate ("The second texture is sampled at the diffuse coordinate...") is already a
   stated approximation rather than a reading. The paired **vertex** program (which would say what `f[TC0]` and
   `f[TC1]` actually carry) was not traced this pass.
3. **`paraboloidReflectionTex`'s reflection tint** was left out here (the map is engine-supplied). It is wired:
   "The glass floor's reflection" below.

## The magstrip floor scrolls a wave texture off the engine clock (2026-10-05, `lane/magstrip-floor-anim`)

**The player report**: "Magfloors themselves also have some (texture?) animations
on their own, at least in the latest title." The law is in the fragment programs,
and it is one law for the whole family.

**Which materials.** `crates/render/examples/hd_mag_params.rs` sweeps all four PS3
archives for fragment variants declaring the wave sampler `0x85c9fd48`
(`ds_mag_wave_c.gtf`), the emissive sampler `0x1202d8df`, `time` (`0x906b67ba`),
`Colour` (`0x02ab9f07`) and a scale `k` (`0x220cf0e6`) together: `mageffect08` and
`mageffect08_floor` (Talon's Junction, Amphiseum, Modesto Heights, `02_track`,
`03_track`), `mageffectloop`, `mag_effect_loop_opaque`, `chevron_pulse` and
`mageffect_modded` (Ubermall). Talon's Junction's wall `mageffect08` (94 variants)
declares the wave and `Colour` but **not** `time` or `k`: it is not scrolled by this
law and is left alone.

**The microcode** (`scripts/ps3-microcode.py fp-file`; `mageffectloop` block `@0x6b20`,
`mag_effect_loop_opaque` `@0x6ae0`, `mageffect08_floor` `@0x61d0`, all lit blocks;
unlit block #2 of `mageffectloop` has the same lines):

```text
MAD  R.xy, uv, {k}, time      ; time added, no multiplier, to BOTH axes
TEX  wave, R.xy               ; ds_mag_wave_c.gtf (unit 3, or 4 on mageffect08)
TEX  e, uv                    ; the emissive picture (1202d8df)
m = e.rgb + e.a * (wave - e.rgb)
d = e.rgb / (1 - m * Colour)  ; MAD 1 - x*c, RCP, per channel
```

`time` is the engine's seconds clock ([renderer.md](../ghidra/functions/ps3-hdfury-eu/renderer.md),
"the engine's own parameter table"), so the wave **repeats exactly once a second on a
diagonal**: measured on `oag-game`, frames 60 ticks apart match to 1 pixel of the
panel region, frames 15, 30 and 45 ticks apart differ by 49k, 59k and 62k.
Talon's Junction authors `k = 0.2` and `Colour = (0, 1, 0.147)` on the loop pair and
`(0, 0.861, 0.127)` on `mageffect08_floor`: only green and blue take the dodge, which
is why the panels swing to green-white as the band passes. The wave texture is a
horizontal bright band (about 10% of its height) over vertical streaks. Talon's
`mag_emiss_*` pictures carry alpha 255 everywhere, so `m` is the wave itself there;
the lerp is implemented as read for circuits that author real alpha.

**The floor loop pair's combine** (`mag_effect_loop_opaque`, `mageffectloop`, which
this page called "open" on 2026-09-17), same blocks:

```text
grid = tex(a2d555b9).x                ; glass_etched_tech.gtf, unit 1
ramp = tex(cc98c527, -dot(N, V))      ; dc_iridescent_gradient.gtf, unit 4
colour = vertexLight * grid * (ramp + c) + (grid + ramp) * d     ; c = 0x6c57ba63
alpha  = grid
```

`vertexLight` is the same `f[TC0] + f[TC1] + f[TC5].x * sun * N.L` the glass sheen
reads (the same approximation: `in.colour`). `c` is `0.67188` here. Left out, named:
the `paraboloidReflectionTex` term (unit 2, engine-supplied, no probe here), as
`glass_sheen` leaves it.

**Wired as** `mesh::rcs::mag_wave` and `slots::MAG_WAVE` / `slots::MAG_LOOP`
(`MATERIAL_SHIFT` 17 to 19): the emissive picture rides in the third binding (the
`pad_masks` slot, which no wave material shares with a pad), the wave in a new
fourth (`Model::wave_maps`, binding 4), `Colour`, `k` and rate 1 in the material's
`Emissive` entry (and `c` in its `offset` on the loop pair). The matched pose
`talons-matched/03` now draws the blue grid with translucent panels the original's
frame shows, where it drew black over a rainbow ramp before; `ADD_SECOND` is cleared
on these materials because their second texture is not an additive glow.

**Chosen, not measured** (no confidence): the dodge's divisor is floored at 0.05 and
the result clamped to 1, because `Colour.g = 1` and the band reaches 1 so the quotient
diverges and a black texel gives `0/0`; the RSX saturates at 8 bits. `uv` stands for `f[TC3]`/`f[TC5].zw` on the same unproven-equality terms
`skin::roles` already states.

**Tests.** `crates/mesh-render/tests/hd_mag_wave_lit_path.rs` (no disc: the pixel swings
with `scene.time` and repeats at +1 s) and `hd_mag_wave_ground_truth.rs` (Talon's
builds the bindings and classifies the loop). **Not done:** a reference capture of
the moving strip from RPCS3 (the stills agree with `03.png` in layout only; the rate
is from the code), 2048's Vita `mageffect08` program, and the `mageffect08` floor's
own diffuse-plus-normal-plus-lightmap composition (only the wave term is added to it).

## The magstrip taps are decoded on fetch, and the wave runs on the frame clock (2026-12-26, `hd-magfloor`)

**The report:** at Moa Therma, Chenghou and Metropia the original's floor is dark blue with orange rings; ours
had turquoise plates, a pale floor and yellow rings.

**Read live, confidence 95.** RPCS3 0.0.43-20574, `hd-timetrial-moa-therma-harimau-std-start-2611`, one frame by
`hd-draw-dump.py`, programs named by `rsx_fp_match.py` against the circuit's `.rcsmaterial` files, units printed by
`rsx-draw-list.py --samplers`. Moa Therma's floor draws (indices 146, 147 of the frame and eight more) run
`mageffect08` fragment block #7. Its `SET_TEXTURE_ADDRESS` words:

| unit | sampler | word | gamma nibble (bits 20-23) |
| --- | --- | --- | --- |
| 0 | diffuse `28e981a4` | `0x60710101` | 7, decoded |
| 1 | normal `d9d6922d` | `0x60010101` | 0, raw |
| 2 | **emissive `1202d8df`** | `0x60710101` | **7, decoded** |
| 3 | `37b5db58` | `0x60010101` | 0, raw |
| 4 | **wave `85c9fd48`** | `0x60710101` | **7, decoded** |

So `e` and the wave reach the dodge in linear light (alpha raw), and the program adds `d` to the lit diffuse before
the fog and the closing `/2`, outside the light multiply. Ours fed the stored bytes into that linear sum, so a
`(1, 0.5, 0)` ring texel drew yellow and the floor's blue rose to turquoise. 2048's programs square both pictures
and Omega's sample decoded, so all three now reach one decode (`shade.wesl`).

**The clock.** `time` is engine parameter 0, the frame context's global seconds clock, not the scenery clock a pair
records as `world_clock_offset_s`. On Moa Therma Reverse the two differ by half a period, so a pair drew the band
half a second out. `--flame-clock` (which every HD pair already passes) now also drives the wave, through the second
lane of the scene block's `time`; in a race both lanes are the same clock.

**Measured** over mean absolute grey of whole HD frames against the original, tour pairs rendered by one build each
side.

**Scores** (20 of the 144 HD tour pairs move, none worse; summed mean grey of those 20 from 347.9 to 144.8). Box means in
levels per channel, chosen on the originals:

| pair | original plate | before | after |
| --- | --- | --- | --- |
| Moa Therma Reverse 17 % | 44 50 71 | 70 190 194 | 46 52 75 |
| Moa Therma Reverse 83 % | 33 38 56 | 69 186 190 | 32 38 54 |
| Chenghou Reverse 17 % | 24 29 38 | 68 80 84 | 25 31 40 |
| Metropia 50 % | 29 35 43 | 80 85 77 | 28 35 43 |
| Metropia Reverse 50 % | 120 58 36 | 187 143 87 | 92 57 36 |

**Open: Metropia's red.** `02_track` authors `Colour = (1, 0.75, 0)`, so red rides the wave. Ours reaches 75 to 95
for the box's red across a +/-25 ms pin around the recorded clock and drops to 22 a quarter period away, against the
original's 120. Lifting our clamp of `d` to 1 does not move it. A second capture at a pinned frame clock would separate
phase from law.

**2048 and Omega: checked, applies, same output.** Their branches decoded already, so their shader result is
unchanged; no 2048 or Omega pair passes `--flame-clock`.

## A Zone race draws the magstrip family without its wave (2026-10-05, `hd-zone-magfloor`)

**The report from play:** a Zone race on Talon's Junction no longer looked like it did before the wave
landed. Cause: `slots::MAG_WAVE`/`MAG_LOOP` replaced the shaded result outright, so the strip floor drew
exactly as in Time Trial while the walls and sky took the Zone grade.

**What the original does.** The six wave materials (`mageffect08`, `mageffect08_floor`, `mageffectloop`,
`mag_effect_loop_opaque`, `chevron_pulse`, `mageffect_modded`) each ship `ZoneMode` fragment variants. Those
declare `zoneColourTint`, `zoneEffectInner` (and `Outer`), the zone textures, the grid and the paraboloid
reflection - and **no wave sampler (`0x85c9fd48`), no emissive picture (`0x1202d8df`), no `time`, no iridescent
ramp (`0xcc98c527`)**. Read with `scripts/ps3-microcode.py fp-file` on Talon's `mag_effect_loop_opaque`,
block #15 (`@0xbb40`): the colour is `light * (zoneTex * zoneEffect + zoneBase * rim^10 + zoneBaseAlt *
rim^5 [+ grid-alpha glow]) + reflection`, the same Zone surface every other material gets. So in Zone the
strip is recoloured by the stage, not scrolled. Census: `crates/render/examples/hd_zone_variants.rs` prints
the per-variant table; `hd_zone_wave_census_ground_truth.rs` asserts no Zone variant of any wave material
declares the wave, across all four PS3 archives. Not one exception, so one gate serves the family.

**Wired as** a `scene.zone.enabled == 0.0` condition on both branches in `mesh.wgsl` (the wave dodge and the
floor combine); the floor then falls through to the generic Zone surface. A branch, not a mix: the Time Trial
frame at the lead's matched pose is byte-identical before and after. Test:
`hd_mag_wave_lit_path::a_zone_race_draws_the_strip_without_its_wave` (fails without the gate).

**Not done:** an RPCS3 Zone frame of the strip for a side-by-side (the decoded program is the evidence); the
Zone variant's own grid-alpha glow term and paraboloid reflection are not drawn (as off Zone); whether the
Zone floor's alpha (`@0x82 MOV H0.w`, a literal the decoder prints as 0) means anything for a blended pass.

**In a Zone race the sheen is not run.** `etched_glass_tech`'s ten Zone variants (blocks 10 to 19) sample no facing ramp, so
`ramp_sheen` is off when the Zone surface is (`shade.wesl`; `hd_zone_wave_census_ground_truth`,
`no_zone_variant_of_a_facing_ramp_material_samples_the_ramp`;
[detonator-look.md](../ghidra/functions/ps3-hdfury-eu/detonator-look.md), "Track fog and the glass floor").

## The Zone glass program (2026-11-25, `det-zone-glass-reflection`)

**Read** with `scripts/ps3-microcode.py fp-file` on `etched_glass_tech.rcsmaterial` (Talon's Junction, `DATA00`), `etched_glass`
(Modesto Heights) and `etched_glass_amph` (The Amphiseum). Their Zone variants are the blocks that sample the zone textures
(`0xd5e000d1`, `0x1f6f85a3`): ten per material (`etched_glass_tech` blocks 10 to 19). Block 10 (`@0x7b30`, vertex-lit) reads:

```text
N = normalize(TC0.w, TC1.w, TC2.w)          V = normalize(TC2.xyz)
light = TC0.xyz + 0x81db67ea + sat(N.sun 0x02df31e5) * 0x2dba643d           @0x09..@0x18
rim = 1 - |V.N|                                                               @0x12
surface = zoneTex(uv' ) * zoneEffect + zoneBase * rim^5 + zoneBaseAlt * rim^10   @0x19..@0x33
glow = sat(2 |N.y| - 1) * (1 - depth) * zoneEffect.w * lookup(unit 3 -> unit 4)  @0x37..@0x45
r = reflect(V, N); uv = (0.25 + ..., 0.5 + 0.5 r.y)                          @0x0c..@0x35  (the hull's dual-paraboloid address)
R = paraboloidReflectionTex(uv) * iblScalePower; R = lerp(R, luma * ibl, ibl.w) @0x3c..@0x4c
grid = Texture1(TC4).x                                                        @0x50
rgb = (fog(light * surface + glow + grid * 0x5e5b1937 * R) + TC1.xyz) / 2      @0x51..@0x5a
alpha = grid                                                                  @0x54
```

**Coverage, confidence 80.** Every Zone block of the three materials that is not a `ShadowToAlpha` redraw (6 per material; the
redraws declare `shadowMapTex` `0x730df9ee` and write `1 - shadow`) takes its output alpha from the `Texture1` grid's own unit.
Census: `hd_zone_wave_census_ground_truth::the_glass_floors_zone_variants_take_the_grid_as_their_alpha` (`output_texels()[3]`
against the declared unit, all 30 Zone blocks). Two independent readings agree: the census and the hand read above. Not
confirmed live. **Wired:** `shade.wesl` keeps the sheen's alpha (the decoded grid red) on a glass chunk in Zone, vertex-lit as well
as lightmapped. Until then only the lightmapped one did, and Talon's vertex-lit floor drew opaque in Zone. Test:
`hd_shadowed_track_redraw::a_vertex_lit_glass_floor_keeps_its_grid_coverage_in_zone` (blended over black, the Zone colour under
a grid of red 96 is the full-grid colour times `decode(96)`; red without the change).

**The reflection term, read and not drawn.** Every Zone block samples `paraboloidReflectionTex` (the circuit's sky,
`mesh::sky_paraboloid`) under the weight `0x5e5b1937` and the engine's `iblScalePower` (`0x7480de6d`). The two families
gate it differently. On `etched_glass_tech` and `etched_glass` the weight multiplies the grid's red
(`MUL H0.w, H1.xxxx, {w}`, block 10 `@0x51`). On `etched_glass_amph` it multiplies the reflection alone (`MAD H2.xyz, H6, {w}, H2`,
block 10 `@0x50`), and four of its Zone blocks declare no `Texture1` at all. **The tint, unread when this section was first written, is read live below.**
The hulls' value is `(2 * Track.Base Colour Highlight, 1)` ([zone-hull-light.md](../ghidra/functions/ps3-hdfury-eu/zone-hull-light.md)),
`(0.314, 0, 0, 1)` at Detonator stage 1. But scenery glass on Moa Therma read `(1, 1, 1, 0)` in the same frame where hulls read
`(4, 4, 4, 0)` ([hd-track-tone.md](../rendering/hd-track-tone.md)), so the hull's value is not the glass's. The draw-hook read of the constants it asked for is the next paragraph.

**The tint and weight, read live (2026-11-25, `det-zone-glass-tint`, confidence 85).** RPCS3, two boots (restores of
`hd-detonator-talons-feisar-grid` and `-grid-late`, Detonator on Talon's Junction, Feisar), one frame each, `hd-draw-dump.py` with
`HOOK_LIGHT=1 HOOK_FP_LEN=0x800`, the live fragment program matched to `etched_glass_tech` by opcode stream
(`rsx-fp-match-material.py`), its patched constants read with `ps3-fp-live.py`:

| read | block | `iblScalePower` `0x7480de6d` (slots) | weight `0x5e5b1937` (slot) |
| --- | --- | --- | --- |
| grid state, draw 527 (1767 indices, blend on) | #15 (`@0xa470`, lightmapped) | `(1, 1, 1, 0)` (`0x4d`, `0x4f`, `0x51`) | `(1, 0, 0, 0)` (`0x6f`, `MUL H0.x, grid, {1}`) |
| late state, draw 236 (924 indices, blend on) | #10 (`@0x7b30`, vertex-lit) | `(1, 1, 1, 0)` (`0x44`, `0x4a`, `0x4d`) | `(1, 0, 0, 0)` (`0x52`) |

So the program adds `grid * sky(reflect)` unscaled and un-desaturated (`.w` 0): the scenery glass's tint, as on Moa Therma, not the hull's
stage-driven `(0.314, 0, 0, 1)`. Unit 1 of both draws is a 512x256 `A8R8G8B8` target (rect `0x02000100`, format `0x00018529`, local
offset `0x054c0000`), the circuit's `paraboloidReflectionTex` ([hd-track-tone.md](../rendering/hd-track-tone.md), "What
`paraboloidReflectionTex` is"); read through the GDB stub on both states it holds the same daytime sky (mean `(40, 64, 64)`), the cube's bytes,
not a Zone-graded one. Dumps and the map: lane scratch only.

**Drawn with those values, it makes the picture worse; not wired.** `shade.wesl` given `grid_linear * 1 * sky(reflect(-V, N))` inside the
Zone glass arm's `lit_linear` (the `zone_glow_term` slot, ahead of the fog, `output_scale` applied), a test that failed without it (a full-grid
Zone glass chunk with a grey sky bound draws brighter than with none), and the three Detonator pairs re-rendered: `mines-ahead` box
`x1170..1300 y375..465` **9.23 to 20.55** mean abs grey (ours `(39.4, 8.7, 6.3)` to `(51.7, 31.0, 28.5)`, the original `(46.4, 12.6, 8.7)`), whole pair
14.43 to 14.72, `pad` 8.47 to 8.54, `cannon-volley` 15.06 to 15.30 (against the previous lane's own renders). The crops show the grid's lines
reflecting a grey-teal sky in ours where the original's are dark brown: the original shows essentially no sky on that glass although its
program multiplies by 1. Reversing the normal changes nothing (`reflect(I, -N)` equals `reflect(I, N)`). The causes not yet separated: the draw the
pairs show runs another program than the two read (the matcher found one glass draw per frame, in a grid-state frame, not a pair's moment), the
program's `fog` factor or `TC1` term hides it in a way ours does not, or our grid sample is brighter than the original's. **Open: one A/B inside the
original** (patch the weight slot of the live program to 0 through GDB and grab the same paused frame twice) says whether the term shows at all.

**Numbers** (`detonator-talons-mines-ahead`, box `x1170..1300 y375..465`: 80 % glass by an `OAG_SKIP_MATERIAL=etched_glass_tech`
diff, the mine's halo outside it; mean absolute grey difference against the original): **9.89 to 9.23**. Mean RGB in the box: ours
`(57.2, 11.7, 8.2)` to `(39.4, 8.7, 6.3)`, the original `(46.4, 12.6, 8.7)`. Whole pairs (mean grey): `pad` 7.62 to 7.61,
`mines-ahead` 13.60 to 13.62, `cannon-volley` 14.15 to 14.18. All of the two pairs' loss sits in two 160x120 cells around the
mine and the structure under the glass (`x960 y360`, `x1120 y480`). There the original draws the large lit mine, and ours draws the
structure behind the now-translucent glass brighter than the original's. `talons` (Time Trial, no Zone grade) is
pixel-identical.

**2048 and Omega: checked, differs.** Neither ships an `etched_glass*` material (see the 2026-10 note above and
[2048-material-params.md](2048-material-params.md): Altima's `track_a_glass_etched` is a texture drawn by
`fc01_emissive_alpha_emistint`, which has no Zone variant family), and no file under the extracted Omega tree names one.

## Talon's race-pair road decals: the teal fill is the wave's phase, and the engine `time` at the capture is unread (2026-10-27, `hd-talons-road-decals`)

**Claim (not met, cause found):** on `hd-race/talons-pack` the large arrow and strip panels on the road draw as filled
translucent teal where the original draws thin white outlines over the dark hex road. **Which draws.** A skip sweep
(`OAG_SKIP_SLOT`, the whole frame's luma change per slot): slot **330** `mag_effect_loop_opaque` (centre strips: 48.3
change in the centre box) and slot **422** `mageffectloop` (the blended pass; 40.2 in the lower-left box), both on
`mag_emiss_floor_seethru_talons.gtf` (1024x512 DXT1: the panels' bluish-grey fill, black outside, alpha 255 but for 0.3 %
of texels), `glass_etched_tech.gtf` (the grid: panel outlines and hexagons) and `ds_mag_wave_c.gtf`. No other slot of 0-439
moves either box by more than 0.1. The program is the one the page already wires (block `@0x6ae0` / `@0x6b20`:
`light * grid * (ramp + c) + (grid + ramp) * d`, `d = e / (1 - m * Colour)`, `m` the wave when `e.a = 1`).

**Since 2026-12-26 the emissive and wave taps are decoded** ("The magstrip taps are decoded on fetch", above), and
the wave runs on the clock `--flame-clock` imposes; the measurements below predate both.

**The teal is the dodge term.** Drawing `(grid + ramp) * d` alone shows all of it; the light term alone is a grey fill.
At the pair's instant ours has `e.a = 1` and the wave's green channel at 1 over every panel (the wave texture is dark
except one bright horizontal band, about 10 % of its height, and `uv * 0.2 + time` puts that band over the whole panel at
`time = 0`), so `d.g = e.g / max(1 - 1, 0.05)` is the divisor floor and the panels glow. Ours' `time` is the race clock
(0 at `--ticks 0`); the original's is **engine parameter 0**, the frame context's global seconds clock
(`engine-trail.md`, "The draw state's two non-material constants": it ran 48.97 to 119.37 in one session, and the two HD
ship frames in `hd-ship-materials.md` read 186.4 and 712.7), not the race clock. Only its fraction matters (the wave repeats
once a second). **Sweep** (`--anim-seconds t`, which also moves the other scenery clocks; mean abs grey difference to
`theirs.png`; boxes A `640,730 120x120` inside the lower-left panel, B `940,300 100x180` on the centre strip, B holds the
original's purple lightning): whole frame 46.63 (t 0.0), 46.80 (0.1), 46.48 (0.2), 46.10 (0.3 to 0.5), 46.19 (0.6), 46.27
(0.7), 46.26 (0.8), 46.44 (0.9); mean luma of B, ours minus theirs, +16.3, +15.6, +7.2, +2.3, +1.0, +0.6, -0.2, -0.5, -0.4,
+9.5 over the same steps; mean luma of A, ours minus theirs, 58.6 at 0.0 and 48.3 to 53.0 from 0.3 on. From about 0.3 to 0.8 the
teal is gone; the panel still draws as a grey translucent fill (term A) lighter than the original's near-transparent
interior and without its bright outline, so **phase explains the colour and not the whole picture** (the whole-frame number
moves 0.5 at best). A phase is not committed: picking the fraction that matches would be fitting the picture.

**What is unread, and where.** The original's `time` at the capture. Its storage is the static vec4 at guest
`0x00c50c20`: entry 0 of the engine parameter table (`hash 0x906b67ba`, kind `0xc000`, value pointer `+0x18`) reads
`0x00c50c20` in every copy of the table in `hd-race-talons-venom-pack.SAVESTAT` (38 hits; the other entries' value pointers
are `0xc490c0`, `0xc49000`, ...). The pair's capture does not record it. **To close it:** at the pair's stop run
`rpcs3-drive.py capture --region 0xc50c20:16` (a `<chain>:<len>` region, `docs/reverse-engineering/rpcs3-capture.md`), read
the four equal big-endian floats `T`, and pass ours `--world-clock-offset (T - race_clock_s)` (that flag moves only the world
meshes' clock, which `scene.time` follows). The savestate itself was not decoded offline: its RAM image is not linear in file
offsets here (a `0x44444444` fill pattern reads as 785.07 as a float and is not the clock; `.rodata` strings are absent).
Unread besides: the paraboloid reflection term (unit 2, the program adds it scaled by `grid`), and the panel's bright outline,
which the original shows at full white and ours draws faint.

**Omega / 2048:** checked, not wired. `2048-material-params.md` lists `mageffect08` as a `time`-only material; Omega's own
wave program is not wired (`omega-status.md`), so the same mechanism (a global seconds clock into a one-second wave) would
apply there and the same unread-clock question follows it. The loop pair on Omega's Talon's Junction was not opened.

## Omega and 2048 draw their see-through materials off the state word (2026-10-05, `transparent-floors`)

Omega and 2048 authored HD's state word on every material (PS4 header `+0x22`, Vita `+0x12`; evidence
and the draw-order key in [`material-state.md`](../ghidra/functions/ps4-omega-eu/material-state.md)),
and `oag_mesh::mesh::rcs::psp2::transparency` routes a textured draw with mode 1 to the blended list and
mode 2 to the alpha-tested list, where before **every** Omega and 2048 draw was opaque.

- **Law recovered:** mode bits as HD (confidence 75), sort priority bits 9 to 11 (75, not yet used for ordering).
- **Chosen, not measured:** the blend equation (alpha-over; Omega's header carries no factor pair - the additive
  family is now HD's own pair by name, see the next section) and the alpha-test reference `0.5` (HD's).
- **Looks:** Tech De Ra's glass tubes now show the crowd through them and its road panels take their see-through
  layer; 2048's cockpit glass and billboard signs draw.
- **Not done:** HD is untouched (its own factor path); the `etched_glass_tech` sheen and `Transparency` param on
  Omega are not read; GCN pixel programs were not read for an alpha source, so a blended draw uses the first texture's alpha.

## Omega and 2048 blend with HD's own factors where the material name is HD's (2026-10-05, `omega-2048-materials`)

The previous section drew every Omega and 2048 blended material alpha-over and left the additive family a
dim sheet. This pass looked for the real equation and found it nowhere in the two titles' own data, then took
the one honest source left: **Wipeout HD authors a factor pair beside the state word, and the three discs
share material names.**

- **Not found in Omega or 2048.** Omega's header holds no pair (see the evidence page
  [`material-state.md`](../ghidra/functions/ps4-omega-eu/material-state.md)). In 2048 the blend is a
  `SceGxmBlendInfo` given at runtime to `sceGxmShaderPatcherCreateFragmentProgram`, whose single wrapper
  `FUN_812f6bee` has 22 callers and none is the model-material pass
  ([`fragment-programs.md`](../ghidra/functions/vita-2048-eu-v104/fragment-programs.md), 80). The one blend table
  readable there (a sprite batcher) holds alpha-over, `SRC_ALPHA`/`ONE` and a reverse-subtract, so the engine
  does draw additive, which the state word cannot say. No GCN pixel program was read: no decoder exists, so the
  **alpha source stays the first texture's alpha, chosen, not measured**.
- **Census (disc, `crates/rcs/tests/hd_lineage_blend_ground_truth.rs`).** HD's blended materials author
  `SRC_ALPHA`/`ONE_MINUS_SRC_ALPHA` on 1,648 of 2,362 and the rest `SRC_ALPHA`/`ONE` (348), `ONE`/`ONE` (144),
  `ONE`/`ONE_MINUS_SRC_ALPHA` (142), `SRC_COLOR`/`ONE` (57), and two odd pairs. Over Omega's five base archives 1,738
  materials are mode 1 on 211 names, 2048's base package 1,481 on 134; 156 and 92 of those names exist in HD. Three HD names
  author two pairs (`basicalpha`, `lambert`, `dc_lightcone`) and are left alone.
- **What ships.** `oag_rcs::rcsmodel::psp2::lineage_blend::INHERITED`: 70 names whose HD pair is single and not
  the default, each a name Omega or 2048 draws in mode 1; `psp2::transparency::route` gives such a draw HD's
  pair through the same `blend_state` HD's own path uses, and every other blended draw stays alpha-over. 363 of Omega's
  1,738 and 260 of 2048's 1,481 blended materials take an inherited pair (`Report::inherited_blend_draws`
  counts the draws, and the load report says so). The ground-truth test rebuilds the table from the three discs, so a dropped,
  added or edited row fails. **Inherited from HD, not measured on Omega or 2048**: no confidence score.
  Names only the two later titles have (388 Omega and 893 2048 blended materials, `fc06_lambert_alpha`,
  `fc01_emissive_alpha_emistint`, `2048_ship_glass_dg`, `2048_engine_additive`, ...) draw alpha-over, chosen.
- **Looks.** Tech De Ra's start beam (`cf_startbeam_glow`, `SRC_COLOR`/`ONE`) and the hex glass band
  (`glass_texture`, `ONE`/`ONE_MINUS_SRC_ALPHA`) change; most of the inherited names are weapon and shield
  effects that a stationary lap never meets, and Altima and Tower, whose floors are `fc01`/`fc12` families HD
  does not have, are byte-identical. HD's `talons-matched/03` pose is byte-identical before and after (the
  code path is Omega and 2048's only).
- **The start-grid laser is inherited by equivalence, not by name.** Altima's red beam across the grid
  (`fc01_effects_vscroll_emissive_alpha_glow`, picture `start_grid_laser_da`) drew as a near-opaque red line:
  routed to the blended list, but alpha-over because no HD material has its name (2048 start-of-race frame, tick 1500,
  proved by hiding material 508 of `altima/track.rcsmodel` in a local patch: `OAG_SKIP_MATERIAL` is not honoured on the
  psp2 path). The census over 2048's base package, patch and both DLC packs and Omega's archives is 29 material entries (patch copies included), all of
  them this name, all state `0x39`/`0x3d` (a blend, no test), all one submesh, all on `start_grid_laser_da` (`cf_startline`
  on Tech De Ra's DLC circuit, the picture HD's `cf_startbeam_glow` draws). `lineage_blend::EQUIVALENT` maps the name to
  `cf_startbeam_glow`, so **Omega's** draw takes HD's `SRC_COLOUR`/`ONE`; depth and test stay the file's own state word.
  **Inherited from HD by equivalence, not measured on Omega**: no confidence score. **2048's is measured and differs**:
  `SRC_ALPHA`/`ONE_MINUS_SRC_ALPHA` on colour and alpha
  ([2048-material-params.md](2048-material-params.md), "The start beam is unlit"). Not wired: Pulse's start laser (`startline_laser_ADD_GLOW`) stamps the glow mask
  (`crates/game/tests/glow_stamp_ground_truth.rs`); whether HD's `cf_startbeam_glow` does is not documented, and the psp2
  path stamps for no draw, so the beam is additive but does not bloom through a mask.
  The texture's own alpha is 0.13 to 0.57, yet the alpha-over draw read near-opaque: the draw took the lit path (lightmap and sun added), which its fragment programs do not read; see 2048-material-params.md, "The start beam is unlit".
- **2048's own shield shell is inherited by equivalence, with a frame behind it.** `2048_magnetic_shield`
  (`wire_pulse`, blended, 2048 and Omega) takes `hexagonalshield_rich`'s `SRC_ALPHA`/`ONE`; of four pairs drawn it
  is the one whose tint fits 2048's screen (75,
  [shield.md](../ghidra/functions/vita-2048-eu-v104/shield.md#the-shells-look)).
- **2048's muzzle flash material is inherited by equivalence too.** `Data\Weapons2048\hd_muzzleflash.rcsmodel`
  binds `wo2048_muzzleflash` where HD's and Omega's copies bind `hd_muzzleflash`; the picture is the same
  `pulse_muzzleflash_glow`. Drawn alpha-over it read as a brown patch on the Cannon's muzzle;
  `lineage_blend::EQUIVALENT` gives it `hd_muzzleflash`'s `SRC_ALPHA`/`ONE`, and
  `hd_lineage_blend_ground_truth.rs` pins the census. **Inherited from HD by equivalence, not measured on
  2048.** Omega: checked, differs (its copy carries HD's own name already).
- **A third mode.** 16 2048 materials (`fc06_lambert_alpha`) carry low bits `3`, which `Material::mode`
  reads as none and draws opaque; on HD's register reading that is a blend and an alpha test together. Not wired.

## Open

- **63 of the 125 sampler hashes**, after the wider sweep below - down from
  the 87 this section used to carry, which was stale: it never folded in the
  `zoneTexInner`/five-more-names batches this same page already recorded
  above. The three commonest residual hashes
  (`0xd5e000d1`, `0x00e5b679`, `0x1f6f85a3`, ~4,400 uses each across every
  unit) are `zoneTexInner`/`zoneTexInnerNearest`/`zoneTexVis` themselves and
  so are **not** part of the 63 - they were the correction, not new debt.
- **197 of the 300 parameter hashes**, likewise down from 236.
- **2026-09-16 preimage sweep, done properly this time**
  (`crates/render/examples/rcs_preimage_sweep.rs`, reproducible with
  `cargo run --release -p oag-render --example rcs_preimage_sweep -- <image>
  <decrypted EBOOT.elf> <decrypted DFEngine.prx>`): four candidate sources -
  `EBOOT.elf`'s own identifier-shaped strings, `DFEngine.sprx` (decrypted, as
  `EBOOT.BIN` is), every identifier-shaped string inside every
  `.rcsmaterial`/`.rcsmodel`/`.vex` on the disc, and a generated vocabulary
  (the known names' own tokens, recombined camelCase/PascalCase/snake_case,
  with digit suffixes and `_vp`/`_fp`/`Tex`/`Texture`/`Map`/`Colour`/`Color`
  affixes). Named **15 more samplers** (13 from `EBOOT.elf`, 2 generated:
  `Pitch`, `textureSpot0Tex`, `textureSpot0ShadowTex`, `Rock`,
  `alpha_emissive`, `Electricity`, `Wave`, `GradientColour1`,
  `paraboloidIblTex`, `ambientShadowTex`, `textureSpot1Tex`,
  `zoneAnisoPalette`, `textureSpot1ShadowTex`, `zoneAnisoPaletteOuter`,
  `screenSpaceReflectionTex`) plus **1 on a second pass**
  (`TextureGradient`, once the first batch's own tokens joined the
  vocabulary) - 46 to 62 of 125. And **39 more parameters**, all from the
  generated vocabulary alone (`colour1`, `SpecPower`, `ShadowAlpha`,
  `SpecularScalar`, `SpecularColour`, `spec`, `SpecScale`, `spec_power`,
  `SpecularColor`, `DiffuseColour`, `diffuse`, `power`, `NormalPower`,
  `FresnelMin`, `EmissiveColour`, `ColourTint`, `DiffuseColour1`,
  `ShadowColour`, `Scaler`, `DistortionSpeed`, `VScale`, `Reflection`,
  `SpecularPower`, `FresnelScale`, `scale1`, `colour2`, `VSpeed`, `Spec`,
  `power1`, `Speed2`, `FresnelPower`, `SpecColour`, `SmokeScale`, `colour3`,
  `noiseScale`, `Specular`, `min1`, `Emissive`, `SmokeScale1`) - 64 to 103 of
  300. Zero ambiguous (no two distinct candidate strings landed on the same
  hash) across both sweeps. All names now live in
  [`oag_rcs::rcsmaterial::names`](../../crates/rcs/src/rcsmaterial/names.rs),
  looked up rather than re-derived, with a unit test that every entry
  round-trips through its own hash and a ground-truth test
  (`rcsmaterial_ground_truth.rs`) that every entry's hash is one the disc
  itself declares or authors.
- **Confidence, by source.** `EBOOT.elf`-sourced names sit at confidence 90 -
  a 32-bit hash match against a string demonstrably shipped in the
  executable, the same standard `viewProj`/`fogColour` were confirmed at in
  [renderer.md](../ghidra/functions/ps3-hdfury-eu/renderer.md). Names from the
  generated vocabulary alone sit at confidence 82: still a genuine preimage
  (the false-positive rate over ~90,000 candidates against a ~260-hash
  residual population is on the order of 1 in 200 across the whole batch,
  not per name), but without the independent "this string ships somewhere"
  corroboration the executable gives.
- **The discriminating target the sweep was also run against**:
  `0xce5c4410` (`Weapon Pad`'s own colour parameter) was already named
  `W_Cycle` by the 2026-08-31 parameter sweep above, in this same page - the
  miss was that [pads.md](../rendering/pads.md) never cross-referenced it.
  `0x7611a2d8` (`Speedup Pad`'s parameter on two circuits) stays unresolved
  even after this wider sweep. See pads.md's 2026-09-16 update: naming the
  hash was never going to settle "is this the glow colour" on its own
  (`W_Cycle` turns out to sit on files still called `weapon_pads.rcsmaterial`
  even where the geometry is a `Speedup Pad`) - reading the *value* across
  every circuit is what settled it.
- **The remaining 63 sampler / 197 parameter hashes.** The residue is not
  arbitrary: the named ones are artist-facing (`Colour`, `Speed`,
  `Brightness`) and the unnamed ones cluster on one material each, which is
  what a name that never reaches the executable's own string table looks
  like.
- **The `time` scroll is read and unwired**, and what blocks it is the additive
  second-texture layer rather than the scroll itself. `uvScale`/`uvOffset` are
  read and unwired too and are **not** the cheaper first step they looked like:
  2,510 of 2,582 records author the identity.
- **The microcode**, which is where the operation - multiply, add, replace -
  actually is.

## The PS4 Omega Collection wraps this in a different, unread container

**2026-09-16, `lane/omega-rcs`.** Same finding as [rcsmodel.md's own PS4
section](rcsmodel.md#the-ps4-omega-collection-a-different-container-not-a-byte-swap-of-this-one),
which has the full evidence; this page carries the summary specific to
`.rcsmaterial`.

Every real (non-all-zero) `.rcsmaterial` sample on `omega-ps4-eu`'s five
`dataNN.psarc` archives opens `e5 ad 5c ca` at `+0x00` - `0xCA5CADE5`
little-endian, the same `0xCA5CADxx` tag family `.rcsmodel` carries as
`0xCA5CADED`. **Confidence 85.** This is not the PS3 container: this page's
own "The container" section above describes a 0x0c-byte header naming a
variant table and a `0x40`-byte-per-record layout, and no field of a tagged
PS4 sample matches that shape at any byte order. `crates/assets/examples/psarc_oracle.rs`
now scores the tag the same way it already scores `.vex`'s `VEXX` and
`.gnf`'s `GNF `, turning "no magic, zero-vs-nonzero only" into a real
valid/all-zero/garbage split - **439 of 1,270 `.rcsmaterial` entries carry
the tag** disc-wide; see [psarc.md](psarc.md#block-data-location-and-the-short-read-extraction)
for the per-archive table.

**The names inside still resolve.** `crates/rcs/examples/ps4_hash_scan.rs`
found at least one known sampler/parameter `~crc32` preimage (this page's own
"The sampler names" / "The parameter names" tables, and
[`oag_rcs::rcsmaterial::names`](../../crates/rcs/src/rcsmaterial/names.rs))
in **386 of the 439 tag-confirmed files (88%)**, 2,451 hits total - `Texture1`/
`Texture2`/`Texture3`, `ShadowColour` (at the identical `+0x724` offset on
every hit, which a byte-position coincidence does not produce), `power`,
`Colour_Tint`, `EmissiveTexture`, `lightmap` and `ColourAnim` among the
matches. Same reading as `.rcsmodel`: whatever the PS4 container turns out to
be, the material data inside it hashes names in the same namespace PS3 uses.

**No parser exists for this container either**, for the same reason: a
materially different, unread layout from a handful of samples is a
reverse-engineering project of its own, and this session's evidence supports
measuring and naming the container's existence, not guessing its fields.
`oag_rcs::rcsmaterial`'s existing container reader is untouched.

## HD's light cone was a grey wedge; its combine is two taps and a saturate (2026-10-05)

`dc_lightcone.rcsmaterial` (Talon's Junction slot 440, Amphiseum slot 610 -
exactly two materials disc-wide, `crates/render/examples/hd_light_cone_census.rs`)
drew as opaque grey radial wedges across the upper left of
`talons-matched/03`, where the original draws pale translucent streaks over
the blue tunnel. Cause: the picture was `Texture1` (`dc_gradient_noise.gtf`,
grey, alpha 255 everywhere) with the texture's own alpha as coverage.

**The program** (resolved fogged variant, `scripts/ps3-microcode.py fp-file`;
confidence 85 for the arithmetic, read instruction by instruction):

    colour = fog-lerp(noise.x * K)         K = parameter 0x60eaf40d, 100 on Talon's Junction, absent (1) on Amphiseum
    alpha  = noise.x * s * ramp(N.V)       s = parameter 0x7611a2d8, 1.0 on Talon's Junction, 0.49596 on Amphiseum
    N.V    = (N . V) / sqrt(|N|^2 |V|^2)   ramp = dc_gradient_e.gtf at (cos, cos); its red is a function of u alone, 0 at 0 and 1 from 0.5 up

The vertex program writes the attribute in slot 1 into the `w` of three
interpolators and `eyePositionWorldSpace - position` into `TC2.xyz`. **That
attribute is a constant `(0, 0, 1)` on every authored cone** (a `CMP` field,
raw bytes `7f 80 00 00` in every vertex), not a surface
normal: the fade is against a fixed axis. Confidence 90.

**The colour saturates before it blends.** With `K` = 100 an unclamped
colour on this project's float target is `100 * noise` of light times the
alpha, and it drew a white wall; the original's 8-bit surface clamps to 1
first. The clamp is the cone's own in `mesh.wgsl`, not a global one.

**The ramp tap is predicated on Talon's Junction's variant** (`@0x1550`: `FENCT
R63, R0, R0` then `TEX H2.x, R2.wwww unit1 [NE(wwww)]`) and not on
Amphiseum's (`@0x1520`). `H2.x` already holds the noise, so a skipped tap
makes the alpha `s * noise^2`. `R0` is `f[TC1]`, whose `w` is the normal's
`y`, which is zero on every cone. **Confidence 60, one matched frame**: that
`FENCT` sets the condition register from its source is a hypothesis (the
opcode writes no register, 59,256 of 59,256 uses name 63). The alternative
reading draws the shafts as an opaque white wall; the skipped-ramp reading
reproduces the translucent streaks of `talons-matched/03`. Amphiseum's
variant, whose tap is unconditional, was read from its microcode only; the 2026-10-26
section below has a matched frame and a live draw for it, and both taps are sRGB-decoded.

Implemented in `mesh::rcs::light_cone` (`slots::LIGHT_CONE`, bit 19, which
moved `MATERIAL_SHIFT` from 19 to 20) and `mesh.wgsl`; pinned by
`hd_light_cone_lit_path` (fixture) and `hd_light_cone_ground_truth` (disc).

## A program with no `LG2` reading a dot product draws no specular; the cone's taps are sRGB-decoded (2026-10-26, `hd-top-right-band`)

**The gap.** On the 13 HD compare pairs (`compare-page/hd/`, Harimau classic, Time Trial start) the
top-right band (120 px tiles tx 9-12, ty 0-1) ran the brightest of any block (+6.3 luma, 9.9 error per
pixel). Per-slot ablation on the two worst pairs (`OAG_TINT_MATERIALS` to name the slot under a pixel,
`OAG_SKIP_SLOT` to remove it) split it in two.

### 1. Vineta K: white lines on the ramp edges are a specular the program does not compute (confidence 85)

Slot 257 (`lambertzeroalpha.rcsmaterial`, `martin_alum_grill.gtf`) carries 70 % of the band's net luma
error; removing it takes the band from +14.9 to +1.9, and `OAG_ALBEDO_ONLY` has no lines, so they come
from the light. The program (27 instructions, `Program` dump) has **three `LG2`s, all on the lightmap
tap** (`TEX unit1`, then `LG2` / `MUL k` / `EX2`, the `pow(lightmap, k)` curve), an `N.L` `DP3` and the
fog `EX2`; there is no `DP3` of the normal against a half vector and no `LG2` of a dot product. It
has no `pow(N.H, e)`, and `material_specular_exponent` gave it the shared stand-in 32 because
`Program::specular_exponent` returns `None` for it, **and also for `jd_simplespecular`**, whose
`DP3`, `DIVSQ`, `LG2`, `MUL 32` shape its plain-`DP3` filter refuses. `None` is therefore no proof of a
program without a specular term, and neither is "has an `LG2`" (the lightmap curve has one).

`Program::has_dot_power` asks the question both ways round: does any `LG2` read a value that depends,
through registers and every instruction but a texture fetch, on a `DP3`? A program for which it is
`false` gets `NO_SPECULAR` (`skin::light_inputs`), hull or track surface, and `mesh.wesl`'s
`no_specular` is now that exponent alone (it was `&& colour_factor`, which turned a no-chain track
program back into the stand-in). Registers are keyed `(index, half)`, as `dp3_feeding` reads them; a
first version that merged the halves lost `diffuse_normal_specular`'s real specular on Moa Therma
(`LG2 R1.y` after a half-register `TEX` wrote `R1`), which the 13-pair re-score caught.

Band luma bias, ours minus the original (mean per-pixel abs RGB error in brackets), before to after:
Vineta K +14.9 (25.1) to -3.1 (9.1); Moa Therma +7.1 (11.6) to -1.3 (5.1); Sebenco Climb +8.4 (15.1) to
+5.5 (13.0); Chenghou Project +2.7 to +1.2; Tech de Ra +2.9 to +2.1. Whole frame on Vineta K +3.1 to
-0.2. The craft block (tx 6-9, ty 5-8) and the track blocks (tx 0-5 and 10-15, ty 5-6) moved by under 0.3
luma on 12 of 13 pairs; Vineta K's craft block moved +0.7 (error 7.7 to 7.5) and its track block +0.4
(error 5.6 to 5.7). Left wall: Talon's pairs 0.5 worse in absolute error (the cone streaks, below). Pinned by
`hd_lightmapped_albedo_ground_truth::vinetas_lightmap_only_lambert_slot_draws_no_specular` (slot 257
is `NO_SPECULAR`, every `jd_simplespecular` slot is not; it fails with the rule dropped).

**Open:** Vineta K's band is now 3.1 luma dark, not bright. Slot 96 (`mt_uvanim_diffuse_emissive2`,
`and_lightstripv01_d`, no dot power, `add_second`) draws grey where the original's strip is blue: a
hue, not a specular, left alone. The Amphiseum frame is not touched by this rule (global no-specular
moves its band +16.1 to +15.3).

### 2. The Amphiseum's light cone: its noise and ramp taps are gamma-7 units (confidence 80)

Slot 610 (`dc_lightcone`) is the whole of the Amphiseum band's excess: skipping it takes +16.1 to +2.3.
The section above has the program; what it could not say was the cone's brightness, because "raw
samples, the program applies no transfer function" was read off the program, and the transfer function is
the **sampler's**. A live RPCS3 frame dump (the pair's save state, `hd-draw-dump.py`, then
`rsx-fp-match-material.py`) matched two draws (724 and 730 of 855) to `dc_lightcone` block #3 at
`@0x1520`, the Amphiseum variant, and read their sampler words: unit 0 (the noise, 256x256)
`SET_TEXTURE_ADDRESS` `0x60710101` and unit 1 (the ramp, 128x128) `0x60750102`, **gamma nibble 7 on
both**, as on every HD colour unit read live (`docs/ghidra/functions/ps3-hdfury-eu/renderer.md`). Blend
`SRC_ALPHA, ONE` on the draw, which is the file's authored pair (`0302`/`0001`, `Blend::Factors`).

`mesh.wesl` now decodes both taps. Amphiseum's band luma bias +16.1 to +5.7 (error 23.5 to 14.4),
shafts the same translucent streaks in the same places at the same brightness class (crops read at
player size). The remaining +3.4 over the no-cone floor is unexplained: shaft width or the `s`
scale, not measured. Pinned by `hd_light_cone_lit_path` (a noise byte of 128 draws alpha 0.2158, not
0.5, on the GPU fixture). Talon's Junction's cone takes the same decode (same material, same program,
`K` = 100, gated ramp); its `talons-matched/03` was judged raw, and the compare pairs
`talons`/`talons-assegai-c1` now show no streaks where the original shows none (they did before), but
those pairs are capture-mismatched and do not frame a cone, so Talon's is not independently verified.

### 2048 / Omega check

- **Omega: ships both materials, not checkable at program level.** `lambertZeroAlpha(_1,_2)` is in
  `data00.psarc`/`data05`/`data08` and `DC_LightCone`(`_2`) for Amphiseum and Talon's Junction in
  `data02`/`data05`/`data08`, re-cooked as PS4 containers (176-222 KiB, recompiled shaders). The
  `has_dot_power` reader and the gamma nibble are NV40 microcode and `SET_TEXTURE_ADDRESS` facts; Omega's
  containers and its texture-state setup are unread here. The way to ask is `eboot.bin` in Ghidra.
- **2048: not checkable.** Neither name is in the Vita `data.psarc` listing; its shaders are GXP, no NV40
  microcode.

## A lightmapped material's picture must be a sampler its variant declares (2026-10-07, `hd-vineta-floor`)

**The report** came from play on Vineta K (tick 2820, world `[-839.8, -146.6, 215.0]`): the floor
texture seems off compared to the original. **Reference:** an RPCS3 capture of the same circuit, eight shots, under
`data/reference/hd-capture/vineta-floor/` (shot `03`, eye `[-861.6, -145.6, 179.0]`, looks at the reported spot;
untracked, `data/` is gitignored). It shows a grey road with a blue stripe and drain grates across the whole width.
Ours drew the **left third as black glass with cyan ripple rings**.

**Cause (measured).** The road tile, chunk 1051 of `01_vineta_k/track.rcsmodel` (DATA02), has six surfaces, each its
own material. Surface 5 is `d_s_n_customr` with, in file order: `ds_dualparaboloid_c` (512x256 reflection map,
sampler `0x8365b1f3`), `ds_floorplain_wet_cs` (2048x512, `0x3bdc0403`), `ds_floorplain_waterleadin_n` (`0xa2d555b9`
normal) and the lightmap. Its resolved variant declares `{0x37b5db58: unit 2, 0x3bdc0403: unit 0, 0x9edd3243: unit 3,
0xa2d555b9: unit 1}` - **`0x8365b1f3` is declared by no sampler**, the engine binds that slot itself. A lightmapped
material skipped the microcode read in `skin::picks` and took "the first entry that is not a lookup", which is the
reflection map. Skipping chunk 1051 removes the black; drawing the reflection map as albedo is the black-and-ripples.
This is the `Pick` collision of the glass-floor case (a), not a UV, decode or combine fault. Its colour lane is
`Texel::Mixed`, so the unit trace cannot name the picture either; the declared-sampler filter does.

**Fix.** `skin::lightmapped_albedo`: the first non-lookup entry **among those the resolved variant declares**, the old
rule where no variant resolves. Before/after at the capture's own camera (`hd-frame-compare`'s comparison setting).
Pinned by `crates/mesh-render/tests/hd_lightmapped_albedo_ground_truth.rs` (fails with the filter removed).

**Disc-wide census** (`crates/render/examples/hd_lightmap_albedo_census.rs`, all 28 circuit models, 8,129 lightmapped
materials with a resolved declaration): the albedo entry changes on **14** slots, three distinct materials:
`d_s_n_customr` (`ds_floorplain_wet_cs`, `ds_floorchevron_wet_cs`; Vineta K both directions) and
`sebenco_ice` (`and_ice2` -> `and_ice1`; Sebenco Climb reversed, a DLC material, **same undeclared `0x8365b1f3` at
entry 0, no reference frame taken**). Nothing else on the disc is touched.

**Still open on this frame** (not this lane): the hex windows show teal sea in the original and black in ours (sky
lane); the wet floor's reflection (`ds_dualparaboloid_c`, an engine-bound slot) is not drawn, so the floor is the
albedo and lightmap only, which matches the capture to the eye.

**2048 / Omega check: not checkable.** The rule reads a PS3 `Declared` sampler table out of an NV40 microcode block;
2048's Vita and Omega's PS4 shader containers are unread here (see the two sections above), so whether they carry an
engine-bound slot like `0x8365b1f3` cannot be asked.

## Vineta K's ceiling: the tunnel glass reads the screen, and the arch lights lost their glow (2026-10-07, `hd-vineta-ceiling`)

**The report**: meshes on Vineta K's ceiling that should not be there. **Reference:** RPCS3
`data/reference/hd-capture/vineta-teleport/pair-00.png` and `vineta-floor/03.png` (matched pose rendered with
`--camera-pose`, untracked). In the original the tunnel's hex windows are teal glass with the sea behind them and
the arch pillars carry smooth yellow-orange light blocks. Ours drew the hex frames over **black** panels and the
pillar blocks as an orange honeycomb with dark cells. Two causes, neither a texture-pick fault.

### 1. The hex glass is `out = fog(C + grab * W)` over an engine-bound screen grab (confidence 85)

`mt_tunnelrefraction` (slots 80 and 635) and `cl_tunnelrefraction` (slot 95) declare sampler `0x88a0df95`, which no
`.rcsmaterial` record names a texture for (`hd_refraction_census.rs`; the census over all 28 circuit models finds it
in **six slots, all Vineta K, both directions**). Disassembly (`ps3-microcode.py fp-file`, `mt` block `@0x1fb0` and
`@0x9de0`, `cl` block `@0x18b0`): a normal map at unit 0 (`mt_tunnelhex_n`), the hex picture at unit 1, and unit 2
sampled at `(clip.xy / w) * {1,-1} + {0.5, 0.5}` perturbed by the normal map - **a copy of the frame behind the
glass, not an environment probe the disc fails to ship**. The colour is

    C = diffuse * lit + specular
    mt: W = diffuse.a * 0x78575769          record value [0.2, 0.6, 0.6]  (the teal, authored)
    cl: W = 2 * 0x78575769                  record value [1, 1, 1]; C is scaled by DiffuseColour 0.2549
    out = f * (C + grab * W) + (1 - f) * fogColour

with a constant output alpha, so it is not a blended surface in the authored sense: it replaces the pixel with
something that includes it. `mt_tunnelhex_d` has alpha 0 on the frame struts and 255 in the panes, which is why the
frames stay metal and the panes show the sea. Drawn as an ordinary opaque lit surface, `C` alone is black.

**Corrected 2026-12-27:** both programs double the grab and halve the sum, so `cl`'s `W` counts once ([below](#the-tunnel-glass-reads-encoded-values-along-a-bent-normal-2026-12-27-hd-obvious)).

**Superseded 2026-10-07 (`hd-behind-glass`):** the grab is not the frame behind the glass but the behind-the-glass
target, and the glass is one opaque draw that reads it; see "The behind-the-glass target is drawn" in section 3 below.
The two-pass reading that follows is kept as the record of what was drawn until then.

**Fix** (`mesh::rcs::refraction`, `slots::REFRACTION`/`REFRACT_GRAB`, `mesh.wesl`'s `fs_main_blend`): no scene-copy
pass is needed, the equation is linear in the grab. A chunk is emitted twice into the transparent list, depth write
off like every transparent draw: pass 1 `dst = dst * src` with shader output `f * W`, pass 2 `dst = dst + src` with
output `C`. `MATERIAL_SHIFT` moves 20 -> 22 for the two new bits. **Chosen, not measured:** the normal map's offset of
the grab coordinate is not drawn (the grab is read at the pixel's own position); transparent draws never write depth,
so a blended draw submitted after the glass (the sea foam, slot 770) can land over it - it did not show at
`vineta-floor/03`. Pinned by `crates/mesh-render/tests/hd_vineta_ceiling_ground_truth.rs`
(`the_tunnel_glass_is_two_blended_passes_over_the_screen`, fails with the classifier removed).

### 2. `Program::accumulates` read a write to `H2.w` as taking `H2.xyz` away (confidence 90)

`2uv_offset_lights` (slot 14, the pillar light blocks; `under_strut.gtf` plus `under_strut_glow.gtf`) ends
`MAD H1.xyz, H1.wwww, H2, H1` with `H2 = unit1 * tint` - an accumulate - but `@0x11 DIVSQ_SAT H2.w` sits between the
sample and its use. `accumulates` tracked taint per register, so the lane-w write cleared it and the material got no
additive glow layer: the honeycomb diffuse drew alone. The taint is now per lane (`BTreeMap<(reg, half), lanes>`;
a write clears only the lanes it covers). Unit test `a_write_to_another_lane_does_not_clobber_the_sample`, ground
truth `the_arch_light_strips_carry_their_glow_layer` (fails with the old rule).
**Known approximation:** the glow is sampled at the diffuse coordinate, the program samples it at `f[TC0].zw`
(a second set); the strip reads as the reference's smooth block either way.

**Reach, measured, and wider than the lane:** `hd_add_second_census.rs` counts vertices carrying `ADD_SECOND` per
circuit model before/after: 718,576 -> 860,624 vertices, 147 -> 194 role words, **20 of 28 models move** (Amphiseum,
Modesto Heights 52k -> 62k, Talon's Junction 29k -> 61k, Tech De Ra, Vineta K, Anulpha Pass, Sebenco Climb, Ubermall,
Chenghou, Sol 2 and the main track among them). Checked against a reference where one exists: `talons-matched/03`
(the only pose of 00/01/03 that moves, 9,622 px of 1.7 M) gains **brighter cyan light bars on the upper-left wall,
matching the reference's cyan bars**. No second-circuit reference
frame was taken beyond Talon's Junction.

**Still open on this frame (not this lane):** the sky behind the glass (blue/purple, a volcano drawn saturated red)
is `hd-sky-luma`'s; every before/after of the glass is confounded by it. The reference sea is teal.

**2048 / Omega check: not checkable** for the glass (PS3 microcode and an engine-bound sampler; 2048's Vita and Omega's
PS4 shader containers are unread). **Checked, applies, not wired** for `accumulates`: it is a PS3 microcode reader
and does not run on either.

## A picture the program reads one lane wide is a scalar, not the colour (2026-10-07, `hd-sebenco`)

**Reports** (from play): Sebenco Climb's rails and surfaces violet (tick 720, world `[-337.1, 16.7, -14.9]`; tick
4380, `[-429.9, 21.7, 369.4]`), and Vineta K's tunnel glass showing a saturated red shape. **References:** RPCS3
`place` captures (forward, both poses; forward sky poses; reversed); ours at the kept pose beside each (`pair_00.png`, `pair_01.png`, `rvpair_0.png`, `rvpair_1.png`,
`vk_rab.png`; untracked).

Three materials, one cause class: **a lightmapped or opaque material's picture was bound by file order, and the entry
first in the file is a map the program reads as a scalar or a normal.**

| Material (circuit) | What was bound | What the program reads | Now |
| --- | --- | --- | --- |
| `track_coloured_specular_alpha4glow` (Sebenco, the solar wall, slot 102) | `ds_solarwall_n` (normal map, sampler `0x48f37f5a`, entry 0) as colour: the violet wall | the picture is `ds_solarwall_c_withglow` at unit 0 (`0x3bdc0403`, entry 2) | `0x48f37f5a` joins `skin::NOT_A_PICTURE` (confidence 85: its 5 binds disc-wide are `ds_solarwall_n`, `tracknormal`, `aadc_build_g_window_n`, `jd_chenghou_windowtrans_01_n`) |
| `sebenco_ice` (Sebenco, the pool, slot 366 and 5 more) | `and_ice1` (purple, mean `(69,25,160)`) | `TEX H1.x ... unit0`: one lane, a specular-power scalar (`H0.w = H1.x * 296.89`). The colour is constants (`(0.0475,0.106,0.147)` deep, `(0.13,0.755,0.872)` cyan, `(0.66,0.76,1.0)` pale) lerped by the pond mask (unit 1, `.x`) and `and_snow3alpha`'s `.xyz` (unit 2), plus the paraboloid reflection (`0x9edd3243`, engine-bound) times parameters that are 0 on this material | `Program::samples_colour(unit)`; the first entry the program reads as a colour wins, then the first declared. Binds `and_snow3alpha` (white). The constant water/ice lerp is drawn since 2026-10-07: see "Water family" below |
| `and_rocktosand` (Vineta K backdrop terrain, slot 26) | `j_rockblend5`, a red-channel blend mask, as the terrain's colour: the red shape behind the glass | mask at unit 2 (one lane), sand `and_sand_sand` unit 0, rock `and_rock4` unit 1 (colour lane `Mixed`) | opaque materials: the same `declared_picture` rule in `skin::picks`' fallback, so it binds `and_rock4` |

**The solar wall again, 2026-12-27:** its `_alpha4glow` twin had since come to bind the specular map as its picture; see "The solar wall's specular map" below.

**This corrects two earlier readings.** The 2026-10-07 `hd-vineta-floor` section's `sebenco_ice` change (`and_ice2` ->
`and_ice1`, "no reference frame taken") **was wrong**: `and_ice1` is the purple scalar map; the reference pool is white with
cyan water (`pair_01.png`, `rvpair_1.png`). It also named the reversed circuit only: the forward track has the same slots
(slot 366), which is where it was seen. The Vineta glass lane's "sky behind the glass is `hd-sky-luma`'s" is
**not the sky**: `OAG_SKIP_SKY`-style masking changes nothing behind the panes (`vk_skysky.png`); the red was terrain
(`OAG_TINT_MATERIALS` + `hd_slot_list` hue decode: slot 26), now grey-green rock (`vk_rab.png`, ref | before | after).

**Disc-wide reach, measured** (`hd_lightmap_colour_census.rs`, `hd_pick_dump.rs`, all 28 circuit models): the lightmapped
rule changes 63 slots in 16 (family, old -> new) pairs, nearly all a `*_alpha.gtf`/mask first entry replaced by the window or
land colour (`glass_2nduv_reflect_glow` on 02/03/04/Sol 2/Vineta K, `2rocksandblend_via_diffuse` on Vineta K,
`mt_diffuse_glow_specular_01` on Anulpha, `sebenco_ice`); the opaque fallback adds 68 more over 9 families (window glass,
`nr_twinblend`, `nr_facinglcdstrips`). Blended materials are deliberately excluded from the fallback (glass has its own
rules, not measured here). **Reference check:** Sol 2 pose 00 (the only pose of Sol 2 00/01 and Talon's 00/01 that moves,
12k px) shows the right-hand building's window rows gaining colour with no visible regression; Talon's 00/01 are bit-identical. The other 66 slots have no reference.
Pins: `crates/mesh-render/tests/hd_lightmapped_albedo_ground_truth.rs` (three new tests, each fails with its rule removed),
`a_unit_sampled_one_lane_wide_is_not_a_colour`.

**2048 / Omega:** not checkable (PS3 microcode and sampler hashes; their shader containers are unread). Confidence 90
for the cause of the wall, the pool's wrong picture and the red shape (each found by decode, fixed, and the frame
re-read); 60 for the 127 other slots (rule justified by the program text, not by a reference frame each).

## A normal map is not the picture: HD's purple start line (2026-10-19, `hd-finish-line-purple`)

**Reported from play: "on several tracks at the finish line is a purple line".** The
object is the start-line strip: Talon's Junction draw `ds_sfblend_ns.gtf` (512x256,
1,440 triangles at world `(23, -54, -186)`) on material
`constantdiffuse_specular_normal`, drawn as the road's colour. The file is a
tangent-space normal and specular map (RGB mean near `(128, 128, 250)`, the ridged
purple/blue pattern the strip showed), not a picture.

**What the program does with it** (Talon's `constantdiffuse_specular_normal`,
lightmapped variant, fragment block #7, `scripts/ps3-microcode.py fp-file`): `TEX R0,
R0 unit0` is followed at once by `MAD R0.y, R0, {2,-1}.xxxx, {2,-1}.yyyy` - the
`2 * tap - 1` unpack of a normal - and its lanes only ever feed `DP3`s with the light.
Colour comes from `MOV R3.xyz, f[TC0]` (vertex colour) plus the lightmap and sun terms,
finished by `MAD H0.xyz, H0, C, H1` with `C` patched from the unnamed parameter
`0x7611a2d8` (`0.037, 0.054, 0.077` here: a dark blue-grey, matching the `startdark*`
textures the same area uses). So the surface is **no texture**: constants and light.
Confidence 85 (one traced program per family, the census below for the rest).

**Why the old pick bound it.** `skin::picks` took the first entry that is not a lookup.
`0x3bdc0403` (`Texture1`) binds 1,438 paths disc-wide, pictures and maps alike, so the
hash cannot refuse it; the program can. `Program::samples_as_normal` (the water lane's
reader) is now consulted by `lightmapped::declared_picture`, and a lightmapped material
left with no picture is `Albedo::Unsampled` instead of entry 0. Where the family's
program multiplies the light by a constant, that constant is bound as a one-texel
picture: `diffuse` (`0x515e298e`, `diffuse_spec_constant`) and
`constantdiffuse_specular_normal`'s `0x7611a2d8`. Other families were left white times light
(their parameter was not traced); **all but `emissive` were traced on 2026-10-20 and bound**, see
[Scenery that is a constant, and the booth glass](#scenery-that-is-a-constant-and-the-booth-glass-2026-10-20-hd-scenery-materials).
`martin_inflatable2` and `glass_2uv_rgb_reflect_normal_glow` moved to their real
pictures.

**Against the original (2026-10-19).** `data/reference/hd-capture/talons-grid-wcb-on-s150/00.png`
(RPCS3, `feisar_c1`, eye `-143.57, -48.45, -175.11`) rendered by this build at the same
pose (`--camera-pose`, fov 60): the original's pit-lane lines across the road are thin
dark grey; ours with the constant diffuse are thin and darker (no specular or normal
sheen is applied, so black rather than grey), and the same surface bound white drew
glowing cream bars, plainly wrong. The constant diffuse is therefore kept. Three
weapon-scene proxies in `oag-game` sit on this strip and were re-baselined for it
(`hd_weapon_scene_ground_truth`, `hd_plasma_ball_ground_truth`).

**Disc-wide effect**, every HD circuit model before and after
(`crates/render/examples/hd_albedo_dump.rs`, 14,373 material slots): 173 slots changed,
and the constant diffuse is bound on 46 of them (42 `constantdiffuse_specular_normal`, 4
`diffuse_spec_constant`; no other family carries `diffuse`). Start frames of 02, 03,
05, Amphiseum, Modesto, Tech De Ra and Vineta K show no blown-out or dark strip; no
pre-fix frame exists per changed family.
Normal maps no longer bound as colour: `ds_pipe_nc` (51), `ds_sfblend_ns` (25),
`ds_glass_panels_ns` (16), `ds_mesh_n`, `j_window9_n`, `bumpycones_normal`.
Lightmap atlases that were also the albedo (so lit twice): `metallic` (38),
`cf_constantcolourglow`, `dc_constantglow`, `diffuse_spec_constant`. And
`nr_holobowlparallax` (`(family, 0xa2d555b9)` joins `CIRCUIT_SURFACE_MAP_SAMPLERS`): its
unit 2 is a hologram overlay multiplied in, its picture is unit 0 (`auricom_landscape01`
on 02, Sol 2 and Anulpha; `qirex02_flat` on Modesto, where unit 2 was
`hologramscanlines`, a picture - **Modesto's bowl moved with the rest and is unchecked
against the original**).

**The test that was missing.** Every format-level test said "every material names a
texture" and none looked at what a draw binds. `crates/render/tests/track_albedo/mod.rs`
judges every drawn colour slot of a built circuit: not the slot's own lightmap atlas, a
texture that decoded, and - on titles with normal maps - not a tangent-space normal map
by its texels (unit-length `2c - 1`, z-dominant, on 90% of 4,096 sampled texels; a light
grey picture is a unit vector too, hence the z test; two-channel DXT5 packings read flat
and are **not** caught). It runs inside walks that already build every circuit:
`hd_water_ground_truth` (HD, all 16 circuit directories, both ways),
`pvs_placement_ground_truth` (Pulse PSP and PS2, every track variant),
`lod_switch_ground_truth` (Pure, all 16 `PI_Track` circuits of its own definition),
`omega_transparency_ground_truth` (Omega per circuit, 2048's Vita package). Before the
fix Talon's alone failed with `ds_sfblend_ns`, `ds_pipe_nc` (x2), `ds_glass_panels_ns`
and the `diffuse_spec_constant` lightmap; after it HD is clean on every circuit.

### 2048 and Omega: **ported in part** (2026-10-19, `normal-maps-as-colour`)

Both ship these same materials and files (`ds_sfblend_ns.gxt`/`.gnf`, `ds_pipe_nc`,
`ds_glass_panels_ns`), and their builder (`oag_mesh::mesh::rcs::psp2`) bound the first
non-lightmap texture, so the same strip drew purple. Census of drawn colour slots that are
normal maps (ratchets in `omega_transparency_ground_truth`, per circuit, may shrink and
never grow):

| | before | after |
| --- | ---: | ---: |
| 2048 (Vita package, 18 circuit models) | 66 | 41 |
| Omega (34 circuit models) | 223 | 149 |

**2048: read from the material's own programs, no instruction decoded.** A `.rcsmaterial`
holds one fragment program per permutation, and a sampler is declared only in a permutation
that reads it. The ambient-only permutation (no `liveLighting*` uniform) leaves out a
sampler for eight families, which therefore read it for lighting alone and take their
colour from one constant uniform: `constantdiffuse_specular_normal` (and `New`), `ds_booth_glass`,
`fc15`/`fc17_effects_vscroll_water`, `dc_seawater`, `dc_seawater_cheap`,
`reflectplane_dc_seawater`. The build binds no picture from those samplers and draws the
constant (`Constant1`, `ColourConstant`, `Watercolour`, named by the program) as a one-texel
picture, as HD's `constant_diffuse` does. The rule and its numbers are in
[gxp.md](gxp.md#which-sampler-carries-the-colour-2026-10-19-normal-maps-as-colour);
`oag_rcs::gxp::sampler_use`. **Not changed, and why:** `m_diffuse_normal_constantspecular`
(and `New`) samples `Texture1`/`Norm` in its ambient-only program too: **wired 2026-10-31** as
`Constant1` times the map's alpha (`mesh::rcs::psp2::alpha_product`; the law is in gxp.md, read on
both titles' programs); the Altima water edge (`fc17_..._wateredge_vertexcol`) samples
`NormalMap` in its ambient-only program (an opacity term, unread) - open; `temp_diffuse` on
Square and Subway reads as a normal map by texel and has no program evidence.

**Omega: checked, applies, inherited.** Its programs are PS4 GCN in a container nothing
parses, so the question cannot be asked of them. Its material *instance* is 2048's for
three families, record for record (same non-lightmap sampler hashes, same parameter hashes
in the same order): `constantdiffuse_specular_normal` (49 materials), `ds_booth_glass` (24),
`reflectplane_dc_seawater` (21), no instance of any of them differing
(`psp2_sampler_use_ground_truth`). Those take 2048's answer
(`oag_rcs::rcsmodel::psp2::lighting_only`), labelled inherited in the load report. It is not
measured on Omega: the shader is recompiled, and HD's own program for the first family
(traced above) agrees with 2048's declared interface, which is the corroboration. Every
other Omega family stays as it was.

Pulse, Pure: **not applicable**, the PSP/PS2 games ship no normal maps (the oracle is off
there; the walks still check the lightmap and undecoded clauses). They also have no shader
variant table (fixed-function GE), so the census's "a shader variant resolves" clause is
HD's alone: `hd_water_ground_truth` freezes the per-circuit counts of materials and chunks
with no variant (Modesto 21 and 176, Talon's 16 and 54, Tech De Ra 17-18 and 103, every
other circuit zero; may shrink, never grow). 2048 reads its programs' declared interface
only and Omega none, so that clause does not exist there; `psp2::Report::unresolved_draws` is not ratcheted
(about 2,100 on Amphiseum alone, not taken apart).

## Water family: `water_test_2`, `water_noref` and `sebenco_ice` (2026-10-07, `hd-water`)

**Reports:** Vineta K's sea behind the tunnel glass is blue where the RPCS3 capture is teal, and Sebenco Climb's pool is
snow-white where it has cyan streaks. **References:** `data/reference/hd-capture/vineta-floor/03.png` (camera
`-861.568,-145.613,178.961`); before/after frames were untracked and are not kept.

### Census (measured, confidence 95)

`crates/render/examples/hd_water_census.rs`, all 28 circuit models of DATA00-03 (zones 1-4 have one direction): **979
slots in 24 models resolve to a program that declares `paraboloidReflectionTex` (`0x9edd3243`)** - overwhelmingly the glass
and `d_s_n_r` families. The water members:

| Material | Slots (per direction) | Program reads |
| --- | --- | --- |
| `water_test_2` (Vineta K) | 1 (slot 5) | `waves2` as a normal map, vertex colour, ambient + sun, the probe |
| `water_noref` (Vineta K) | 3 (93, 387, 547) | `waves2` at 3 taps as a normal, its alpha, the probe, a sun glint |
| `sebenco_ice` (Sebenco Climb) | 3 (270, 366, 374; reversed 258, 349, 357) | three constants lerped, see below |
| `reflectplane_dc_seawater[edging]`, `water` (Amphiseum), `cf_waterfall`, `and_waterfall` | other circuits | **not this family**: no probe, or a different program; not touched |

### The two programs of Vineta K (confidence 90, read off `scripts/ps3-microcode.py fp-file`)

`waves2.gtf` is **not a picture**: `water_test_2` block `@0x1d60` and `water_noref` block `@0x3870` fetch it three times,
each decoded `MAD r, tap, {2,-1}.x, {2,-1}.y` (`2 tap - 1`) and summed into a normal. Binding it as the albedo drew a blue
sheet of normal-map colour. The vertex program (`vp-file`, block 3) writes `TC1 = vertex colour`, `TC2 = eye - position`
(world), `TC4/TC0/TC6.yzw` = tangent, bitangent, normal, and scrolls the wave coordinates off `time`. The colours:

```text
water_test_2:  out = fog( TC1 * (ambient + sun * sat(N.L)) + TC1 * R * 0x7480de6d-tint )
water_noref:   out = fog( R * 0x7480de6d-tint * (0.2 w + 0.4) + sun * glint * (0.2 sat(w * 0x697f57e3) + 0.4) )
R              = tex(paraboloidReflectionTex, u, v)      u = 0.25 + (d.x > 0 ? -d.z : d.z + 0.5),  v = 0.5 - 0.5 d.y
d              = n (n.w) - w                             w = unit vector to the eye, n the perturbed normal
```

`water_noref` declares no `constantAmbientColour` and reads no vertex colour: with the reflection taken out it is **black plus
a glint plus fog**. Reading `water_test_2` the same way gives lit vertex colour with no picture. Both are now drawn that
way under `graphics.water` `off` (`mesh::rcs::water`, report "water material(s) whose picture is a normal map"). Under
`original` the taps, the frame and the sky reflection are drawn: [water.md](../rendering/water.md), "HD/Fury: Vineta K and
Amphiseum" (2026-11-17), which also corrects `water_noref`'s formula above for its lightmapped block (`@0x3870` weights the
reflection by `a` alone; `0.2 a + 0.4` is block `@0x24b0`'s).

### What the reflection is: not established (confidence 40 that it is a sky panorama; do not wire)

**Superseded 2026-10-07:** measured as a runtime dual-paraboloid render target bound at unit 1; see "Vineta K against a draw capture", section 2, at the end of this page.

- The `.rcsmodel` records of `water_noref` carry `skyreflect.gtf` (512x512, a sky panorama mirrored about its middle row)
  under sampler `0x8365b1f3`, and `sebenco_ice` carries `and_ice2`, `d_s_n_customr` `ds_dualparaboloid_c`, Amphiseum's
  `water` `dc_waterreflection`. **`0x8365b1f3` is `~crc32("PerMaterialEnvMap")`, an exact preimage (confidence 95)**, and no
  HD program declares it.
- 2048's `Environment_Load` (Ghidra `/2048/eboot-vita-2048-eu-v104.elf`, `0x8102fe42`) hashes `"PerMaterialEnvMap"` and
  scans every material for it, and loads `skyParaboloid.gxt` beside `skycube.rcsmodel` as the environment's probe
  (`DAT_816a3ee4`); 2048 ships 14 `skyParaboloid.gxt` in its base archive. **HD's executable contains neither string**
  (`grep -a -c PerMaterialEnvMap EBOOT.elf` = 0; `paraboloidReflectionTex` is there once, as the engine parameter name),
  and its engine parameter table slot 8 (`paraboloidReflectionTex`) is filled by something this lane could not find. So
  the lineage says the probe is a sky paraboloid, and HD's data names a per-material map the HD engine does not
  visibly read. A frame with the reflection drawn from `skyreflect.gtf` by the program's own coordinate was built and
  **reverted**: on a flat sea `d.y` is 0, so `v` is 0.5 and the lookup lands on the dark horizon strip.
- `0x7480de6d`, the engine tint that scales `R`, has no preimage and no authored value.

### Vineta K: measured; the windows are not the water, the sea beside them got paler (confidence 75)

Window pixel means at the capture's pose (x scaled by 1882/1600), reference / before / after / water skipped
(`OAG_SKIP_MATERIAL=water_noref,water_test_2`, after the change):

| Window | Reference | Before | After | After, water skipped |
| --- | --- | --- | --- | --- |
| right pane `(1250,330,1330,420)` | `(33,147,147)` | `(47,117,159)` | `(52,116,153)` | `(50,117,156)` |
| middle pane `(900,400,1000,470)` | `(16,145,146)` | `(43,94,147)` | `(48,96,141)` | `(46,97,143)` |
| sea band, left `(600,400,700,450)` | `(15,145,145)` | `(127,178,220)` | `(176,217,219)` | `(132,196,160)` |

- **The two panes do not show the water**: skipping both programs moves them by 1 to 4 levels, and the change moves them
  by 2 to 6. Their residual (green about 30 low, red 15 to 20 high) is the backdrop behind the glass; a sky-only frame has
  mean `(234,228,182)` there, so the sky tint (`hd-sky-luma`'s open item) and the glass multiply decide it.
- **The sea band beside them did move, and away from the reference**: it was blue (the normal map painted as a picture)
  and is now pale `(176,217,219)` against the reference's teal. A program with no picture is lit vertex colour, which is
  pale here; the reference's teal is therefore carried by the term this lane leaves out, the reflection times the engine
  tint `0x7480de6d`. Drawing the program's colour minus its one unknown term is the honest reading and is also further
  from the capture in this window. If the old blue is preferred, dropping the `water::water` call in
  `rcs/setup.rs` restores it, and `OAG_WATER_OFF=1` shows it.
- `OAG_ONLY_SLOT` isolation: `water_test_2` draws the sea plane (teal when seen alone, `iso_test2.png`) and `water_noref`
  a horizon band.

### Sebenco ice: closes entirely from data (confidence 85 for the program, 60 for the picture)

`sebenco_ice` blocks `@0x111b0` (lightmapped, the pond) and `@0x4480` (no lightmap), `fp-file`:

```text
mask  = tex(unit 1 = 0xf1d875a1, TC4.zw).x      the pond transition map, on the SECOND uv set (`Uv2`, byte 22)
snow  = tex(unit 2 = 0x2e7d71db, TC4.xy).rgb    and_snow3alpha
F     = V . N'                                  N' = vertex normal bumped by two normal-map taps
water = deep + F (cyan - deep)                  0x1f3b345d, 0xef8869cd
ice   = pale + F (snow - pale)                  0x4042b6e6
A     = water + mask (ice - water)
out   = fog( A * L + spec ) ,   L = the baked lightmap lighting; reflection weight 0xe7a83aef, 0xa1b54b80 = 0
```

The reflection weights are authored **0** on every `sebenco_ice` slot, so the probe drops out and nothing is missing.
Authored values: deep `(0.0475,0.106,0.147)`, cyan `(0.131,0.755,0.872)` on the pond slot and `(0.392,0.596,0.634)` on
the cave-entrance slots, pale `(0.663,0.763,1.0)`. The pond mask is dark in the pond and white around it
(`and_snow_ice_transition_pond.gtf`, 256x256). **`Uv2` is `TC4.zw`**: `Mesh::second_texcoords` reads it (declared `Uv1` at
byte 18, `Uv2` at 22 on all three chunk kinds), `GpuVertex::texcoord2` carries it (a 13th attribute, last), and the
fragment varying widens `lightmap_texcoord` to a `vec4` rather than adding a location. `mesh::rcs::ice` classifies by
program facts (declares the probe, the mask and snow samplers, patches all three colours, mask read one lane wide), puts
the three colours in three consecutive glow-table entries, binds snow first and the mask third, and sets
`slots::ICE` (bit 22; `MATERIAL_SHIFT` moved 22 to 23).

**Chosen, not measured:** `N'` is the vertex normal, so `F` is smooth where the original's streaks; the three colours are
display values decoded with `pow(2.2)` to the domain the textures are sampled in; the program's own specular is left to
the generic one. **Result** (an oblique camera at the pond;
`OAG_WATER_OFF=1` restores the before): the pool goes from a snow-white sheet to an authored pond - deep-blue blotches in
the middle (the mask's dark region), pale icy blue around, white beyond. The reference (`ref/01.png`) is paler
and brighter - pool pixels `(155,244,249)` with 63 % cyan and 39 % white, against ours `(19,95,130)` in the pond - and
the difference is not closed: the original's bump-perturbed `F` and its HDR sun and bloom are not reproduced. No matched
camera exists (the reference's chase camera is not recoverable from the capture), so this is a look comparison, not a
measurement.

### 2048 / Omega

- **2048 (Vita): checked, differs.** Its Vineta K ships `dc_seawater` and `reflectplane_*`, not `water_noref` or
  `water_test_2`; it has no Sebenco ice material. It does ship `waves2.gxt` and 14 `skyParaboloid.gxt`, which is the
  evidence for what the probe is there.
- **Omega (PS4): checked, applies, not wired.** The PS4 data ships the same materials: `Water_noref`, `WATER_Test_2`
  (`data01`, `data05`, `data08`, each with `_1`/`_2` shader splits) and `Sebenco_ice` (`data02`, `data05`, `data08`), and
  `Water_lapping_waves2_N.gnf`. Omega's circuits read through the 2048 `.rcsmodel` path whose shaders are PS4 GNM, not RSX
  microcode, so the classifiers here (microcode facts) do not run on it. The three ice colours are model parameters in
  HD's record and probably in Omega's, so wiring `Sebenco_ice` there is a data read plus the same shader branch; left open.
- **Not checkable:** whether Omega's `paraboloidReflectionTex` string exists (its string search found none, which
  is not a proof).

## Vineta K against a draw capture: the start line's light bars, the sea's real inputs, and the alternate fog (2026-10-07, `vineta-k-fidelity`)

**Reports (from play):** the sea is cyan where the original's is teal; meshes show on the tunnel ceiling that the
original does not show; purple textures at the start line. **Method:** one RPCS3 frame at the reported pose
(`place --pose=-839.8,-146.6,215.0`, kept `-840.6,-146.7,214.2`, three boots agree to 0.1) and one at the start slot
(`178.0,36.9,-116.75`), each with the RSX command stream, every fragment program, the index and vertex ranges and the
first bytes of every bound texture read out of guest memory while the emulator was paused
([rpcs3-capture.md](../reverse-engineering/rpcs3-capture.md), "Capturing one frame's draws"). Dumps and analysis were untracked and are not kept. 285 draws at pose A (ours: 463).

### 1. Purple start line = the emissive term was never bound (fixed; confidence 85)

`diffuse_normal_specular_emmissive` (sic: `ds_sf`, `ds_sfline_trench`, `ds_pit`, `ds_wall`, `ds_rail`; 13 slots on Vineta K)
has the pad programs' shape in its lit variant (block `#5`): unit 1 is the `_ne` file, its RGB a tangent normal, and
`@0x26 MAD H4.xyz, R1.wwww, {C}, H0` adds `_ne.a * C` after the light, `C` patched by `0x7611a2d8`
(`Program::alpha_gated_parameter` already reads exactly this). The model authors `C` per slot: `(0, 0.25, 1)` on
`ds_pit`/`ds_wall`, `(0, 0.271, 0.656)` on `ds_sf`/`ds_rail`, `(0.975, 0.975, 0.975)` on the other wall slots. `bind_scene_pad_masks`
bound the `_ne` mask only for the speed pads' unreferenced chunks (its doc says this family "is a different program"), so
these surfaces drew as the dark diffuse alone: navy with a violet cast. **Fix:** `pads::is_light_bar_material` adds the
family to that routing; `pad_ne` still accepts a slot only after matching the program.

| Start slot, 1882x1058 | bright-blue pixels (b>150, r<90) | their mean |
| --- | --- | --- |
| RPCS3 (`out/boot7/00.png`) | 40,440 | `(28,120,214)` |
| before | 1,529 | `(84,95,174)` (violet: red 84) |
| after | 49,896 | `(24,95,174)` |

The camera of the two is not identical (ours sits closer), so the count is an extent, not a pixel match; by eye
(`pairB_fix1.png`: reference, before, after) the panels, the cyan wall lamps and the blue chevrons match. After is about
20 % dimmer than the reference (G 95 against 120): the bloom/exposure stage, not measured. **Reach:** Sol 2's start strip
changes from blue-violet dashes to the reference's red line (`talons`/`sol2` matched frames,
`reach_sol2-matched_00.png`); Talon's Junction changes 662 px; Amphiseum's and every other matched reference frame
are bit-identical (`reach/`). Pinned by `hd_light_bar_ground_truth`.

**Reach census** (`hd_light_bar_census`, every `track.vex` of the disc, `light_bar_census.tsv`): the family has 3 to 26
slots on each of the 24 circuit models of the 12 circuits and none in the four Zone models, and `pad_ne` binds every one of
them (unread 0): Vineta K 13/14, `02_track` 26/24, `03_track` 4, Chenghou 4, Ubermall 4, Sebenco Climb 11/8, Sol 2 5/7, Anulpha Pass 6,
Talon's, Amphiseum, Modesto and Tech De Ra 3 each (beside their pads). **Judged against a reference: Vineta K (start slot and
the tunnel pose) and Sol 2 (matched frame 00); not judged: the direction of Talon's 662 px (matched 00), and every other circuit
with no reference frame.** It is a global change on a program-match, as the pads' was.

### 2. The sea: what the original's `water_test_2` draw reads (measured, confidence 90 unless noted)

Draw 66 of the pose-A frame is `water_test_2`: **one opaque draw, 186 indices**, blend off, depth `LEQUAL` with write on, back-face
cull with CCW front. The sheet is at world `y = -50.8` and the eye at `y = -143.8`: **the sea is 93 units above the tunnel
and is seen from below.** Its vertex colour (attribute 2) is `(0, 0.498, 0.486)`, the teal, on all 47 vertices. The program
in RAM (`ps3-fp-live.py`) is the one this page decoded from the disc:
`out = fog(TC1 * (0.4 + sun * sat(N.L)) + TC1 * R)`, `sun = (8, 4.52, 2.16)`.

- **The vertex colour multiplies the light.** The generic reading adds it to the light and multiplies a white picture, so the
  sheet drew pale and blown out (a white sheet over the sky; whether it is what the earlier lane's `(176,217,219)` band measured was not diffed). Drawn now as the program states it:
  `slots::ICE` with `WATER_FLAG` (glow-entry rate 2.0) selects, in `shade.wesl`, picture = vertex colour and
  light = ambient + sun diffuse, with no vertex-light or prelit term. Pinned by `hd_light_bar_ground_truth`.
- **`paraboloidReflectionTex` is bound, at unit 1, and is a runtime render target.** `0xc4065380` in VRAM, 512x256 linear
  `A8R8G8B8`, clamp (`0x60730303`). With RPCS3's `Write Color Buffers` on its contents read back: **a dual paraboloid of the environment - two discs, the sky with its clouds,
  mountain horizon and sun glow above the middle row, a teal sea gradient below it.** The row split at `v = 0.5` is the
  program's own coordinate law (`v = 0.5 - 0.5 d.y`). Seen from below, the sheet reads the **lower** half: mean
  `(0.15, 0.36, 0.41)` (upper half `(0.43, 0.59, 0.57)`, whole texture `(0.31, 0.49, 0.51)`). Without `Write Color Buffers` the same address reads as stale noise, which is what an earlier
  reading of this capture saw. It is not a disc texture (no `.gtf` of 512x256 `A8R8G8B8` matches any of its samples) and
  HD's executable never names a source for it.
- **What this settles of the 2026-10-07 `hd-water` reading:** `skyreflect.gtf`/`PerMaterialEnvMap` is not what the program reads
  (confidence 85); the probe is an environment render, so "a sky panorama" (confidence 40 there) is half right: its upper half is
  the sky, its lower half is not any disc data this project has located. **Corrected 2026-10-21 (`hd-one-pair-moa`): the whole map, lower half
  included, is the circuit's own `sky.gtf` (its nadir and below-horizon faces), resampled to two hemispheres; it is disc data after all**
  ([hd-track-tone.md](../rendering/hd-track-tone.md), "The reflection map is the sky"), and Moa's `dc_windows_a` glass now reads it. The sea sheet's
  term below is still not drawn. **Not drawn, on the repo's own rule**: the
  lower half is the part this view needs, and nothing authored supplies it. `TC1 * R` is therefore missing from the sheet
  (about `(0, 0.18, 0.20)` added to a lit term of `(0, 0.2, 0.2)` before the sun's share).
- **The panes' teal is probably the glass over a bright background, not the sea sheet (confidence 60, inferred).**
  `mt_tunnelrefraction`'s `W = (0.2, 0.6, 0.6)` times a near-white grab is `(0.2, 0.6, 0.6)`, the reference's `(33,147,147)`;
  the white swirls read as clouds. `W` times the probe's own upper-half sky `(0.43, 0.59, 0.57)` would give about `(22, 90, 87)`,
  so the grab is brighter than that sky. The sheet itself covers
  only the upper-left of the frame there (draw 66's projected triangles, `overlay66.png`). Ours grabs a light-blue sky
  (`(52,116,153)`): that is the sky-tint item in `hd-sky-luma`'s thread, not the water.

### 3. The ceiling meshes: the original fogs the scenery beyond the glass differently, and does not draw some of the meshes ours shows

Two separate measured facts, not one cause.

**(a) The original uses the alternate fog pair for one group of draws (confidence 90 for the values).** The fragment
programs' patched fog constants are `{0, 0.031373, 0.031373, 0.0045}` on draws 39-74 of the pose-A frame (scenery beyond the
tunnel glass: `j_arch_support`, `and_metal_struts`, `j_arch_lights`, `and_rock4`, `and_sand_sand`, `and_tower_3pyt2`,
`mar_glowstrips`, the sea sheet) against `{0.039216, 0.086275, 0.070588, 0.00025}` on the track draws (`ps3-fp-live.py`).
**Both are the circuit's own `.envsettings`**: `Fog.Alternate Fog Color` / `Alternate Fog Density` against `Fog Color` /
`Fog Density`. This repo reads the primary pair for every draw (`environment.rs`: "what selects [the alternates] is unread").
`exp(-(0.0045 d)^2)` is 0.9 at 70 units, 0.56 at 170, 0.16 at 300 and 0.0006 at 600: **it darkens the near struts and takes the
far scenery to dark teal; it does not remove what is within 170 units.** The group is **not** spatial (members 23 to 930
units from the camera, `y` -158 to +9), **not** a material family (`ds_concrete_band_cs` is in it, `ds_wall_cs` is not) and
**The selector is the chunk's own render flag `0x20` (confidence 88; 2026-10-07, `hd-glass-opus`).** Both fog
publishers, B4 (`FUN_00400a00`, `0x00400c38`) and B5 (`FUN_003ff860`, `0x003ffa90`), pick the draw's `fogColour`
buffer from the record's flag halfword (`block->0x06`, `Mesh::render_flags`): bit `0x20` set reads
`Scene_GetAlternateFog` (`0x00c49120`, which `Scene_PrepareFrame` fills from `+0x4f0`/`+0x504` at `0x003acb88`),
clear reads `Scene_GetPrimaryFog` (`0x00c49110`); a track chunk (bit 0) in Zone reads `0x00c49130` instead. Checked
draw by draw on the pose-A capture, each draw tied to its chunk by vertex offset: **all 35 alternate-fog draws are
`0x20` chunks and all 76 primary-fog draws are not.** An earlier reading matched by texture, which mixes chunks
of both kinds, and could not see it. Not wired. See
[visibility.md](../ghidra/functions/ps3-hdfury-eu/visibility.md), 2026-10-07.

**(b) The meshes ours draws on the tunnel ceiling are behind-the-glass scenery, which the original never draws in
the main view (confidence 88; 2026-10-07, `hd-glass-opus`; supersedes the "unexplained" reading).** Every chunk whose
render flag has `0x10` is drawn only into a **640x360 target** (VRAM `0xC1E50000`, 16-bit colour), together with the
sky, under a projection 4/3 wider in tangent than the main view (75.2 degrees against 60); the tunnel glass reads
that target at its own position (its draw carries both matrices, `c[256]` main and `c[260]` the target's). 39 of 39
640-wide draws are `0x10` chunks and 84 of 84 main-view draws are not, with no exception in three captures (370
draws). This project draws them in the main view, so they show at full resolution through and around the glass:
chunk 1574 (`and_metal_struts`, the dark curved band across the ceiling, 76 units away), 1320 (`and_girder3`),
1315/1317-1321 (`and_metalshine2`, `and_bubbles`, `mar_col_rim3`), 55 and 16-18 (`and_metal_struts`,
`and_metalstruts_pt2`) are all `0x10`. **They are not light helpers**: ordinary materials (`lambertzeroalpha`,
`jd_simplespecular`, `lambert_simple`). Chunks 1305 and 1286, named here before by texture, are node-placed and sit
at the origin in both games; they were never on screen. The flag occurs on Vineta K only (420 chunks). Of the five
the earlier capture named, ours draws 1305/1286 at the origin and 1311 off-screen, so the on-screen extras are the
`0x10` set above. The law and the score are on
[visibility.md](../ghidra/functions/ps3-hdfury-eu/visibility.md), 2026-10-07. Separately, ours draws all 197
node-placed chunks the PVS allows with no frustum test, against the original's 5 or 6.

**Wired (2026-10-07):** `rcsmodel::RENDER_BEHIND_GLASS` names the bit and the scene build leaves those chunks out of
the main view, in both the node and the world-space pass; the load report counts them and says the target is not
drawn. Pinned by `hd_behind_glass_ground_truth` (census: 210 chunks in each direction, no other file; build: none of
them reaches a draw, the capture's main-view chunks do). At the tunnel pose the dark band and the mid-height girder
are gone and the tunnel reads like the reference (reference, before,
after); the start slot is unchanged (`trioB.png`). **Not drawn until later the same day: the behind-the-glass
target itself** (now drawn, see "The behind-the-glass target is drawn" below), so the panes
now multiply the sky drawn behind them (cyan) where the original shows its target (sea surface and dunes under the
alternate fog, teal). The sea sheet (`water_test_2`, chunks 6 and 23) is one of these chunks, so it too is drawn
only in the target. Building the target is open: the `0x10` chunks and the sky into an offscreen picture at 4/3 the
main view's tangent, the `0x20` alternate fog inside it (33 of the 35 alternate-fog draws are there), and the glass
sampling it under that projection. **What this costs, measured:** pane colour moves further from the reference at the matched camera
(right ceiling panes: reference `(17,86,84)`, before `(75,130,149)`, after `(139,213,164)`), because the panes now
multiply the sky instead of the scenery ours used to draw behind them; both are wrong, and only the target fixes it.
A lap sweep (8 autopilot frames each direction, both builds, identical poses)
changes pixels only inside glass panes; no opaque scenery outside glass moves. Draws at the matched camera: 540
before, 489 after (the original: 285). The rest of the gap is chiefly node-placed chunks under an **animated**
anchor (`DrawCall::moving`), which this renderer cannot frustum-test without their current matrix; static
node-placed chunks are already baked to world space and tested.

#### The behind-the-glass target is drawn (2026-10-07, `hd-behind-glass`)

**What the original's target draws bind**, read off the boot-2 capture of the pose-A run (`place --hook`, 262 draws,
`py/targets.py`/`py/tdraws.py` in the lane's scratch, each draw grouped by `SET_SURFACE_COLOR_AOFFSET`): 41 draws into
the 640x360 surface at offset `0x1e50000`, encoded before the main view's 136.

| Draws | What | State |
| --- | --- | --- |
| 33-38 | the sky's six faces, the same six textures and the same plain textured program (`0x744181`) the main view's sky uses | no face culling |
| 39-73 | 35 chunk draws, each its own lit program with the fog pair patched in | `CULL_FACE_ENABLE` 1, back faces, counter-clockwise front, on all 35 |

Every one: blend off, depth test `LEQUAL` with write on (`0x0a6c` = `0x203`, `0x0a70` = 1; `rsx_fifo.NAMES` labels
`0x0a6c` "DEPTH_MASK" and `0x0a60` "DEPTH_FUNC", which is one register off), viewport scale `(320, -180)` offset
`(320, 180)`, so the target covers its matrix's whole clip square. The last clear value is opaque black. The target
draws are culled with the main view's planes (visibility.md, above). Confidence 90 on the state.

**The glass draws read it as one opaque surface.** The 13 main-view draws that bind the target (`0x01e50000`, format
`0x1a429`, image rect `0x0280 x 0x0168`, clamp to edge `0x60030303`, linear `0x02022000`) are all blend off with depth
written (`LEQUAL`, mask 1), so the glass is opaque: no main-view picture is behind it, and no consumer of a main-view
grab is left on the disc. Confidence 90.

**Where the glass reads it** (live programs, `scripts/ps3-fp-live.py`, draw 90's `@0xc074c2c0`; confidence 85):

- `distortion` (`0x9fc59444`) is `(0, 0, -1, 1)` live. Its `z` negates a negated normal, so the projected point is
  the surface position (`TC3.xyz`, world space) **plus the normal-mapped normal, one world unit**; its `xy` is the
  coordinate bias, zero; its `w` scales the projected `xy`, one.
- `refractProject` (`0x590bc10e`) is the target matrix with rows `x + w`, `y - w`, `z`, `w`: every coefficient of
  draw 40's `c[256..259]` reproduces to six digits (`-0.724613 - 0.015665 = -0.740278`, `-618.206 - 229.977 =
  -848.183`, ...).
- Taken literally the program samples at `(1 + x/w, 1 - y/w)`, **twice** the target's own coordinate, which would
  read only its top-left quarter. The captured picture says otherwise: over 7,341 pane pixels of `00.png`, 90 % of
  those whose red is zero land on a target texel whose red is zero under the target's own coordinate
  `0.5 + 0.5 (x/w, -y/w)`, and none under the literal one. **Drawn: the target's own coordinate.** Where the factor
  of two goes (texture normalisation of a linear `R5G6B5` surface, most likely) is not read. Confidence 75 on the
  mapping, from that agreement alone.
- The captured target `target_be.png` is upright as stored: the sea sheet (draw 62, `y = -50.8`) projects through
  draw 40's matrix into its upper half, where the rippled sea underside is.

**Drawn** (`oag_raceplay`'s `scene::behind_glass`, `oag_mesh::mesh::rcs::build_scene_views`, `refraction.wesl`): a
640x360 target (the original's size, at any window size; measured, not chosen) in the HD scene format, cleared black,
drawn before the main view with the sky, then the two chunk groups' solid lists, the sky, then their blended lists.
The matrix is the main view's unjittered one with clip `x` and `y` scaled by 0.75; culling is the main view's PVS and
frustum. The chunks split into two models by flag `0x20`: **198 per direction fogged with the alternate pair**
(`Fog.Alternate Fog Color` `[0, 0.031, 0.031]`, `Alternate Fog Density` 0.0045, read from the circuit's
`.envsettings`) and 12 with the primary one; all 210 reach the target (`hd_behind_glass_ground_truth`). Both are
drawn single-sided: drawn two-sided, the tunnel's outer concrete shell, seen from inside, covered the whole upper
half of the target. The models reuse the main view's material decode and keep only the textures their own draws name
(60 and 10 textures, about 23 MiB of GPU memory with their geometry). The glass is one opaque draw,
`fog(C + grab * W)`, with the grab read at the point above; the two blended passes and `slots::REFRACT_GRAB` are
gone. `OAG_DUMP_BEHIND_GLASS=<png>` writes the target after a `--screenshot`.

**Judged against the capture** (the capture's own camera at pose A,
`--camera-pose` from draw 90's `c[256]`, fov 60):

- The target (`target_pair.png`, capture above, ours below): the arch struts and their boxes, the strut column on the
  left, the dark metal band, the dunes on the right and the teal below the horizon are where the capture has them.
- The right ceiling panes (`trioA.png`, `panes_A.png`; median of the pane pixels in `(1250, 120)-(1880, 380)` of the
  1882x1058 frame): **reference `(4, 87, 87)`, before `(135, 176, 57)`, after `(14, 72, 72)`**. The previous lane's
  `(17, 86, 84)` / `(139, 213, 164)` were a different region of a different frame.
- Start slot (`trioB.png`): 187 pixels change, all in a distant glass pane.
- Lap sweep, 8 autopilot frames each direction (`sweep/`): with the glass material skipped in both builds
  (`OAG_SKIP_MATERIAL=tunnelrefraction`), 3 of 16 frames are byte-identical and the others differ in a few pixels
  by 1/255 (1 to 3 in the four counted). Pulse PSP is byte-identical; Talon's Junction differs in 1 pixel of 518,400 by 1/255 in green. Its loader report and draw counts are unchanged, and restoring either fragment entry point's old code (the
  blended one's glass branch, or the opaque one without the glass's path) does not remove it; the cause is not
  isolated.
- Draws at pose A: 398 before, 443 after (the sky's 6 and 39 chunk draws added; the original's target is 6 and 35).
- Cost, `OAG_RENDER_GPU_BENCH=200` at 1280x720 on an RX 7800 XT (RADV), two interleaved rounds each under a load
  average of 51: `Scene::render` median 1,008 / 990 us before, 1,078 / 1,109 us after, so the target costs about
  90 us; the race pass itself fell from 247 to 218 us, the glass's blended passes (58 us of "track blended") becoming
  one opaque draw (16 us).
- Pinned by `crates/game/tests/hd_behind_glass_frame_ground_truth.rs` (teal pane pixels: 33,430 with the target,
  3,387 with the old passes, 116 with the target unbound) and `hd_behind_glass_ground_truth` (the two groups).

**Still not as the capture:**

- The dunes are drawn as rock where the capture shows sand: `and_rocktosand`'s blend mask (`j_rockblend5`) is still
  read as the rock picture alone (the table above, "the red shape behind the glass").
- The upper part of the target is the sea sheet (`water_test_2`; with it skipped the sky shows there,
  `sea_check.png`), drawn as a smooth fogged gradient where the capture shows a rippled underside: the sheet's
  `TC1 * R` term, the paraboloid reflection, is not drawn (section 2).
- The normal map's offset of the glass's projected point is not drawn (the vertex normal is used).
- The 5 main-view chunks with flag `0x20` keep the primary fog.

### 4. Lineage

**The behind-the-glass target and the glass's read of it (2026-10-07):** checked, differs. Omega's Vineta K carries no
HD render-block halfword, so neither flag exists there to route a chunk, and its glass programs are GNM; whether Omega
draws a target at all is not checkable (no PS4 capture path). 2048 ships no Vineta K.

Omega ships `Water_noref` and `WATER_Test_2` (GNM shaders; the microcode classifiers do not run). **The light-bar family:** `diffuse_normal_specular_emmissive` is in Omega's `data00`, `data01` and `data02` archives
(`rg -a` over the extraction); checked, applies, not wired (PS4 GNM programs, so the microcode check `pad_ne` makes does not
run); 2048 differs (its own material names). **The sea:** checked, applies, not wired; Omega's probe would also be a runtime target
(2048's per-environment `skyParaboloid.gxt` is the authored half of the same idea). **The alternate fog:** `Alternate Fog` keys
exist in every HD-lineage `.envsettings`; Omega not checkable (no PS4 emulator). **The behind-the-glass flag `0x10`:** checked, differs. Omega's
Vineta K is a psp2-layout `track.final.rcsmodel` (the 2048 lineage), whose mesh records carry a `u16` of node flags
(`0x0101`/`0x0201`) and no HD render-block halfword, so the bit has no counterpart this reader can see; whether Omega
draws a separate behind-glass pass is not checkable (no PS4 capture path).

## Scenery that is a constant, and the booth glass (2026-10-20, `hd-scenery-materials`)

**Report:** the near-white pit-wall arches and tunnel pipes on Sebenco Climb (and the same class on four other
circuits) where the original's are dark. **Method:** `OAG_TINT_MATERIALS` (a flat colour per slot ordinal, exact in
the unlit path: the hue walk is `isolate::tint`) names the slot under a white pixel, `OAG_SKIP_SLOT` (new, beside
`OAG_ONLY_SLOT`) drops it to confirm, then the material's resolved variant is read with `scripts/ps3-microcode.py
fp-file`. Every row is a program read off the disc, no frame needed for the law; the magnitude was checked against
`theirs.png`.

| Family (circuit) | Block read | What the program does | Bound as |
| --- | --- | --- | --- |
| `ds_booth_glass` (Sebenco arch glass, slot 346) | lit lightmap variant `@0x5ca0` | `Texture1` is a tangent normal (`MAD 2, -1` on xyz, never colour); light sum times `0x7611a2d8`, plus a reflection of `paraboloidReflectionTex` (unit 2) tinted by `0x7480de6d` and gated by `R0.w`, **the unit-0 fetch's alpha** (`MUL H1.xyz, R0.wwww, H5`; the earlier reading of `R0.w` as the `MOV H0.w, {0}` literal was wrong, that instruction writes the output alpha) | the constant (`0, 0, 0` on Sebenco): black, **plus the reflection through the normal map's alpha since 2026-10-27** ([hd-track-tone.md](../rendering/hd-track-tone.md), "`ds_booth_glass` reflects the sky through its normal map's alpha") |
| `m_diffuse_normal_constantspecular` (Sebenco pipes, slots 351-354) | blocks `#5` (ambient) and `#7` (lightmap), both | `MUL H.xyz, R.w, C` with `R` the unit-0 texel and `C` = `0x7611a2d8`: **the diffuse is `Texture1`'s alpha times the constant**, its RGB a normal | a picture the size of the map, `alpha * C` per texel (`skin::alpha_diffuse`) |
| `metallic`, `dc_metallic` (Amphiseum, Moa Therma) | `#12` / `#3` | `MAD H0.xyz, light, 0x512f8e65, specular`, no diffuse texture at all | `0x512f8e65` |
| `mesh_colour_constant` (Metropia) | `#5` | `MAD H0.xyz, light, 0x02ab9f07, reflection`; unit 0 is a normal map | `0x02ab9f07` |
| `dc_glowlightband` (Moa Therma) | `#3` | `(0x81db67ea + sun * sat(N.L)) * 0x7611a2d8`, fogged | `0x7611a2d8` |
| `dc_constantglow`, `cf_constantcolourglow` (Moa Therma, Metropia, Ubermall) | `#3` | fog over `0x4d60d566` / `0x7611a2d8` and **no light** | the constant |

**Magnitude: a program-computed diffuse has to be encoded.** `ModelTexture` bindings are sRGB-decoded here and the
RSX multiplies raw 8-bit values, so a constant bound as its own bytes reads `x^2.2` too dark. Sebenco's pipe pixels
(ours against the original's `theirs.png`): before the fix 211 / 205 / 216 (white), with the alpha product bound raw
24 / 23 / 2 against the original's 50 / 61 / 21, with it encoded (`skin::raw_to_texel`, `c^(1/2.2)`) 46 / 58 / 15.
The same rule applied to `constantdiffuse_specular_normal`'s start-line constant and `diffuse_spec_constant`'s
`diffuse` moved all 13 HD pairs down (mean grey difference 25.76 to 24.94; Talon's 26.1 to 25.0, Talon's Assegai
23.2 to 22.0, Sebenco 25.0 to 24.5). That also answers the 2026-10-19 note above that the pit-lane lines were
"thinner and darker" than the original's: they were `x^2.2` too dark, the original's thin dark grey is the encoded value.

**Per-pair mean absolute grey difference against the original** (`theirs.png`; ours rendered with this build's
`oag-game` from each pair's recorded argv, so the numbers are an A/B of two binaries and not the remade pairs):
before; then cumulatively the booth glass; the pipes' alpha product; that product encoded; the constant diffuses encoded.

| Pair | before | + glass | + pipes | + pipes encoded | + constants encoded |
| --- | ---: | ---: | ---: | ---: | ---: |
| Sebenco Climb | 28.53 | 26.28 | 25.24 | 25.00 | 24.45 |
| Ubermall | 24.25 | 22.98 | 19.04 | 18.40 | 17.81 |
| Talon's | 27.30 | 26.52 | 26.41 | 26.10 | 25.00 |
| Tech de Ra | 40.58 | 38.90 | 37.31 | 36.56 | 35.55 |
| Chenghou Project | 18.56 | 18.56 | 16.79 | 16.61 | 16.49 |
| Sol 2 | 31.57 | 30.70 | 29.83 | 29.10 | 28.74 |
| Moa Therma | 26.85 | 26.17 | 26.04 | 25.98 | 25.83 |
| Modesto Heights | 26.65 | 26.63 | 25.94 | 25.82 | 25.56 |
| Amphiseum | 27.24 | 27.03 | 26.97 | 26.84 | 26.25 |
| Vineta K | 30.17 | 29.97 | 28.90 | 28.84 | 28.76 |
| Talon's Assegai | 25.10 | 23.97 | 23.77 | 23.19 | 21.98 |
| Anulpha Pass | 26.72 | 26.72 | 26.33 | 26.30 | 26.01 |
| Metropia | 22.52 | 22.52 | 22.25 | 22.17 | 21.81 |

The constant-colour families after that table (`metallic` through the glows, a later commit) are not in it: Amphiseum 26.25 to
25.86 and Moa Therma 25.83 to 25.80 improve, **Metropia 21.81 to 22.2 rises**. The reason is the glow strips, not the
law: `cf_constantcolourglow` now draws its authored colour (the "Be" neon sign gains its magenta, the stand sign
its lime) where it drew grey, but the original draws it **blown white with a large halo** (255 against ours 153-174)
and our bloom does not reach it, so a grey that happened to sit nearer white scored better. That is the bloom lane's
number, not a material one, and is named in the thread.
**Closed 2026-10-21 (`hd-emissive-glow`):** the "0.7x" is the program's own `/2` (ours' pre-bloom value matches the original's `(155, 166, 175)` against `(153, 164, 174)`); the halo is the glow mask the program writes (`MOV H0.w, 1`), which ours did not stamp: [hd-glow-mask.md](../rendering/hd-glow-mask.md).

**Not drawn, named:**

- **`glasstest` (Tech de Ra's stand glass, slots 428/437/447)** - **wired 2026-10-21 (`hd-billboard-glass`), probe reflection and alpha ramp not drawn.** Block `#5`
  (`@0x3150`): `lit = TC0 + TC1 + TC5.z * sat(N.L) * sun` (the paired vertex block `#5` writes `TC1.xyz` and `TC2.xyz` as the literal 0, so the
  `ADD /2 H0.xyz, R0, H2` that adds `TC2.xyz` after the fog adds nothing), then `rgb = b * (orange.rgb * lit) + b * orange.a * (TC5.z * pow(N.H, e) * sat(8 N.L) * sun) + probe
  reflection`, with `b` = `bwgradient` (unit 1, `0x7bdf9b36`) read at **`TC5.xy = v[8].zw`, the chunk's `Uv2`** (the high half of attribute `0x1aefe524`, whose low
  half is the diffuse `Uv1`), and alpha `orange.a * glass_fratio(-N.V) * 1.25` (unit 3, `0xaad2fd79`). **Why it drew peach:** the slots resolved to `ADD_SECOND` (the
  reflection term's `MAD H2, H3, H4, H2` is an accumulate of a value derived from `b`), so `b` was **added** to the picture at the diffuse UVs. Now: `Emissive::program`
  mode 2 (`PROGRAM_BW_GLASS`), `shade.wesl` multiplies the lit sum and the specular by `b` decoded like the picture, and `Uv2` is routed into the vertex's `texcoord2`
  (`billboard_glass::second_uv`, in both emit paths). **Chosen, not measured:** `b`'s gamma nibble was not read off a live draw. **Not drawn, named:** the probe reflection
  (`0x7480de6d`/`0xd5814b74` tints; needs the dual-paraboloid probe) and the `glass_fratio` alpha ramp (about 0.83 of `orange.a * 1.25`, not bound). Mean over the glass box
  (300x150 at 1500,150), ours before / after against the original: `(92, 81, 88)` / `(47, 48, 56)` against `(53, 52, 41)`: the "olive" `(53, 52, 41)` was **savestate garbage in the stored original** (2026-10-21,
  `hd-savestate-glass`, [rpcs3-capture.md](../reverse-engineering/rpcs3-capture.md)): a cold-boot frame of the same glass is a dark amber crowd behind glass with no blue sheen, so the
  blue in ours is an **extra term**, not a missing reflection, and "the orange reflection term" explanation is withdrawn. **Corrected 2026-10-21 (`hd-stand-glass`): the extra blue was the untinted `lambert_spec_mult` panels behind the glass, not this program** - see "Tech de Ra's stand glass was a tint" below. `0x7611a2d8` is a float1 specular power here (63.4 and 30), not a diffuse: `glasstest` stays out of `DIFFUSE_PARAMETER`.
- **`cf_vex_billboard` (Vineta K's `harimau` billboard, slot 330, and every slot of the family)** - **wired 2026-10-21.** Block `#3` (`@0x1b40`):
  `g = k * tex1(uv.x * su, uv.y * sv)`, `light = 0x81db67ea + sat(N.L) * 0x2dba643d` (no prelit, no sun mask, no shadow), `out = tex0 * (g.a + light * g.rgb)`, then
  fog and the `/2`; alpha `g.a`. **The earlier reading of this page was wrong on `k`:** `0xb17204e5` and `0x287b555f` are the glow tap's `u` and `v` scales (harimau 1.5 and
  1.0095, a Vineta side board 4.0 and 1.1141) and `0x21db4cba` is the multiplier on every glow lane (1 on Vineta K). Wired as `Emissive::program` mode 1
  (`PROGRAM_BILLBOARD`, the `u` scale in `program[1]`, the `v` scale in `scale`, `k` in `tint`), no specular. The harimau card reads `(255, 255, 28)`-class yellow
  where it read `(164, 183, 118)`; Vineta K 25.26 to 24.15.
- **`emissive` (Amphiseum, 3 slots)**: `(f[TC1] + C * fog) / 2`, constant `0x6223f485`; the vertex-colour term makes it
  not a plain constant, left unbound.

**Cross-title (CLAUDE.md, 2048 and Omega).** `ds_booth_glass`: **checked, already wired** - 2048's `lighting_only`
table already names `Constant1` (`0x7611a2d8`, the same hash HD's block names) as its colour and Omega's instance is
2048's record for record. `m_diffuse_normal_constantspecular`: **checked, applies** - 2048's ambient-only
program samples `Texture1` and the instance carries `0x7611a2d8`, the shape HD's `MUL H.xyz, R.w, C` reads.
**Verified 2026-10-31** on 2048's USSE program and Omega's GCN one (Omega fetches alpha alone, `dmask:0x8`):
[gxp.md](gxp.md), "`m_diffuse_normal_constantspecular` colours by `Texture1`'s alpha". **Wired** on both, 2026-10-31
(`mesh::rcs::psp2::alpha_product`). The `metallic` family and its siblings: not looked up in 2048's materials this lane (open). **The encode:**
`psp2.rs` binds its constants as unorm bytes "the way `skin::constant_diffuse` binds HD's"; the reasoning (an
sRGB-decoding binding against a raw multiply) is the renderer's, not HD's, but no 2048 frame was compared, so it is
**checked, applies, not wired**.

**2048's `glasstest` is wired with its reflection and ramp** (2026-12-27, [2048-material-params.md](2048-material-params.md), "The
grandstands' glass"). What follows predates that reading.

**2048 and Omega, `glasstest` and `cf_vex_billboard`:** **not checkable here** - neither title's materials were opened for these two names this lane, and their
programs are declared-interface only (no PSSL/GXP decoder), so "same program" cannot be read; the family names appear in neither `omega-status.md` nor
`2048-material-params.md`. Open: a name census of both packages' material lists.

## Tech de Ra's stand glass was a tint, and Moa's grandstand glass is its reflection (2026-10-21, `hd-stand-glass`)

**Against clean cold-boot originals** (the three `scripts/rpcs3-hd-cold-pair.sh` frames; a restored savestate paints garbage on glass, see [rpcs3-capture.md](../reverse-engineering/rpcs3-capture.md)), ours re-rendered from each pair's recorded argv **and its own profile** (the baseline reproduces the stored `ours.png` exactly, grey difference 0.00). Method: `OAG_TINT_MATERIALS` and `OAG_SKIP_SLOT` (`hd_slot_list`'s `hue` is `isolate::tint`'s 0-6 sector value, not radians), the material's blocks through `scripts/ps3-microcode.py fp-file`, instances through `hd_glass_sheen_census --params <name> <archive index> <track.vex>`.

**1. Tech de Ra: the blue was the panels behind the glass (confidence 90).** Skipping slot 447 (`glasstest`, `orangeglass`) leaves the cyan strip; the pixels under it are slot 236, `lambert_spec_mult` with `whitehexagon_colour_spec`. Both lit blocks of that material (`@0x1cf0` #2, `@0x1f50` #3) read `TEX H, Texture1` then `MUL H.xyz, H, C` with `C` from parameter `0x6d0178af`, and the light, specular and fog work on the product. Instances (68 slots of the exact family): `(1, 1, 1)` on 37, `(0.078, 0.1296, 0.26)` on `whitehexagon`, `(0.096, 0.1408, 0.32)` and `(0.084, 0.1167, 0.28)` on `bluewhite_band`, `0.8` and `1.8` greys. Ours bound the bare picture. `picture_tint` now bakes the product (the constant encoded by the `raw_to_texel` rule: **chosen**; the `1.8` instances bind `startdarkouter01` and `startdarkline01`, brightest texel `(132, 125, 132)`, so nothing clips). Only Tech de Ra of the 16 HD circuits carries the family (census of every `track.vex`).

| Region (Tech de Ra, cold original) | ours before | ours after | original |
| --- | --- | --- | --- |
| slot 236 not covered by glass, mean RGB | (114, 119, 144) | (69, 79, 107) | (63, 76, 105) |
| slot 236 behind the glass | (53, 83, 96) | (39, 37, 53) | (46, 38, 41) |
| grey difference, panel pixels behind glass / open | 42.4 / 47.5 | 14.7 / 8.4 | |
| glass-covered pixels, mean RGB | (67, 65, 67) | (63, 54, 58) | (62, 53, 52) |
| whole frame | 30.33 | 28.31 | |

Moa Therma (24.48) and Anulpha Pass (24.56) are unchanged (no tinted instance in view). Pinned by `hd_picture_tint_ground_truth`. The glass program itself (`glasstest` block #5, traced in the section above) was not the source: skipping all three `glasstest` slots moves the whole-frame difference by about 2. The `_scroll`, `_reflect` and `_emissive` siblings carry the same parameter and hold `(1, 1, 1)` on every instance: left unlisted until one does not (not read block by block). `cf_constantcolourglow_ramp_*` also declares it: its use there is **unread**.

**2. Moa Therma's ground-floor glass: `dc_windows_a` slot 609, the reflection term (the missing term, not drawn).** Skipping 609 shows the grandstand behind it; in the 43,800 pixels of the lower-left box ours with the glass is `(21, 24, 26)`, without it `(68, 68, 59)`, the original `(101, 118, 108)` (grey difference 85.5): the original is **brighter than the surface behind the glass**, so the glass adds light. Slot 560, the same material in the upper stand, reads the same way (ours `(94, 97, 97)`, without the glass `(40, 44, 44)`, original `(135, 146, 140)`). Block #3 (`@0x43d0`): `rgb = fog(reflection * 0.8 + light * Texture1)`, the reflection being `paraboloidReflectionTex` (unit 2) tinted by `0x7480de6d` with a desaturation mix (`DP3 {0.3, 0.59, 0.11}`) and scaled by `0x5e5b1937` (0.8 on every instance read); `0x7480de6d` is engine-supplied, absent from the instances. The pale teal with sky in the cold frame is the sky read through it. **Not drawn, on the repo's rule:** the unit-2 map is unsourced (corrected 2026-10-21: it is the circuit's sky, `hd-one-pair-moa`) for a scenery draw (`probes.rs`: the hull's is a 128x64 blend of the baked `.probes`; the sea sheet's measured 512x256 render target is a different binding), and nothing in the cold frames settles which. Open: a cold-boot draw capture of this draw (`scripts/rpcs3_draw_hook.py`: unit 2's address, size, format). `ds_booth_glass`, `glasstest` and the rest of the "declares `paraboloidReflectionTex`" family wait on the same answer.

**3. Sweep of Anulpha Pass (cold frame).** Blended slots in view, ours against the original over each slot's pixels (tint frame mask): 539 `and_window` (`lambert`) 38,600 px, grey difference 12.9; **579 `mt_windows_a` 16,800 px, ours `(15, 19, 18)` against `(42, 46, 47)`, 28.1** - the same class as slot 609 (a `windows_a` family, reflection undrawn, program not read this lane); 577 `m_metalmeshv01_da` 8.5; 557 `mar_greenglass` 7.2. No other term found. Tech de Ra's other two `glasstest` slots (428, 437) are not visible in the frame.

**Cross-title (2048, Omega): not checked.** No 2048 or Omega material was opened this lane, and no census of their material names ran. `picture_tint` sits in the shared `skin::skin` path, so it applies to any title whose `.rcsmaterial` family is named `lambert_spec_mult` with that parameter hash; whether Omega's re-shipped HD-lineage circuits carry one is unknown. Their programs are declared-interface only (no decoder), so "same program" cannot be read.

## See also

- [rcsmodel](rcsmodel.md) - the material record, and the two texture paths
- [renderer.md](../ghidra/functions/ps3-hdfury-eu/renderer.md) - the `SHO` block
  framed, and the executable's own 124 shader programs
- [gtf](gtf.md) - the textures both slots name

## The glass floor's gamma, curve and sun weight (2026-10-07, `talons-glass`)

**Report:** on Talon's Junction the glass floor's rainbow reads far stronger than the original's. **Method:** RPCS3 teleport (`scripts/rpcs3-drive.py place`) to `327,-42,-158` and `76.9,-46,148`, a draw hook that disassembles every draw's fragment program and keeps the one whose code is block #7 (`etched_glass_tech`, `fp 0x7777c0` in the first boot), its vertex constants, texture registers and, for one blended glass chunk, its vertices.

**Falsifier written first:** if the original's glass draw is block #7 with a 0..1 sun weight, our floor-region chroma stays above the reference after the fix. It is block #7 (constants below), so the arithmetic is the original's and the gap had to be in inputs. Findings:

1. **Sun weight (confidence 90, instruction-level).** The paired vertex program (`Static`/`StaticQuake` `etched_glass_tech`, blocks 7 and 35) writes `o[TC5].x = v[3].w`, the colour set's fourth byte. Ours used the UV's `u` (range -3.6..5.7). Now `in.sun_mask`. Vertex inputs of one captured chunk match ours: normals within 5e-4, colours exact, UV exact.
2. **The vertex light is curved (90).** `o[TC0].xyz = v[3].xyz ^ c[207] * c[208]` with the captured constants `[2,2,2]` and `[4,4,4]`, which are `Lighting.Prelit ambient colour power/scale`. Ours used the raw colour.
3. **Texture gamma is set on colour textures (75).** `SET_TEXTURE_ADDRESS` bits 20-23 are `0x7` on the ramp, the grid and the probe, `0x0` on normal maps (draw 258: units 0-2 `0x60710101`/`0x60730303`). Read as R, G, B decode, alpha not (the bit-to-channel order is from RPCS3's field, not measured here). The same applies to the output alpha, `MOV H0.w, H6.x`. This **reopens** renderer.md's "Per-texture sRGB/GAMMA decode: settled negative", which looked at `FILTER`'s top nibble and not at `ADDRESS`.
4. **`c` (90).** `ADD H4.xyz, H2, {0.26562 x3}` inside `light * (ramp + c)`; wired through `glass_sheen::bias`.
5. **Captured engine constants, matching `track.envsettings`:** sun `{2, 1.82745, 0.886275}`, direction `{-0.7776, 0.58152, -0.23911}`, fog colour `{0.2627, 0.2157, 0.3804}` density `0.001`, reflection weight `1`, tint `{1,1,1,0}`. Sampler for the ramp: repeat/repeat, 512x16 DXT1, view coordinate `V.N` with `V` toward the eye (`c[209]` = the camera, equal to the camera matrix's eye to 1e-4).

**Result, matched camera (hook-time matrix) against `01.png`, mean luma of two floor boxes (`py/stats.py`, ours before / after, reference):** right box 190 / 109 / 79, left box 217 / 188 / 143. Chroma (max-min) right 20 / 28 / 27. The rainbow is still visibly stronger than the original's in the far floor; the clamp to 8 bits was tried and changed nothing measurable (left out).

**Open then:** the `paraboloidReflectionTex` term (unit 1, 512x256 A8R8G8B8 render target at VRAM `0x04065380`, clamp, gamma `0x7`) adds `probe * grid.r` (drawn since, "The glass floor's reflection"); the original frame was a few units off the hook-time camera (the craft slides 1-3 units after the shot), so no per-pixel diff exists. Which of the probe, the gamma bit order or a post stage closes the rest is unmeasured. `mag_effect_loop` has the same `in.texcoord.x` sun weight (`light`/`loop_light`) and was **not** changed: no reference. Circuits sharing the classifier: Talon's Junction, `tech_de_ra`, Modesto Heights (`etched_glass`); none has a reference frame. Omega lineage: see "The glass floor's reflection" (its archives do ship `Etched_Glass*.rcsmaterial`).

## The track's road and the lightmapped glass (2026-10-21, `hd-track-surface`)

**What a player sees.** Tech de Ra's floor ahead painted a rainbow wedge and its right-hand lane a blown-white stripe; Modesto Heights' road drew its bump-less
concrete with a white stripe on the right; Talon's race floor glowed cyan with a hard craft shadow on it. Three causes are closed here and two are named open.

**How it was read.** A frame of the original on RPCS3 (`hd-draw-dump.py`, `HOOK_FP_LEN=0x800`, the Tech de Ra time-trial state and the Talon's race state)
gives every draw's fragment program as it runs, with the patched constants. The glass draws of Tech de Ra's frame are two draws, two programs:

| Draw | Fragment | Declares | Light |
| --- | --- | --- | --- |
| 354 (216 indices) | `0x76fac0` | grid (unit 0), paraboloid probe (1), ramp (2) | `TC0 + TC1 + TC5.x * sat(N.L) * sun` |
| 355 (51 indices) | `0x7704c0` | grid (0), **atlas (1)**, probe (2), ramp (3) | `TC0 + prelit_scale * atlas^power + atlas.a * N.L * sun` |

Both end `ADD /2 H0.xyz, ..., H2` and write `MOV H0.w, H6.x` (the grid's red). Neither samples a shadow map. The ramp is unit 2 of draw 354: its first DXT1 blocks
equal `dc_iridescent_gradient.gtf`'s, so the binding is the disc's file (confidence 95); the grid is `glass_etched_tech.gtf` (same).

1. **The sheen skipped the program's `/2` (confidence 95).** The authored path multiplies by `Light::output_scale` (0.5) because every lit HD program ends on a
   `/2`; the glass branch returned the unscaled sum, twice the original's light. It now carries `scene.light.output_scale`. Test:
   `hd_shadowed_track_redraw::the_glass_sheen_carries_the_programs_output_scale`.
2. **A fourth shape was the same combine and drew as a lightmapped surface with the ramp as its picture (confidence 90).** `0x7704c0` declares `lightmap` as well, so
   `glass_sheen::classify` (exactly three samplers) refused it and `skin::picks` took the generic lightmapped route: the ramp was the albedo, which is the blown white
   stripe. `classify` now accepts the three plus `lightmap` (the atlas entry is carried in `GlassSheen::lightmap_entry`), the grid rides the **third** binding
   (`glass_sheen::lightmapped_grids`, merged beside the magstrips' and the ice's) and `shade.wesl` lights it as `0x7704c0` does, the atlas raw (its address word's gamma
   field is 0, the ramp's and grid's are 7). Census (`hd_glass_sheen_census`, all four archives): **9 materials, 18 chunks** against 6 and 15; the three new ones are
   Tech de Ra slots 450 and 451 and Amphiseum slot 617 (`etched_glass_amph`). Test: `hd_track_surface_ground_truth::tech_de_ras_lightmapped_glass_is_the_sheen_with_its_grid_bound_third`.
   `TC0` for this variant stays the vertex-colour term the other variant reads: its vertex program was not read (chosen, not measured).
3. **The craft's shadow is not drawn on these floors (confidence 85).** The fallback `colour * (1 - coverage * strength)` darkened the glass and the magstrip floor under the
   craft; the glass programs have no shadow lookup, and the magstrip floor's `ShadowToAlpha` redraw (`0x78d0c0`, Talon's race frame, three draws with `TXP unit5`) lights with
   `TC1 + TC2`, no sun, so it draws the very colour the lit pass does and the original's frame shows no shadow there. `shade.wesl` sets `SunTerms::exempt` (returned with the colour) for the sheen
   and the (non-Zone) magstrip floor and `shadowed` returns their colour untouched. Test: `hd_shadowed_track_redraw::a_glass_sheen_chunk_is_not_shadowed`.
4. **The magstrip floor carries the `/2` too (confidence 90)**, `MAD /2 H0.xyz, fog, H1, fogColour` at its end. On the Talon's race frame the mean grey error over ours' cyan
   panels fell **87 to 47**. The floor *outside* the panels reads 42 to 52 against the original, which is brighter: its frame shows purple lightning arcs and a lilac wash on the floor around the craft. **The
   "Absorb effect's vertex light" reading is retracted (2026-10-21, `hd-race-floor`):** the SPU vertex-light list read at the pair's own tick (the
   `hd-race-talons-venom-pack` state restored paused, `0x00f4b300 + 0x2098`/`+0x20a0`) holds only the craft engine lights (4 records, `(40, 10, 4)`, one boosted
   `(360, 90, 36)`; 3 on a later running read), no purple record, so the wash is not an `EdgeGeom` vertex light. What draws the arcs and the wash is **unidentified**
   (a particle or sprite pass is the open candidate; the `HUD` word `Absorb` is the idle pickup bar and the state flies the original's Autopilot with weapons off).
   The frame's 413 draws were dumped (`hd-draw-dump.py`, `HOOK_LIGHT=1`); the purple draws are not yet picked out. Decoding the emissive picture and the wave as sRGB, as
   the live address words say, was tried on top and made it worse (65 against 113 in the red of those panels); it is not wired and the dodge stays on raw taps (open).
5. **The road is normal-mapped, and its chunks never carried a tangent (confidence 90).** `track_surface` (Modesto's block `#7` at `0x5930`, read from the disc and its twin in
   the live Tech de Ra frame) decodes unit 1 as `2 t - 1` into `N = nx B + ny T + nz N0`, then
   `diffuse = (lm^p * scale + lm.a * N.L * sun + TC0) * albedo` and
   `spec = albedo.a * specColour * sunScale * sun * lm.a * pow(N.H, exponent) * sat(8 N.L)` with `exponent` the material's `SpecularPower` (70 on Modesto: the exponent was already
   read right, the hull lane's `0x4232e459` census did not reach the road). `hull_normal` read that map only for `/ships/`; the circuits' chunks go through the world
   pass (`pads::emit_chunk`), which passed `tangents: None`. Both are lifted (a material another family gave the third binding keeps it: the magstrip's emissive picture rode
   there and a first cut overwrote it, which made Amphiseum's far floor a lilac slab). The track's specular now takes `sat(8 N.L)` like the hull's (it was held at `N.L`
   "until the track is matched on its own"; with the bump in `N` it moved no pair the wrong way by more than 0.03 and Vineta K's bottom band 17.74 to 14.29). Test:
   `hd_track_surface_ground_truth::modesto_heights_road_carries_its_authored_tangent`.

**Measured** on the 13 HD pairs (the re-made set, each rendered by the previous `main` binary and by this tree against **the same new `theirs.png`**, mean absolute grey difference,
whole frame and bottom half, the band the brief averaged):

| Pair | Whole before | after | Bottom before | after |
| --- | ---: | ---: | ---: | ---: |
| Anulpha Pass | 25.60 | 24.98 | 27.52 | 26.41 |
| Chenghou Project | 16.54 | 16.58 | 13.56 | 13.56 |
| Metropia | 21.76 | 21.79 | 14.34 | 14.34 |
| Moa Therma | 25.60 | 25.59 | 19.77 | 19.76 |
| Modesto Heights | 24.81 | 24.47 | 22.62 | 21.15 |
| Sebenco Climb | 23.29 | 22.36 | 16.41 | 14.95 |
| Sol 2 | 28.49 | 26.75 | 22.88 | 19.46 |
| Talon's Junction | 21.86 | 21.85 | 22.17 | 22.21 |
| Talon's, Assegai_c1 | 22.86 | 22.85 | 22.00 | 22.02 |
| Tech de Ra | 33.91 | 31.62 | 39.50 | 35.07 |
| The Amphiseum | 25.53 | 25.59 | 28.33 | 28.36 |
| Ubermall | 17.59 | 17.27 | 15.07 | 14.39 |
| Vineta K | 26.10 | 25.43 | 17.74 | 14.29 |
| **Mean of 13** | **24.149** | **23.625** | **21.686** | **20.459** |
| HD race pair (Talon's pack) | 54.94 | 54.88 | 44.75 | 48.07 |

**Worse, and why.** The race pair's bottom half is 3.3 worse because the floor off the lanes is now darker while the original's is lit purple by the Absorb effect (item 4),
which ours does not draw; its whole frame is level and the lanes themselves improved. Chenghou, Metropia, The Amphiseum and Talon's move by +0.03 to +0.06 in the whole frame
(Talon's +0.04 in the bottom half), diffuse blocks of the upper structure: the road's normal map and the specular term, whose other effects are the gains above.

**Open, each traced.** (a) **Tech de Ra's rainbow wedge (slot 449, `0x76fac0`) remains.** The program samples the ramp at `V.N` with `V` toward the eye (`c[209] - position`, the
vertex program's `TC0.w/TC1.w/TC2.w`), ours does the same and reads `N.V = 0.2 to 0.4` there, where the ramp is blue, green and purple; the original's frame shows a grey tint
with olive and lilac, as if the lookup landed on the ramp's black end. The binding (equal to the disc), the unit's repeat addressing, the sign (a flip lands on the black end and
reads close to the original's saturation but not its level) and the lack of mip blur at that slope were each checked; what puts the original's coordinate there is unread (the frame's
constants `c[209]`..`c[211]` were not in the dumped ring). (b) **Modesto's white stripe on the right (a `track_surface` lane)** is still 255: ours reads a lightmap sum of about 4
(`prelit_scale` 4 times a lit atlas texel) times a 0.35 diffuse plus a 0.33 specular, where the original's frame is a bluish 200 to 235; whether the atlas texel or the diffuse differs
there is unread. (c) The paraboloid probe term on the magstrip floor (weight `0xe93dfe2c`, 0.6) is still not drawn (the glass's is now, under `0x5e5b1937`: `etched_glass_tech`'s file has no `0xe93dfe2c`), and the purple dynamic light
above.

**2048 and Omega.** The glass family: **checked, differs** (no `etched_glass*` entry in either, `omega-status.md`). The road's normal map and the world-pass tangent: **checked, applies,
not wired** - both titles ship a `track_surface*` family (Omega's `track_surface_displacement2out`, `omega-status.md`) read by the PSARC/`psp2` readers, whose chunks set
`tangent: 0`, with no frame compared. The `/2` is an RSX program fact and says nothing about their recompiled shaders.

## Sebenco's snow-capped rocks draw bare rock: `sebenco_snow`'s snow layer is unbound (2026-10-22, `hd-scenery-materials`)

**Claim**: the rock faces right of the start in `hd/sebenco-climb` (cold RPCS3 original, 1920x1080 scale 100) are snow in
the original and grey rock in ours because one material's snow layer is not drawn. **True; cause measured; wired
2026-10-22 (`hd-texture-slots`, below). The blend's reading below is superseded: the rock is mixed in by the mask, not by a
slope.**

**Where.** Box `1300,240 160x160`: mean grey difference **112.7**; mean RGB original `(166, 175, 189)`, ours `(72, 76, 79)`.
The slot-skip sweep names slot **289**, `10_sebenco_climb/materials/sebenco_snow.rcsmaterial` (box change 79.8; the next,
a post at 28.3). `OAG_ALBEDO_ONLY=1` shows the picture ours binds there is a grey rock texture; the load probe lists the slot
as `lightmap|no_ambient`, the generic lightmapped reading.

**The program** (resolved fragment block #21 `@0xe0d0`, vertex `@0xdef0`; `scripts/ps3-microcode.py fp-file`) samples six
units: `and_snow3alpha` (unit 0, sampler `0xc97c5a4c`, at `TC4.xy`), a near-blend mask (unit 1, `0x40db67c1`, at the second
pair `TC4.zw`), the snow normal (unit 2, `0x67a30ab1`), the lightmap atlas (unit 3, `0x37b5db58`), the rock (unit 4,
`0xc8b6445d`, at `TC4.xy * [0xe7b6ae63]`) and the rock normal (unit 5, `0x85ba9c63`). The two normals are mixed by the mask
into one bumped normal (`@0x05`..`@0x17`), the snow texel is shaded toward `[0x9dbd80db]` by a dot product of that normal
(`@0x29`..`@0x2c`), and **the rock is mixed in by a saturated dot product of the bumped normal with a normalised
`TC1 + [0x02df31e5]`** (`@0x1a`..`@0x24`, `@0x3c`..`@0x3f`: `H2 = H3.x * (rock - snow) + snow`), before the lightmap, the
sun (`[0x2dba643d]`, `[0x8670f0be]`) and fog. So which faces read as snow is a function of the surface's own normal, not of
a painted mask alone. Instance values on Sebenco's two records: `0xe7b6ae63` 1, `0xbd4582d3` 59.63, `0x1017e83c` 0.01864 and
0.02, `0x74a4fe88` `(0.127, 0.127, 0.109)`, `0x9dbd80db` `(0.663, 0.763, 1)`, `0x06f7d6c7` `(0.152, 0.171, 0.171)`.
**Confidence 60 on the reading of the blend**: every instruction was listed, but what `TC1` and `[0x02df31e5]` are (the
paired vertex program's output and a direction) was not traced, so "slope" is a hypothesis; the unbound snow layer is
certain (the frame's picture is the rock texture, and the program draws the snow texel where the factor is 0).

**Superseded 2026-10-22 (`hd-texture-slots`): the rock is mixed in by the painted mask, confidence 85.** Re-read register by
register, block #21's factor at `@0x3f` (`MAD H2.xyz, H3.xxxx, H5, H2`) is **`H3.x`, the mask texel** `@0x0b` writes
(`TEX H3.x, f[TC4].zwzz unit1`), and not `R3.x`, the `DP3_SAT` of the bumped normal with the half vector at `@0x24`. `H3`
and `R3` are different registers. On the RSX a half register is half of a full one (`H3` is the upper half of `R1`), and no
instruction between `@0x0b` and `@0x3f` writes `R1.z`. The program's own later uses agree: `H3.y` (`N.V`, `@0x1f`), `H3.z`
(`@0x26`) and `H3.w` (`@0x18`, `@0x1b`) all keep clear of `H3.x`. `TC1` is `eye - position` (vertex block #15, instruction 9,
`c[209]` being `eyePositionWorldSpace`), so `@0x1a`..`@0x24` is the specular half vector, `normalize(V + L)`. The full law:

```text
m   = tex(unit 1, TC4.zw).x                          the mask, second pair       @0x0b
n   = lerp(2 snowN - 1, 2 rockN - 1, m)              unit 2 at uv, unit 5 at uv k @0x01..@0x0c
N   = normalize(n.x T + n.y B + n.z N0)              B = (N0 x T) w, block #15    @0x0d..@0x1e
s   = lerp(pale 0x9dbd80db, snow.rgb, N.V)           unit 0                      @0x28..@0x2c
d   = lerp(s, rock.rgb, m)                           unit 4 at uv k, k 0xe7b6ae63 @0x36..@0x3f
e   = lerp(0xbd4582d3, 0x1017e83c, m)                exponent                    @0x3d
c   = lerp(snow.a 0x06f7d6c7, rock.a 0x74a4fe88, m)  specular colour             @0x41..@0x43
out = fog((atlas^p 0x8670f0be + atlas.a N.L sun) d + (N.H)^e sat(8 N.L) atlas.a sun.w sun c) / 2
```

Why 85, not higher: every instruction of the lit block is read, and a second variant computes the same mix, the vertex-lit
block #5 `@0x38f0` (its mask `H6.x` at `@0x0b`, `@0x45`). Wiring it brings the cap back as the original draws it (below).
No live draw of the program was traced. The specular colours are what the instructions say: a snow-cap specular `(0.152,
0.171, 0.171) * snow.a` at exponent 59.63, and a nearly flat rock specular `(0.127, 0.127, 0.109) * rock.a` at 0.0186 or
0.02.

**Wired** (`mesh::rcs::snow_rock`, `shade.wesl`, `Emissive::program` mode 4 `PROGRAM_SNOW`). The bindings are:
- the snow (unit 0, `and_snow3alpha`) as the albedo, replacing the rock the generic reading bound;
- the atlas where it was;
- the mask third, at the second pair (`texcoord2`, `TC4.zw`);
- the snow's normal fourth;
- the rock (unit 4) fifth;
- the rock's normal (unit 5) sixth.

The material's constants ride the glow entry and the two after it, and its chunks carry their tangent. Twelve slots bind:
ten use the lightmapped block #21, and two (157 and 290) use the vertex-lit block #5. The generic reading had given block #5's
mask an additive glow (`ADD_SECOND`), which this replaces. Block #5's vertex block feeds the same `v[8].xy`/`v[8].zw` pairs.
Pinned by `hd_snow_rock_ground_truth` (twelve slots, the entries' authored values, tangents and the second pair on every
drawn vertex) and `hd_snow_rock_lit_path` (the mask draws the rock; without the mode the rock is never drawn).

Chosen, not measured:
- **The decode of the snow and the rock.** Both are decoded like every colour unit read live so far (nibble 7). Their
  address words were not read. The normal units are read raw, as the hulls' are.
- **`pale` is used raw**, beside the decoded snow, as the arithmetic has it. `mesh::rcs::ice` decodes the same constant
  `(0.663, 0.763, 1.0)` to linear. The two families now differ on that choice, and neither is measured.
- **Block #5's light.** It is the generic vertex-lit reading's, not checked against block #5's own `TC0 + N.L sun TC5.z`.

**Acceptance on `hd/sebenco-climb`**, mean absolute grey difference (PIL `L`) against the 2026-10-22 re-capture:

| | main | wired |
| --- | ---: | ---: |
| box `1300,240 160x160` | 112.65 | 9.72 |
| its mean RGB, ours (original `(165, 174, 187)`) | `(71, 74, 78)` | `(172, 180, 192)` |
| whole frame | 13.11 | 8.65 |

The other twelve HD pairs are byte-identical, apart from Anulpha's chevron (`docs/rendering/hd-track-tone.md`, "Six
material textures").

**`sebenco_snow_just_snow`** (slots 271, 283): **read, a different program**. Its fragment blocks declare their own
samplers (`0x00e5b679`, `0x1f6f85a3`, `0x9becc725`, `0xa51b8b14`, `0xd5e000d1`, `0x52834137`, `0xcc090349` beside the snow
`0xc97c5a4c` and its normal `0x67a30ab1`), up to seven units, and none of this material's rock or mask. Not wired; its
block is unread.

**Other titles.** Omega ships `Sebenco_snow_new` and `Sebenco_snow_just_snow` under `10_sebenco_climb` (`data02`, `data05`, `data08`; name census); its programs are GCN and unread: **checked,
applies, not wired**. 2048: no Sebenco circuit, **not checkable**. Re-checked 2026-10-22 (`hd-texture-slots`): the six bindings now exist on every title's mesh pipeline, so wiring Omega's
`Sebenco_snow_new` is a matter of reading its GCN program's units and constants; still **checked, applies, not wired**.

## `nr_twinblend`: two pictures, a scrolling wipe and bars (2026-10-26, `hd-tech-de-ra`)

**Found by the glow-mask split of the HD pairs.** The `glow` needle's biggest bias on any HD
pair (+30 luma inside block 1's box on `hd/tech-de-ra`, outside 40 px of the `321go` cards) is
**not** the `banner_*_glow` banners: a per-slot ablation puts 96% of the bias (+73 over 10,359
px) on slot **133**, `tech_de_ra/materials/nr_twinblend.rcsmaterial`, the banner behind the
gantry board. The needle catches it through its bars texture, `glowbars_noisy.gtf`. The
`cf_alpha4glow` banners (slots 131, 132) and `dn_diffuse_specular_emiss_glow` (243) carry +4.

**The material** binds four textures (`Material::samplers`): `BlendTexture` (`0x25c5c4d3`)
`animscaledballs.gtf` (a `512x16` strip of growing discs), unit-3 sampler `0xd284858e` (no
preimage) `glowbars_noisy.gtf` (`64x32` grey bars), `diffuseTexture1` (`0x8e6240ce`)
`ag_square01cl_glow.gtf` and `diffuseTexture2` (`0x176b1174`) `ag_square02cl_glow.gtf` (the red
and the orange AG square). The generic reading drew the wipe as the picture and added the bars
(`emissive|add_second`): a near-white banner where the original's is red.

**The program (confidence 90, read with `scripts/ps3-microcode.py`, not measured live).** The
race resolves fragment block #3 `@0x1430` and vertex block #3 `@0x1240` (feature hash
`0xfb61d927`):

```text
MOV R0.w, c[207].yyyy                   c[207] = (0, 1.875, 0, 0), the block's literal
MAD o[TC4].x, R0.wwww, c[208].xxxx, v[8].zzzz      c[208] = time (parameter c464)
MOV o[TC4].y, v[8].wwww ; MOV o[TC4].zw, v[2].xxxy ; MOV o[TC5].xy, v[8].xyxx

TEX H0.x, f[TC4] unit2                  wipe at (v8.z + 1.875 t, v8.w)
ADD H0.w, -H0.xxxx, {1} ; LG2 x4 H0.w ; EX2 H0.w          w = (1 - wipe)^4
TEX H0.xyz, f[TC4].zwzz unit1 ; TEX H1.xyz, f[TC4].zwzz unit0
ADD H2.xyz, H0, -H1 ; MAD H1.xyz, H0.wwww, H2, H1         c = lerp(first, second, w)
TEX H2.xyz, f[TC5] unit3 [NE(xyzx)]     the bars at v8.xy
MAD R1.xyz, H2, H1, -fog ; ... ; MAD H1.xyz, f, R1, fog   fog(bars * c)
MOV H0.xyz, f[TC1] ; MOV H0.w, {0} ; ADD /2 H0.xyz, H0, H1
```

`f[TC1].xyz` is the vertex block's `c[207].x = 0`, so the close is `fog(bars * c) / 2`, the `/2`
the emissive path's output scale already applies. The bar tap's predicate tests the condition
the lerp's `MAD` wrote; where it fails the product is zero either way. The alpha lane is the
literal 0, so the surface stamps no glow mask ([hd-glow-mask.md](../rendering/hd-glow-mask.md),
unchanged). The unfogged block #2 is the same combine without fog or `/2`; the lit blocks (#5
on) declare the light and are not drawn by any race variant measured.

**The `DATA02` copy** (`15_anulpha_pass`, `04_chenghou_project`, `02_track`,
`10_sebenco_climb`, block #3 `@0x13e0`, vertex `@0x1230`) is the same law with its registers
renumbered: the wipe's `u` scroll lands in `o[TC0].w` and its `v` in `o[TC1].w`, the pictures at
`TC3.xy`, the bars at `TC3.zw`, the `/2` on the fog's `MAD /2` before `MOV H0.w, {0}`, the
literal `c[207] = (1.875, 0, 0, 0)`.

**Wired** (`oag_mesh::mesh::rcs::twin_blend`): `Emissive::program` mode `PROGRAM_TWIN_BLEND`
(6), the rate in the entry's tint `x`, read by `oag_rcs::rcsmaterial::vertex::Program::clock_rate`
(the vertex block's literal table, now read, and the `MAD` of `time` into an interpolator):
never typed. The first picture binds as the albedo, the second where the generic reading put the
second texture, the wipe third (at `lightmap_texcoord`, chunk attribute `0x81bdf44d`, `v[8].zw`),
the bars fourth (at `texcoord2`, `0x7d164d3e`, `v[8].xy`), the pictures at `0xa2762127`
(`v[2]`). Both world-pass builders route the three pairs. The colour taps are decoded and the
wipe is read raw: **chosen, not measured** (the units' gamma nibbles were not read off a live
draw), as the ice pool and the snow-capped rock read theirs. Census (the 12 forward circuit
models built; the four Zone circuits ship no `nr_twinblend`): seven slots on five circuits,
every one bound, none refused (`Report::twin_blend_*`): Tech de Ra 133, Anulpha Pass 521,
Chenghou 485 and 489, `02_track` 272, Sebenco 129 and 327. Not built, but byte-compared: Tech de
Ra's `materials_reversed` copy is byte-identical to its forward one, and the four `DATA03`
`materials_dlc` copies to the `DATA02` one. Only Tech de Ra's slot is in view on a compare pair;
the other six follow the program's text, with no reference frame.

**Measured** on `hd/tech-de-ra` (the pair's own flags, sigma-7 blur, the glow mask of the
render before the change, outside 40 px of the `321go` mask, inside x 720-1560, y 120-600;
26,173 px): mean luma bias **+30.35 to +1.13**, error 0.809 M to 0.087 M, whole-frame mean
abs RGB 8.27 to 7.30. Over six offsets of the 0.53 s wipe period (`--world-clock-offset` 0 to
0.5) the bias is +0.20 to +2.69 and the error 0.079 to 0.124 M; the original's own two captures
differ by 0.097 M there. The bars come through at the original's stripe density (5.3 repeats
of the 32-texel strip over the banner). The other 12 HD pairs render byte-identical.
Tests: `crates/mesh-render/tests/hd_twin_blend_lit_path.rs` (the shader's combine on a fixture),
`hd_twin_blend_ground_truth.rs` (Tech de Ra's slot and Chenghou's two),
`oag-rcs vertex::tests::the_twinblend_mask_scroll_reads_its_literal_rate`.

**2048 and Omega: ported, inherited from HD (2026-10-26, `twinblend-2048-omega`).** Both ship
the material (`nr_twinblend.rcsmaterial`; 2048 in `data.psarc`, `dlc1.psarc` and `dlc2.psarc`, Omega in
`data01`/`data02.psarc`) with HD's four sampler hashes and the same four textures (`.gxt`, `.gnf`), and
their vertices carry HD's `v[8]` as the attribute `barsUV_blendUV` (`0x0e7ea5a8`, four halves: bars
`.xy`, wipe `.zw`). Their programs are GXP and GCN, unread, so the draw is HD's law labelled
**inherited from HD** (provenance, not measured on either title): `mesh::rcs::psp2::twin_blend`
admits a material by the name `nr_twinblend` and all four sampler paths, binds first picture, second
(`lightmaps`), wipe (`pad_masks`) and bars (`wave_maps`) at the draw's texture slot, lays the three
pairs as HD does, and writes one glow-table entry of mode 6. **The rate is HD's 1.875**, a named
const (`psp2::TWIN_BLEND_RATE`) pinned against HD's own `clock_rate` reading in
`hd_twin_blend_ground_truth`; 2048's authored `time` (`19992.0`) is not a rate. The pair attribute
is read through the record's **own** declaration pointer (`+0x28`: a `u32` on the Vita, 64 bits on
the PS4): keyed by stride it is found on 1 of 28 Vita twin-blend submeshes, by pointer on all 28 and
all 20 Omega ones. Census (`crates/mesh/tests/psp2_twin_blend_ground_truth.rs`, every model built):
2048 `data.psarc` 6 materials (Anulpha Pass 1+1, Chenghou Project 2+2 forward and reversed),
`dlc1.psarc` 12 (the same plus Metropia 1+1, Sebenco Climb 2+2), `dlc2.psarc` Tech de Ra 1+1; Omega
Anulpha Pass 1+1, Chenghou Project 2+2, Metropia 1+1, Tech de Ra 1+1, Sebenco Climb 2+2; every one
bound, none refused (`Report::twin_blend_*`). **Seen** on Omega's Tech de Ra start grid (the banner
behind the gantry, 4,669 px of the frame): before, a saturated red AG square; after, the darker red
with grey striped logo HD's matched original shows. No shadPS4 frame of Tech de Ra was had (the pad
walk stayed on the main menu twice); the reference is HD's original crop, so the comparison is of
character, not pixels. 2048's Vita DLC models are covered by the census only, no frame.


## The picture's alpha times a colour: the `alpha_emissive` families (2026-11-11, `hd-worst-pairs`)

**Report:** the buildings behind Metropia's start line (`hd-metropia`, compare box `180,0 1740x480`): the stadium's neon
rings draw a dim cyan where the original's are near white with a halo. **Method:** one `OAG_SKIP_SLOT` render per
material slot of the box's leading families (the mask is where the frame moves by more than 3 of 255 after a sigma-7
blur, the error under it the same blurred mean absolute RGB difference against `theirs.png`), then the slot's resolved
block read with `scripts/ps3-microcode.py fp-file`. `hd_material_probe_dump` prints the block, the samplers, the
parameters and every alpha-gated constant per slot.

**The law (confidence 90: thirteen resolved blocks read over six families and eight circuits, no live frame of the
constants).** Every lit variant multiplies the picture by its light and then runs one instruction before the fog and the
closing `/2`:

```text
dn_diffuse_specular_emiss, Metropia, lightmapped block #21 @0xbb60
@0x2b  TEX H1, R2.zwzz unit0                       ; the picture, sampler alpha_emissive
@0x2c  MUL H1.xyz, H1, H2                          ; times the light (atlas, sun, vertex term)
@0x31  MAD H1.xyz, H1.wwww, {glowtinrt}, H1        ; + picture.a * colour
@0x33  TEX H4.xyz, R2.zwzz unit1                   ; SpecularTexture
@0x3b  MAD H1.xyz, H5, H4, H1                      ; + specular * map
@0x3c  MAD /2 H0.xyz, R0.xxxx, H1, R1 END          ; fog, /2
```

`rgb = fog(light * picture.rgb + picture.a * glowtinrt [+ specular * map]) / 2`. The colour is neither lit nor
shadowed. The picture's sampler is `alpha_emissive` (`0x6f9e6faf`) and the colour `glowtinrt` (`0x8f3d0540`, the disc's
spelling). **Both names are preimages**: 2048's GXP copy of `dn_diffuse_specular_emiss` and Omega's GCN copy declare
them in the clear, and `~crc32` of each is the HD hash (`names::KNOWN_PARAMETER_NAMES`, checked against the disc by
`rcsmaterial_ground_truth`). Metropia's rings paint `mar_col_rim3.gtf`, a metal rim whose alpha is the neon strip, with
`glowtinrt = (0.821, 0.856, 0.993)`.

**Census** (`hd_material_probe_dump` over the 16 circuits; slots whose resolved block has the instruction):

| Family | Slots |
| --- | --- |
| `diffuse_emissive_alpha_glow` | Vineta K 36, Ubermall 15, Metropia 13, Amphiseum 6, Moa Therma 2, Anulpha Pass 1 |
| `diffuse_emissive_alpha` | Moa Therma 24, Anulpha Pass 20, Vineta K 6, Sebenco Climb 2 |
| `dn_diffuse_specular_emiss` | Metropia 17, Ubermall 2 |
| `diffuse_emissive_alpha_glow_v01` | Talon's Junction 9 |
| `mr_diffuse_emissive_alpha_glow_specular`, `vertclr_diff_emissive_alpha_glow` | Vineta K 1 each |

Nothing read the parameter before: 155 slots drew their picture lit and no more. **The `ZoneMode` and `ZoneTrans`
variants do not declare `glowtinrt`** (`diffuse_emissive_alpha_glow` blocks `@0x4150`, `@0xaef0`, `@0x5e00`), so a Zone
race draws none of it. Other programs gate other constants by a unit-0 alpha (`diffusetextureemissivealphascalar`,
`diffuse_emissive`, `animhexlights`, `tracktexture_with_normal`); they are different blocks, not read, and not wired.

**`Program::accumulates(1)` misread `dn_diffuse_specular_emiss`.** Its unit 1 is the specular map and `@0x3b` is the
specular's own tint, but the shape matches the additive glow, so the vertex-lit slots (10 on the disc) added the
specular map, gated by the picture's alpha, as a white layer. The new reading takes those slots and clears
`ADD_SECOND`. The specular map is bound third ("The specular map of `dn_diffuse_specular_emiss`", below).

**Wired:** `oag_mesh::mesh::rcs::alpha_emissive` admits a slot whose bound picture is `alpha_emissive` and whose
resolved program gates `glowtinrt` by that unit's alpha (`Program::alpha_gated_parameter`), and writes the colour as a
glow-table entry of `PROGRAM_PICTURE_ALPHA_EMISSIVE`; `shade.wesl` adds `first.a * colour` where the pads' light bars
are added, off in a Zone race. `OAG_ALPHA_EMISSIVE_OFF=1` draws the frame before. Tests:
`hd_pad_ne_lit_path::a_picture_alpha_emissive_entry_adds_the_pictures_alpha_times_its_colour` (no disc) and
`hd_program_glow_ground_truth` (Metropia's nine ring slots carry the mode and the authored colour, 30 materials bound).

**Measured** (sigma-7 mean absolute RGB against the stored originals, ours re-rendered from each pair's flags):

| What | Before | After |
| --- | ---: | ---: |
| Metropia ring slots 93, 129, 116, 54 (err; bias of slot 93) | 15.4, 16.6, 10.2, 12.8; R -17 G -13 B -15 | 2.0, 2.7, 2.2, 1.4; R -2 G -1 B -1 |
| Metropia box `180,0 1740x480` (this reading alone) | 8.97 | 7.03 |
| Metropia whole frame (this reading alone) | 4.35 | 3.54 |
| Anulpha Pass box `700,0 800x420` (ceiling light panels, dark green to the original's cyan) | 4.34 | 3.13 |
| Anulpha Pass whole frame | 2.86 | 2.66 |

The other eleven race pairs move by 0.01 or less (Vineta K 2.37 to 2.38 low-frequency, 2.81 to 2.80 raw): their
slots of these families are out of view at the start line or author a black colour.

**Open.** (1) ~~The specular map of `dn_diffuse_specular_emiss`~~ bound third (2026-11-12, `hd-specular-nl`; `mr_..._specular` has no such map). (2) No live frame: the magnitude rests on
the pairs above.

**2048 / Omega: ported (2026-11-11, `w2048-alpha-emissive`).** Both re-ship the families with HD's circuits (2048
`data.psarc` 12 entries, `dlc1.psarc` 7; Omega `data00` to `data08`, e.g. `02_metropia/Materials/DN_DIFFUSE_SPECULAR_EMISS_2`),
and their programs declare `alpha_emissive` and `glowtinrt`. Both read off their own pixel programs:

- **2048** (`scripts/vita-usse.py disasm`, no Vita3K involved; confidence 90). Tower's `diffuse_emissive_alpha_glow`, all four lit
  variants (flat ambient `#1`, ambient plus sun `#3`, vertex-lit `#12`, lightmapped `#14`):

  ```text
  #3 @6   mad.f16 pa4.xyzw, pa0.xyzw, sa4.xyzw, sa2.xyzw   ; light = max(0, N.L) * liveLighting0diffuse + constantAmbientColour
  #3 @7   mul.f16 pa0.xyz, pa4.xyz, pa2.xyz                ; light * texel   (pa2 the sample, glowtinrt in sa0)
  #3 @8   mul.f16 pa0.xyz, pa0.xyz, pa2.xyz                ; * texel again: light * texel^2
  #3 @9   mad.f16 pa2.xyzw, pa2.wwww, sa0.xyzw, pa0.xyzw   ; + texel.a * glowtinrt
  #3 @10  add.f16 / @11 mad.f16                            ; the fog mix
  #3 @12  mul.f16 pa0.xyzw, pa0.xyz0, c15.yyyy             ; * 1.0, no HD /2
  ```

  `rgb = fog(light * D^2 + D.a * glowtinrt)`: the colour neither lit nor shadowed, the alpha unsquared (the 2048 texel is
  squared, `2048-material-params.md`, "Vertex-lit and lightmapped combines"). **`scripts/vita-alpha-emissive-sweep.py` over
  `data.psarc`, `dlc1.psarc` and `dlc2.psarc`: 171 of 171 fragment programs that declare both names carry the `mad`** with
  `glowtinrt`'s own register: `diffuse_emissive_alpha` 45, `diffuse_emissive_alpha_glow` 99,
  `mr_diffuse_emissive_alpha_glow_specular` 18, `dn_diffuse_specular_emiss` 9. 29 more programs declare
  `alpha_emissive` without `glowtinrt` (`dn_diffuse_specular_emiss_glow` 17, `mr_..._specular` 12) and have no such `mad`:
  Sol 2's `dn_diffuse_specular_emiss_glow` authors no `glowtinrt` either, so it gets no entry.
- **Omega** (`gcn_dump`; confidence 85). The lit programs of the same families (ambient plus sun `@0x3fc4` of
  `02_metropia/Materials/diffuse_emissive_alpha_glow`, 76 instructions) end `v_mul_f32 v3, s16, v8` (`glowtinrt.x * sample.w`),
  `v_mac_f32 v3, v14, v5` (`+ light * sample.x`), then the fog `v_mad`. **250 pixel programs over 25 materials of
  `data00`, `data01`, `data02` and `data04`: 249 carry the plain `glowtinrt * sample.w` multiply**
  (`diffuse_emissive_alpha` 70, `diffuse_emissive_alpha_glow` 120, `_glow_v01` 10, `dn_diffuse_specular_emiss` 30,
  `mr_..._specular` 9, `vertclr_diff_emissive_alpha_glow` 10). The 250th, `01_vineta_k/materials_dlc/mr_..._specular` `@0x8944`,
  folds the colour into the alpha-weighted specular (`v13 = glowtinrt.x + Specular_Colour * ...`, `v1 += v8 * v13`): the term is
  there, weighted by the alpha like the specular. Omega's lit programs are not squared (`light * sample`).

**Wired:** `oag_mesh::mesh::rcs::psp2::alpha_emissive` admits a material that binds `alpha_emissive`, authors `glowtinrt` and
**draws that sampler's texture as its picture** (the mask is the alpha of the texel the draw samples), and writes the same glow-table
entry as HD's (`PROGRAM_PICTURE_ALPHA_EMISSIVE`, `shade.wesl` mode 12, shared constants `alpha_emissive::PICTURE`/`COLOUR`). It
rides `emissive_add::Plan` with no third binding. `OAG_ALPHA_EMISSIVE_OFF=1` is the before. Tests
(`crates/mesh/tests/psp2_alpha_emissive_ground_truth.rs`, red before, green after): Queens Mall's three authored colours and 8
submesh users, a lightmapped submesh on Metro Park, Sol 2's negative, Omega Metropia (6 entries, 18 materials).

**Omega's `dn_diffuse_specular_emiss` and 2048's: the picture and the specular map (confidence 90).** Both titles list
`SpecularTexture` first in the instance, so "the first sampler listed" drew the specular map as the picture and read the
neon mask off its alpha. Their programs say otherwise. Omega, `gcn_dump` on `02_metropia/Materials/dn_diffuse_specular_emiss`
(the 9 lit permutations, e.g. `@0x3fc4`, 123 instructions; the ambient-only `@0x3244` samples `alpha_emissive` alone): texture
slot 0 is `alpha_emissive` and slot 1 `SpecularTexture`, and the program ends

```text
rgb = fog(light * T.rgb + T.a * glowtinrt + specular * liveLighting0specular * S.rgb)   T = alpha_emissive, S = SpecularTexture
@0x1bc v_mul_f32 v13, s16, v8                   ; glowtinrt.x * T.a
@0x1d8 v_mad_f32 v2, v14, v12, v13              ; (liveLighting0specular.x * S.x) * pow + that
@0x1e0 v_mac_f32 v2, v20, v5                    ; + (ambient + diffuse * N.L).x * T.x
```

`S` is only the specular's weight (no alpha of either gates it). 2048's lit permutations (`scripts/vita-usse.py disasm`, `dlc1.psarc`
Metropia `dn_diffuse_specular_emiss` and Sol 2 `dn_diffuse_specular_emiss_glow`; `alpha_emissive` is resource 0 and `SpecularTexture`
resource 1 in all of them) are the same shape in the Vita's squared texel domain: `mul r0.xyz, spec, S.rgb`, then
`mad pa2, r0, S, pa2`.

**The `_glow` twin** (Sol 2 on 2048, 16 materials in Omega's `data02`; none on Metropia) binds the same pair and weights the specular the
same way (2048: `mul pa2, spec, S; mad pa4, pa2, S, pa4` in both lit permutations; Omega `@0x4504`: `v_mul_f32 v10, s5, v10` scales the
second sample by `liveLighting0specular`), but its emissive term is not the plain family's: it declares no `glowtinrt`, and the 2048
program adds the picture times its own alpha (`mad pa4, T^2, T.a, lit`), which is **not wired** (Omega's `_glow` emissive term is
unread). It takes the picture and the specular weight here, with a zero-tint entry; no `_glow` surface is on a measured frame.

**Wired** (`oag_rcs::rcsmodel::psp2::specular_picture`, keyed by the file stem and an instance that binds both samplers, so a family
not read keeps the sampler order): the picture is `alpha_emissive`; the specular map rides the third binding
(`emissive_add::Add::texture`, so `pad_masks`) and the mode 12 entry's second lane is `ALPHA_EMISSIVE_SPECULAR_MAP`, which
`shade.wesl` reads as `specular_mask = 1`, `specular_tint = decode(third.rgb)` (the pb_glass window's path, with the map third
because Metropia's lightmapped draws hold the second). The `_glow` twin gets an entry of zero tint for the map alone.
`OAG_SPECULAR_PICTURE_OFF=1` is the before. Tests, red before: `psp2_alpha_emissive_ground_truth::
omegas_metropia_specular_family_draws_its_diffuse_and_weights_by_its_specular_map` (6 picture/map pairs over 17 materials, every one
the `alpha_emissive` file as the picture and the specular file third), `..._alpha_emissive_materials_add_their_authored_colour`
(32 materials, 0 left to the generic reading), `..._adds_no_colour` (Sol 2), and `hd_pad_ne_lit_path::
an_alpha_emissive_entry_with_a_specular_map_weights_the_specular_by_its_colour` (fails with the shader branch dropped).

**Measured, Omega Metropia pair** (native port original, 1920x1080, tick 100, the pair's own argv; `OAG_SPECULAR_PICTURE_OFF=1`
is the before; the pixels that change are 1,191 of 2.07 million, in six clusters, the boxes below, named by where on/off differ). Mean RGB over those boxes,
theirs / before / after:

| Box (`x,y WxH`) | Theirs | Before | After |
| --- | --- | --- | --- |
| `777,112 230x82` | 143/132/131 | 118/116/119 | 122/121/125 |
| `1100,121 114x45` | 114/113/111 | 103/100/91 | 110/107/99 |
| `1035,264 130x28` | 81/78/74 | 58/53/48 | 68/64/59 |
| `689,116 53x63` | 117/95/76 | 115/96/75 | 118/100/80 |
| `763,261 23x49` | 121/115/98 | 70/92/82 | 69/92/83 |
| `1221,129 116x73` | 99/93/90 | 107/102/93 | 111/107/98 |

Three of the six boxes move toward the original (`777,112` by 4 to 6 of a 12 to 26 gap, `1100,121` by 7 of 11 to 23, `1035,264` by
10 of 23); `1221,129` moves **away** (+4, already 8 to 9 too bright), `689,116` was within 2 and ends 1 to 5 off, and `763,261` is
unchanged and 51 red short, so that cluster's
remaining error is another term. The `517,112 1000x300` crop's mean absolute error against the original goes from
0.1943 to 0.1935: the family is a few surfaces of the frame, and its picture is now the diffuse map, not a measured match of the
whole.

**Omega: checked, differs, left alone.** Omega's specular is not our `N.H` power: `@0xf0` to `@0x14c` compute `R.L` (`R` the
reflected view) to the power `32 - 24 * s6` (`s6` a `reflectiveBlurCoeffs` lane), scaled by a reciprocal of `s6` as well
(`@0x10c` to `@0x16c`; read at the instruction level, not named). The weighting by `S.rgb` is the
reading wired here; the shape of the lobe is the shared stand-in's.

**Measured.** None of the three 2048 grid pairs has an `alpha_emissive` surface in frame: `OAG_ONLY_MATERIAL` and a magenta override
of mode 12 draw nothing on Empire Climb (Tower: 6 materials, 12 submeshes) or Queens Mall (5 materials, 8 submeshes), and Vineta K's
two submeshes change 0.08 px, so on/off is pixel-identical on all three (`magick compare -metric AE`). Ours at 2048's Anulpha
Pass grid (`--track ...\DLC1\environments\Anulpha_Pass\track.vex`, 960x544, tick 179) changes 25 px, a strip light on the
stand, from 12/17/18 to 21/24/19 over the 53x29 box at (531,133): it glows amber where it drew dark (no 2048 original of that
frame exists). Omega's Anulpha Pass pair (native port original, 1920x1080, tick 100), mean RGB over the box (named by where on/off
differ), theirs / before / after: orange stand panel `1065,268 100x35` 76/80/58, 78/73/55, 79/80/55 (G 73 to 80 against 80);
`1015,203 152x42` 39/63/77, 35/58/72, 45/65/75; `1222,159 76x35` 15/82/114, 18/97/134, 18/100/137 (away, +3 on a box
already 15 too bright).

### The specular map of `dn_diffuse_specular_emiss` (2026-11-12, `hd-specular-nl`; confidence 90 for the program, 60 for the unit's gamma)

**The law.** Every lit variant of `dn_diffuse_specular_emiss` ends `MAD H1.xyz, H5, H4, H1` (block `#21`, `@0x3b`, quoted above): `H4` is the
`SpecularTexture` (`0x20c3e476`, `~crc32` of the name; unit 1) fetched at the picture's own coordinate (`TEX H4.xyz, R2.zwzz unit1`),
`H5` the specular term. `rgb = fog(light * T.rgb + T.a * glowtinrt + specular * S.rgb) / 2`, no alpha of either texture gating the specular,
the same combine Omega and 2048 read (`psp2::alpha_emissive`).

**Wired:** `mesh::rcs::alpha_emissive` binds the map third (`Model::pad_masks`, merged after `mag_wave` and before `hull_normal` reads the
table) for a slot whose resolved program declares `SpecularTexture` and fetches that unit's three lanes, and sets the mode 12 entry's second
lane to `ALPHA_EMISSIVE_SPECULAR_MAP`, the flag 2048 and Omega use; `shade.wesl` reads it as `specular * decode(map.rgb)`. Its gamma
is the decode every colour unit of this path takes: **chosen, not measured** for this unit (the sampler's address word was not read). The
chunks of these materials carry no tangent, so the third binding is not read as a normal map (checked on all 17 slots). Switch:
`OAG_SPECULAR_PICTURE_OFF=1`. Tests, red with the switch on: `hd_program_glow_ground_truth::metropia_carries_its_programs_glow_masks`
(17 slots: entry `[12, 1]`, the third binding the material's own `SpecularTexture` file) and, in `rcsmaterial_ground_truth`, the census of which
programs declare the sampler.

**`mr_diffuse_emissive_alpha_glow_specular` has no specular map on HD (the brief's claim is false for it).** None of its blocks declares
`SpecularTexture` (0 of its programs, Vineta K's `materials` and `materials_dlc`); its unit 1 and 2 are `TXP` fetches, the shadow maps, and its
specular is `picture.a * 0xeca14ca6` (the picture's alpha weights it, which the generic gloss mask already does). Nothing to wire.

**Census** (`every_fragment_program_on_the_disc_decodes_to_a_clean_end`, every fragment program on the disc): `SpecularTexture` is declared by 16 families:
`dn_diffuse_specular_emiss` 120 programs, `dn_diffuse_specular_emiss_glow` 132, `pb_window` 156, `wes_diffuse_colourtint_specular` 24,
`cf_diff_spec` 48, `base_diffusespecular` 48, `pb_diffspecemiss` 36, `mt_diffuse_glow_specular` 40, `tunnel_fx_noalpha` 30, `ab_diff_spec_facing` 26,
`diffuse_colourtint_seperate_specular` 24, `j_diffuse_colour_tint_spec` 24, `tunnel_fx_noalpha_mult` 20, `diffuse_colourtint_diff_spec_facing` 20,
`tunnel_fx_glass` 14, `bluemetal` 10. **Only the first is wired**; the others (and the `_glow` twin, which declares it too) were not read for
how they use the unit and are left open.

**Measured** (HD pairs, ours re-rendered from each pair's recorded flags; the switch off is the before; the boxes are named by where
`OAG_ONLY_MATERIAL=dn_diffuse_specular_emiss` on and off differ, 3,554 px in 10 clusters; mean RGB over the box, theirs / before / after):

| Box (`x,y WxH`) | Theirs | Before | After | Error before to after |
| --- | --- | --- | --- | --- |
| `568,203 39x72` | 114/94/75 | 120/97/77 | 117/96/77 | 4.1 to 2.6 |
| `790,201 80x28` | 63/61/54 | 61/60/54 | 62/60/54 | 1.3 to 0.6 |
| `773,159 83x28` | 64/63/57 | 62/61/57 | 62/62/57 | 1.5 to 1.1 |
| `1096,101 102x29` | 83/86/81 | 77/82/79 | 77/82/79 | 4.4 to 3.9 |
| `1023,160 73x55` | 101/112/127 | 95/106/119 | 95/106/119 | 6.7 to 6.3 |
| `1089,36 102x30` | 83/85/77 | 72/76/71 | 72/76/72 | 8.7 to 8.2 |
| `659,240 47x64` | 73/57/44 | 77/59/45 | 76/59/45 | 2.2 to 1.8 |

Seven of ten boxes move toward the original by 0.4 to 1.5 of error and none moves away; the whole frame's mean grey is 3.12 before and after
(the family is a few small surfaces: 3.5k px of 2.07 M). **Ubermall's two slots change no pixel** on the `hd-ubermall` pair (0 px differ, on and
off, whole frame and with only the family drawn): they are out of view at that start line.

**2048 / Omega: ported** (`psp2::alpha_emissive`, `psp2_alpha_emissive_ground_truth`): the same flag and the same third binding.

### The sun's N.L: which lightmapped programs leave it unsaturated (2026-11-12, `hd-specular-nl`; reading confidence 90, **not wired**)

**The reading.** The lightmapped block of Metropia's `dn_diffuse_specular_emiss` (`#21`, `@0x1f`..`@0x25`) and of Moa Therma's
`diffuse_normal_specular` (`#7` `@0x9960`, `@0x29`..`@0x33`) dot the normal with the sun with **no `_SAT`** and multiply the result into the diffuse light:

```text
Metropia #21   @0x1f DP3 R0.y, R0, {sunDir}          ; N.L, unsaturated
               @0x21 MUL H1.x, H4.w, R0.yyyy          ; * atlas alpha          (the diffuse term)
               @0x23 MUL H2.xyz, H1.xxxx, {sunColour}
               @0x25 MOV_SAT x8 R1.w, R0.yyyy         ; the same DP3, saturated, for the specular's facing term only
Moa #7         @0x29 DP3 R1.w, R0, {sunDir}  /  @0x2b MOV_SAT x8 R1.x, R1.wwww  /  @0x2e MUL H0.w, H6, R1  /  @0x33 MUL H6.xyz, H0.wwww, {sunColour}
```

`Program::sun_diffuse_unsaturated` is that shape: an unsaturated `DP3` against `directionalLight0DirectionWorldSpace` that a later unsaturated
`MUL`/`MAD`/`ADD` reads (the `MOV_SAT x8` reader every lit program carries is ignored). **Census** (`rcsmaterial_ground_truth`, all 37,461 fragment programs): 7,211 are
lightmapped and **2,349 of them leave the sun's `N.L` unsaturated**. The plain diffuse families clamp (`diffuse`, `diffuse_emissive`, `diffuse_emissive_alpha`,
`diffuse_emissive_alpha_glow`, `_v01`: 0 of 14, 12, 60, 54, 6); the specular families do not (`dn_diffuse_specular_emiss` 22 of 24, `_glow` 18 of 18,
`dn_diffuse_specular` 36 of 36, `diffuse_normal_specular` 152 of 328, `diffuse_specular` 172 of 360, `track_surface` 24 of 56; the partial counts are the Zone, shadowed
and no-sun variants). Both quoted blocks read unsaturated. The brief's per-program list is this census.

**Wiring it makes the picture worse, so it is not wired (measured, not explained).** A branch in `shade.wesl` took the raw `N.L` on the 2,349 programs
(a role bit, the light floored at zero before the albedo multiply; reverted). Sigma-7 mean absolute RGB against the stored originals, ours
re-rendered from each pair's recorded flags:

| Pair, box | Clamped (as drawn) | Unsaturated |
| --- | ---: | ---: |
| Moa Therma `0,540 840x540` | 1.40 | 1.54 |
| Moa Therma `1020,720 660x360` | 1.17 | 2.63 |
| Moa Therma whole frame | 1.86 | 2.11 |
| Ubermall `1063,381 857x336` | 2.49 | 11.24 |
| Ubermall whole frame (mean grey 3.80 to 5.36) | 2.02 | 3.43 |

Ubermall's right-hand walls and the track's far edge draw a deep navy where the original is tan and grey: faces turned from the sun lose the
sun's red and green and keep the blue of the lightmap. Restricting it to chunks with no tangent (no normal map) still reads worse on Ubermall
(3.80 to 4.46), so the normal map is not the cause. The program is unsaturated and the original's pixel is not darkened.

**What decided it (2026-11-12, `hd-ubermall-nl-dump`; RPCS3 draw dump of an Ubermall Time Trial start, camera `182.47 143.58 -231.47`, two frames of one boot; confidence 75 for the numbers, 45 for the mechanism).**
Neither branch of the question held; a third did.

| Quantity, Ubermall right wall (draw 98 of the frame, `d_s_n`-family program `0x01135e00`, lightmap unit 2) | Original (live) | Ours |
| --- | --- | --- |
| Patched `directionalLight0DirectionWorldSpace` | `(-0.842152, 0.336861, 0.421076)` in all 541 live programs | `track.envsettings` `Sun direction` `(-2, 0.8, 1)` normalised: the same triple |
| Sun colour | `(4, 3.482353, 2.494118)` | the envsettings value, same |
| Unit-2 texture | `0x076a8400`, DXT5 1024x1024, remap `0xaae4`, gamma nibble 0; mip 0 byte-identical to `lmaps/ile_mesh_combine22-lmap.gtf` | the same file |
| `lm.a` at the draw's 1,513 pixels with vertex `N.L < -0.2` | mean 0.976 | same bytes |
| `N.L` there | vertex normal mean -0.29; with the live normal map (unit 1, uv0 unflipped) 21 % of them still negative | the same vertex data |
| Pixel RGB there (2,280 depth-visible pixels over draws 98, 102, 101, 76, `N.L<-0.2`, `lm.a>0.9`) | **103.6 113.4 119.5** | unsaturated term drawn **75.6 89.1 100.4**; clamped (as shipped) **103.2 113.6 119.1** |

(a) is false (alpha 0.976 on identical bytes) and (b) is false in its stated form (identical sun, negative `N.L`). The live program multiplies `lm.a * N.L` with the dot unsaturated at the `DP3` but saturated at the reader by bit 24 (see "Bit 24 is a source saturate"; `@0x26 DP3 R0.y`, `@0x29 MUL H1.x, H6.w, R0.y`), and still the original draws the **clamped** picture, so **the negative product does not reach the pixel**. Binned by normal-mapped `N.L` over draw 98's 12,638 pixels with `lm.a>0.9`: for `N.L` in `[-0.6,-0.1)` original 79 to 81, clamped 80 to 85, unsaturated 48 to 53.

**Bit 24 is a source saturate (confidence 90).** The `MUL` (`d0=02000282 d1=1c9dff18 d2=0100aa00`) has bit 24 of dword 2 set. Dword 2 is RPCS3's `SRC1` word (`rpcs3/Emu/RSX/Program/RSXFragmentProgram.h`, `union SRC1`): bits 19-21 `src0_prec_mod`, **22-24 `src1_prec_mod`**, 25-27 `src2_prec_mod`, 28-30 `scale`. Bit 24 alone is `src1_prec_mod = 4`, `RSX_FP_PRECISION_SATURATE` (`enum register_precision`), and `FragmentProgramDecompiler::GetSRC` / `ClampValue` (`FragmentProgramDecompiler.cpp`) emit `precision_clamp(src, 0., 1.)` for it, applied to the source after its swizzle and before `abs` and `neg`. So the `MUL` reads `saturate(R0.y)`: the unsaturated `DP3` is clamped by its consumer (Cg folds `saturate(N.L)` into the reader), and the original's `lm.a * N.L` term is clamped, which is the picture the dump measured. Chain: dword layout from RPCS3 (primary source, read in a sparse checkout), the measured `d2` of the live `MUL` (this section), and the dump result above (original equals the clamped picture); nouveau's `nvfx_shader.h` was not read (the layout is RPCS3's, tested there on hardware: "tested with fp_dynamic3 autotest sample, DS2" for the clamp). `scripts/ps3-microcode.py` now prints it as `sat(R0.yyyy)` (also `fx12(...)` for code 2 and `fx9(...)` for code 3; codes 1 half and 5 unknown print nothing); `scripts/ps3-microcode-selftest.py` checks that one instruction.

**Census (`Program::sun_diffuse_unsaturated`, now reading `Instruction::source_precision`): of the 2,349 lightmapped programs with an unsaturated sun `DP3` and an unsaturated `MUL`/`MAD`/`ADD` reader, all 2,349 (100%) read it through a saturate source modifier, so 0 of 7,211 stay unsaturated.** Per family the `(programs, unsaturated before the modifier, after)` triples are `dn_diffuse_specular_emiss` (24, 22, 0), `dn_diffuse_specular_emiss_glow` (18, 18, 0), `dn_diffuse_specular` (36, 36, 0), `diffuse_normal_specular` (328, 152, 0) (`crates/rcs/tests/rcsmaterial_ground_truth.rs`, `SunCensus`). The "unsaturated N.L" reading above was therefore a decoder gap, not a different picture: HD clamps the sun term everywhere, and drawing it unclamped is wrong. Cross-title: 2048 (GXP) and Omega (GCN) are **not checked here**; Omega's `@0x228`/`@0x260` clamp modifiers are the lead and need that title's own census, the RSX bit says nothing about their encoding.

Reproduce: state `scripts/emu-hd-timetrial-state.sh <lane> 6 0 0 <name>`, `cross` then `rpcs3-drive.py restart`, `HOOK_TGT=1920000 HOOK_NO_HEADS=1 HOOK_FP_LEN=0x800 scripts/hd-draw-dump.py`, textures with `scripts/hd-rsx-read.py` and `scripts/dxt5-decode.py`, vertices with `scripts/hd-draw-vertices.py` (layout `s16x3` position at `raw/128 + c467`, `CMP` normal, `u8x4` tangent, `f16x2` uv0 and uv1). Ours: `git revert --no-commit 8dafabc54`, build, `OAG_UNSATURATED_SUN_OFF=1` for the clamped picture. Bit 24 read against RPCS3's decompiler (above); nouveau's `nv40_fragprog.h` not read.

**2048 / Omega: not determined.** Omega's lightmapped Moa permutation (`03_moa_therma/Materials/Diffuse_Normal_Specular_1`, `gcn_dump --at 0x4124`)
carries two `clamp` output modifiers in its lighting chain (`@0x228`, `@0x260`) and no `v_max_f32`; which instruction is the sun's `N.L` and whether
either clamp is on it was not traced. 2048's GXP was not read. The reading is therefore **checked, applies, not wired** for both.

### The window with a specular map: `pb_glass_2nduv_reflect_specular1_glow` (confidence 85)

The tower behind the same start line is the disc's one slot of this family (Metropia slot 146), and it was the
box's largest single error: ours R +18 G +20 B +22 over 84,670 px. Its vertex-lit block (`#5 @0x2c00`) is
`glass_2nduv_reflect_glow`'s ([hd-track-tone.md](../rendering/hd-track-tone.md), "Chenghou's background windows")
with two more instructions:

```text
rgb = fog(light * T.rgb + glow * (1 - G) + specular * S.rgb + (1 - T.a) * reflection) / 2
T = texture1_alpha_for_reflect (0xc29b64e4, unit 1)   wes_windows_d: beige wall, dark panes, alpha 1 on the wall
G = Texture2_alpha_for_glow (0x290a5adb, unit 0).a    wes_windows_d_strip at the second coordinate set: a few lit panes
S = TextureSpecular (0xe69a79f6, unit 2)              pb_wes_windows_d_s
glow = Glow_colour_strength2 (0xfc21467a)             (0.918, 0.921, 0.849)
```

The four names are preimages too, off Omega's GCN copy (`Texture2_alpha_for_glowSampler`,
`texture1_alpha_for_reflectSampler`, `TextureSpecularSampler`, `Glow_colour_strength2`); they say what each binding
is for. `Glow_colour_strength` (`0x98ce0669`, `glass_glow`) and `Glow_colour_strength1` (`0x652817c0`,
`glass_2nduvfor_glow`) land the same way. The family had no row in `window_glass`, so the generic reading bound the
white strip (entry 0) as the facade and added the specular map as a glow.

**Wired:** a `window_glass` row (reflective, with the glow pair), and the specular map bound second where the variant
has no atlas (`window_glass::specular_map`, the entry's `program[1]`), multiplying the specular in `shade.wesl`. The
map's gamma nibble was not read live: decoded like every other colour unit, **chosen, not measured**. Tests:
`hd_pad_ne_lit_path::a_windows_specular_map_tints_its_specular` and `hd_program_glow_ground_truth` (picture, mask, map
and glow colour of the slot).

**Measured:** slot 146 err 20.2 to 3.5 (bias R +2.8 G +3.1 B +3.5); with the row and no map 7.2 (the specular weighted
by the picture's alpha, 1 on the wall where the map is about a quarter), with the specular removed 4.4. Metropia box
`180,0 1740x480` 7.03 to 5.32, whole frame 3.54 to 2.84; from the start of this section 8.97 to 5.32 and 4.35 to 2.84,
and the compare list's hot region there (blocks of 6 or more, merged) 6.58 M to 2.36 M of impact. No other pair
moves (the family has one slot).

**What was left in that box** after both: the three gantry cards R +15 to +22 G +18 to +24 B +8 to +11 over about
115,000 px and the GO glyph R +32 G +29 B +15 (next section); `glass_2uv_rgb_reflect_glow` slot 31, the cream tower
right of frame, R -9.5 G -9.9 B -9.9 over 78,406 px (the section after).

**Omega: names checked, not wired.** Omega ships the material for Metropia (`data02`, `data05`) with the
names above; 2048's `dlc1.psarc` copy declares `texture1_alpha_for_reflect`, `Texture2_alpha_for_glow`,
`TextureSpecular` and `Glow_colour_strength2` in its GXP. **2048: ported** (2026-12-27), read off its own GXP program,
[2048-material-params.md](2048-material-params.md), "The reflective windows". Omega's combine is still unread.

### The gantry boards on Metropia: `cf_vex_billboard` compiled without `k` (confidence 90)

Metropia's two board slots (270, 281) and Chenghou Project's five resolve to block #3 `@0x1360` of their own copy of
`cf_vex_billboard`, an older compile than Vineta K's `@0x1b40` ("Not drawn, named", above): the same two taps, the
same `light = constantAmbientColour + sat(N.L) * sun`, and

```text
@0x17  MUL H2.xyz, H1, H5              ; picture * light
@0x19  MUL H4.xyz, H4, H2              ; glow.rgb * picture * light
@0x1c  MAD H1.xyz, H1, H4.wwww, H4     ; picture * glow.a + that
@0x1d  MOV H0.w, {1}
```

`out = picture * (glow.a + glow.rgb * light)` with no `k` (`0x21db4cba` is not declared, and nothing multiplies the
glow). Anulpha Pass's `cf_vex_billoard_glow` (sic, block #3 `@0x2230`, two slots) is the same program with the alpha
`glow.a`. It is the combine RPCS3 showed on Metropia's draws 96, 101 and 106
([hd-glow-mask.md](../rendering/hd-glow-mask.md), "The GO board"). `billboard_glass::classify` asked for `k` among the
declared parameters, and the generic pass does not flag this compile's last `MAD` (its addend is not its destination),
so all nine slots drew their card lit by the sun and nothing else: on Metropia the card read R +15 to +22, G +18 to
+24, bright enough for the bloom to close the `G` of the glyph. **Wired:** `k = 1` where the program declares none,
and the slot takes `ADD_SECOND` there. Tests: `billboard_glass::tests` and `hd_program_glow_ground_truth` (both board
slots carry the billboard entry).

**Measured:** the cards' masks err 14.6, 19.4 and 9.0 to 6.6, 4.7 and 5.6; the glyph's 25.1 to 5.1 (it reads `GO`);
Metropia box `180,0 1740x480` 5.32 to 4.19, whole frame 2.84 to 2.38. Anulpha Pass's side board (box `660,170
140x110`) 23.6 to 20.5 and its frame 2.66 to 2.63: the board is brighter, as the original's, and still shows the
placeholder where the original shows an advert. Chenghou's frame does not move (its boards are out of view).
**Three more preimages**, off Omega's GCN copies: `aspect_ratio_U` (`0xb17204e5`) and `aspect_ratio_V` (`0x287b555f`),
the glow tap's two scales, and `texture2overlaystrength` (`0x21db4cba`), the `k` above.

**2048 / Omega: checked, applies, not wired.** Both re-ship the material per circuit (Omega `data02` 6 entries,
`data05` 30; 2048 `dlc1.psarc` 4, `data.psarc` 3), and Omega keeps the split: its Metropia pixel programs declare
`aspect_ratio_U`, `aspect_ratio_V` and `constantAmbientColour` and no `texture2overlaystrength`, its Vineta K ones
declare all four (`gcn_dump --summary`). The combine was not read on either title, and their gantry boards are the
native `321Go_2048` ones ([start-gantry.md](../rendering/start-gantry.md), "Omega and 2048"), so which quads still
draw this material there is open.

### The window whose mask's red gates the reflection: `glass_2uv_rgb_reflect_glow` (confidence 85)

Thirteen slots, all on Metropia (the cream and green towers). Blocks #5 `@0x2f70` and the lightmapped `@0xaf10` are
`glass_2nduv_reflect_glow`'s with the gate moved: the mask is fetched two lanes wide (`TEX H5.xw`), the picture three
(`TEX H4.xyz`), and

```text
rgb = fog(light * T.rgb + glow * (1 - G.a) + (1 - G.r) * reflection) / 2
@0x28  MAD H3.xyz, -H5.wwww, {Glow_colour_strength2}, {Glow_colour_strength2}
@0x35  MAD H0.xyz, -H5.xxxx, H0, H0     ; H0 the tinted reflection
```

The family had no row in `window_glass`, so the mask drew as the facade with no glow and no sky: slot 31 R -9.5 G -9.9
B -9.9 over 78,406 px. **Wired:** a row with a fourth reflection gate (`Mode::ReflectiveByMask`, `tint.z` 3). The red
lane's gamma nibble was not read live: decoded like every colour lane read so far, **chosen, not measured**. Tests:
`hd_shadowed_track_redraw::the_rgb_window_reflects_the_sky_by_one_minus_its_masks_red` and
`hd_program_glow_ground_truth` (13 slots, picture and mask by sampler).

**Measured:** slot 31 err 11.6 to 1.9, slots 76 and 30 5.6 and 4.0 to 0.8 and 1.1; Metropia box 4.19 to 3.18, whole
frame 2.38 to 1.97. **From the start of these four readings: box `180,0 1740x480` 8.97 to 3.18 (impact 7.49 M to
2.66 M), whole frame 4.35 to 1.97 (raw mean grey 5.65 to 3.09), and the compare list's hot region there 6.58 M of
impact to pieces of 0.70 M and under.** Every other HD pair but Anulpha Pass (2.86 to 2.63) is unmoved or moves 0.01.
`glass_2uv_rgb_reflect_normal_glow` (four slots: Metropia 2, Vineta K, Amphiseum) declares a normal map as well and is
not read.

**What is left in Metropia's box:** the cards' glyph pulse and the side cards' advert state (the largest hot region,
61,200 px, 0.70 M); `dn_diffuse_specular` slot 78 (`j_concrete_wall2`) R +10 G +10 B +18 over 22,648 px; `pb_window`
slot 450 R -17 G -10 B -2; `glass_reflect_normal` slot 80 (`ad_blue2`) R +15 G +16 B +34 over 9,300 px; the neon
sign's halo (`cf_constantcolourglow` slot 275) +5 to +7. None is read.

**2048 / Omega: checked, applies, not wired.** Omega ships `GLASS_2UV_RGB_REFLECT_GLOW` for Metropia (`data02`,
`data05`); 2048's `dlc1.psarc` ships it too. Programs not read, no row in the `psp2` loader.

## The two-lane normal map: Moa Therma's floor and garages (2026-11-11, `hd-worst-pairs`)

**Report:** the floor and the left wall of `hd-moa-therma` (compare box `0,540 840x540`, err 7.46 on this method's
whole box, 12.1 over its hot blocks): ours washed and flat where the original's panels are dark with hard seams.
**Method:** the family ablation of the section above puts 99.7 % of the box on `diffuse_normal_specular`, and the
per-slot one on two slots: 323 (`ds_garage_c`, the garage bays, 170,801 px, R +8.7 G +7.6 B +5.8) and 233
(`ds_pit_cs`, the floor panels, 230,240 px, +3.2). On the bays the error is contrast, not level: where the original
is under 40 it reads 27 and ours 46, where it is over 80 the two agree.

**The program (confidence 90, block #7 `@0x9960` and its vertex block `@0x9780`).** Moa's compile fetches its `_n`
file two lanes wide and rebuilds the third component, into the frame the hulls use:

```text
@0x00  TEX R0.yw, f[TC4] unit1                              ; green and alpha only
@0x01  MAD R3.zw, R0.wywy, {2, -1}.xxxx, {2, -1}.yyyy       ; x = 2a - 1, y = 2g - 1
@0x05..0x0d  1 - x^2 - y^2, RSQ                             ; z = sqrt(1 - x^2 - y^2)
@0x07  MUL R0.xyz, R3.wwww, f[TC0]                          ; y * B
@0x0a  MAD R1.xyz, f[TC3], R3.zzzz, R0                      ; + x * T
@0x10  DIV R0.xyz, f[TC2], R3.zzzz                          ; + z * N0, then normalised
vertex: T = 2 * tangent.xyz - 1, B = cross(N0, T) * tangent.w (raw), N0 = normal
```

The normalised `N` feeds the sun's `N.L` and the specular's `N.H`. The four original circuits' compile of the same
family reads three lanes (`Program::samples_as_normal`), which `hull_normal` already bound; the two-lane fetch failed
that test, so 63 Moa slots (`diffuse_normal_specular` 38, `dc_diffusenormalspecular` 25) drew with the vertex normal.
`ds_garage_n` is a whole bay baked into one map (12 % of its texels have `z` under 0.7), so the flat normal was wrong
by the bay's own relief.

**Census** (`hd_material_probe_dump`, column `normal_units`): 130 slots on the disc decode a two-lane normal, 768 a
three-lane one. Opaque and on unit 1 with no second normal map, the ones the reading takes: Moa Therma 63, Amphiseum
14 (`dc_windowstest`, `windowsnormaldiffusespecular`), Modesto Heights 14 (the same and `_nonemissive_customr`),
Metropia 9 and Ubermall 1 (`pb_window`). Every one of their resolved blocks was checked for the same four steps (the
two-lane fetch, the `2x - 1` on alpha then green, the `RSQ`, the `DIV` of an interpolator by it). The sea planes
(`reflectplane_dc_seawater`, `water`) decode two maps and are left out; the blended and unit-0 ones (`dc_windows_a`,
`glassalpha`, `mt_tunnelrefraction`) are other programs.

**Wired:** `Program::samples_as_packed_normal`, and `hull_normal` unpacks such a map once at load into the three-lane
picture `shade.wesl` already reads (`x` from the alpha, `y` from the green, `z` rebuilt per texel, where the program
rebuilds it after the filter: the two agree at a texel centre). The loader report counts them. Tests:
`fragment::tests` (the fetch shape), `hull_normal::tests` (the unpacking) and
`hd_sky_reflection_ground_truth::moas_window_glass_is_tagged_to_read_the_sky` (63 maps unpacked, the garage's bound
third, its chunks carrying the tangent).

**Measured** (sigma-7 mean absolute RGB, ours re-rendered from the pair's flags):

| What | Before | After |
| --- | ---: | ---: |
| Moa Therma box `0,540 840x540` | 7.46 (impact 3.39 M) | 1.47 (0.67 M) |
| its hot blocks, as the compare list counts them | 219,600 px, err 12.1, 2.65 M | none over 0.26 M |
| slot 323, the garage bays | 10.8, R +8.7 G +7.6 B +5.8 | 2.0, R -0.3 G -0.4 B -0.7 |
| slot 233, the floor panels | 6.3 | 1.2 |
| box `1020,720 660x360` (the list's second Moa region) | 6.21 | 1.31 |
| whole frame (raw mean grey) | 3.96 (6.85) | 1.92 (4.44) |

Every other HD pair is unmoved (Metropia's raw mean grey 3.09 to 3.10): their two-lane slots are window panes away
from the start line.

**Open.** The block multiplies the sun by the **unsaturated** `N.L` (`DP3 R1.w` with no `_SAT`, then `MUL H0.w, H6,
R1` against the atlas's alpha), where ours clamps at zero. With the map bound, the unsaturated form on every bumped
lightmapped slot reads 1.60 on the box against 1.47 and moves the whole frame 1.92 to 2.18, so it is not wired:
which programs leave it unsaturated was read per block ("The sun's N.L", above): Moa's own block is one of them, and wiring them still reads worse.

**2048 / Omega: checked, differs.** Omega's `03_moa_therma/Materials/Diffuse_Normal_Specular_1` fetches its normal
map three lanes wide (`image_sample ... dmask:0x7`, `gcn_dump --at 0x4124`): the `.gnf` maps are re-cooked, and the
`psp2` loader already binds them (`omega_normal_map_ground_truth`). 2048's GXP operands are unread and a Vita build
binds no normal map at all, so its packing is not checkable.

## Two surfaces the maintainer saw wrong: Modesto Heights reversed's banner band and Metropia's lattice floor (2026-11-12, `hd-modesto-textures`)

**Report (from play):** Modesto Heights reversed at `[741.7, 61.9, -120.9]` (tick 1020, spline 14.71) and Metropia
at `[-311.2, 101.1, -13.8]` (tick 900, spline 8.28) probably show wrong textures, Metropia's on the floor. **Claim:** the two
surfaces are named (slot, material, pictures) and each is measured against the original on a pair. **Came out true for
both; neither is a fidelity match. Metropia needs no new reverse-engineering step; Modesto needs the distortion and overlay
values pinned (below).**

**Method.** The original: `scripts/rpcs3-drive.py place --pose X,Y,Z --speed S --settle T --camera-shots 3` on the EU
disc (Racebox, Feisar concept hull because this profile's save has Assegai padlocked; the track is read off `TTY.log`'s
`Loading World` line, not the press count: reverse is `down` on Track Select's `CIRCUIT DIRECTION` row after the circuit's
`right`s). World coordinates are ours unchanged (`rpcs3-capture.md`, "Teleporting the craft in HD"). Ours: the `place`
`render_with` line (the settled pose and `--ticks 30`), then `OAG_TINT_MATERIALS=1` for hue to slot ordinal,
`OAG_SKIP_SLOT=<n>` to confirm by watching the surface vanish, `hd_material_probe_dump` for the slot's material and
pictures, `scripts/ps3-microcode.py fp-file` for the program. Frames are 1760x990 (original, trimmed) against 1440x816
(ours), so boxes are fractions of the frame. **Pairs** (reference frames, not committed, `data/reference/hd-capture/`):
`metropia-lattice/` (`theirs.png` and `theirs.json` with the pushbuffer camera, `ours.png` from that camera, `ours-slot510-skipped.png`)
and `modesto-reversed-banner/` (`theirs.png` boot 1, `theirs-boot3.png`, `ours.png`, `ours-slot550-skipped.png`, `theirs.json`).

```sh
# the original (one boot each; add `--oag-game target/release/oag-game --out DIR` as in rpcs3-capture.md)
rpcs3-drive.py --image data/images/hdfury-ps3-eu-dec.iso place --track 'Data\Environments\Modesto_Heights\track_reversed.vex' \
  --nav "Main Menu=right" --nav "Track Creation=right,right,right,right,right,right,right,right,right,right,down" \
  --speed 0 --settle 8 --camera-shots 3 --camera-gap 3 --pose=741.7,61.9,-120.9
rpcs3-drive.py --image data/images/hdfury-ps3-eu-dec.iso place --track 'Data\Environments\02_Track\track.vex' \
  --nav "Main Menu=right" --nav "Track Creation=right,right,right,right" \
  --speed 28 --settle 3 --camera-shots 3 --camera-gap 3 --pose=-311.2,101.1,-13.8 --pose=-311.2,101.1,-13.8
# ours, from the settled pose each `NN.json` records (--ticks 30), and the confirmation by removal
oag-game --race --track 'Data\Environments\Modesto_Heights\track_reversed.vex' --team feisar_c1 --variant concept1 \
  --pose=729.72,58.95,-119.54 --ticks 30 --screenshot ours.png <image>
OAG_SKIP_SLOT=550 oag-game <the same line> --screenshot ours-slot550-skipped.png
oag-game --race --track 'Data\Environments\02_Track\track.vex' --team feisar_c1 --variant concept1 --pose=-354.28,110.69,-53.17 \
  --camera-pose=-359.527,114.760,-57.758,-0.75248,0.04911,-0.65678,0.01272,0.99811,0.06007 --camera-fov 60.48 --ticks 30 --screenshot ours.png <image>
OAG_SKIP_SLOT=510 oag-game <the same line> --screenshot ours-slot510-skipped.png
```

The `Track Creation` presses are the carousel index (Metropia 4, Modesto Heights 10) and, for the reversed circuit, a `down` for
`CIRCUIT DIRECTION`; the race's track name is read back from `TTY.log`. A cold RPCS3 boot on a loaded machine needs
`OAG_EMU_STALL=1200` and `emu-run.py --silence 1200`. Two RPCS3 boots at each spot (a third Modesto boot, speed 40, flew 225 units on during its
three pushbuffer reads and is not used).

### Metropia: the lattice floor is an opaque black sheet (slot 510)

- **Surface.** Slot **510**, `mesh_colour_constant.rcsmaterial`, picture `hd_textures/dds2/ds_mesh_n.gtf` (DXT5, 512x256, a
  normal map), lightmap `lmaps/ile_mesh_combine6-lmap.gtf`, constant `0x02ab9f07` = `(0, 0, 0)`, list **blended**. Tint
  decodes the black pixels on both sides of the central beam to hue 0.197, slots 133 or 510; `OAG_SKIP_SLOT=510` removes the
  black and shows the city below, `=133` changes nothing.
- **What the original draws there.** A hex wire lattice (grey wires, lit) with the city and its lights seen through the holes.
- **Number** (frame fractions, `floor-left` x .04-.22 y .58-.76, `floor-right` x .70-.88 y .52-.69, mean grey 0-255 /
  pixels under grey 12): original boot 1 **102.6 / 7 %** and **81.3 / 2 %**, boot 2 **103.2 / 7 %** and **82.0 / 2 %**
  (second placement **103.5 / 82.4**); ours **1.5 / 98 %** and **17.9 / 80 %**; ours with slot 510 skipped 87.6 / 4 % and
  63.1 / 21 %. Whole lower 65 % of the frame, pixels under grey 12: original **2.8 %** (three frames), ours **41.2 %**,
  ours skipped 5.2 %. With the original's own camera (boot 2, `--camera-pose`): ours 31.9 % black, skipped 3.9 %, original 2.8 %.
- **Cause, confidence 75.** The block ours resolves (`0x5c80`, lit lightmap variant) writes **`MOV H0.w, R0`** (`@0x3e`):
  the output alpha is the unit-0 texel's alpha, and the reflection term is multiplied by it too (`MUL H0.xyz, R0.www, H0`,
  `@0x48`). `ds_mesh_n`'s alpha is a binary mask (decoded: 78 % of texels under 32, 22 % over 224), i.e. the wires.
  `mesh_colour_constant` is in `skin::DIFFUSE_PARAMETER` (the picture becomes the black constant) and **not** in
  `skin::ALPHA_DIFFUSE`, so the picture carries no alpha, the blend sees coverage 1 and the sheet paints solid black. The
  fix shape is `("mesh_colour_constant", 0x02ab_9f07, AlphaUse::Gate)`, which keeps the map's alpha as the texel's own;
  whether the lit specular term (`H4`) also reads the lightmap through that alpha is part of the wiring, not read here.
  Not tried (no renderer change in this lane), so the 75 is the program read plus the alpha census, not a before and after.
- **Wired (`hd-metropia-lattice`, 2026-11-12): the pair closes, cause now confidence 90.** The row is
  `("mesh_colour_constant", 0x02ab_9f07, NORMAL_SAMPLER, AlphaUse::Gate)` in `skin::ALPHA_DIFFUSE`. One correction to the
  fix shape above: the family names its map under sampler **`0xd9d6922d` (`Normal`)**, not `Texture1` (`0x3bdc0403`), the
  hash the table's two older rows read, so the table gained a sampler column (a first build with only the row was
  byte-identical to before: `alpha_diffuse` found no map). The blend then reads the map's alpha as coverage with no other
  change. Same ship, track and camera as the pair (`oag-game ... --pose=-354.28,110.69,-53.17 --camera-pose=... --camera-fov
  60.48 --ticks 30`); all numbers below are mean grey / share of pixels under grey 12, measured on the pair's stored frames
  with the same script for every column:

  | box (frame fractions) | original | ours before | ours after | ours slot 510 skipped |
  | --- | --- | --- | --- | --- |
  | x .04-.22, y .58-.76 | 100.0 / 7 % | 88.5 / 28 % | 94.1 / 13 % | 95.4 / 10 % |
  | x .70-.88, y .52-.69 | 78.6 / 2 % | 80.2 / 7 % | 80.7 / 5 % | 80.8 / 5 % |
  | x .04-.22, y .78-.96 | 104.3 / 2 % | 19.7 / 77 % | 80.7 / 10 % | 96.2 / 3 % |
  | x .70-.88, y .78-.96 | 72.4 / 8 % | 23.8 / 78 % | 73.0 / 18 % | 86.7 / 7 % |
  | lower 65 % under grey 12 | 3.2 % | 37.1 % | 7.7 % | 4.4 % |

  **The "ours 1.5 and 17.9" above does not reproduce from the stored `ours.png`** with the boxes as written (the first two
  rows give 88.5 and 80.2: those boxes fall on the rail wall and kerb, where the floor is not). The lattice sits lower in the
  frame, so the last two rows are the boxes that see it; the original reads 100.0 and 78.6 in the first two, a little under
  the 102.6 and 81.3 written above (boot 1 against the stored `theirs.png`). Read off the picture, the city, the lit towers
  and the lights now show through the holes as in the original. **What was left:** the wires were darker than the original's
  grey (left box 94 against 100, 13 % under grey 12 against 7 %). Read and closed below: `H4` is the light, not a
  specular, and ours lacked the sky reflection (the guess here that ours drew a reflection was wrong).
  Test: `hd_lightmapped_albedo_ground_truth::metropias_lattice_floor_keeps_its_maps_alpha_over_its_constant` (red before:
  "slot 508 binds constant diffuse 02ab9f07"; green after).
- **The wires' brightness: `H4` is the light, not a specular, and the wire is the sky (`hd-metropia-h4`, 2026-11-12;
  formula confidence 88).** Block #7 (`@0x5c80`, `ps3-microcode.py fp-file mesh_colour_constant.rcsmaterial 7`, the
  material out of `DATA02.PSARC` `/data/environments/02_track/materials/`). Units: 0 `Normal` (`0xd9d6922d`, `ds_mesh_n`,
  at `TC4.xy`), 1 `lightmap` (`0x37b5db58`, at `TC4.zw`), 2 `paraboloidReflectionTex` (`0x9edd3243`, engine-bound).
  Per instruction:

  ```text
  N     = normalize(TBN (2 n.rgb - 1))                       @0x00..@0x0c, @0x13
  sun   = lm.a * sat(N.L) * 0x2dba643d                       @0x14 DP3_SAT, @0x17, @0x34
  H4    = lm.rgb ^ 0x002c73e8 * 0x8670f0be + sun             @0x12..@0x3b (LG2/MUL/EX2), @0x3c
  env   = paraboloid(reflect(-V, N))                         @0x1c..@0x38 TEX unit2
  refl  = lerp(env * T.rgb, luma(env) * T.rgb, T.w)          @0x39, @0x3f, @0x42, @0x44 (T = 0x7480de6d)
  alpha = n.a                                                @0x3e MOV H0.w, R0
  rgb   = fog(H4 * C + n.a * refl) / 2                       @0x48 MUL R0.w, @0x49 MAD [C = 0x02ab9f07], @0x4b
  ```

  So **`H4` is the whole light sum (baked atlas plus the sun), and it multiplies the constant `C`, which is
  `(0, 0, 0)` on Metropia: it contributes nothing.** There is no specular term in this block, and no specular-map
  weight like `dn_diffuse_specular_emiss`'s (no specular parameter or sampler is declared). The lightmap does **not**
  enter through the normal map's alpha: `R0.w` (the unit-0 texel's alpha, which no later instruction overwrites:
  `R0.x`, `.z` and `.xy` are rewritten, `.w` never) gates only the reflection, and is also the output alpha. N.L is
  clamped (the decoder prints `DP3_SAT` at `@0x14`), which is moot under a black `C`. **The wire is `n.a` times the tinted sky reflection, and nothing else before fog.**
- **The same program as `ds_booth_glass`.** Sebenco Climb's `ds_booth_glass` block #7 (`@0x5ca0`) computes the same
  sum: the same normal decode, atlas power and scale, sun, dual-paraboloid address (`-V.x > R.x` select, `0.25`/`0.5`
  offsets), luma `{0.300049, 0.589844, 0.109985}`, `0x7480de6d` lerp, `R0.w` gate and `MAD /2` fog, scheduled
  differently (a line diff of the two listings differs in register allocation and order only). Three differences: the
  constant hash (`0x7611a2d8` there), the map's sampler (`Texture1` there) and the output alpha (`0` there, `n.a`
  here). `mesh::rcs::window_glass` already draws the booth's reflection as `Mode::Gated` (`tint` `[1, 0, 2]`), so this
  family is a second call site of a measured reading.
- **Ours against the original, before this lane:** ours drew `fog(light * C)` with alpha `n.a` and **no reflection**
  (`mesh_colour_constant` was in no `window_glass` row), so a wire was `0 * light`, black, plus whatever generic
  specular the authored path adds (the before frame's wires are black, so that term is near zero on the pair; not
  measured apart). **The differing term is `n.a * refl`, missing.** It is the darker-than-the-original's-grey wire.
- **Wired: one `window_glass::FAMILIES` row,** `mesh_colour_constant`, `weight: None`, `Mode::Gated`, no picture, glow
  or specular, the booth's row with the family's name. Same pair, camera and boxes as the table above, re-rendered from
  the branch before and after (the before frame reproduces the table's "ours after" column exactly):

  | box (frame fractions) | original | before | after | slot 510 skipped |
  | --- | --- | --- | --- | --- |
  | x .04-.22, y .58-.76 | 100.0 / 7 % | 94.1 / 13 % | 97.0 / 7 % | 95.4 / 10 % |
  | x .70-.88, y .52-.69 | 78.6 / 2 % | 80.7 / 5 % | 81.8 / 3 % | 80.8 / 5 % |
  | x .04-.22, y .78-.96 | 104.3 / 2 % | 80.7 / 10 % | 92.3 / 2 % | 96.2 / 3 % |
  | x .70-.88, y .78-.96 | 72.4 / 8 % | 73.0 / 18 % | 86.8 / 5 % | 86.7 / 7 % |
  | lower 65 % under grey 12 | 3.2 % | 7.7 % | 2.8 % | 4.3 % |

  Grey is the mean of R, G and B; the share is of pixels under 12. Every under-12 share now meets or beats the
  original's. The fourth box's mean rises past the original's (86.8 against 72.4): the two frames do not hold the same
  content there (the original's craft and speed readout cover part of it; ours, rendered from the pushbuffer camera,
  does not show the craft), and the before value's match was black wires over a brighter city. **Open:** that box now reads
  86.8 against the original's 72.4 (73.0 before); the likely cause is the reflection angle, since ours reflects about
  the unperturbed vertex normal where the program reflects about the normal-mapped `N`, so the wires there sample a
  brighter part of the sky than the original's do. Read off the frames, the wires go from black to the original's brownish grey.
  Confidence 88: a static read whose instruction listing agrees with a second family already drawn and measured
  through the same reading, and the pair's black shares close. It is short of the 90s because `env_gain`/`env_desat`
  (the `0x7480de6d` tint, engine-supplied) and the normal map's perturbation of `N` (not drawn: a track vertex carries
  no tangent frame here) are shared approximations, not re-measured on this surface. Test:
  `hd_sky_reflection_ground_truth::metropias_lattice_reflects_the_sky_through_its_normal_maps_alpha` (red before:
  "slot 508 carries no glow-table entry"; green after).
- **Other circuits (census, `psarc.py list` over the seven `DATA0n.PSARC`).** `mesh_colour_constant.rcsmaterial` exists
  only under `02_track/materials/` and `02_track/materials_dlc/`: the one circuit, so a wired `ALPHA_DIFFUSE` entry moves
  Metropia's slots and no other circuit's.
- **Omega / 2048: checked, applies, not wired.** Omega's `data02.psarc` ships `Data/environments/02_metropia/Materials/
  Mesh_Colour_Constant{,_1,_2}.rcsmaterial` (and `Materials_DLC/`), and 2048's `dlc1.psarc` ships
  `DLC1/environments/Metropia/materials/mesh_colour_constant.rcsmaterial`: the same family, so the same lattice is authored
  there. Their programs are PS4 GNM and Vita GXP, which `ps3-microcode.py` does not read, and ours was not rendered on either
  title at the spot (the existing 2048 Metropia pair is a grid frame with no lattice in view; Omega's shadPS4 race shots are not
  a reference). Whether their reading draws the lattice is open. **Not covered by the HD row:** the Vita and PS4 builds go through
  `mesh::rcs::psp2`, which has no `mesh_colour_constant` reading (the family draws as the generic path there), so
  `skin::ALPHA_DIFFUSE` does not reach them; the same fix there is a `psp2` family module like `alpha_product.rs`, after the
  program's alpha use is read from the GXP and GCN compiles. Checked, applies, not wired (named in the
  `omega-and-2048-draw-normal-maps-as-colour` thread). **The gated sky reflection (`hd-metropia-h4`) does not reach them either**: `window_glass` runs from
  `rcs::setup`'s `material_setup`, which `psp2` never calls, and `psp2` binds no sky probe. Checked, applies, not wired:
  a `psp2` reading would need both the coverage and the reflection, after the GXP and GCN programs are read.

### Modesto Heights: the banner band is drawn white (slot 550 reversed, 551 forward)

- **Surface.** Reversed slot **550**, `materials_reversed/uvdistortion_diff_vertexcolplusoverlay.rcsmaterial`, pictures
  `and_ossego.gtf` (unit 2, DXT1, the Ossego logo on white), `and_tunnelscreens_small.gtf` (unit 1, a dark grille with
  alpha) and `and_line_rgb_clouds_alpha.gtf` (unit 0, a cloud map whose alpha distorts its own UVs); four draws of 476 to
  1,800 triangles tiled 29 to 143 times along the band (centres `(531, 45, -79)`, `(509, 40, -10)`, `(302, 19, 102)`,
  `(284, 17, 165)`). Found by skipping slot groups until the band left the frame (group 6 of 16, then one slot);
  `OAG_SKIP_SLOT=550` removes the white band and nothing else. Forward `track.vex` carries the same family as slot **551**
  with the same pictures from `materials/`: **not a reversed-only fault**, nor one of the 8 chunk-less nodes (forward has the
  same 8 and the same 21 unresolved materials, `396 of 404` against `326 of 334`). The family is 8 slots per direction on
  Modesto (96 `...plusoverlaybloom`; 464, 467, 472, 486, 527, 539 `uvdistortion_diff_vertexcol`; 550/551), and the census over
  the seven archives finds `uvdistortion_*` only in `modesto_heights` (3 files per direction) and `amphiseum`
  (`...plusoverlay`, one per direction: not measured here, the same reading would move it).
- **What the original draws.** The band dark navy with a teal screen pattern; in ours it is white with blue logos.
- **Number** (top band of the frame, y .03-.32 and x .15-.85): pixels over grey 200 and blue-white pixels (b over r by 25,
  grey over 150): original boot 1 **0.1 % / 0.0 %**, boot 3 (pose 731.4, 56.9, -112.7) **0.3 % / 0.5 %**; ours **8.5 % / 5.2 %**;
  ours with slot 550 skipped **0.3 % / 0.9 %**. Mean grey 70.4 and 64.6 against ours 81.7 (61.4 skipped). Within a
  matched pose, not a matched camera (both camera reads were null on this stationary craft).
- **Cause, confidence 85 (was 70; the before and after below closed it).** Block `0x2ad0` (read with
  `ps3-microcode.py fp-file`; its vertex block `@0x2880` with `vp-file`): the output is
  `VertexColour1 x tunnelscreens.rgb x light + over` with, per instruction (`t` the engine clock `906b67ba`, `uv` the diffuse
  pair `v[2].xy`, `D`, `A`, `S`, `B`, `R` the record's parameters):

  ```text
  warp = clouds(uv).a                                       @0x12 TEX R0.w, unit0
  c    = clouds((uv + A t + D warp) S)                      @0x09, @0x13, @0x16, @0x19
  a    = VertexColour1 x teal x c x tunnelscreens.a         @0x1a, @0x1d, @0x1f
  b    = ossego((uv + B t) R)                               @0x0b, @0x0e, @0x24
  over = 2ab (a < 0.5), 1 - 2(1-a)(1-b) (else)              @0x20 SLT, @0x22..@0x29 [NE]
  ```

  The white Ossego picture enters only through the overlay, so the frame stays dark. The parameters' roles, which this page
  had partly wrong: `c0594d0e` (`A`) is **unit 0's scroll rate** and `2bdce348` (`S`) its coordinate scale, `d0989794` (`D`)
  the distortion amount (times the cloud map's own alpha, tapped at the undistorted pair), while `fe619466` (`B`) and
  `96e30da5` (`R`) are the **Ossego's** scroll rate and scale, not unit 0's; `VertexColour1` multiplies the teal too. Ours had
  bound `and_ossego` as the diffuse picture (`roles no_ambient|add_second`) and added the second one on top, white where the
  logo's ground is.
- **Values read, from the model's own material record (`hd_material_probe_dump`, confidence 95 for the numbers, 85 for the
  roles above).** Slot 550 (reversed) and 551 (forward): `D = 0.14348`, `A = 7.174`, `S = -0.05`, `B = 1`, `R = -0.25`,
  `teal = (0.1438845, 0.52450675, 0.80834)`. Slot 96 (`...plusoverlaybloom`, `and_tunnelscreens`, `mr_blueglass_a`,
  `and_ossego_alpha`): `D = 0.79324`, `A = 1.0936`, `S = 3.3002`, `B = 1`, `R = -0.9145`, `teal = (0.892, 0.950338, 1)`.
  Nothing is typed: `mesh::rcs::uv_overlay` reads them, with the three sampler hashes `030fd39b` (clouds, unit 0), `515e298e`
  (the grille, unit 1) and `fb3f2dac` (the logo, unit 2).
- **Wired (2026-11-12, `hd-modesto-banner`).** `mesh::rcs::uv_overlay` binds the grille as the albedo (lit as every
  `VertexColour1`-factor surface is), the clouds second and the logo third, writes the two values entries (mode 13,
  `PROGRAM_UV_OVERLAY`) and clears the generic additive second texture; `shade.wesl` adds `over` after the light and before
  the fog through `mag_glow`. Matched by the material's name prefix (`uvdistortion_diff_vertexcolplusoverlay`) and its program's shape (exactly the three samplers and an `SLT`): the
  `uvdistortion_diff_vertexcol` family has no logo unit and takes its own mode ("The vertex-colour UV distortion", which
  corrects the slot list's 538 to 539). Tests: `hd_uv_overlay_ground_truth` (slots 550 and 551 bind the grille, clouds and logo and carry
  these values; red when the binding is dropped, as on main) and `hd_uv_overlay_lit_path` (the shader's `2ab` and screen
  branches; red without the `mag_glow` term).
- **After (same boxes, y .03-.32 x .15-.85, over grey 200 / blue-white).** Ours at the matched pose `729.72,58.95,-119.54`:
  **0.26 % / 0.78 %** (was 8.5 % / 5.2 %; original 0.1 % / 0.0 % and 0.3 % / 0.5 %). At boot 3's pose `731.4,56.9,-112.7`:
  0.25 % / 0.65 %; at the reported spot `741.7,61.9,-120.9`: 0.27 % / 0.81 %. Mean grey 59.6, 60.3, 56.9 against the
  original's 70.4 and 64.6 (ours 81.7 before, 61.4 with the slot skipped): the band is now dark where the original's is, a
  little darker than it. Read as pictures: the grille with a dark-teal mottle, the original's teal blocks brighter and larger.
  The forward circuit's slot 551 draws the same dark grille (skipping it removes it).
- **Open: the units' gamma nibbles.** The three colour taps are decoded like every colour tap on this path (**chosen, not
  measured**, the choice `nr_twinblend` and `dc_hologramwithstatic` make). Reading them raw instead lifts the band's mean grey
  by about 2 and changes nothing else measurable; only a live `SET_TEXTURE_ADDRESS` read on this draw decides it. The bloom
  copy also writes the logo's alpha as its output alpha (`@0x26 MOV H0.w, H0`), which is not wired.
- **Omega / 2048: checked, applies, not wired.** Omega's `data02.psarc` ships `Data/environments/modesto_heights/materials/
  uvdistortion_diff_vertexcolplusoverlay.rcsmaterial` (and `_1`, `_2`, `...Bloom{,_1,_2}`, `uvdistortion_diff_vertexcol{,_1,_2}`;
  Amphiseum's `..._1`): the base file declares all three sampler hashes and all six parameter hashes (and `time`) ten times
  each, one per program variant, so the same inputs feed the same law; its programs are GNM and 2048's are GXP, neither read,
  and no render of ours exists on either title at the spot. 2048's `dlc2.psarc` ships only `...plusoverlaybloom` for Modesto
  (the slot-96 shape). Open.
- **Amphiseum: wired by the same reading, seen, not compared.** Its `...plusoverlay` (19,168 bytes, a different binary) resolves
  to block `@0x1720`, which is Modesto's block #3 instruction for instruction (`fp-file`: the same five parameter roles, `@0x24`
  logo tap, `@0x25` `SLT`, `@0x30` `2ab`), with `TC0 = v[3]` and the pair in `TC3.w`, `TC4` (`vp-file` `@0x1580`). Slots 355 and
  445 forward, 357 and 447 reversed (teal `(0, 1, 1)` and `(0.126, 0.148, 0.194)`, grilles `mar_cellular_lamps_blue` and
  `dc_gradient`, logos `feisar_square01` and `mr_line_rgb_clouds_alpha`). Rendered at `--pose=-524,46,-379` (inside the tower;
  a bare `--camera-pose` ring around the draw bounds' centre showed no pixel of either slot, possibly because the craft stayed at the start): before, the
  window panes carry big white Feisar logos on sky blue; after, a cyan cellular screen with no logo (the logo enters only
  through `2ab`, weighted by the grille's alpha), and the ceiling's dot lamps glow cyan instead of dark. Reading the three taps
  raw changes neither. No capture of the original at this spot exists, so whether the logos should be there is **unmeasured**.
  Elsewhere the table and the report differ only by the new entries (`emissive` 54 to 58 on Modesto, 23 to 27 on Amphiseum,
  both directions; the limit is 64) and the `uv_overlay_*` counters.

**Falsifier.** Had RPCS3 drawn an opaque dark floor on Metropia, or a white Ossego band on
Modesto, ours would have matched and the threads closed; the original draws neither. The 75 and 70 stay below 80 until a
wired build shows the pair closing: the check is the same boxes after the fix. **Modesto's closed (0.26 % against 0.1 to
0.3 %, "After" above); Metropia's is still open.**

## Omega's constant diffuse families: the Amphiseum's white stands and pad strips (2026-11-16, `omega-amph-crowd`)

**Report:** on the worst Omega pair (`omega/the-amphiseum`, whole-frame mean grey 56.0) ours drew the stands washed to white and the
track's pad strips as hard white bars; the original draws neither.

**Method.** `OAG_SKIP_SLOT` ranges, binary-searched on near-white pixels in two boxes of the 1920x1080 frame, named slot 199
(`metallic`, 5 submeshes) under the stands and slot 493 (`diffuse_spec_constant`, 1 submesh, a lightmap and nothing else) under
the strips. Neither material names a colour texture, so the loader left them unbound and the draw was white times light.

**Reading (confidence 85).** `gcn_dump` on the two `.rcsmaterial` files (Omega `data02`): every pixel program of `metallic` and of
Moa Therma's `dc_metallic` has the constant buffer `[constantAmbientColour, DiffuseColour, fogColour, fadeResCoeffs]` and no sampler
(45 instructions each); `diffuse_spec_constant`'s lightmapped program (`@0x9b24`) samples only `lightmapSampler` and ends
`v_mac_f32 v1, s41, v16` ... `v_mad_f32 v1, v7, v1, s4`: the `diffuse` constant times the light sum, plus the specular, then the fog. The same
combine HD's microcode has (`DIFFUSE_PARAMETER`, "Scenery that is a constant"), with the same parameter hashes (`0x512f8e65`,
`0x515e298e`) in Omega's records. **Wired:** `psp2::flat_constant::diffuse` binds that constant as a one-texel picture, encoded for
Omega's sRGB texels (`SceneStore::SrgbTexels.texel_encode`, the reason HD's rows are encoded). The `emissive` family (919 spectator
figures, 29 materials above are the diffuse ones) is `EmissiveColour` mixed with the fog: constant buffer `[EmissiveColour, fogColour,
fadeResCoeffs]`, no sampler, no light, the vertex's texcoord never interpolated (`@0x30e4`, 43 instructions). Drawn unlit in that colour
(`flat_constant::emissive_colour`), through the Zone colour path.

**Result (ours, same flags, before to after, mean absolute error 0-255 against `theirs.png`).** Box A, the stands band `0,150 1920x180`:
84.2 to 65.4. Box B, the strips `400,380 1100x150`: 46.7 to 34.7 (the brief's wider `0,380 1920x220`: 49.5 to 34.1). Whole frame mean grey 56.0
to 50.1, rmse 0.328 to 0.295. Other Omega pairs, same procedure: Talon's Junction 31.9 to 28.9 (same two families), Moa Therma
38.12 to 38.04 (`dc_metallic`), Modesto Heights, Sebenco Climb, Metropia, Sol 2, Vineta K, Anulpha Pass, Chenghou, Ubermall and Tech de Ra
pixel-identical (no unbound constant family of these in frame).

**Left.** (1) The 919 `emissive` figures are the front-row spectators and draw as flat grey silhouettes where the original shows coloured
people: their colour comes from something the material does not carry (unread, Ghidra); hiding them scores 63.2 on box A against 65.4 drawn,
so they are drawn, as the program says. (2) The upper stands stay lighter than the original's and the far crowd's cutouts read as white
speckle (`NR_crowd_bustle`, whose program shifts the sprite by a scrolled noise, "The crowd"; the
shift is wired on Omega, the speckle not re-judged). (3) The red banner under the HUD is the gantry board (pair caveat). (4) Moa Therma's
`dc_constantglow` and `dc_glowlightband`, Sebenco's `cf_constantcolourglow`: constant-only programs of the same shape (`dc_constantglow`
`[ColourConstant, fogColour, fadeResCoeffs]`), now routable through the `emissive` path, not wired because HD's glow strips there score worse
without the glow mask.

**Cross-title.** HD: **ported already** (`skin::DIFFUSE_PARAMETER` holds `metallic`, `dc_metallic`, `diffuse_spec_constant`; `hd/the-amphiseum` is
4.6 grey): Omega's loader lacked it. HD's `emissive` has a vertex-colour term (`f[TC1]`), Omega's does not: **checked, differs**. 2048: `diffuse_spec_constant` is **ported**
("2048's constant diffuse families" below: `dlc2.psarc` ships it; a first census read `data.psarc`, `dlc1`, `data1` and `data2`
only and found no file; `metallic` and `dc_metallic` were not rechecked in `dlc2`); `emissive` ships in two files (base, patch) and `cf_constantcolourglow` (wired since, "2048's signs without a picture"): **checked, applies, not wired** (the loader gate is `ps4`; the
2048 program is unread and its store is gamma-2, so the encode would differ).

## 2048's constant diffuse families: the white start-grid bars (2026-12-13)

**Report:** ours drew bright white lines across the grid of `talons-junction` and `amphiseum`; the originals draw dark surface
there. `OAG_ONLY_MATERIAL` named the draws and `OAG_SKIP_MATERIAL` removed them: `diffuse_spec_constant` on Talons Junction
(`dlc2.psarc`, materials 138 and 292) and `fc05_colour_lambert` on Amphiseum. Neither names a colour texture, so both were left
unbound and drew the white texel times light. They are not the start beam (`cf_startbeam_glow`): hiding that moves 2 pixels.

**Reading (confidence 85).** `python3 scripts/vita-usse.py disasm <dlc2.psarc>:<material path> <n>`, fragment programs 3, 12, 14
and 16 of `diffuse_spec_constant` and 14, 16 and 20 of `fc05_colour_lambert`. No program samples a colour texture. The lightmapped
ones end in `light * C`, `C` being the uniform `diffuse` (`0x515e298e`) or `ColourDiffuse` (`0x7819cc87`), `light` being
`lightmap.rgb * novaScaleBiasPower.x + novaScaleBiasPower.y + liveLighting0diffuse * max(0, N.L) * lightmap.a` (the shadowed
ones scale the live term), then the fog mix. `C` is used unsquared, so it is linear light in 2048's gamma-2 space.
`diffuse_spec_constant` adds `spec * liveLighting0specular * max(0, R.L)^spec_power` to that.

**The whole family, not just the two copies.** Each circuit ships its own file, so every `fc05_colour_lambert.rcsmaterial` and
`diffuse_spec_constant.rcsmaterial` in `data.psarc`, `dlc1`, `dlc2`, `data1` and `data2` was listed (29 files, four distinct program sets):
each declares the colour uniform in 9 fragment programs, and the only samplers beyond lightmap, occlusion and shadow are the Zone-mode
`zoneGrowing*` pair. The base game's Altima copy (programs 3 and 14) ends in the same `light * ColourDiffuse`.

**Wired:** `psp2::flat_constant::vita_diffuse` binds `C` as a one-texel picture holding `sqrt(C)`, which the scene's `decode` squares
back. **Not wired: the specular term** of `diffuse_spec_constant`; on the Talons bar pixels ours reads 10.6 grey against the
original's 17.9.

**Result (the 2048 pair set, same flags).** Mean grey `talons-junction` 15.75 to 10.85, `amphiseum` 22.64 to 20.79, `ubermall` 16.49 to
16.04, `sebenco-climb` 17.86 to 17.83, the other 23 pairs unchanged. Pixels ours draws 50 grey or more brighter than the original in
y 175 to 340 (hud and rival boxes and the hull below y 330 excluded), as a share of the frame's mean grey: Talons 3.97 to 0.35 (what is left
is the hull above y 330), Amphiseum 1.79 to 0.20. Unbound draws: amphiseum 223 to 89, Talons Junction 2 to 0, Ubermall 91 to 81,
Metropia 85 to 67, Anulpha Pass 10 to 0, Sebenco Climb 6 to 0; base circuits altima 19 to 3, arena 9 to 0, bridge 30 to 18,
cathedral 41 to 36, subway 25 to 6 (their `fc05_colour_lambert` accents now draw in their authored colour; no base-circuit frame with them in view was found).
On Ubermall the arch over the start gantry, black before, now draws the original's olive.
`the_2048_dlc_and_patch_circuits_bind_every_texture_they_name` pins the two circuits' pictures.

**Omega: checked, applies, not wired.** Its Talons Junction and Amphiseum `diffuse_spec_constant` were already bound (the section
above; neither circuit's model ships `fc05_colour_lambert`), and Omega's 2048 circuits (`data04`, `data05`) ship
`fc05_Colour_lambert`, which its loader still leaves unbound. Altima's copy (`data04`) has GCN pixel programs that declare `ColourDiffuse`
and sample at most the lightmap and shadow map (`gcn_dump --summary`; instructions unread).

## 2048's signs without a picture (2026-12-27, `2048-obvious`)

Metropia's red shop letters, its giant blue-white start sign and the ship lights around them drew cream. Their material names no
picture and no lightmap, only a colour, and ours left it unbound: the white texel under the scene's light.
`vita-usse.py disasm <package>:<file> <n>` of each family that names no picture and authors a colour, over the 26 circuits' models
(confidence 92, instruction words; every colour permutation of the unlit three is the same three instructions):

| File | Colour | Drawn on | `rgb`, before the fog |
| --- | --- | --- | --- |
| `fc01_colour_emissive` | `Colour` (`0x02ab9f07`) | Metropia, Moa Therma, Amphiseum, Unity Square | `C` |
| `cf_constantcolourglow` | `Constant1` | Vineta K | `C` (alpha 1) |
| `dc_constantglow` | `ColourConstant` | Ubermall | `C` |
| `fc05_simplecolouremissive` | `Constant1` | `cathedral`, `bridge`, `tower`, `mall`, Sol | `light * C + C` |
| `dc_metallic_noref` | `DiffuseColour` | Moa Therma | `light * C + SpecularColour * sunSpecular * max(0, R.L)^SpecularPower` |

`C` is used unsquared, as on `fc05_colour_lambert` above.

**Wired:** `psp2::flat_constant` binds `sqrt(C)` for all five and draws the first three unlit; `psp2::emissive_add` adds
`fc05_simplecolouremissive`'s second `C`. **Not wired:** `dc_metallic_noref`'s specular; `fc05_colour_phong` (Altima, 190 triangles)
and Tech De Ra's `temp_glass` name no picture either and were not read.

`psp2_window_glass_ground_truth::metropias_signs_draw_their_colour_unlit` pins the red letters.

**Omega: checked, applies, not wired.** Its 2048 circuits ship `fc05_SimpleColourEmissive` and `fc05_Colour_lambert`; the GCN programs
are unread. **HD: checked, differs:** its `cf_constantcolourglow` and `dc_constantglow` are drawn by `mesh::rcs::skin`'s own table.

## 2048's `sign_emissive_glow`: the gantry and hoarding quad reads its picture alone (2026-12-13)

**Confidence 90** (read off every variant's GXP on Chenghou Project; other circuits share the inputs).

Every 2048 circuit puts its `billboardN` quads on a per-circuit `sign_emissive_glow.rcsmaterial`
(ten files). Each fragment program that samples `Texture1` is, in full,

```text
pa0.xyz = texel.xyz * texel.xyz
pa0     = lerp(fogColour, pa0, fog)
pa0.w   = c15.y
```

It reads no vertex colour, no lightmap and no light, including the variants whose vertex programs
declare `NOVAColor` or `lightmapUV` (they emit only position, `Uv1` and fog). The one other
fragment program, block #10, samples `lightmap` alone and belongs to the `lightmapUV` vertex
program #9, a different permutation; which pass it serves is not read.

The meshes carry data the program ignores, and applying it drew the boards black:

| circuit | what the mesh carries | what ours drew |
| --- | --- | --- |
| Chenghou Project | `NOVAColor` (0, 0, 0) on the `billboard7`/`billboard8` quads | black gantry and side boards |
| Tech Tower, Cathedral | a near-black lightmap bound to the `billboard8` quad | black gantry board |
| Sol, Mall, Sol 2, Vineta K | baked colour or lightmap tint | dim or tinted card |

The loader draws these quads as their picture (`oag_mesh`, `vita_slots::is_vita_sign_glow`:
white colour, no scene light). Ground truth: `psp2_sign_glow_ground_truth`. Original: the Vita3K
`chenghou-project` pair shows the `3` board and the two teal side boards.

**Omega: ported.** Omega's GCN pixel programs for the material (Tower and Chenghou Project,
`gcn_dump`) sample `Texture1Sampler`, fog it and read no vertex colour or lightmap, although
vertex permutations declare `NOVAColor` and `lightmapUV`. The loader applies the rule on both
(`omegas_chenghou_quads_draw_their_picture_alone`). **Omega's Tower gantry is still black**: its
`billboard8` quad is on `shared/objectlibrary/materials/fc06_lambert_emissive.rcsmaterial`, not
`sign_emissive_glow`; its programs are read below.

## Omega's `fc06_lambert_emissive` adds its own picture (2026-12-25)

**Confidence 90** (every pixel program of all 31 copies in the package, read with `gcn_dump`).

Each program that samples `DiffuseMapSampler` outside the Zone pass ends
`texel * (light + 1)`, `light` being that permutation's ambient, sun or lightmap sum: the lit
ones as `v_mac_f32 vN, vX, vN` on the three texel registers, the ambient-only one as
`v_mad_f32` with `constantAmbientColour`. The emissive term is the picture itself, outside the
light, as on 2048 (`docs/formats/2048-material-params.md`, "The lit walls' own emissive").
The loader applied it on 2048 only (`emissive_add.rs`, `ps4`), so a quad whose lightmap is near
black drew black: Tech Tower's gantry board, the one case seen. The add now applies on both, to
every surface on the file. Ground truth: `omegas_tower_gantry_quad_adds_its_own_picture`.

Reproduce: `cargo run -p oag-rcs --example gcn_dump -- data/extracted/ps4/omega-eu-merged/data08.psarc
data/environments2048/shared/objectlibrary/materials/fc06_lambert_emissive.rcsmaterial --at 0x9e24`.

## The glass floor's reflection (2026-12-25, `talons-glass`)

This closes item 3 of the 2026-09-17 section and the "not drawn" probe of the 2026-10-07 one: the map is
`mesh::sky_paraboloid`, the circuit's sky.

**The term, read on every lit block that declares the probe** (`scripts/ps3-microcode.py fp-file`; Talon's blocks
`#5`, `#6`, `#7`, Tech de Ra's `#20`, Modesto Heights' `#14`, the Amphiseum's `#5` and `#7`; confidence 90):

```text
N = normalize(f[TC3])                         the vertex normal (paired vertex program: o[TC3] = v[1])
V = normalize(TC0.w, TC1.w, TC2.w)            eye - position
r = reflect(-V, N); u, v = env_probe_uv(r)    0.25 - r.z/4 (r.x <= 0) or 0.75 + r.z/4; 0.5 - r.y/2
R = probe(u, v) * iblScalePower.rgb; R = lerp(R, luma(probe) * iblScalePower.rgb, iblScalePower.w)
sum = light * (ramp + c) + ramp + grid.r + R * w * k
rgb = (fog(sum) + f[TC2].xyz) / 2             o[TC2].xyz is the literal 0;  alpha = grid.r
```

`w` is the material's `0x5e5b1937`, `1` on all nine instances. **`k` is `grid.r`** on `etched_glass_tech` and
`etched_glass` (`MUL H2.w, grid, w`) and **`1` on `etched_glass_amph`** (`MAD colour, R, w, colour`), in the
lightmapped block too. The sum has no clamp; only the fog factor saturates. The probe, the grid and the ramp are
sRGB-decoded (the 2026-10-07 draw read). `iblScalePower` on a race frame is `(1, 1, 1, 0)` (the same read), which
is what `probe_tint` gives a track chunk. The address is the hull's (`env_probe_uv`).

**Wired** (`mesh::rcs::glass_sheen::bias`, `shade.wesl`): the glow entry carries `w` in `tint.x`, the `k` choice
in `tint.y` (read off which instruction holds the weight, `grid_gates_reflection`, not off the material's name),
and `c` in `offset`. The shader samples the sky only on a glass chunk. Tests:
`hd_shadowed_track_redraw::the_glass_sheen_adds_the_sky_by_its_weight_and_the_grid` (no disc) and
`hd_track_surface_ground_truth::every_glass_sheen_slot_carries_its_c_and_reflection_weight`. Each goes red with the
term or the entry's weight removed.

**Measured against the original** (RPCS3 cold boot, Time Trial, Talon's Junction, Harimau, the craft teleported
to `76.9,-46,148` (floor A) and `327,-42,-158` (floor B), both glass pairs passing the pair script's parity
checks; `rpcs3-drive.py place`, then `capture --press none`, then `rpcs3-hd-pair.py --json`). Mean RGB of two
floor boxes, `(300,620)-(800,850)` and `(1300,650)-(1700,900)`:

| | original | ours before | ours after |
| --- | --- | --- | --- |
| A, left | (139, 157, 149) | (132, 145, 148) | (135, 148, 150) |
| A, right | (68, 96, 119) | (65, 91, 115) | (68, 94, 117) |
| B, left | (96, 122, 128) | (93, 117, 122) | (95, 120, 125) |
| B, right | (68, 94, 109) | (65, 88, 104) | (68, 90, 107) |

Whole-frame RMSE `0.095` to `0.093` (A) and `0.075` to `0.072` (B); the older pairs: Tech de Ra mean grey 4.01 to
3.86, Modesto Heights 3.93 to 3.85, the Talon's start pairs unchanged (the glass is a few hundred pixels there).
The change is small to the eye.

**The Amphiseum, the ungated case, does not improve** (same method, teleport `262,-47,121`): whole RMSE `0.12836`
to `0.12854`. The left lane gets closer (`(35,39,45)` to `(37,41,46)` against `(39,43,48)`), the right lanes were
already 1 to 4 levels brighter than the original and gain up to 1 more. So this frame confirms neither `k = 1` nor
its opposite; the reading rests on the instructions. Its large error is the open item below, seen bigger: under the
glass the original shows green ground and ours shows white-grey.

**Not done:** a Zone race draws the Zone glass program instead, whose own reflection is read above and still not
drawn (`det-zone-glass-reflection`). Frame cost: one more texture sample per glass fragment; not measured (the
machine was loaded).

**Other titles.**

- **2048: checked, applies, not wired.** `dlc2` ships `etched_glass.rcsmaterial` for Modesto Heights alone of the
  four circuits; its parameter tables carry the ramp, `c`, the weight and `paraboloidReflectionTex`. Its GXP
  programs were not decoded, so the term's form there is not read. 2048's Talon's Junction, Tech de Ra and The
  Amphiseum ship no material of that name (other glass materials).
- **Omega: checked, differs.** `Etched_Glass*.rcsmaterial` (Modesto Heights, Tech de Ra, The Amphiseum) carry the
  ramp, `c` and the weight, but declare `cubeReflectionTex` with `reflectiveBlurCoeffs` and no
  `paraboloidReflectionTex`: a blurred cube map, not this map. Its programs were not decoded.

## What shows through the glass floors (2026-12-25, `talons-glass`)

Under two HD glass floors ours drew white where the original draws the scenery: two causes, both a
two-picture material read by the generic path. Found with `OAG_SKIP_SLOT` on RPCS3 pairs at two
teleport poses, programs read with `scripts/ps3-microcode.py fp-file`.

### `clouds` (Talon's Junction, slots 398 and 437), confidence 90

```text
light = v + ambient + sat(N.sun) sunColour
spec  = sat(8 N.L) sat(N.H)^32 sunColour
rgb   = fog(C(uv1 + (t r, 0)) (light + spec k)) / 2
a     = M(uv2).r
```

`C` is `clouds_new.gtf` (`0xfd669142`, unit 1), `M` is `cloud mask.gtf` (`0x515e298e`, unit 0), `k`
is `0x05fec07d` (0.654, 0.774, 0.8 on slot 398; 0.619, 1, 1 on 437), `r` is `0x549310b8` (0.08).
`uv2` is the second half of attribute `0x1aefe524`, 0..1 across a plate, where `uv1` tiles. Ours
read the mask at `uv1`, did not scroll, left the specular white and unweighted, and added the
mask on top of the lit picture.

The mask is decoded from sRGB, confidence 90: a cold-boot RSX frame on Talon's Junction holds three
plate draws whose programs match `clouds` fragment block #3 (`rsx-fp-match-material.py`), and both
their texture units carry address word `0x60710101`, gamma nibble `0x7` (red, green, blue decoded
on fetch). The scroll's phase was not matched to the original.

### `wes_grassvariant` (The Amphiseum, slot 96), confidence 90

```text
rgb = fog(G(uv) (S(uv s) + c) light) / 2      plus sun specular
```

`G` is `pb_grass_01d.gtf` (`0x515e298e`, unit 0), `S` is `smoke.gtf` (`0x6bc21771`), `s` is
`0xe3cddfe2` (0.11), `c` is `0xc53c27ce` (0.554, 0.336, 0.218). Ours drew the smoke map as the
surface. Its specular stays the generic path's.

### Measured

`mesh::rcs::layered_ground`, glow program codes 52 (cloud), 38 (grass) and 60 (traffic). The Amphiseum box
`(850,900)-(1050,1060)`: original `(61,64,38)`, before `(127,128,125)`, after `(61,64,38)`.
Talon's floor A: box `(300,650)-(800,950)` RMSE `0.176` to `0.101`, mean `(164,175,172)` to
`(166,178,164)` against `(165,180,166)`; whole frame `0.093` to `0.077`.

### `animating_traffic` (Talon's Junction, slots 399 to 401)

Fragment block #3, run by the traffic's draws in the same cold-boot RSX frame (their three texture
units all carry address word `0x60710101`, so all three taps are decoded):

```
colour = A(uv) k light + sun sat(N.H)^E P(uv) + e C(uv)      alpha = A.a
uv     = (u + rate time, v)
```

`A` `0xfd669142` (`traffic_atoc.gtf`, unit 0), `P` `0x576c4bf3` (`trafficspec_atoc.gtf`, unit 1),
`C` `0x3bdc0403` (`traffic_emmisive_atoc.gtf`, unit 2), `k` `0x1ead5c60`, `E` `0x05fec07d`, `e`
`0x7611a2d8`. All three taps read `TEXCOORD4`, which vertex block #3 scrolls by `rate`
(`0x549310b8`) times the clock (`0x906b67ba`, `~crc32("time")`).

| Slot | `k` | `E` | `e` | `rate` |
| --- | --- | --- | --- | --- |
| 399 | 0.3 | 50 | (80, 78.8, 45.5) | 0.7 |
| 400 | 1.0 | 10 | (100, 98.5, 56.9) | 0.3 |
| 401 | 0.648 | 30 | (100, 98.5, 56.9) | 0.5 |

Wired as glow program code 60 (`mesh::rcs::layered_ground`). Against the original at floor A's
pose the row of bright lozenges is gone and small faint cars with headlights remain; box
`(300,650)-(800,950)` RMSE `0.101` to `0.098`, mean `(166,178,164)` to `(163,175,162)` against
`(165,180,166)`. The box mean moves slightly away while the error drops. The cars' positions at
that frame were not matched: the scroll's phase is not measured. HD ships the material on Talon's
Junction only (both directions; no other circuit in `DATA00` to `DATA03`).

### Other titles

- **2048: checked, applies to the grass, not wired.** `dlc2.psarc` ships
  `DLC1/environments/amphiseum/materials/wes_grassvariant.rcsmaterial`; its GXP was not decoded.
  Its Talon's Junction has no cloud plate: `dlc2.psarc` ships no `clouds` material there and
  `track.rcsmodel` names none. Its traffic is `animating_traffic_cheaper`, a different material
  whose GXP was not decoded: checked, differs, not wired.
- **Omega: checked, applies, not wired.** It ships `clouds`, `wes_grassvariant` and
  `animating_traffic` materials for the same circuits, and draws the plate wrong: rendered at
  floor A's pose with the glass skipped (`OAG_SKIP_MATERIAL=glass,...`), solid white slabs lie
  on the left lane and go away with `clouds` skipped too. In a race ours draws Omega's glass
  floor opaque, so neither shows there. Its programs were not decoded.

The plate's scroll rides the world (scenery) clock every other texture scroll uses, which counts
simulation ticks and the pre-race flyby: a paused race holds it.

Frame cost: one extra texture sample per grass fragment; not measured (the machine was loaded).

## The curved banners (2026-12-26)

The large curved trackside banners carry team art through two lit programs that take a second
picture as well. The generic reading drew the first sampler as the surface's picture, which
made them a white honeycomb (Sol 2) or flat purple (Ubermall).

Both programs read the vertex's `float4` coordinate `v[8]` in two halves: the art at `v8.zw`,
the other picture at `v8.xy`.

| Material | Sampler hashes | Art | Other picture |
|---|---|---|---|
| `nr_greyscale2colour` | `0x11cb4f74` unit 0, `0x01b8d21d` unit 1 | unit 0, at `v8.zw` | a cell pattern (`reflectcells`), at `v8.xy` |
| `nr_lcd_strips_alpha` | `0x9965651b` unit 0, `0xdcaf37ac` unit 1 | unit 1 (`*_lcd`, `qirex02_flat`), at `v8.zw` | noise (`animgradient_noisergb`), at `v8.xy` |

`nr_greyscale2colour`, fragment block #3 `@0x1420` with vertex block #3 (confidence 90):

```text
a     = mix(art, cells * (art.r + art.g + art.b) * 0.333, dot(N, V))
spec  = the authored specular power 0x7611a2d8, times (1 - cells)
out   = ((ambient + sun * sat(N.sun)) * a + spec), fogged, / 2
```

`nr_lcd_strips_alpha`, fragment block #3 `@0x1450` with vertex block #3 (confidence 90):

```text
n1 = noise(v8.xx).x
n2 = noise((n1 - dot(N, V)).xx).x
d  = abs(n2 - art)
g  = (art.a + dot(N, V)) * (art - d) + d
out = g * (light * art + 1), alpha = 0x2f1fc695 (0.75)
```

`|-H1|` in the listing is `-|H1|`: the absolute value applies before the negate, so the second
operand of the `MAD` is `art - d`. Read as `art + d` the banner washes out to white.

Both textures are decoded from gamma on fetch, like the units read live elsewhere; for the noise
and the cells this is **chosen, not measured**. The wiring is
`oag_mesh::mesh::rcs::banner_art` (the pictures and the coordinates) and `shade.wesl`'s modes 55
and 56; `hd_banner_art_ground_truth.rs` holds the real circuits to it.

Circuits that carry them: greyscale on Sol 2, Metropia (`02_Track`) and Tech De Ra; LCD strips
on Ubermall and Modesto Heights; each in both directions.

Measured against the original's frames at the same poses, mean absolute grey over the banner
box, before to after: Sol 2 lap 83 % 74.4 to 4.9 and 62.7 to 2.6; Ubermall Reverse lap 33 %
29.6 to 9.1, lap 83 % 29.3 to 22.6. The lap 83 % figure is mostly the two captures' camera: our
whole frame sits 5 to 8 px off the original's, static buildings included. Shifting ours by
(7, -1) and leaving out the HUD panel takes the banner box from 26.0 to 10.6 with mean colour
98/88/114 against 99/88/114.

### Other titles

- **2048: ported.** See "2048's three laws" below. It ships no `nr_lcd_strips` material.
- **Omega: checked, applies, not wired.** It ships `NR_greyscale2colour` (and `_1`, `_2`) and
  `NR_LCD_strips_alpha` with the same sampler hashes. Its compiled programs were not read.
- **The second coordinate: ported for 2048, not checkable yet for Omega.** 2048's banner
  chunks declare one `float4` (`0x875926de`, `cellUV_diffuseUV`). Its vertex programs pass
  `.xy` to the cells and `.zw` to the art, HD's split, although both declared names sit on the
  second half. Omega declares the same `float4`; its vertex programs are unread.

### 2048's three laws (2026-12-26)

The three DLC circuits that carry `nr_greyscale2colour` (Sol 2 and Metropia in `dlc1.psarc`,
Tech De Ra in `dlc2.psarc`; none in the base archive) each compile their **own** fragment
program. Read from the static-directional fragment programs (confidence 90):

```text
a   = mix(art^2, cells^2 * (art.r^2 + art.g^2 + art.b^2) * 0.333, w)
lit = ambient + sun * sat(N.L), fogged
```

| Circuit | Fragment program | `w` | Specular, times `1 - cells^2` |
|---|---|---|---|
| Sol 2 | #42 (and local #3) | `dot(N, V)`, unclamped (HD's law) | `pow(sat(R.L), Constant1)` |
| Metropia | #41 | `sat(2.998 * (1 - N.V))` | none |
| Tech De Ra | #39 | `sat(2.998 * (1 - N.V))` | `pow(sat(R.L), 300)`, a literal |

The loader reads the law off each file's own programs (`oag_rcs::gxp::cell_mix`), so no circuit
name is in the code. `psp2_banner_art_ground_truth.rs` holds the three circuits to it. 2048's
own circuits render pixel-identical before and after (Altima, Sol, Queen's Mall, three places
each).

Against the original's frames (Vita3K) at the same poses, mean absolute grey over the banner
box after aligning the two cameras, raw and with a 2 px blur: Sol 2 lap 83 %, right banner
14.6 to 7.9 and 12.4 to 2.0 (mean grey 116 to 104 against 104); middle banner 8.5 to 7.7 and
5.1 to 2.9. Metropia lap 33 %: 21.7 to 16.3 and 17.7 to 11.8, mean grey 91 to 85 against
**74**. **Open:** Metropia's white stripes read about 146 in the original and 240 in ours. The
mix weight is near 1 across that banner, so the gap is in the cell tap or in the lighting of
that program's variant, neither settled. No Tech De Ra banner changes at any of the six tour
places, so it is held by the ground truth alone.

## The billboard cards keep the hologram's own pictures (2026-12-26)

Tech de Ra's hanging EG.X signs are `scanlinebillboard` quads (slot 455 forward) whose
advert is billboard slot 2's card, drawn each frame into `billboard2.tga`'s target. The
card rebind (`oag_raceplay::drawable::Drawable::set_albedo`) handed every placeholder quad the
card plus 1x1 stand-ins for the other pictures, so the program's second layer
(`hologramscanlines`) read a flat normal and the overlay came out black on an additive blend.
The quads whose look is `Surface::HoloBillboard` now keep their own scanline and layer
pictures, and only the albedo is the card (confidence 90: the program samples three units,
and the frame matches the original).

- Circuits: Tech De Ra's slots 432, 438, 445 and 455 and Tech De Ra Reverse's 422, 442, 447
  and 449 carry this look on a card quad, and no other circuit of the HD tour does. Every
  other card quad reads its look as `Lit` and keeps the stand-ins as before.
- Against the original's frame at the same pose, mean absolute grey over the two sign boxes
  (`320x200+540+0` and `170x200+1215+0` of 1920x1080): 28.8 to 25.6 and 23.6 to 21.5. The rest
  of the difference in those boxes is the HUD panel and the two captures' camera.
- `hd_card_hologram_ground_truth.rs` holds it.
- The HD census ran every HD circuit in both directions and the four Zone circuits: only the two
  Tech De Ra layouts have such a quad.
- **2048 (2026-12-27): ported.** Tech De Ra's advert boards were black. The test above asked
  `Model::looks` at the texture slot's number, which is a slot's own look on HD only: 2048 lists
  each look once and its draws name them, and `mesh_render::encode::lower` folds them into the
  vertices before a card is bound. `drawable::holo_card::shows_a_hologram` reads the draw's
  vertices, so it holds on both. Four of 2048's Tech De Ra card slots are holograms (33, 50, 130,
  157: `scanlinebillboard`, `_alphaboost` and `_desaturate`); an earlier census said none, by the
  same wrong index. At the tour's lap 50 % place the board draws `Piranha_LANDSCAPE.vex`'s yellow
  card with its scanlines as the original does (confidence 92); which second of the card's loop
  is on screen is not matched. Its Talon's Junction places do not change by a pixel.
- **Omega (2026-12-27): checked, differs.** The same board at the same pose and the pairs of
  Tech De Ra and Talon's Junction draw bit-identically before and after: its boards were lit
  already.
- The lettering sits where the original's does: at the lap 17 % pose, with the original's HUD
  safe area, the two signs' letters agree within about a pixel. The card's brightness follows
  the scenery clock (`--world-clock-offset`) and its lettering does not move with it. Ours reads
  more yellow than the original's orange on the scanlines (open).

## The Tech De Ra gantry holograms (2026-12-26)

Four materials on Tech De Ra and its reverse, and on no other circuit (the loader counts 10
material slots on each, none unread): the gantry lettering
`cf_constantcolourglow_ramp_02`, the halo behind it `_03`, the hanging strip
`hologram_strip` and the glass film over them `hologram_strip_spec`
(`adverts/`, `materials/` and `materials_reversed/`). Read off fragment block #3 and vertex
block #3 of each (`scripts/ps3-microcode.py fp-file` / `vp-file`). Confidence 85.

With `(x, y)` the coordinate under attribute `0xc3602a42`, `t` the engine clock and the
record's `b = 0x8f3d0b43`, `m = 0x68d512e9`, `p = 0x5963a112`, `a = 0xe0dcab49`:

```text
n1    = smoke(x p, y p).y
s     = scanlines(x, y b - t m)
n2    = smoke(x p + t a, y p + t a + n1)
o     = overlay(s, n2)                      2 s n2 where s < 0.5, else 1 - 2 (1 - s)(1 - n2)
_02   : rgb = probe(R) g C3 + g C1 + o C2,  g = gradient(N.V),   opaque
_03   : rgb = C1,  alpha = o.x + B
strip : rgb = C1,  alpha = (o.x + B) mask(Uv1).x
```

`C1 = 0x6d0178af`, `C2 = 0xbbe42ccd` (its `.x` is `B` on the blended two), `C3 =
0xd5814b74`. `probe` is `paraboloidReflectionTex` under the engine's `iblScalePower`, and `R`
the view reflected about the normal. `_02`'s state word `0x7c` selects no blend, so its
alpha (a literal 0) is not read. `_02` and `_03` share a vertex program; the strip reads the
same pair as `zw` of its four-component attribute `0x4487cbd4`, `xy` of which (`Uv1`) is the
mask's.

`hologram_strip_spec` ends `MOV H0.w, 0xef18f362`, a constant alpha of `0.031`. Its colour (a
facing ramp divided into one, plus a sun lobe) can only move 3 % of the pixel, so it is drawn
black at that alpha (chosen, not measured). Drawn by the generic reading it was an opaque
olive sheet that hid the rock behind the lettering.

Every tap is decoded as the holographic billboards' are (chosen, not measured; the three
units' gamma was not read live). On the Tech De Ra Reverse 83 % frame the lettering's mean
absolute grey error against the original falls from 48.6 to 30.3 and the logo's from 49.1
to 18.7. **Open:** the word still reads pinker than the original: `o C2` is mostly blue and
its strength moves with the clock and the tap decoding.

2048 ships `_03`, the strip and its film (`2048-material-params.md`, the alpha census), and
Omega re-ships the circuit: **checked, applies, not wired**. Their programs are separate
shader builds and were not read.

Pinned by `hd_gantry_hologram_ground_truth`.

## The specular map of `d_s_n_r` (2026-12-26)

Ubermall's road and wall surfaces (`d_s_n_r`, `materials_dlc/` and `materials/`) bind
`D_Specular_A_Reflection` (`0x68a741d2`, the `_sr` map). Fragment block #7
(`HalfBrightIleLightmapSunSpot0SVC0`) multiplies the sun lobe `(N.H)^32 sat(8 N.L)` by the
map's colour (`TEX H4 unit1`, `MUL H3.xyz, H4, H3` @0x58), and the reflection probe by its
alpha (`MAD H2.xyz, H2, H4.wwww, H3` @0x5e). The albedo's alpha is solid, so the generic
gloss-in-alpha mask drew a full-strength lobe: Ubermall Reverse's left road edge was a white
band over its dark lanes. Confidence 90.

**The normal map was missed** (2026-12-27): the program reads it on unit 2, not unit 1. See
"Ubermall's road reads its normal map on unit 2" below, which also moves the specular map to the
fourth binding.

The map now rides the third binding under the entry `dn_diffuse_specular_emiss` uses, with no
glow colour (`mesh::rcs::alpha_emissive::specular_reflection`); only Ubermall and its reverse
ship it (83 and 63 material slots, none unread). On the reverse 83 % frame, mean absolute grey
falls from 17.3 to 12.8 and the near-white share of the road-edge box from 62 % to the
original's 26 %; no other place of either circuit got worse.

**Open:** the probe term weighted by the map's alpha (mean 2 to 5 of 255 on the two maps
looked at) is not drawn.

2048's Ubermall ships `d_s_n_r` with the same sampler (`shader-census.md`), and Omega
re-ships the circuit: **checked, applies, not wired**. Their programs were not read.

Pinned by `hd_road_specular_ground_truth`.


## Tech De Ra's rock is a vertex-weighted blend (2026-12-26)

Both materials keep their data in `VertexColour1` (`0x7493d450`), a lane the generic path added as
baked light (the first four-byte colour attribute). Read from the RSX blocks of the two
`.rcsmaterial` files (`scripts/ps3-microcode.py`), matched by sampler set; disc-backed by
`hd_rock_blend_ground_truth`. Confidence **85** for the laws (read, and the pictures agree);
the block the engine resolves per slot was not traced live.

**`tech_de_ra_rocks`** (slots 340, 343 to 355 on the forward circuit). Vertex blocks #3 and #5 move
`VertexColour1.x` into an interpolator. The permutation follows the chunk's declaration
(`Features::chunk_word`): the lightmapped chunks take `IleLightmap` (fragment `0x3230`), which
does not read `0x1aaf7631`; slot 343 has no lightmap and takes `IleVertex` (fragment `0x9170`,
vertex `0x8e70`), which reads `0x1aaf7631` as its baked light, through the prelit power and scale
(`0x002c73e8`, `0x8670f0be`), with its fourth byte as the sun mask. With `w = VertexColour1.x`:

```text
n   = lerp((0.2195, 0.2195, 1), 2 tex(normal) - 1, w)
d   = lerp(sand 0xc6f8b4a7 * tex(sand), rock 0x35c6685c * tex(rock), w)
out = fog(d * light + w normal.a 0x2eb5fc2a (N.H)^0x2a2dc10b sun) / 2
```

`light` is the lightmap (`IleLightmap`) or the baked vertex light plus the masked sun `N.L`
(`IleVertex`); neither adds the constant ambient. Samplers:
`0xc7aab177` sand, `0x6884eb63` rock, `0x0cddca48` normal. The disc's values: sand tint 0.70586,
rock tint 0.88542, specular 2.0, exponent 30.

**`tech_de_ra_rock_floor`** (slots 22, 338, 339): picture * `0xaf3f1e2e` * `VertexColour1.rgb`,
baked light from `0x1aaf7631`, no specular. Each slot authors its own tint.

**Result** on four places of the HD comparison tour, mean grey difference against the original:
lap 67 % 27.6 to 14.0, Reverse 83 % 21.6 to 11.4, Reverse 33 % 20.4 to 9.9, lap 33 % 12.9 to 5.8.
The white blocks came from the generic path's full-gloss specular on the sand picture, the pale
rock from the weight added as light, and the missing red from the rock picture never being drawn.

**2048: checked, applies, not wired.** The Fury pack's Tech De Ra ships `tech_de_ra_rock_floor`
(Vita, GXP) declaring `VertexColour1`, `Colour1`, `Colour_Mult` and `constantAmbientColour`, the
same shape; it has no `tech_de_ra_rocks`. **Omega: checked, applies, not wired.** It ships
`Tech_De_Ra_Rocks` (PS4, with `RockTexture`, `DirtTexture`, `RockMult`, `DirtMult`) and
`Tech_De_Ra_Rock_Floor` (and `DC_Rocks`). Both titles load through `mesh::rcs::psp2`, which this
law does not touch; how they draw these two materials today was not checked.

## Tech De Ra's clouds are an overlay (2026-12-27)

`tech_de_ra_cloud_effect` (slot 444 forward, 448 reverse; the two files are byte-identical). Read
from the RSX fragment blocks `0x16c0` (lit), `0x1d90` (shadowed), `0x11e0` (no sun) and the vertex
block `0x1530`. With `t` the parameter `time` (`0x906b67ba`):

```text
A     = 0xa2d555b9(uv1 + t (0x7611a2d8, 0x2481ef75))
B     = 0x3bdc0403(uv1 + t (0x87d769dc, 0x2481ef75))
over(a, b) = a < 0.5 ? 2 a b : 1 - 2 (1 - a)(1 - b)      per channel
out   = fog(over(0xef18f362, over(A, B)) * light) / 2
alpha = 0xd5d2652f(uv2).r
```

The disc's values: tint (0.511, 0.366, 0.220), rates 0.05 and 0.02 along `u`, 0.06 along `v`.
`0x981fc3f4` is authored and read by no block. Confidence **95**: with ours at the `time` the
capture recorded (141.86 s) the cloud shapes coincide and the measured box is (219, 226, 176)
against (218, 226, 177); with `time` off by 8 to 24 s it differs. The generic path drew one
picture, unscrolled and untinted: the white block under the glass floor.

**2048: checked, applies, not wired.** The Fury pack ships the family with the same inputs
(`Constant1`, `Constant2`, `U_offest_per_second`, three textures, `time`) and its loader draws it
by the generic reading (40 submeshes). **Omega: checked, applies, not wired**, the same (18
submeshes). Neither program was read.

## Tech De Ra's heat haze (2026-12-27)

`emissive_alpha_heathaze_noalpha` (block `0x1420`; slots 341, 342, the far cliffs; forward and
reverse byte-identical) and `emissive_alpha_heathaze_test` (block `0x1d50`; slots 414, 421, 424,
425 forward):

```text
n     = 0xc39746d2(uv (4, 1) 0x5b71c54f + t 0x7eec5275).r
out   = fog(0xfd669142(uv + 0.01 n 0x737084b2) * EmissiveMult 0x464ac094) / 2
alpha = 1 (noalpha), the shifted picture's own (test)
```

No lightmap, no sun, no ambient. Confidence **90**: read, and the box on the reverse lap's cliffs
goes from (233, 229, 214) to (67, 56, 48) against the original's (67, 55, 48). The generic path
took the noise for a glow map and added it: the white sky patch.

**2048: checked, applies, not wired.** The Fury pack ships `_test` only, declaring `Noise`,
`Frequency`, `DistortionAmplitude`, `DistortionSpeed` and `EmissiveMult`; drawn generic (70
submeshes). **Omega: checked, applies, not wired**: both families, the same inputs, drawn generic
(110 and 10 submeshes).

## Tech De Ra's `lambert_spec` family (2026-12-27)

Three programs with one shape: `lambert_spec_mult` (lightmapped block `0x2b50`),
`lambert_spec_reflect_mult` (`0x35a0`) and `lambert_spec_reflect_mult_emissive` (`0x6540`; its
block `0x7510`, for a chunk without a lightmap, has no specular):

```text
spec  = pow(N.H, 0x7611a2d8) sat(8 N.L) lightmap.a pic.a SpecMult 0x8ed32c39
refl  = probeTint(sky(reflect)) pic.a ReflectMult 0xd5814b74          (reflect_mult*)
glow  = 0xfa79b1cd(uv) EmissiveMult 0x464ac094                        (_emissive)
out   = fog(light pic ColourMult 0x6d0178af + spec + refl + glow) / 2
```

`pic` is `0x3bdc0403`. `SpecMult` is 0.12074 with exponent 100 on the pipes' slot 19; the
reflecting pistons (11, 16, 269) author 0.5 with exponents 60, 60 and 50; the towers are slots 79,
81, 328 and 329. A slot whose `SpecMult` is 1 and that has neither reflection nor glow keeps the
earlier readings: the law gives it the same picture. Confidence **90**: read, and the boxes below
agree. The generic path left `SpecMult` at 1 and the exponent at 32, and
drew no reflection.

**2048: checked, applies, not wired.** The Fury pack ships `lambert_spec_mult` with the same
inputs (`ColourMult`, `SpecMult`, `Constant1`), drawn generic (18 submeshes), and neither
reflecting family. **Omega: checked, applies, not wired**: all three (382, 24 and 24 submeshes),
drawn generic. Both titles also ship `lambert_spec_mult_scroll` and `_emissive_scroll`, which are
not these laws.

**Result of the three laws** on the HD comparison tour, a box at each place (sRGB 0 to 255) and
the place's mean grey difference:

| Place | Surface | Original | Before | After | Whole picture |
|---|---|---|---|---|---|
| lap 67 % | clouds under the glass | (218, 226, 177) | (236, 245, 213) | (219, 226, 176) | 13.99 to 12.60 |
| Reverse 83 % | sky patch | (67, 55, 48) | (233, 229, 214) | (67, 56, 48) | 11.35 to 3.35 |
| Reverse 83 % | tower's black side | (117, 115, 111) | (19, 17, 14) | (118, 114, 111) | |
| Reverse 33 % | tower | (140, 134, 120) | (223, 222, 219) | (145, 140, 126) | 9.89 to 9.16 |
| lap 33 % | behind the pipes | (50, 56, 62) | (205, 197, 164) | (49, 55, 61) | 5.83 to 4.49 |

All three families ship on Tech De Ra only (every HD/Fury archive listed); no picture of another
circuit moves, and none of the 144 places gets worse. Pinned by `hd_rock_blend_ground_truth` and
three pixel tests in `hd_shadowed_track_redraw`.

## The exponent is whatever patches the `MUL` (2026-12-27)

A lit program computes `pow(N.H, e)` as `LG2`, `MUL`, `EX2`. The engine overwrites the `MUL`'s
constant at draw time with a parameter of the material instance, so `e` is that parameter's
value whatever its name, and the literal in the file (often `0.0`) only counts where nothing
patches the slot. `oag_rcs::rcsmaterial::fragment::Program::specular_exponent_parameter` names
it; `mesh::rcs::skin::light_inputs::specular_exponent` reads it. A list of known hashes is not
needed. Confidence 85 (static read; no program was traced live).

Finding the chain needs four properties of the microcode, each of which cost materials their
exponent:

- **A half register and a full one are two files.** A write to `H2` leaves `R2` alone
  (`nitro_body_new`, `dc_windows_a`, `nr_greyscale2colour`).
- **`LG2` and `EX2` are scalar: they read lane x of the swizzled source**, whatever they write.
  A `MUL` belongs to the chain only if it reads a lane the `LG2` wrote (`dc_whiteplastic`,
  `mageffect08`).
- **`N.H` of an unnormalised `H` is a saturated `DIVSQ`** of the `DP3` by `|H|`
  (`jd_simplespecular`'s shape; most hull and circuit materials patch it).
- **A `MOV` of a register onto itself** between the dot and the `LG2` is nothing
  (`lambert_spec_reflect_mult`).

Census over every HD/Fury model (15,762 material slots, `scene_from` on each `.vex` with a
sibling `.rcsmodel`): every slot that moved went from the stand-in 32 to an authored value, none
the other way. The Nitro hulls draw 260; Amphiseum and Modesto Heights' `base_diffusespecular`
and `cf_diff_spec` draw 0.01 to 100; Moa Therma's `dc_whiteplastic` 80. One row per thread
family is pinned by `mesh-render/tests/hd_specular_exponent_ground_truth.rs`.

What still draws 32 with a parameter that looks like an exponent: programs whose power reads an
`ADD_sat` or a `DIV_sat` rather than a half-vector dot (`flame_test`, `holographic_test`,
`detonator_*`), which are rims and fades, not Blinn terms (not traced live), and
`mr_diffuse_emissive_alpha_glow_specular` (below).

2048 and Omega read their exponents through `rcs/psp2`, not this chain: checked, differs. Their
shader censuses and model digests are unchanged by it.

## The lobe masks the authored exponents need (2026-12-27)

A low authored exponent spreads the lobe over the whole surface, so a mask the program applies
and ours did not now shows. Each was found as a tour place that got worse, and read in the
program. Confidence 90 (static reads, scores below).

| Family | Lobe is multiplied by | Where it rides |
|---|---|---|
| `mt_diffuse_specular`, `pb_diffusealfa4opacity_specscalar` | the `_s` map, sampler `0x152839b8` | third binding, as `d_s_n_r`'s map |
| `cf_diff_spec`, `base_diffusespecular` (the same programs) | `SpecularTexture` | the same |
| `art2_basic` | its own picture's colour | the same |
| `outersurround01` | the picture's alpha times `0x9fc347ff`, zero on the adverts it also dresses | `spec_mult` |

`mr_diffuse_emissive_alpha_glow_specular` multiplies its lobe by the picture's alpha times
`0xeca14ca6` (about 0.04), and its slot's glow entry leaves no room for that colour, so it stays
at 32 (`light_inputs::UNMASKED`): at its authored 1 Vineta K Reverse's 83 % place scored 0.15
grey worse.

Thirteen slots of that pair of names on Modesto Heights (9) and Amphiseum (4) already hold an
additive picture entry, so their map cannot bind: they draw their authored exponent unmasked, and
none of those two circuits' places got worse.

On the 144 HD places the exponents and masks take the mean grey difference from 6.290 to 6.151:
69 places better, 3 worse by 0.012 or less (both Moa Therma, Talon's Junction 17 %). Without the
masks, 18 places were worse, Anulpha Pass 50 % by 2.9. No Nitro hull is on the tour.

## The solar wall's specular map (2026-12-27, `hd-obvious`)

Sebenco Climb's banked walls (`track_coloured_specular`, and `_alpha4glow` in the shade) drew a white
band where the sun hits them, and white chevrons where it does not. Fragment block #7 of the first
(`@0x6b10`) and of the second (`@0x5490`), `scripts/ps3-microcode.py fp-file`, confidence 95:

```text
N    = unit 1 as a tangent normal                                              @0x00..@0x21
lobe = (N.H)^32 sat(8 N.L) lightmap.a sun.a sun                                @0x27..@0x3a
rgb  = fog(light D + [D D.a, _alpha4glow only] + lobe S.rgb) / 2      D unit 0, S unit 2
```

`S` is the sampler `Specular` (`0xf476bff0`, `ds_solarwall_s` and `ds_solarsurface_s`). Three things
were wrong, one behind the other:

1. **`S` was not bound**, because the third binding holds the normal map: it now rides the fourth
   (`LobeMap::Fourth`, the same row as "The specular map of `d_s_n_r`").
2. **On `_alpha4glow` `S` was the picture.** Its file order is normal, `S`, picture. `Specular` joins
   `skin::NOT_A_PICTURE`; its 41 binds on the five circuits dumped are the two `_s` maps.
3. **`D D.a` was not drawn** (`LobeMap::FourthSelfGlow`): the chevrons light themselves in the shade.
   The Zone variants (blocks #15 to #19) have no such term.

`S`'s gamma is the colour units' decode: **chosen, not measured**. The census moves three program keys
(233, 53 and 4 chunks), all Sebenco's.

**2048: ported** (`nova_phong`, the same two files in DLC1). **Omega: checked, applies, not wired**:
it draws `track_coloured_specular_displacement*` (239 chunks) and `mr_coloured_specular` (86) generic.

## Sebenco's ice tunnel (2026-12-27, `hd-obvious`)

`cf_icetunnel` (one slot per direction, 17,133 triangles) drew its first sampler as a flat grey picture.
The program is the snow-capped rock's combine with the mask turned round and a constant in place of
the rock; block #5 `@0x30e0`, confidence 93:

```text
m    = and_snow_ice_transition(second pair).x             1 is snow
N    = lerp(and_ice_norm(uv 0x591c1bc2), cf_ice2_norm(uv), m)
snow = lerp(0x4042b6e6, and_snow4alpha(uv).rgb, N.V)
d    = lerp(0xef8869cd, snow, m)
rim  = 0.3 sat(1 - N.V)^6 (1 - m)                          unlit
rgb  = fog(light d + rim + (N.H)^0x244cd369 sat(8 N.L) sun.a snow.a 0x54d8a0ff sun) / 2
```

The vertex program (`@0x2e30`) sends the light raised to `lightmapPower` and scaled, the prelit alpha as
the sun mask, and attribute `0x1aefe524`'s two pairs. It draws under the rock's program (`mesh::rcs::ice_tunnel`,
the row's second lane negative), so no other pipeline compiles it. The rim is the white ripple on every
ring of the tunnel.

**2048: checked, differs**: DLC1's Sebenco ships `IceCaveTEST` and no `cf_icetunnel`. **Omega:
checked, differs**: `rt_icetunnel`, a refraction (its page).

| Place (rmse) | before | after |
| --- | ---: | ---: |
| `sebenco-climb/lap-17` | 0.125 | 0.070 |
| `sebenco-climb/lap-83` | 0.116 | 0.069 |
| `sebenco-climb/lap-67` | 0.051 | 0.032 |
| `sebenco-climb-reverse/grid` | 0.141 | 0.085 |
| `sebenco-climb-reverse/lap-67` | 0.079 | 0.034 |
| `sebenco-climb-reverse/lap-33` | 0.064 | 0.054 |

All twelve Sebenco places get better. Pinned by `hd_snow_rock_lit_path` (both laws, no game content),
`hd_snow_rock_ground_truth` and `hd_lightmapped_albedo_ground_truth`.

## Ubermall's road reads its normal map on unit 2 (2026-12-27, `hd-obvious`)

`d_s_n_r` and `d_s_n_r_uvflip`, block #7 (`@0xab10`, `@0x6190`): `@0x00 TEX R3.xyz, f[TC4] unit2`, `2t - 1` on all
three lanes into the tangent frame, and every light term after it takes that normal. `mesh::rcs::hull_normal`
looked at unit 1 alone, which here is `D_Specular_A_Reflection`, so 232 submeshes of road and wall (its census
row) were lit flat. The road's wide grey band, its grooves and its thin bright lines are in `ds_surface_plain_n`: the picture
holds three plain stripes. The normal map now goes third and the specular map fourth
(`alpha_emissive::specular_reflection`'s bumped path). Confidence 95: read to the instruction, and the picture agrees.

| Place (rmse) | before | after |
| --- | ---: | ---: |
| `ubermall/lap-67` | 0.093 | 0.057 |
| `ubermall/lap-17` | 0.094 | 0.080 |
| `ubermall-reverse/lap-17` | 0.083 | 0.039 |
| `ubermall-reverse/lap-67` | 0.075 | 0.063 |
| `ubermall-reverse/lap-33` | 0.065 | 0.056 |

None of the twelve Ubermall places gets worse. Pinned by
`ubermalls_road_binds_its_normal_map_beside_its_specular_map`. **Omega: checked, applies, not wired** (169 chunks of
`d_s_n_r` and `d_s_n_r_displacment_2out` draw generic there). **2048: checked, applies, not wired**: DLC1 ships the file; its
Vita program was not read.

## The tunnel glass reads encoded values along a bent normal (2026-12-27, `hd-obvious`)

Vineta K's panes were too dark, too contrasty and too flat (`vineta-k/lap-67`). Three faults in
"The behind-the-glass target is drawn", all in how the glass reads its target:

1. **The grab is the stored value, not light (90).** The glass binds the target with address word `0x60030303`, gamma
   nibble 0 (read live, that section), and the scene's programs encode to sRGB on write (`SET_SHADER_PACKER` 1,
   [renderer.md](../ghidra/functions/ps3-hdfury-eu/renderer.md)). It is the surface the sea reads raw
   ([water.md](../rendering/water.md), "The planar reflection, drawn"), which already had this rule. Ours decoded it.
   The packer word on the 640x360 pass itself was not read; the picture settles it: the sky through the top left
   pane, `(60, 130, 140)` in the original, was `(25, 75, 90)`.
2. **The sample point follows the hex normal map (95).** Unit 0's A/G map with `z` rebuilt (`@0x00` to `@0x1a`) bends the
   normal the point is pushed along, and the light takes it too. This is the rippled look of the panes. HD now sets the flag 2048's
   glass has (`Surface::Refraction::bent`).
3. **`cl_tunnelrefraction`'s grab counts once, not twice (90).** Both programs double the grab (`mt` `@0x41`, `cl` `@0x48`) and
   both halve the sum. The earlier reading took `cl`'s `x2` and missed `mt`'s and the `/2`.

| Place (rmse) | before | after |
| --- | ---: | ---: |
| `vineta-k/lap-67` | 0.088 | 0.052 |
| `vineta-k/lap-33` | 0.053 | 0.050 |
| `vineta-k-reverse/lap-17` | 0.093 | 0.057 |
| `vineta-k-reverse/lap-33` | 0.097 | 0.067 |
| `vineta-k-reverse/lap-50` | 0.042 | 0.034 |
| `vineta-k-reverse/lap-69` | 0.058 | 0.047 |

None of the twelve Vineta K places gets worse. Pinned by `only_2048s_glass_squares_the_texel_it_grabs` (the encoded row, no
game content) and `the_hex_glass_bends_with_its_normal_map`. **Not drawn:** `cl`'s own normal map (an RGB map, 48 triangles) and
the target's 5-6-5 rounding. **2048: checked, differs**: its glass squares what it reads and already bends. **Omega: checked,
differs**: it draws 2048's record over a float target.
