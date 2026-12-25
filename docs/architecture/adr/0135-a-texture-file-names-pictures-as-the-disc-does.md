# ADR-0135: A texture file of our own names pictures as the disc does

## Status

Accepted (2026-12-25). All titles come in one release: nothing merges before every title reads
its table.

## Context

Today a modder replaces a picture by writing an emulator's number for it (`textures.ini` for
PPSSPP, a file name for PCSX2). Each number works on one platform. We want one form that names a
picture as the game's disc does, on every title.

## What it looks like

A mod has `oag-textures.toml` beside `oag-mod.toml`:

```toml
[toml-schema]
location = "https://openantigrav.pages.dev/mods/schemas/v1/textures.tosd"
version = "1.0.0"

[wipeout-pulse]
"data/fe/images/pulse_logo" = "art/logo.png"
"data/ships/feisar/textures/texture1" = "art/feisar.png"
"data/ships/auricom/textures/texture1@data/ships/auricom/ship_fe" = "art/auricom-menu.png"  # PSP and Pure only
"#F47C198E" = "art/big-picture.png"

[wipeout-pure]
"data/fe/images/fetextures" = "art/menu-icons.png"
```

## The rules

1. **One table per title**: `wipeout-pulse`, `wipeout-pure`, `wipeout-hd`, `wipeout-2048`,
   `wipeout-omega-collection`. Two tables may point at one PNG.
2. **The name** is the disc's path. Capitals do not matter, `/` and `\` are the same, and the file
   ending is left off (only a picture or model ending: the dot in `caustics/save.03` stays). So one line finds `.tga` on PSP, `.pct` on PS2 and `.gtf`, `.gxt` or `.gnf`
   on the others. Omega's `texturesps4` folder counts as `textures`.
3. **`name@model`** narrows a name to one model file, for the few names that mean two pictures. The
   model is a path or, when it has no known name, its `#` number. **PSP and Pure only.** A PS2
   texture set is decoded before any model asks for it, and the HD, 2048 and Omega decoders are
   given the picture's path alone, so a line with `@model` there is refused with a message.
4. **`#` and eight digits** is for a picture with no known name. It is the number the disc stores
   instead of the name. It works on one platform, because the file ending is part of it.
5. **A skin block** (the alternative and Eliminator ship paint) is `name:1` to `name:4`.
6. **A platform table** such as `[wipeout-pulse.ps2]` beats the title's table. Only needed when the
   PSP and PS2 layouts differ.
7. **Pictures** are PNG with normal alpha, at most 4096 a side and 16 MiB (chosen; player skins
   stop at 2048 and must be square, but disc pictures are not and packs go larger). Keep
   the shape of the original. A font needs a whole multiple of the original size. We build
   the smaller copies (mips). The alpha takes whatever part the disc's alpha takes: on a 2048
   hull it is the glow mask, so an opaque picture there glows.
8. **Which way up.** A menu or HUD picture reads as it shows on screen. A model picture has the
   rows of the disc's file, which the model's coordinates are written for; on HD these differ
   (a `.gtf` sheet picture is stored bottom up and turned over for the screen).

The engine needs no list of names to run. It compares what you wrote with the path a model
carries, or hashes it with each picture ending and compares that with the disc's number.

## How it sits with what exists

- `textures.ini` and PCSX2 folders are read as before.
- **Two mods that change one picture: the higher one wins.** This holds for every mod, whatever
  kind of file it has ([mod order](../../tools/mods.md#mod-order)). They share one pack stack
  (`oag_texture::replacer::Stack`), asked in mod order.
- **Inside one mod** that has both this file and `textures.ini` (or a PCSX2 folder), this file wins.
- **Where a new mod stands** before the player sets an order: in search order. Mod folders come
  before the texture pack folders, so it is above packs kept there. A pack added into a mods folder
  (ADD GAME, DLC OR MOD does that) stands by its file name, above or below. A mod that has both
  files counts as a pack and takes its date from its name. A modder can tell a player: "On the
  MODS page, use ORDER to move me above the texture pack."
- The `overrides/` folder ([asset-layers.md](../asset-layers.md), ADR-0061) swaps a **whole disc
  file** for another of the same format. This file swaps **one picture** for a PNG, also one
  inside a model. Both use the same path rule. A picture entry applies after an override.
- It changes drawing only. Nothing reaches the simulation, replays or the LAN fingerprint.

## Finding a name

`oag-unpack textures <your disc> <folder>` writes a page with a small picture, the
size and the line to copy for every picture on your own disc, with no emulator. `--check <mod>`
lists lines that match nothing on that disc. The output holds game art. It stays on your machine.

On PSP, PS2 and Pure the disc stores numbers, not names. The tool ships no list of names taken
from discs. It reads names from your disc's own files and tries your disc's folders with your
disc's file names. The rest show as `#` numbers with their picture. On HD, 2048 and Omega it
builds every model and lists as a model's picture what the loaders ask the packs for. A right name you got elsewhere works too.

## What can use it, and what it costs

Place counts are about, from a search, not a read.

| Titles | What is needed | Size |
| --- | --- | --- |
| Pulse PSP, Pulse PS2, Pure | the pack hooks exist but receive bytes only; pass the name (and model) to each, about 10 places | M |
| HD/Fury, 2048, Omega | hooked where models and sheets decode `.gtf`, `.gxt`, `.gnf`; not effect modules or particles (below) | done |
| Listing tool | walk the archives, decode, write the page | S to M |

Pure's menu fonts keep the disc's picture, as they do with emulator packs. Particle
(`.pob`) pictures have no hook. On HD, 2048 and Omega a PNG takes several times the video memory
of the disc's compressed picture, which may limit large sets on small machines.

## Deliberately left out

Sounds and models, one PNG per mip level, cube maps, normal and light maps, animation, movies,
matching by what a picture looks like, and converting emulator packs into this form.

## What HD, 2048 and Omega read

Hooked: a model's colour pictures (albedo, the colour of a tinted or alpha-product pair) and
every front-end and HUD sheet picture and font (a marked atlas checked in each title's menus; on
Omega the title face `helvb` wants a 2048 x 1024 multiple, and a wrong one is refused with a line). Model pictures are kept from the disc where a
slot may hold data: the second slot, lightmaps and normal maps. **Not hooked** and drawn from the
disc (advert billboards are models and do read the file): the effect pictures the race reads by its own names (noise, shadow, sun flare, caustics
and the like), particle sprites, the canvas atlases 2048's and Omega's front ends cut pictures
from, and the few `.gnf` Omega's front end turns over itself. The listing tool offers none of
them, and `--check` says so of a line naming one.

- A menu picture can exist twice under one name. HD's Ship Select thumbnail has a 256 x 64 copy
  and a later 126 x 64 one; the grid draws the later, so the replacement is its shape.
- Some disc pictures are larger than 4096 a side: Omega's Assegai hull pictures and
  `track_de_ra` are 8192 square. The 4096 limit holds: such a picture is replaced at up to 4096,
  drawn in its place and less sharp than the disc's. A replacement is at most half that, and a 4096 picture can pass
  the 16 MiB file limit (a hull picture was 18 and 22 MiB as PNG; 2048 square fits).
- A replaced menu picture moves others on the sheet. A 2048-wide logo widened HD's sheet from
  1026 to 2818 texels (about 34 to 92 MB). A sheet past 4096 texels with pack pictures is rebuilt
  with each capped at four times the disc's size.
- Measured 2026-12-25 with disc pictures replaced by their own copies (4x on HD and 2048;
  Omega's 8192 hull pictures halved twice): menus and race frames match the disc's. The race
  frames compare the hull only on HD and Omega, hull and road on 2048. Loading an HD race with the player's two hull pictures
  at 4096 took 0 to 60 ms longer than without (release build, four rounds of 0.67 to 1.1 s).
  Each such picture is 85 MiB of video memory with its mips, against under 1.4 MiB for HD's
  compressed 1024 (Omega's own compressed 8192 hull picture is about 85 MiB already).

## How good the names are

Counted on 2026-12-25 from every picture **shipped** (not every picture seen): all disc archives
and DLC held, HD's update, 2048's patch and DLC, Omega's patch. PSP, PS2 and Pure count different
pictures by their pixels. The other three count file names.

| Title | Pictures | The tool shows a name | Name alone picks one picture | Same names elsewhere |
| --- | ---: | ---: | ---: | --- |
| Pulse PSP | 2,672 | 95 % | 93 % | EU and USA: all, same pixels |
| Pulse PS2 | 3,792 | 69 % | 68 % | has 2,617 of PSP's 2,732 names |
| Pure | 3,423 | 87 % | 87 % | EU and USA: all, same pixels |
| HD/Fury | 7,156 | 100 % | 100 % | 4,293 of PSN HD's 4,325 names are on the disc |
| 2048 (EU) | 12,572 | 100 % | 100 % | USA's 11,348 are all in EU |
| Omega (EU) | 13,969 | 100 % | 100 %, but 2 names | one release held |

- "The tool shows a name" is what the listing tool above can find from that one disc.
  The last column counts names known from any disc.
- Every picture without a name has a `#` number that means only that picture. EU and USA agree on
  every number both discs have.
- `name@model` tells apart every ambiguous picture on PSP and Pure (some need the model's `#`
  number). On PS2 31 pictures have only ambiguous names.
- Omega has 2 names (in Modesto Heights) with one picture in `textures` and another in
  `texturesps4`. A line that writes `texturesps4` finds only that one. The other cannot be picked
  alone yet.
- A match on pixels would not replace names: only 795 of PSP's 2,671 pictures are pixel for pixel
  on PS2. Many PS2 pictures are another size under the same name.
- **2048 and Omega: checked.** They share 3,553 names, so one line often serves both. **HD:
  checked, differs** for ships: HD has `data/ships/...`, 2048 and Omega
  `data/art/published/hdships/...`. All three share 806 names, mostly menu and effect pictures and
  adverts.
- Pulse and Pure share only 69 known names, and 43 of those have the same pixels.
- Not counted: font atlases and pictures stored inside other files on HD, 2048 and Omega, and 102
  pictures inside PS2 `.vex` files (the engine reads PS2 model textures from separate sets).

## Consequences

- One form for all titles, and a modder needs no emulator.
- Names are not one for all titles. A mod for two titles usually writes two tables.
- We must keep the name rule stable: changing it breaks mods.
- A disc ships pictures no model we load draws: a line naming one does nothing. On Pulse PSP the
  `livery...` pictures of a hull are such (no hull in Ship Select or a race draws them).
- PSP hull paint is in `texture1` to `texture4`, PS2's is one `all_textures` sheet and Pure's is in
  `..._shinemap` pictures, so a mod that repaints a ship on several of them writes each name.
