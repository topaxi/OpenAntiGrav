# Player skins

Put a PNG in a folder and it is one more look of that team's ship in Wipeout
Pulse (PSP and PS2 discs) or Wipeout Pure (both PSP discs). It shows in Ship
Select after the team's own looks, under the file's name, with nothing to
unlock. The folder, the info file, the zip and OPPONENT PAINT are the same for
both; what differs for Pure is in "Wipeout Pure" below.

The original does the same with skins saved by its community:
[`custom-skins.md`](../ghidra/functions/psp-pulse-usa/custom-skins.md). This
engine reads PNG only; it never opens a PSP save, which is encrypted.

## The folder

```
<data folder>/oag/skins/wipeout-pulse/<team>/<name>.png
```

`<data folder>` is the platform's own, the one that holds `oag/mods`
(`~/.local/share` on Linux, `%APPDATA%` on Windows,
`~/Library/Application Support` on macOS). A checkout also reads
`data/skins/wipeout-pulse/`.

`<team>` is the team's name as the game spells it, in any case, with or without
spaces, `_` or `-`: `Feisar`, `AG Systems`, `EG-X`, `Goteki 45`, `Mirage`; the archive ids (`EGX`, `AG_Systems`,
`Mantis`) work too.

The folder is read when the menus open and again when Ship Select does.

| Limit | Value |
| --- | --- |
| Picture size | square: 256, 512, 1024 or 2048 pixels |
| File size | 16 MiB |
| Skins per team | 32 |
| Name | 32 characters, without `.png` |

A file over a limit, or one that is not a PNG, is skipped with one warning that
names it and says why. So is a folder that names no team. A skin that was
picked and has since gone leaves the normal paint.

## While Ship Select is up

The folders are looked at about twice a second, on a worker thread. A picture
saved while its ship is on screen repaints that ship within about a second,
with the turntable left where it was. A file that appears, goes or is renamed
changes the row. A file half way through being saved, or saved broken, keeps
the last paint that read, with one warning at most. In a split screen both
halves follow. A change to an info file counts as a change to its skin.

## The info file

`<name>.toml` beside `<name>.png` is optional
([`skin.tosd`](../../schemas/v1/skin.tosd)):

```toml
toml-schema = { location = "https://openantigrav.pages.dev/mods/schemas/v1/skin.tosd", version = "1.0.0" }

name = "Night Run"           # shown instead of the file name, 32 characters
author = "A N Other"         # shown under Loyalty as Variant by A N Other, 32 characters
description = "One stripe."  # 256 characters; not shown yet
team = "Feisar"              # only needed outside a team folder
game = "wipeout-pulse"       # or "wipeout-pure"; only ADD GAME reads it
modes = ["normal", "eliminator"]  # or ["all"]; ["normal"] when unwritten
```

`description` is read and checked, and no screen shows it.

The author's line stands in the panel's empty row under Loyalty, at the size of the skin's name. A
line wider than the loyalty bar is clipped to it and scrolls as a long menu value does
(`oag_ui::anim::marquee_offset`), from the last selection; on a split screen each half does so.
Without an author the row stays empty.

`--skin-template` writes a filled-in one beside its picture, and leaves one
that is already there. A file is at most 16 KiB. A field that is unknown, too
long or holds control characters is left out with one warning naming the file
and the field; the picture still works.

## One file

```sh
oag-game --skin-pack "Night Run.png"
```

writes `Night Run.toml` into the picture, as an `iTXt` chunk with the keyword
`OpenAntiGrav skin`, and leaves every other chunk byte for byte. The picture
then carries its own info. A `.toml` beside a picture wins over the text inside
it, as a whole file, never mixed.

A paint program that saves the picture again usually drops the chunk. So keep
the `.toml` while you paint, and pack last.

## A zip

A `.zip` of skins goes straight into the skin folders and is read where it lies,
with nothing unpacked:

- in a team folder, every picture in it is that team's;
- in `skins/wipeout-pulse/` itself, the team comes from the folder inside the
  zip (`Feisar/Night Run.png`, with at most one folder around the team
  folders), else from the info file's `team`.

A picture loose in `skins/wipeout-pulse/` also takes its team from its info
file. One with no team anywhere is skipped with one warning.

A zip may hold many skins, each with its `.toml` beside it or packed inside.
Where two have the same name, a loose file wins over a zip, and zips go by
name, so a pick survives moving a skin between a folder and a zip.

The picture and team limits count the unpacked size, as it is read. A zip is
looked at up to 256 files; names that climb out of it, links and zips inside
zips are ignored.

## Adding one from the game

ADD GAME, DLC OR MOD takes a `.png` whose info names its team (beside it or inside it) into that
team's folder, with its info file, and a `.zip` of skins whole into the title's folder. One that names
no team is asked about, "Which team is this skin for?", and goes into the folder of the team
picked. Which game comes first, from the first of these that answers:

1. `game` in the info, which `--skin-template` writes. An unknown value is left out with a warning.
2. Only one game has the named team.
3. Only one of those games is in the chooser.
4. Otherwise ADD GAME asks, "Which game is this skin for?".

The team buttons list the games' disc teams and, for Pure, each downloadable team whose pack is in
the DLC folder. The check's worker opens the packs for that, only when it has a team to ask about.
A long list takes a fourth column where three would pass the page's foot (a phone, with every
pack installed) ([launcher](../ui/launcher.md), "Adding a game").

## Wipeout Pure

The folder is `wipeout-pure`, and the team names are Pure's, the DLC packs'
teams included. Pure's original has no custom skins, so the layout is this
engine's.

```
<data folder>/oag/skins/wipeout-pure/<team>/<name>.png
<data folder>/oag/skins/wipeout-pure/<team>/classic/<name>.png   # the Classic league
```

A Classic circuit puts every craft in the team's `VR\Ship.vex` hull, which has
its own textures. A picture in `<team>/` does not fit it, so that race offers
only the pictures in `<team>/classic/`.

### The picture

A square of the usual sizes, in four quarters, **the right way up**. A quarter
holds one paintable texture of the team's hull: every embedded texture whose
name has none of `env`, `glow` or `lod`, sorted by name, read top left, top
right, bottom left, bottom right. A texture smaller than its quarter sits in
the quarter's top left corner. A 256 picture holds them at the disc's sizes;
a larger picture paints them at that multiple.

The disc's alpha is each texture's shine weight, so it is kept: the picture's
transparency is ignored.

```sh
oag-game <pure disc> --skin-template Feisar
oag-game <pure disc> --skin-template Feisar/classic
```

### Pure's Ship Select

Pure's Team Selection has no livery row. A team with at least one picture gets
one above its stats, `< NAME >`, stepped with Left and Right or a click on
either half; the first entry is the disc's own look. A team with no picture
looks as it did. The author's line, when the info file has one, stands on the
same row in the second stat column, and scrolls where it is too long.

The disc's looks keep the disc's three outline drawings. A player's picture is
drawn on the team's hull at the three drawings' angles, unlit, in the drawing's
place and fitted to its outline. The white outline is not drawn over it
(`preview::skin_still`). Saving the picture while it is shown
redraws it.

An active texture pack's pictures stand in for the disc's three drawings; a player's picture wins
over both.

The stat bars and texts belong to the team's slideshow, so a step through one
team's looks keeps the last picture until the painted one is ready (hundreds of
milliseconds). Another team's drawings and bars are never shown under the new
name past 12 ticks (0.2 s): a team change shows the disc's drawings as soon as they are
read and the painted ones when ready, and draws neither until then. A paint for a
team the cursor has left does not delay the next one.

## Modes

| Race | Offered |
| --- | --- |
| time trial, speed lap, single race, tournament, head to head | skins with `normal` |
| Eliminator | the mode's own paint, plus skins with `eliminator`, on the plain hull |
| Zone, Zone Battle | the mode's own paint only |

Stepping back to the Eliminator paint forgets an `eliminator` pick and leaves
any other stored pick alone.

`modes = ["zone"]` is refused with a warning. `Zone.vex` is another hull with
its own unwrap (read off Feisar's and Assegai's, both discs):

- on the PSP it names `texture1` to `texture4` at the race hull's sizes, but the
  parts lie elsewhere in them, so a race picture would land on the wrong parts;
- on the PS2 it has one 256x256 `Zone_ColourMap.tga`, laid out unlike the race
  atlas, plus `zone_engine.tga`.

A Zone skin would need its own picture: its own template from `Zone.vex`, and a
measured PS2 atlas placement for that hull.

## Opponents

**OPPONENT PAINT**, on the display page, sets what the other craft wear. It
applies from the next race.

- **ORIGINAL** (default) is the disc's rule
  ([`ship-skin.md`](../ghidra/functions/psp-pulse-usa/ship-skin.md), "The
  opponents' paint"): pick a team's Alternative or Eliminator paint and the
  field wears its own teams' version of it; pick the Concept model and the
  field flies it where a team has one. With a custom skin they race their
  normal paint.
- **RANDOM** is this engine's: each opponent takes one of its own team's normal,
  Alternative and Eliminator paints or your PNGs for that team, never the
  Concept model. The draw is seeded by the race, so a restart keeps it, and it
  is outside the simulation: no race outcome depends on the draw. In an Eliminator
  only your `eliminator` pictures are drawn.

With the Concept model picked, the two choices differ in one thing a race can
feel: under ORIGINAL an opponent flies its Concept hull, so its Plasma bolt is
released from that hull's muzzle. A replay recorded before opponents took paint, with a Concept
player, still opens (the muzzle is not in the state hash), and once such an opponent fires Plasma
the viewer says it stops matching the recording.

A LAN or online race is not affected.

**Known limit:** a replay keeps no id of a player's skin, your own craft's
included. It shows the disc's paints and none of your pictures.

## The picture

Four quadrants. The first three are the hull's `texture1` to `texture3`, each
**upside down**:

| Quadrant | Holds |
| --- | --- |
| top left | `texture1` |
| top right | `texture2` |
| bottom left | `texture3` |
| bottom right | nothing; ignored |

This is the layout of the community's editor, shipedit (confidence 92). The order
was first measured against its published screenshots (its pages give 256x256 and
the preview in the lower right, not the order), then checked on 2026-12-25 against
skins saved by the editor itself, drawn on their ships in Ship Select: on Feisar,
Goteki 45, AG Systems and Icaras the writing and numbers read the right way and
are not mirrored, and on the three with a preview picture of the finished ship
(Feisar, Goteki 45, AG Systems) the colours and the roundel, stripes and lettering
sit on the parts the preview puts them on. The previews are a few dozen pixels, so
they settle placement and not text. Some faces take their part of the picture
rotated, so writing is not always upside down in the file.

Transparency is ignored. A larger picture is
drawn at its own resolution. The hull's fourth texture is made from the three,
as the original does when a skin brings none
([`ship-skin.md`](../ghidra/functions/psp-pulse-usa/ship-skin.md)).

The original stores 16 colours per texture; this engine does not reduce a
picture.

## A starting picture

```sh
oag-game <pulse disc> --skin-template Feisar
oag-game <pulse disc> --skin-template Feisar --skin-template-out Feisar/Mine.png
```

writes the team's normal paint in the layout above. It is made from your own
disc, for your own use. `--skin-template` takes a team by any name its folder
under `skins/` would be taken by (`AG Systems`, `Goteki 45`, `EG-X`, `Mirage`,
or the id), in any case.

## The PS2 atlas

A PS2 hull has one 256x256 texture instead of four. The same picture is placed
in three of its quadrants and the rest of the atlas stays the disc's. Which
quadrant takes which texture was measured by edge correlation between the two
discs' art over all twelve teams:

| Teams | `texture1` | `texture2` | `texture3` |
| --- | --- | --- | --- |
| all but Assegai | bottom left | bottom right | top left |
| Assegai | top left | bottom left | bottom right |

PS2 artists put some engine and cockpit parts inside the painted quadrants
(Assegai's nozzle is one). A picture painted from the PS2 disc's own template
keeps them; a picture drawn for the PSP layout paints over them.

## Where a skin does not show

- A Zone or Zone Battle race, and an Eliminator unless the skin says
  `eliminator`.
- A LAN or online race: you race the team's normal paint, and Ship Select in a
  room does not offer your skins.
- A replay plays with the normal paint.
- Records, ghosts and loyalty name no skin.

Only Wipeout Pulse takes skins. The opponents' paint rule is data a title
declares (`RaceDefaults::opponent_paint`): Pulse's is measured; HD/Fury's own
rule (opponents match the player's variant) is wired separately, and Pure,
2048 and Omega declare none.
