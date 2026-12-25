# Player skins

Put a PNG in a folder and it is one more look of that team's ship in Wipeout
Pulse, on the PSP and PS2 discs. It shows in Ship Select after the team's own
looks, under the file's name, with nothing to unlock.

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

- A Zone, Zone Battle or Eliminator race: the mode decides the paint.
- A LAN or online race: you race the team's normal paint, and Ship Select in a
  room does not offer your skins.
- A replay plays with the normal paint.
- Records, ghosts and loyalty name no skin.
