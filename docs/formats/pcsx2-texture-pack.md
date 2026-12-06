# PCSX2 texture packs

**Status: the name law is read from PCSX2's source and measured (726 of the 771 names of the
Pulse pack reproduced from the disc, every palette hash); wired for Pulse PS2's `.vex` model
textures (ships, tracks) as an off-by-default mod.** A PCSX2 pack replaces a texture by **a
file name PCSX2 computes from the GS memory the texture sits in at the draw**, not from
anything in the file. This page is the name, its evidence and what is wired. Code:
[`oag_texture::replacement_pcsx2`](../../crates/texture/src/replacement_pcsx2.rs) (the name),
[`oag_texture::xxh3`](../../crates/texture/src/xxh3.rs) (the hash),
[`oag_texture::replacer::Replacements::pcsx2`](../../crates/texture/src/replacer.rs) (the
lookup). Test:
[`crates/texture/tests/pcsx2_pack_ground_truth.rs`](../../crates/texture/tests/pcsx2_pack_ground_truth.rs).
The PSP counterpart is [ppsspp-texture-pack.md](ppsspp-texture-pack.md); finding a pack is
[mods.md](../tools/mods.md), "Texture packs".

The one pack measured is **WipEout Pulse - PCSX2 Pack (2026-01-07)**, a fan pack in NR74W's
`WipEout Mods` download (`Texture Packs/WipEout Pulse - PCSX2 Pack (2026-01-07).zip`, 668 MB,
SCES-54748 only; its `Infos.txt` asks for PCSX2 v1.7.2389 or later, mipmapping off). Unofficial
and unlicensed; never committed (`data/`, gitignored).

## The layout

```text
textures/SCES-54748/replacements/<any folders>/<name>.png
```

PCSX2 lists `replacements/` **recursively** (`FindFiles ... FILESYSTEM_FIND_RECURSIVE`, and a
`replacements.zip` beside it), so the folders (`ships/feisar/`, `environments/...`, `fe/`,
`hud/`, `psys/`, `music/`) are the author's filing and mean nothing to the lookup. The pack's
31 `desktop.ini` files are Windows folder settings, not configuration. 771 PNGs.

## The name

Read from PCSX2 v2.9.146, `pcsx2/GS/Renderers/HW/GSTextureReplacements.cpp`
(`ParseReplacementName`, `CreateTextureName`) and `GSTextureCache.cpp`
(`HashCacheKey::Create`, `HashTextureLevel`, `PaletteKeyHash`). Confidence 90 (source read and
726 of 771 names reproduced; the remainder below).

```text
TTTTTTTTTTTTTTTT-CCCCCCCCCCCCCCCC-BBBBBBBB.png
texture hash     palette hash     TEX0 bits
```

- **`T`** is XXH3-64 (seed 0, default secret) over the texture's **GS blocks in block raster
  order**, the bytes as the GS memory holds them (swizzled inside the block), when the texture
  is at least one block wide and tall (`PSMT8` 16x16, `PSMT4` 32x16). Smaller than a block, or
  a format whose bits do not fill 32, it is hashed over the texels **read back row by row**
  (`rtxP`), because the block's padding is junk. Mip levels are hashed in as well when
  mipmapping is on; the pack asks for it off.
- **`C`** is XXH3-64 over the palette: 16 or 256 entries, **logical index order** (after the
  CSM1 reorder), each as the GS holds it, four bytes with alpha on the 0 to 128 scale. A
  texture with no palette has no `C` and PCSX2 writes the two-field form.
- **`B`** is `TEX0.PSM | TW << 6 | TH << 10` as eight hex digits (`TEXA` is zero for a palette
  format). The pack's names carry **bit 14 set**, the old `TCC`; PCSX2 clears it when it parses
  a name (`RemoveUnusedBits`), so the lookup does too. Each hash is parsed with `%llx`, so an
  older dump's hash with leading zeros cut (100 of the pack's names) is the same number.
- A lookup is the **exact name**: nothing falls back to a name without the palette hash.
- Other forms exist (`-r<w>x<h>` region names, `-mipN`); the pack has none, and this build does
  not look them up.

A name's `B` reads straight off the file: `00005553` is `PSMT8` (0x13), 32 x 32 once bit 14 is
cleared (`00001553`: TW = 5, TH = 5).

## What the disc's bytes become

A Pulse PS2 texture blob is the **upload packet**
([ps2-texture.md](ps2-texture.md)), so the GS memory the draw hashes is rebuilt by doing what
the packet does:

1. A `PSMT8` or `PSMT4` texture stored swizzled is a **`PSMCT32` host-to-local transfer** of half
   the size (a quarter of the height for 4-bit): the packet's texels written as 32-bit pixels
   through the CT32 block and column tables.
2. The draw reads the same pages as `PSMT8` or `PSMT4`: the blocks come out through the 8-bit
   (or 4-bit) block table. The 266 textures stored linear are a direct `PSMT8` transfer, written
   through the 8-bit column table.
3. The blocks are concatenated in raster order and hashed; the palette is the blob's, CSM1
   reordered ([`unswizzle_clut`](../../crates/texture/src/ps2_texture.rs)).

The tables are PCSX2's own (`GSTables.cpp`: `blockTable32`, `blockTable8`, `blockTable4`,
`columnTable32`, `columnTable8`). **The model reads back what the decoder unpicks on all 5,348
textures** (an independent check of both: the decoder's `psmt8_offset` and the GS tables
agree), asserted by the ground-truth test.

## Census (confidence 85)

Pulse EU PS2 (`SCES-54748`): 5,348 texture blobs in `WADS2.WAD` and `WADSP.WAD`, 3,727
distinct names. Against the pack's 771 names:

| | Reproduced |
| --- | ---: |
| palette hash `C` | 771 of 771 |
| `TEX0` bits `B` | 771 of 771 |
| texture hash `T` | 726 of 771 (94.2 %) |
| whole name | 726 of 771 |

Palette and bits match for every name, so the palette's order and alpha scale and the
`PSM`/`TW`/`TH` are right, and the CT32-to-`PSMT8` path is right for the 726.

### Not reproduced: runtime variants of nine disc textures

The 45 misses are not 45 textures the model fails to find. Every one of their palette hashes
matches **one** disc texture, and the 45 names fall on **nine** of them, many names each:

| Disc texture (shape, palette hash) | Pack names |
| --- | ---: |
| 128x8 `45c9a378...` | 22 |
| 128x32 `a2614202...` | 10 |
| 256x32 `b5c819cc...` | 6 |
| 128x32 `3ea008fc...` | 2 |
| 64x16 `88525ee8...`, 64x16 `ae6a881f...`, 64x128 `93e8a5c8...`, 64x8 `918fc1b1...`, 64x8 `6e3ba2cb...` | 1 each |

Same palette, same `TEX0` bits, different texture hash: the **game rewrites these textures'
texels at run time** (short, wide strips are the shape of drawn text), and PCSX2 dumped one
name per state it saw. The disc holds only the blank template, so no hash of the disc's bytes
can name them. Hashing them needs the texels the game writes, that is the draw of the text into
the texture, and **that is not wired**: the pack's PNGs for them stay unused. Their number is
small (45 of 771) and they are text and similar strips, not model textures. Confidence 80 (the
palette and bits agree for all 45 and the variants-per-palette pattern is plain; the writer
itself was not observed on PCSX2). The scratch sweep that prints them is
`sweep_the_unreproduced_names` (`OAG_SWEEP=1`).

## Is it the same on the other title?

The pack and the law are Pulse PS2's. **Checked, differs** for the PSP: PPSSPP hashes guest RAM
(close to the disc's bytes) with XXH64 and names a texture in an ini; PCSX2 hashes GS memory
after upload and names it by file. **Not checkable** for Pure, HD/Fury, 2048 and Omega: Pure
has no PS2 release, and the others are not PS2 titles (Fusion's PCSX2 pack exists in the same
download, a different game: a PCSX2 pack whose serial none of our titles ships is not offered at
all, `oag_game::mods`).

## Wired

`oag_mesh::mesh::ps2_textures::Ps2TextureSet::parse` asks the active pack
(`oag_texture::replacer::ps2`) for each texture of a model's set (ships, tracks) by
`name(blob)`; a hit is drawn at the picture's own size. A Pulse PS2 race with the pack on
loads its 771 names, replaces 53 textures and grows 18 of the track's texture slots
(`crates/game/tests/texture_pack_pcsx2_ground_truth.rs`).

Also asked, each by `oag_texture::replacer::ps2` on the blob it would decode: the ship skin
atlas swap (`oag_livery::ship_skin`, landing in a hull atlas of the disc's size or a whole
multiple of it), the glow strip (`oag_render::loading`), the HUD and front-end sprite sheets
(`oag_hud::sprite`; `PulseHUD.mip` is drawn 2048x2048 for the disc's 256x256) and a face's
atlas (`oag_ui::font::Atlas::from_pack`, read from the `.fnt`'s following entry). A race with
the pack on reports the sheet and a face from the pack (same test).

**Alpha**: PCSX2 dumps the GS's own alpha (0 to 128, 128 opaque; the HUD picture's tRNS tops out
at 128), so `Replacements::find_ps2` doubles it as `Ps2Texture::to_rgba` does. Without that the
HUD's bars drew at half strength (checked by screenshot, pack on against off).

The front end's main menu on a Pulse PS2 source, pack on against off (`--menu-page main
--screenshot`): the title bar, button strip and faces draw from the pack and read as the disc's at
higher resolution.

## Open

- **Mipmaps**: PCSX2 hashes the mip chain into the texture hash when mipmapping is on. The pack
  asks for it off and no Pulse PS2 texture authors a level; unchecked beyond that.
- **Pages other than `main`** and the garage were not looked at; they ask the pack by the same
  calls.
