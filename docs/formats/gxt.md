# GXT: the Vita's texture container

**Status: understood - all six format bytes the corpus carries decode.**
370 + 8,430 + 99 + 505 + 493 + 13 = 9,910 textures, one per file (every
`.gxt` this corpus ships carries exactly one), so that is also 9,910 of
9,910 files. `UBC2` at confidence 85, `PVRTII4BPP` at 92, `U8U8U8U8` at 95,
`UBC1`/`UBC3` at 88, `U8U8U8` at 70 for its tiling and packing. `oag_texture::gxt` for the container,
`oag_texture::pvrtc` for the PowerVR codec ([pvrtc.md](pvrtc.md)),
`oag_texture::bcn` for the shared BC1-3 block math. Measured on
`data/extracted/vita/PCSF00007` (Wipeout 2048, EU, patch v1.04), 2026-08-26, 2026-08-27, 2026-08-28 and
2026-09-16.

```sh
OAG_REQUIRE_GAME_DATA=1 cargo nextest run -p oag-texture --run-ignored all \
    -E 'test(/^gxt_ground_truth::/)'
```

## The container

```text
+0x00  u32   tag                  "GXT\0"
+0x04  u32   version              0x10000003 on every file measured
+0x08  u32   texture count
+0x0c  u32   texel data offset, from the start of the file
+0x10  u32   texel data length
+0x14  u32   16-entry (P4) palette count
+0x18  u32   256-entry (P8) palette count
+0x1c  u32   padding
then `count` descriptors, 32 bytes each:
+0x00  u32   texel data offset, from the start of the file
+0x04  u32   texel data length
+0x08  u32   palette index, or 0xffffffff for none
+0x0c  u32   flags
+0x10  u32   type
+0x14  u32   format               `SceGxmTextureBaseFormat`, top byte only
+0x18  u16   width
+0x1a  u16   height
+0x1c  u8    mip levels           at least 1
+0x1d  u8[3] padding
```

**Little-endian throughout**, unlike [`.gtf`](gtf.md)'s big-endian PS3
descriptor - this title's whole package is little-endian, per
[2048-status.md](2048-status.md). There is no `pitch` field: a mip chain is
tightly packed.

Corroborated against the public `vitasdk`/`vita-toolchain` headers
(`psp2/gxt.h`, `SceGxtHeader`/`SceGxtTextureInfo`), the same kind of external
check `.gtf`'s own header rests on for `CellGcmTexture`. Every field was also
independently re-derived from the bytes: on
`Data\XML\2048_hud\Texture\hud_2048.gxt` (524,352 bytes), `dataOffset` (0x40)
+ `dataSize` (0x80000) is the file length exactly, and the descriptor's own
`dataOffset`/`dataSize` repeat the same two numbers.

## The format byte names a `SceGxmTextureBaseFormat`

The top byte of `format` names the base format; the low bytes of the two
uncompressed formats carry the swizzle. Swept across all 9,910 `.gxt`
files the base package ships:

| Format byte (top byte of `format`) | `SceGxmTextureBaseFormat` | Raw `format` seen | Count | Decoded |
| --- | --- | --- | ---: | :-: |
| `0x83` | `PVRTII4BPP` | `0x83000000` | 8,430 | **yes** |
| `0x86` | `UBC2` (BC2/`DXT23`) | `0x86000000` | 370 | **yes** |
| `0x85` | `UBC1` (BC1/`DXT1`) | `0x85000000` | 505 | **yes** |
| `0x87` | `UBC3` (BC3/`DXT45`) | `0x87000000` | 493 | **yes** |
| `0x0c` | `U8U8U8U8` | `0x0c001000` | 99 | **yes** |
| `0x98` | `U8U8U8` | `0x98001000` | 13 | **yes** |

`UBC2` decodes through `oag_texture::bcn::dxt23` - the same BC2 block math
[`.gtf`](gtf.md) uses, moved into a shared `oag_texture::bcn` module on
2026-08-26 since the block layout is a hardware standard rather than something
either console's container defines. `PVRTII4BPP` decodes through
`oag_texture::pvrtc` ([pvrtc.md](pvrtc.md)), first added 2026-08-27; the section
below is the evidence from the disc.
`UBC1`/`UBC3` decode through `bcn::dxt1`/`dxt45`, added 2026-09-16 - see
"`UBC1`/`UBC3` decode too" below. **The last two rows' raw `format` carries non-zero low bits** (`0x001000`), the swizzle
below; every compressed row's is clean.

**`0x0c` was mislabeled `U4U4U4U4` until 2026-08-28.** Corroborated against
the public `vitasdk` headers (`psp2/gxm.h`, `SceGxmTextureBaseFormat`) two
ways rather than one: the enum's own ordering (`U8` at `0x00`, `S8` at `0x01`,
`U4U4U4U4` at **`0x02`**, ..., `U8U8U8U8` at **`0x0c`**), and the raw `format`
these files carry, `0x0c001000`, decomposing exactly as
`SCE_GXM_TEXTURE_BASE_FORMAT_U8U8U8U8 | SCE_GXM_TEXTURE_SWIZZLE4_ARGB` -
`0x0c000000 | 0x00001000`. The low three bytes are not noise, then: they are
`SceGxmTextureSwizzle4Mode`, and this title's whole corpus at this format byte
carries the *same* swizzle (`ARGB`, `0x001000`), not a mix. **Decoded as of
2026-08-28** - see the sections below.

## The swizzle names the word from its top

**Confidence 95** for `U8U8U8U8`. A `SceGxmTextureSwizzle4Mode` name lists the channels of the
packed 32-bit word from its most significant byte down, and the Vita is little-endian, so the
file's bytes run the other way: `SWIZZLE4_ARGB` (`0x1000`) is `B, G, R, A` in the file and
`SWIZZLE4_ABGR` (`0`) is `R, G, B, A`; `SWIZZLE3_RGB`/`BGR` likewise for `U8U8U8`. Four checks agree:

- `teamgrid/lock.gtf`'s disc texels are `00 68 E0 FF`, orange as the original draws it.
- Wipeout HD ships the same Zone track art as `.gtf` (`DXT45`): `data/Tex/zoneModeTrack0` and `7`
  read this way equal HD's decode on **every texel of all four channels** (mean difference 0.00;
  the old `A, R, G, B` reading differed by 73 and 165 in blue and alpha).
- Vita3K maps `SCE_GXM_TEXTURE_SWIZZLE4_ARGB` for `U8U8U8U8` to a BGRA component mapping
  (`vita3k/renderer/src/vulkan/gxm_to_vulkan.cpp`, `translate_swizzle4`).
- vitasdk's `A8B8G8R8` (`SWIZZLE4_ABGR`) is the layout whose pixels are written `0xAABBGGRR`.

**`oag_texture::gxt` reads the field** (`Order`) and refuses a swizzle no shipped file uses.
Tests: `gxt_ground_truth::the_u8888_decode_matches_hd_s_zone_track_art_and_the_orange_padlock` and
`gxt::tests`.

**What the order changed** (census, 2026-12-11, all five EU packages: 141 `U8U8U8U8` textures:
99 base, 30 patch, 4 DLC 1, 8 DLC 2): the padlock and two front-end pictures (`TinyCallout`,
`Parade_button_Icon`; no screen of ours loads either), the Anulpha Pass sky cube (its sky showed
blue-purple through the roof gap; now dark as on the original, pair RMSE 0.102 to 0.096), the Zone
and Detonator "Track" stage art, and the DLC `skyParaboloid`/`zoneSky` files. The native circuits'
`skyParaboloid` and every `zoneMode<n>`/`detonatorMode<n>` file are uniform white, so unchanged.

## `U8U8U8U8`: no block structure, twiddled at texel granularity

**Confidence 95.** `oag_texture::gxt::Format::Argb8888`, `unit_len` 4 bytes,
one texel. Unlike the two compressed formats, `U8U8U8U8` has no block
structure to quantise a mip level's storage to - `Texture::level_len` reads
each level as the plain `width * height * 4`, with no `MIN_LEVEL_LEN` floor,
which is measured rather than assumed: all 99 `0x0c` textures in the base
package, across nine distinct `(width, height, mip count)` shapes down to a
chain that bottoms out at a single 4x4 level, agree with the unfloored
arithmetic exactly.

**The tiling question is settled the same way `UBC2`'s was, but at texel
rather than block granularity.** `type` at descriptor `+0x10` is `0` on every
`0x0c` texture measured, the same uninformative value the `UBC2` reticle
texture carried before that question was settled by decoding both ways and
looking at the picture. Raster order on `data/Tex/zoneModeTrack{0,7,14}.gxt`
(256x256) decodes to horizontal-banded noise, the same signature as `UBC2`'s
wrong-order control. Reading the same bytes through [`twiddle`]'s general grid
algorithm applied directly to texel coordinates `(x, y)` - there being no 4x4
block to twiddle over - decodes to HD's own picture (above).

## `PVRTII4BPP`: PowerVR texture compression, and not the PVRTC-I lookalike

**Confidence 92**, from the comparison against Wipeout HD below. This is 85% of
every `.gxt` on the disc and effectively every texture a `.rcsmodel` material
names, so until 2026-08-27 [2048-status.md](2048-status.md)'s "the circuit and
the craft draw, untextured" had two independent causes and this was one of them.

**The decoder, the word layout and the per-mode scores are on
[pvrtc.md](pvrtc.md).** `crates/texture/src/pvrtc.rs` is written from the Khronos
Data Format Specification 1.4, chapter 24. What belongs to this container:

- **It is not a block codec.** A word is 8 bytes over 4x4 texels but stores only
  two colours plus sixteen 2-bit modulation values, and a texel reads the words
  around it. Treating it as a block codec gives a wrong picture rather than an
  obviously broken one.
- **The words are in the same Morton order as the `UBC2` block grid**, not the
  linear order the specification gives PVRTC2.
- **It is PVRTC-II, not the PVRTC-I lookalike.** The hard transition flag only
  PVRTC-II has is not a corner case here: 4,802,259 of 67,683,840 words (7.1%) of
  the base package set it (bit 47 of the word).

### A level under eight texels stores its own words

**Confidence 90.** A level narrower or shorter than 8 texels **stores only its
own words**: a 4x128 level is 32 words (256 bytes), one wide, in Morton order over
`1 x 32`, and a texel that needs a neighbour across the short axis takes the same
word again (the specification's wrap, [pvrtc.md](pvrtc.md), "Decoding a texel").
Reading it as if padded to two words wide takes every second word and zeros for the
rest. 35 `.gxt` of the EU packages have such a base level (4x128, 128x1, 4x4, ...).
20 of the 35 share a name with an HD `.gtf`, 17 distinct names. **17 names measured, one copy
each; all 17 move toward HD's art** with the wrapped reading (mean absolute difference over RGBA
of 255): `hd_detonator_cannonbolt_glow` 103.6 to 1.5, `animgradient_pingpong` 125.6 to 1.4,
`thickline_hardedged` 116.9 to 2.7. Some stay far (`vr_fxgrid1` 92.8, `bg_gradient` 41.7), which
may be different art under one name; the 15 with no HD twin have no oracle. Test:
`gxt_ground_truth::the_pvrtc_decode_agrees_with_wipeout_hd_s_own_copy_of_the_same_art`.

### Wipeout HD decodes the same art, and this agrees with it

**The strongest evidence this decode has**, and it exists because 2048's DLC
re-ships HD/Fury's circuits and its whole fourteen-team roster: 2,284 textures
exist twice, as a `.gtf` on the PS3 disc in a BC format
[`oag_texture::gtf`](gtf.md) decoded long before this, and as a `PVRTII4BPP`
`.gxt` here. The same HD-as-ground-truth method that settled the `WO Track`
point tail, 2048's vertex normal and its `Uv1`
([2048-rcsmodel.md](2048-rcsmodel.md)).

Two lossy codecs never agree bit for bit on one source image, so the argument
is a comparison of comparisons and the controls carry it. Mean absolute
per-channel difference out of 255, **median over 2,284 pairs**:

| Compared against Wipeout HD's own decode of the same art | Median |
| --- | ---: |
| this decode | **3.83** |
| this decode, with HD's copy flipped vertically | 10.01 |
| the same payload read in **raster** word order | 34.60 |
| a different texture of the same size (chance level) | 59.74 |

The flipped row is what says the Vita's rows are top-down where the PS3's are
bottom-up - measured, not assumed. The raster row is the wrong answer this
codec is most likely to give, and it lands nine times further away. About a
quarter of the pairs are genuinely different art sharing a basename (several
circuits each ship their own `billboard3`), which is why the median is the
statistic and not the mean.

### A font atlas is the picture check, because a smoothness metric is not

`RussianHud.gxt` (1024x1024) renders the full Latin and Cyrillic alphabets,
crisp, right way up, over a twiddled surface - see `data/shots/`. Letterforms
survive none of a wrong word order, a wrong bit layout or a wrong
transposition. The ground-truth test asserts what a font atlas *is*: **100.0%
of its texels are monochrome** (the three channels come out of three different
bit fields in both colour modes, so a wrong layout tints them), 82.2% have
alpha at one extreme or the other, and 63.9% are fully clear.

**A smoothness metric was tried first and is too weak to use**, which is worth
recording: an untwiddled control scores only 1.4x rougher than the real decode
(mean adjacent-texel delta 9.60 against 6.65), because PVRTC's bilinear
upscale smooths the wrong answer too. Contrast `.gtf`'s own endianness
question, where the same style of metric settled it outright.

### The length arithmetic closes, once a level is floored at 16 bytes

`Gxt::parse` only length-checks a texture whose unit size this crate knows, so
teaching it `PVRTII4BPP` put 8,430 more textures in this package (10,204
across all three) under the same check - and they only pass because of one
measured rule: **a mip level occupies at least 16 bytes.**

| Per-level formula | Closes on |
| --- | ---: |
| `ceil(w/4) * ceil(h/4) * 8` | 2,923 of 10,204 |
| the same, floored at 16 bytes | **10,204 of 10,204** |

The shortfall is exactly one word, on exactly those chains that bottom out at
a single-word (4x4) level; every level with two words or more is stored at the
plain figure. Free for `UBC2`, whose one block is already 16 bytes.
`oag_texture::gxt::MIN_LEVEL_LEN` carries it.

### Two modes no shipped texel reaches

Counted 2026-11-28 by decoding every level of every `PVRTII4BPP` texture in the
base package, both DLC packages and both v1.04 patch archives (10,442 textures,
63,615 levels, 1,732,656,396 texels) and classifying each texel by the two flags
that pick its mode (Table 195):

| Mode | Texels |
| --- | ---: |
| Standard bilinear | 1,613,061,104 |
| Non-interpolated | 119,595,292 |
| Punch-through alpha | 0 |
| Local palette | 0 |

No word that governs a texel sets the modulation flag. So punch-through and local
palette rest on the specification alone: neither the picture nor the cross-title
comparison can say anything about them.

## The block grid is twiddled, not raster - measured, not assumed

**This is the load-bearing finding.** A naive raster-order block read of
`missile_reticule.gxt` (256x256, one `UBC2` level) decodes to noise, with one
anomalous horizontal band that reads clean - the signature of a swizzle that
happens to agree with raster order along one axis. There is no bit in the
descriptor this module reads that states the layout (`type`, `+0x10`, was 0
on every texture measured, and nothing here has proven what value would mean
"raster") - unlike `.gtf`, whose `is_linear` bit states exactly this. So it
was settled the way `.gtf`'s own endianness question was: decode both ways
and look at the picture.

Reading the block grid in **Morton (Z-order) order** instead decodes cleanly:
`missile_reticule.gxt` renders four recognisable lock-on reticle pieces (a
dashed bracket ring, a filled circle backdrop, a thin dashed ring, a
crosshair with a dashed arc) and `hud_2048.gxt` (1024x512, the non-square
case) renders a full, legible sprite sheet - weapon pickup icons, position
chevrons, a warning triangle, a speed-bar gradient ellipse, all right way up.
See `crates/texture/tests/gxt_ground_truth.rs`, which is where those renders
come from and re-runs on demand.

**Corroborated externally**: `ClassiCube`'s own Vita port computes the same
even/odd bit-interleave masks (`TwiddleCalcFactors`) to write
`sceGxmTextureInitSwizzled` textures - this is Sony's documented hardware
tiling scheme, not a guess that happened to render something.

`oag_texture::gxt::twiddle` implements the general (non-square) algorithm:
`bx` bits in the odd positions and `by` in the even ones while both
dimensions have more than one step left, then the remaining bits of whichever
dimension is larger are appended **linearly** once the smaller one is
exhausted - `hud_2048.gxt`'s 256x128 block grid is what forced the general
form over a plain full bit-interleave, which only agrees with it for a square
grid like `missile_reticule.gxt`'s 64x64.

**Not flipped vertically**, unlike `.gtf`'s bottom-up PS3 rows: both renders
above came out the right way up as decoded, so the Vita's GXM convention is
top-down. Confidence 85 rather than higher for the same reason `.gtf`'s
picture-based checks are not the ceiling: no sprite has been compared against
a running frame of the original, only against "does this look like authored
art" - see [2048-hud.md](2048-hud.md#what-is-not-done) for what that still
leaves open.

## `UBC1`/`UBC3` decode too: the same twiddled block walk, BC1/BC3 instead of BC2

**Confidence 88, added 2026-09-16.** `UBC1` (BC1, 505 files) and `UBC3` (BC3,
493 files) were the two format bytes this page previously named as "the same
BC family as `UBC2` and would each be a small addition". They were: both
route through the same `blocks()` twiddled-block walk `UBC2` already uses,
generalised to take a block size and a decode function rather than being
hard-coded to BC2's 16 bytes and `bcn::dxt23` - BC1 is 8 bytes (`bcn::dxt1`,
no alpha channel), BC3 is 16 (`bcn::dxt45`, an interpolated alpha ramp). The
twiddle order is a property of the block *grid*, not of what a block decodes
to, so nothing about generalising it needed re-measuring on its own terms -
what did need checking, separately, was the length arithmetic and the
tiling/channel picture for each new block size.

**The length arithmetic closes without the `MIN_LEVEL_LEN` floor ever
firing**, which is worth recording precisely because the floor exists
specifically for a format whose *word* is smaller than 16 bytes
(`PVRTII4BPP`, 8-byte words) and `UBC1` is the first *block* format at that
same 8-byte size. Swept across all three EU packages
(`crates/game/examples/vita_gxt_ubc13_extent.rs`): the plain
`ceil(w/4) * ceil(h/4) * unit_len` formula, with no floor at all, closes on
**835 of 835** `UBC1` textures and **957 of 957** `UBC3` textures found
across base+DLC1+DLC2 (more than the base package's own 505/493, which is
what `docs/formats/README.md`'s and this page's own corpus counts are scoped
to). Every shipped `UBC1` chain has `mips = 1` and a base level of at least
64x64 (16x16 blocks), and every `UBC3` chain that reaches a single 4x4-block
level is already exactly 16 bytes there (`UBC3`'s own block size), so **the
16-byte floor case is genuinely unexercised by the shipped corpus for either
format** - it is applied anyway (`Format::unit_len` feeds the same
`level_len` every other block format goes through) for consistency, since a
floor that never fires cannot be wrong on the files that exist, and there is
no reason to special-case these two out of a check every other block format
in this module passes through.

**The tiling order is confirmed by the same "decode both ways and look at the
picture" method this page already used for `UBC2` and `U8U8U8U8`, and no HD
`.gtf` twin exists for either format to check against numerically** -
`crates/game/examples/vita_gxt_ubc13_hd_oracle.rs`, the same cross-title
oracle that gave `PVRTII4BPP` its 3.83-of-255 median, finds **0 same-name
same-size pairs** across all three EU packages for `UBC1` or `UBC3` - these
998 files are book/manual pages and front-end callouts, not the shared
circuit or roster art the DLC re-ships from Wipeout HD, so there is nothing
for either format to be twinned against. So the picture check is the only
oracle available,
and it discriminates cleanly because BC has no bilinear upscale to smooth a
wrong answer the way PVRTC does:

- **`UBC1`**: `data/Books/Manual/Pages/02/001.gxt` (1024x1024, one level, the
  electronic manual's own title page). Raster block order decodes to
  scrambled horizontal noise; twiddled order renders the full page crisply -
  the "WIPEOUT 2048 - MANUEL" heading and cover art, legible right down to
  the sponsor logos on the in-art billboards. Roughness (mean adjacent-texel
  delta, the same metric `U8U8U8U8`'s smoothness check uses) is 3.56
  twiddled against 5.57 raster, 1.56x - smaller than a clean win alone would
  suggest, because BC1 already compresses fine detail; the picture is what
  carries this, not the number.
- **`UBC3`**: `data/FE/NewImages/TinyCallout_MP.gxt` (512x256, one level, the
  front-end's "MULTIPLAYER / TOUCH TO START" callout). Raster order decodes
  to noise with fragments of the red/white text bleeding through; twiddled
  order renders the callout legibly, including a controller icon and the
  callout's own border outline that only become visible once alpha
  composites correctly - BC3's interpolated ramp reproduces the punch-through
  edge exactly the way `bcn::dxt45` already does for HD's own `.gtf` copies
  of BC3 art. Roughness is 2.09 twiddled against 4.08 raster, 1.95x.

Both renders are pinned in `crates/texture/tests/gxt_ground_truth.rs`
(`ubc1_decodes_to_something_a_human_can_check`,
`ubc3_decodes_to_something_a_human_can_check`) and written to a `.png` under `data/shots/`. The
roughness numbers above are not part of that pinned test - they come from
the scratch probe `crates/game/examples/vita_gxt_ubc13_picture_check.rs`,
which also writes the raster-order control PNGs
(the control PNGs the probe writes under `data/shots/`)
that are the actual evidence for the twiddle claim on these two formats -
the ground-truth test only renders the correct decode. `UBC1`'s own
check cannot reuse `UBC2`/`UBC3`'s shared `render_checkerboard` helper - BC1
has no alpha channel at all (`bcn::dxt1` always decodes opaque), so the
helper's "not every texel opaque" flatness assertion is the wrong invariant
for it; `UBC1`'s test checks colour diversity and full opacity instead.

**Why 88 and not the 92 `PVRTII4BPP` holds**: no cross-title numeric oracle
exists for either format (unlike `PVRTII4BPP`'s 2,284 HD-paired textures), so
this rests on a picture check plus a roughness metric: the picture check is *legible running
text at multiple sizes* on two independent files with two independent block sizes, and the length
arithmetic had a real edge case (the 8-byte-block floor) to fail on and didn't.

## `U8U8U8`: the last format byte, two measured claims and one chosen, not measured

**Confidence 70 for tiling and packing, added 2026-09-16. Channel order
carries no score - it is chosen, not measured, per this project's own rule
against scoring an unverified pick as if it were evidence.** `0x98`, 13
files, all `Data\FE\NewImages\scepresents\scee_presents_<language>.gxt`
(512x64, one level each) - the Vita's per-territory "Sony Computer
Entertainment presents" splash. `oag_texture::gxt::Format::Rgb888`,
`unit_len` 3 bytes, no block grid, the same shape [`Format::Argb8888`] is
except one byte narrower.

**Measured claim 1: 3 tightly-packed bytes a texel, no floor.** `width *
height * 3` matches the declared texel length exactly on all 13 files
(`crates/game/examples/vita_gxt_u8u8u8_extent.rs`) - the same verification
`Argb8888`'s own unfloored arithmetic rests on, not assumed by analogy to it.

**Measured claim 2: the tiling order.** Confirmed the same way as every
other format on this page: raster order decodes to noise; twiddled order
(texel granularity, the same [`twiddle`] algorithm `U8U8U8U8` uses) renders
"Sony Computer Entertainment presents" crisply, right way up, on every one
of the 13 files sampled (`crates/game/examples/vita_gxt_u8u8u8_picture_check.rs`).

**The channel order is inferred from the swizzle rule above, not seen.** Every texel of all 13 files
has `max(byte) - min(byte) == 0`: the art is grey line work, so no picture here can tell one order
from another. The decoder reads `SWIZZLE3_RGB` as `B, G, R`.

**The decode is kept anyway, not withheld pending that corroboration** -
worth stating outright, since a chosen-not-measured field is exactly the
shape `CLAUDE.md`'s "never invent what the assets already author" rule
warns against. The difference here: every permutation of the three bytes
produces the *bit-identical* output on 100% of the shipped corpus (max
channel spread 0 on all 13 files), so this is not a stand-in painted over
missing data - it is one specific, disclosed reading of data that happens
to be unable to distinguish itself from five others on the only evidence
available.

## Lightmaps: 972 `-lmap.gxt`, all `UBC3`, decode with alpha (2026-12-08)

**Confidence 90.** Every `*-lmap.gxt` in the five archives that carry them (base 477, `dlc1` 284, `dlc2` 180, the
v1.04 patch's `data2` 31; 972 files, one texture each) is `UBC3` with format word `0x87000000` (no swizzle bits), 512,
1024 or 128/64 square, with a full mip chain. The BC3 alpha ramp (`bcn::alpha_ramp`, both the 8- and the 6-value mode)
carries the baked sun-occlusion mask: 255 lit, 0 baked dark. **All 972 decode; 957 carry alpha on thousands of texels.**
The 15 that carry none (at most 5 texels non-zero) are named in
`every_2048_lightmap_is_bc3_and_carries_alpha_but_the_named_few` (`crates/texture/tests/gxt_ground_truth.rs`): three
Altima `tracksurface`, one Sol, two Subway, one Tower, six Modesto Heights `section4`, one Vineta K, one Tech De Ra.
**Moa Therma's and Ubermall's 82 lightmaps (17 in base, 65 in `dlc1`) all carry alpha** (fewest non-zero texels 2,154
of a 64 x 64 file; the 1024 ones 290,000 to 970,000). The `0x83000000` (`PVRTII4BPP`) files that match `lmap` in a path
are `*normalmap.gxt`, not lightmaps.

So a black 2048 sun-occlusion atlas under a craft on those two circuits is **not** a GXT decode fault: a CPU read of
the texels under the craft (Ubermall, craft at `(55.2, 138.5, -211.7)`, the model `psp2::build` makes) finds 67 of 106
nearby road triangles at alpha 255 and 38 at 0, and a `textureLoad` in ours' occlusion pass shows the bound texture is
the 1024-wide lightmap. What blacks the layer is the pass's draw set and order
(`docs/ghidra/functions/vita-2048-eu-v104/ship-shadows.md`, "Why ours' layer 0 reads black").

## Mip chains

A file's mip chain is what the engine binds (2026-12-23). `ModelTexture::from_gxt` decodes every level and
carries them as `Texels::Authored`, which `upload` writes as they are: the GPU texture has the file's level
count, so nothing samples below the last level the file holds. Level selection is unchanged
(`Texels::Chain` would also turn on the PSP's slope law). A `mip_count` cap still applies, so 2048's
one-level Zone track skins stay one level. A one-level file gets the renderer's box-filtered chain, as
before. A count past 1x1 is clamped.

Census over all five unpacked 2048 archives (`base`, `patch-v104`'s `data1` and `data2`, `dlc1`, `dlc2`):
11,499 files author a chain and 1,411 one level; no chain fails to decode and none declares more levels than 1x1 allows. Of the
thirty `zoneMode*` files the base package's author 7 levels and the patch's fifteen track skins author 1.

**Who goes through it** (confidence 90, read off the callers):

| Caller | Effect |
| --- | --- |
| `psp2::build` and `decode_shared`: circuit and craft albedo, normal maps, lightmaps, skies, glow maps, HD/Fury content in 2048's packages | authored levels |
| `alpha_product` (the `constantspecular` family's picture) | the product is taken on every authored level |
| Zone stage textures (`from_container`) | authored levels, capped at one for the track set |
| sprites, flares, ribbons | already read the file's levels (`Gxt::lower_levels_rgba`), unchanged |
| HUD, menus, loading screens (`oag_texture::decode`) | base level only, unchanged |
| flat constants, sky reflection map | built from a constant or the base level, unchanged |

All three upload paths take the same levels: desktop and web upload them through `mesh_render`'s `upload`
(the web sink installs nothing), and the ASTC re-encode applies only to block-compressed textures, which a
`.gxt` never is here.

Test: `crates/mesh-render/tests/psp2_authored_mips_ground_truth.rs` builds Altima through the texture sink
and reads the levels back off the GPU.

**The other titles** (2026-12-23): **ported**. Omega re-ships these pictures as
`.gnf` and HD as `.gtf`, and both now use `Texels::Authored` where their blocks
cannot be bound ([gnf.md](gnf.md), "Mip chains"; [gtf.md](gtf.md), "The mip
chain is the disc's").


## Coverage

`oag_texture::gxt::coverage` claims the header, the descriptor table and
every texture's own texel span. `Gxt::parse` already checks that the header's
own texel-span field equals `descriptors_end` on one side and `data.len()` on
the other before it accepts a file at all, so there is no room for a gap once
a file parses - and the sweep confirms it rather than only trusting the
parser's own check: **100.00%** of all 9,910 `.gxt` files in the base
package, 1.59 GB, `crates/texture/tests/gxt_coverage_ground_truth.rs`.

## Wired into the sprite loader

`oag_hud::sprite::Image::decode` tries `.gxt` as a fourth branch alongside
the PSP `.mip`, PS2 and PS3 `.gtf` readers, so a HUD sprite reference that
resolves to a shipped `.gxt` entry decodes to real pixels through the same
`Sheet` every other title's HUD uses. See
[2048-hud.md](2048-hud.md#what-is-not-done) for why nothing draws in a race
yet regardless.

## See also

- [gtf](gtf.md) - the PS3 sibling this module's doc comments compare against
  throughout, and the source of the shared `oag_texture::bcn` block math
- [2048-hud](2048-hud.md) - what this format unblocks and what it does not
- [2048-status](2048-status.md) - where this fits in the wider probe
