---
status: ready-to-wire
titles: [2048]
updated: 2026-11-28
summary: "PVRTC decoder: slower than the one it replaced and panics on a zero size; Table 196 orientation is unmeasured"
size: M (40)
difficulty: medium (40)
---

# PVRTC clean-room rewrite: divergence notes

Behaviour notes for a fixer who must stay clean. The decoder is
`crates/texture/src/pvrtc.rs`, written from the Khronos Data Format
Specification 1.4, chapter 24 ([pvrtc.md](../../docs/formats/pvrtc.md)).

**A fixer lane reads only: the specification, the current decoder and its tests,
`gxt.rs`, `gxt_ground_truth.rs`, `pvrtc.md`, `gxt.md` and this file.** It does not read git history of the PVRTC
files before commit `99f33ef66`, any other PVRTC decoder's source, or the
`test-tail-3` paragraph of `docs/architecture/workspace-layout.md` (it describes
the removed decoder's internals).

Names used below:

- **new**: the current decoder.
- **previous**: the decoder removed in `bb6256461`.
- **reference**: Vita3K's PVRTC-II decode function (commit `07a35987`), built
  standalone and fed the same bytes.

Neither previous nor reference is an authority. Each note is judged against the
specification.

## Open

### What agrees

- **Every shipped texel, new against previous: 0 divergent textures, 0 divergent
  texels**, all four channels. 10,442 `PVRTII4BPP` textures, 63,615 levels,
  1,732,656,396 texels (base, DLC1, DLC2, both v1.04 patch archives).
- Reference against both, on the 53,176 levels with both sides 8 or more: 0
  differing texels.
- Shipped texels are 1,613,061,104 standard bilinear and 119,595,292
  non-interpolated. None is punch-through or local palette. So Wipeout HD's copies
  cannot arbitrate D1 or D5.
- **Which word's `H` and `M` govern a texel: no divergence found.** 10,240
  surfaces of random words (sides 1 to 256, every flag mix, non-square, below
  8x8): 0 differing bilinear and non-interpolated texels, new against previous.
  1,000 random surfaces with sides 8 to 128: reference equals previous
  everywhere. Agreement with a removed decoder is not evidence; the score of 85
  on `pvrtc.md` is unchanged.

Words below are 64-bit values, listed in row-major word order (stored in the
`.gxt` Morton order). Colours are `[r, g, b, a]`.

Omega: **checked, differs**. It ships no `.gxt` (`pvrtc.md`, "Omega"), so none
of this reaches it.

### D1. Punch-through texel: new is right, nothing to fix

- Input: four copies of `0x801f7be1aaaaaaaa`, 2x2 words, 8x8, any texel.
- Expected (24.4, "the output texel is set to transparent black"):
  `[0, 0, 0, 0]`.
- New: `[0, 0, 0, 0]`. Previous and reference: `[123, 127, 127, 0]`, which is the
  PVRTC1 behaviour of 24.2.5 (50:50 colour, alpha 0).
- In the random surfaces, all 863,579 punch-through texels differ this way and no
  other texel of that mode differs.
- Reach: 0 shipped texels. A player would see it only on content that used the
  mode, as a different fringe colour at cutout edges under filtering.

### D2. A side of 8 or more that is not a multiple of 4: new is right, nothing to fix

- Input: six copies of `0xffff7ffe00000000` (opaque white A, modulation 0), 3x2
  words, 10x8.
- Expected (24.4, any size greater than zero, stored at the next larger
  multiple): `[255, 255, 255, 255]` everywhere.
- New: as expected. Previous and reference: `[0, 0, 0, 0]` in columns 8 and 9;
  texel (7, 0) is white in all three. The same happens to rows 8 and 9 at 8x10,
  and to column 8 and row 8 at 9x9.
- Reach: 0. The 16 shipped levels with a side that is not a multiple of 4 all
  have that side under 8, and new and previous agree on such sizes.

### D3. Zero width or height: new panics (fix)

- Input: the crate-private decode of a 0x0, 0x8 or 8x0 level, any data.
- Previous: `Some` of an empty vector. New: panics (division by zero).
  Reference: not run, input outside the specification.
- Out of specification (24.4: "greater than zero") and unreachable today: the only
  caller takes its size from `Texture::level_size`, which floors each side at 1.
- Wanted: no panic. An empty result or `None`, with a test.

### D4. Fewer bytes than the word grid needs: new is right, nothing to fix

- Input: 8x8 with 24 or 0 bytes, 16x16 with 120 bytes, 4x4 with 0 bytes.
- New: `None`. Previous: a full-size image, the missing words read as zero.
  Reference: not run, input outside the specification.
- Unreachable through `.gxt`, which refuses a short level first.

### D5. Table 196 orientation: unsettled, needs a measurement, do not "fix"

- Input: `M = 1`, `H = 1`, 2x2 words, 8x8. With modulation 2 everywhere:
  `0x805f8801aaaaaaaa 0x815fa801aaaaaaaa 0x825fc801aaaaaaaa 0x835fe801aaaaaaaa`
  (modulation 3: replace the low half with `ffffffff`).

| Texel | `(xr, yr)` | Modulation | New | Previous and reference |
| --- | --- | --- | --- | --- |
| (3, 2) | (1, 0) | 2 | `[82, 0, 0, 255]` = `A(1, 0)` | `[148, 0, 0, 255]` = `A(0, 1)` |
| (2, 3) | (0, 1) | 2 | `[148, 0, 0, 255]` = `A(0, 1)` | `[82, 0, 0, 255]` = `A(1, 0)` |
| (5, 3) | (3, 1) | 3 | `[0, 82, 255, 255]` = `B(1, 0)` | `[0, 148, 255, 255]` = `B(0, 1)` |
| (3, 5) | (1, 3) | 3 | `[0, 148, 255, 255]` = `B(0, 1)` | `[0, 82, 255, 255]` = `B(1, 0)` |

(`A(dx, dy)` is Colour A of the word at `(XLow + dx, YLow + dy)`.)

- Over all 16 positions and 4 modulation values, 28 of 64 cells differ. New
  equals Table 196 with its column headers read as `(xr, yr)`, 64 of 64. Previous
  and reference equal the table with headers read as `(yr, xr)`, 64 of 64.
- Palette texels in the random surfaces differ at the rate those 28 cells predict
  (43.75%): 43.6% new against previous, 43.7% new against reference. Nothing
  suggests a second palette difference under this one.
- The invariant after the table (column `xr = 0` reads no word at `XLow + 1`, row
  `yr = 0` none at `YLow + 1`) holds for `(xr, yr)` with 0 broken cells and for
  `(yr, xr)` with 12.
- The worked example names "pixel position 0,1" (offset 2,3), modulation 3,
  `B(XLow + 1, YLow)`. The column headed `0,1` gives `B(XLow, YLow + 1)`, so in
  the headers' notation it contradicts the table either way. It matches the cell
  for `xr = 0`, `yr = 1` only with headers read `(yr, xr)`, the opposite order to
  its own pair.
- Not a word placement question: the non-interpolated texels of the corpus agree
  between all three decoders, so words sit where all three think they do.
- The score of 80 on `pvrtc.md` stands: nothing measured moves it.

### D6. Reference only, on levels the corpus has or could have

New and previous agree with each other on all of these.

- Levels with a side of 4 or less (10,439 shipped levels, 285,644 texels): the
  reference differs from both on 248,347 texels. Fed zeros after the level's own
  words, it returns non-white texels on a uniform white 4x4 level, so it reads
  past them. 24.2.3's wrap and the HD comparison of narrow levels (`gxt.md`, "A
  level under eight texels stores its own words") side with ours.
- A word grid with a side that is not a power of two (12x8): the reference
  differs from both. No shipped level has one.

### D7. Speed: new is slower (fix)

Both decode all 8,430 base-package textures (51,619 levels) from memory, one
thread, decode only, best of 5 each, turn about per level. Output is identical.
24 cores, loaded.

| Build | Previous | New | New / previous | Per texture p5, median, p95 | Load average |
| --- | ---: | ---: | ---: | --- | --- |
| `test` profile (what `test-data` builds) | 12.3 s | 34.7 s | **2.8** | 1.9, 2.8, 3.4 | 31 to 48 |
| `release` | 11.6 s | 21.0 s | **1.8** | 1.5, 1.8, 2.0 | 70 to 64 |

Split by level: mip 0 alone 9.3 against 26.0 s (`test`) and 8.9 against 15.9 s
(`release`). Trust the ratios more than the seconds.

## Next Steps

1. **Fixer lane, speed (D7).** Make the decode faster with byte-identical output:
   hash every level of the corpus before and after. Target: `test` profile 34.7 s
   to 17 s or less, `release` 21.0 s to 14 s or less on the same machine. Half a
   day. Confidence the target is reachable: 40.
2. **Same lane, one small item.** D3: no panic on a zero side, with a test.
   Under an hour. Confidence 90.
3. **Measure D5.** Write a PVR file holding D5's words and decompress it with
   Imagination's `PVRTexToolCLI -d`. Its manual lists `-d` and the `PVRTC2_4`
   format; that its decompressor handles local palette mode is **not checked**,
   and the tool is not installed here. First decode the same four words with
   `M = 0, H = 1`, so a wrong word order in the crafted file is not read as a
   table result. A cheaper first read: Table 196 and its example in other
   revisions of the specification, and Imagination's PVRTC user guide. A few
   hours. Confidence it settles: 40.
