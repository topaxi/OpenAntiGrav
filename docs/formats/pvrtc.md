# PVRTC-II 4bpp: Wipeout 2048's block texture format

**Confidence: 95 for the word layout, the colour expansion and the bilinear and
punch-through modes; 85 for which word's flag governs a texel; 80 for the
local-palette table's orientation.** The scores are for this decoder's reading
of a public specification, checked against the disc (below). They are not for
anything recovered from an executable.

`oag_texture`'s decoder (`crates/texture/src/pvrtc.rs`) was **written from the
public specification alone**: the [Khronos Data Format Specification
1.4](https://registry.khronos.org/DataFormat/specs/1.4/dataformat.1.4.html),
chapter 24, "PVRTC Compressed Texture Image Formats". That chapter states it is
derived from Imagination's PVRTC Texture Compression User Guide. The author read
no other PVRTC decoder's source. Section, table, figure and equation numbers
below are that document's.

The container that carries these words, `.gxt`, is described in
[`gxt.md`](gxt.md). This page covers the words themselves.

## The word

Each word is 64 bits, little-endian (24.1). One word covers a 4x4 texel block
of modulation data. It also holds one sample of each of two low-resolution
images, A and B, centred on texel `(4X + 2, 4Y + 2)` (24.2).

| Bits | Field | Source |
| --- | --- | --- |
| 63 | `Op`: 1 opaque, 0 translucent, for both colours | Table 193 |
| 62..48 | Colour B | Tables 193, 194 |
| 47 | `H`, the hard transition flag | Table 193, 24.4.1 |
| 46..33 | Colour A | Tables 193, 194 |
| 32 | `M`, the modulation flag | Table 193 |
| 31..0 | Modulation: texel `(x, y)` of the block at bits `2(4y + x) + 1 .. 2(4y + x)` | Table 187 |

| Colour | `Op = 1` | `Op = 0` |
| --- | --- | --- |
| B (62..48) | R5 G5 B5 | A3 R4 G4 B4 |
| A (46..33) | R5 G5 B4 | A3 R4 G4 B3 |

Each colour is widened to ARGB 4555 (24.2.4):

- A 4-bit channel `C3C2C1C0` becomes `C3C2C1C0C3`.
- A 3-bit channel `C2C1C0` becomes `C2C1C0C2C1`.
- An opaque colour's alpha is `0b1111`.
- Colour A's 3-bit alpha pads with a 0 (24.2.4). Colour B's pads with a 1 (24.4,
  new in PVRTC2).

Where a mode takes a colour directly, it goes from 4555 to 8888 by replication
again (24.4.3): `C4..C0` becomes `C4..C0 C4C3C2`, and alpha `A3..A0` becomes
`A3..A0 A3..A0`.

## Decoding a texel

`XLow = floor((x - 2) / 4)` and `YLow = floor((y - 2) / 4)`. The offsets
`xr = (x - 2) - 4 XLow` and `yr = (y - 2) - 4 YLow` run 0 to 3 (24.2.3). Word
coordinates wrap toroidally. A level one word wide or tall takes both wrapped
samples from that one word: 24.2.3 states this as PVRTC2's behaviour, and
PVRTC2 has no two-word minimum (24.4).

Two flags pick one of four modes (Table 195):

- `H` is bit 47 of `W(XLow, YLow)`. 24.4.1 stores it in "W(XMod, YMod)" for a
  region that straddles four modulation blocks. Figure 64 draws that region as
  the 4x4 square centred on the corner the four blocks share, which is exactly
  the set of texels with one `(XLow, YLow)`.
- `M` is bit 32 of the texel's own word, `W(floor(x / 4), floor(y / 4))`.
  24.4.1 pairs `H` with "the relevant modulation flag M for the texel
  subregion", the 2x2 piece of the region inside one modulation block.

| `M` | `H` | Mode | What a texel is |
| --- | --- | --- | --- |
| 0 | 0 | Standard bilinear | Image A and B by Equation 10, blended by Equation 11 with weights 0, 3, 5, 8 (Table 190) |
| 1 | 0 | Punch-through alpha | As above, with weights 0, 4, -, 8; modulation `0b10` is transparent black `(0, 0, 0, 0)` (24.4; PVRTC1 kept a 50:50 colour) |
| 0 | 1 | Non-interpolated | The texel's own word's colours in 8888, blended with weights 0, 3, 5, 8 (24.4.2) |
| 1 | 1 | Local palette | One of the four surrounding words' eight colours, by Table 196 (24.4.3) |

Equation 10 weights the four samples `(4 - xr)(4 - yr)`, `xr(4 - yr)`,
`(4 - xr)yr` and `xr yr`. That gives a 5.4 fixed-point colour channel `C`,
which becomes 8 bits as `floor(C / 2) + floor(C / 64)`. An alpha channel is
4.4 fixed point and becomes 8 bits as `C + floor(C / 16)`. Equation 11 is
`floor((A (8 - w) + B w) / 8)` on every channel, alpha included.

### Table 196 and its worked example

The decoder reads Table 196's column headers as `(xr, yr)`. Under that reading
the section's own invariant holds: column `xr = 0` reads no word at `XLow + 1`,
and row `yr = 0` reads none at `YLow + 1`. Read the other way, the table breaks
the invariant. The unit test
`table_196_honours_the_stated_column_and_row_invariant` asserts both.

The worked example after the table says modulation 3 at "pixel position 0,1"
(offset 2,3 from the top left of block `P`) selects `B(XLow + 1, YLow)`. It does
not fit the table cleanly (counted 2026-11-28 by parsing the table out of the
specification's text):

- Read in the column headers' own notation, it contradicts the column it names:
  the column headed `0,1` gives `B(XLow, YLow + 1)` for modulation 3, whichever
  order the headers are in.
- Read by its offset (`xr = 0`, `yr = 1`), it matches that cell only if the
  headers are `(yr, xr)`, so that the example and the headers use opposite
  orders. Headers read that way break the invariant in 12 cells; read as
  `(xr, yr)`, in none.

The decoder follows the headers as `(xr, yr)` and the invariant, and takes the
example as an erratum. The 80 stands: nothing measured moves it. **Unsettled**:
no shipped texel uses this mode ([gxt.md](gxt.md), "Two modes no shipped texel
reaches"). A decode of a crafted word set by Imagination's own tools could
settle it; whether those tools handle this mode is not checked.

The `(0, 0)` cell keeps standard bilinear's blends, `floor((5A + 3B) / 8)` and
`floor((3A + 5B) / 8)` of `W(XLow, YLow)`.

## Word order in a `.gxt`

24.4 says PVRTC2 words are stored in linear order. A `.gxt` does not do that. It
stores them in the same Morton order as its S3TC blocks: `y` in the low bit of
each interleaved pair, with the longer axis's remaining bits appended. That is
the order 24.2.2 calls reflected Morton (`crate::gxt::Twiddle`). This is
measured, not specified: the cross-title check below scores 34.60 when the
same payload is read in raster order. The grid is `ceil(width / 4)` by
`ceil(height / 4)` words, with no padding to two.

The unit test `gxt_words_are_untwiddled_before_decoding` places words with 24.2.2's own
`reflectedMortonOffset` listing rather than with `Twiddle`, so the two
implementations of the order check each other.

## Census and ground truth

Counts come from `crates/texture/tests/gxt_ground_truth.rs`, run 2026-11-28 on
2048's EU packages as extracted under `data/extracted/vita/PCSF00007/`:

| Archive | `.gxt` files | PVRTC-II 4bpp textures | Levels decoded |
| --- | ---: | ---: | ---: |
| `base/PSP2/data.psarc` | 9,910 | 8,430 | 8,430 base + 43,189 lower |
| `dlc1/PSP2/dlc1.psarc` | 1,344 | 906 | 5,316 |
| `dlc2/PSP2/dlc2.psarc` | 1,236 | 868 | 5,084 |
| `patch-v104/PSP2/data1.psarc` | 86 | 29 | 193 |
| `patch-v104/PSP2/data2.psarc` | 334 | 209 | 1,403 |

Every level decodes to `width x height` texels. None is refused. No level's
word grid has a side that is not a power of two, which `Twiddle` would alias.
The tests assert all of these counts.

No shipped texel uses the punch-through or local-palette mode
([gxt.md](gxt.md), "Two modes no shipped texel reaches"), so the scores for
those two rest on the specification alone. The unit test
`random_surfaces_in_every_mode_decode_to_the_pinned_texels` pins every texel of
random words in all four modes: it catches a change, it does not show a mode is
right.

**Cross-title check.** 2048's DLC re-ships HD/Fury's art, so the same texture
exists as a BC `.gtf` on the PS3 disc. This compares each mean absolute
per-channel difference (0 to 255) against HD's own decode, over 2,298 pairs
(`the_pvrtc_decode_agrees_with_wipeout_hd_s_own_copy_of_the_same_art`):

| | Median | p95 | Worst |
| --- | ---: | ---: | ---: |
| This decoder | 3.83 | 50.26 | 204.38 |
| Against HD flipped vertically | 10.01 | | |

The decoder that preceded this one scored the same on every one of the 2,298
pairs, to three decimals. It was removed because of where its code came from,
not because of its output. The checkerboard renders of
`data/fe/fonts/russianhud.gxt` and `data/fe/images/detonator.gxt` match it byte
for byte. A later comparison of the two, 2026-11-28, found them equal in all
four channels at every level of every texture in the census above. The pair
metric is RGB only. Alpha is also checked by the two metrics that weigh it, and both are identical to the earlier decoder's: the RGBA difference of
the narrow levels against HD, and the mip chains of the 338 effect textures
(mean 3.49, worst 22.23, alpha-weighted). The worst pairs are different art that shares a basename (several
circuits ship their own `billboard3`), so the median is the measure.

## Omega

**Checked, differs.** Omega's nine EU archives (base `data00` to `data04`,
patch `data05`, `data07` to `data09`) hold 46,005 entries. None of them is a
`.gxt`; 17,677 are `.gnf`. `oag_texture::gnf::SurfaceFormat` names BC1 to BC7,
8888 and a 16-bit format, and `omega_gnf_ground_truth.rs` refuses any other
format by name. Omega re-cooks 2048's textures for the PS4 GPU, so PVRTC
does not reach it. Counted 2026-11-28 by listing each archive's entries.
