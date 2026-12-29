# The save notice

While a save is slow, a small icon pulses in the top right corner; a save that fails says so and
can be tried again.

## What the originals show

Read from the discs' own UI XML and string tables, so the confidence in the table is in what the
files say, not in how they look on screen. What the originals were seen drawing as their icon is
under "The icon".

| Title | Where | What | Confidence |
| --- | --- | --- | --- |
| Pulse PSP | Pause and front-end `SaveSettingsProperly` screens | A screen titled `MSC_SAVING_PROFILE`; no input; a redirect ends it when the write ends | 85 |
| Pulse PSP | Race end, `Race End Save` | A screen with no text widget, only redirects | 85 |
| Pulse PSP | Save failed or card changed | Dialog `MSC_MSG_AUTOSAVE3`/`4` with `FE_CONTINUE`; autosave is then off, with no retry | 85 |
| Pulse PSP | Memory Stick access | The icon is `Data.wad` entry `0x075EFED6`, seen on the boot notice and the profile save dialog. The HUD model `Data\HUD\memory_stick_anim.vex` was not on either | 85 |
| Pulse PS2 | Memory card access | No icon on the autosave warning, card check, format, profile save or "SAVE OK" screens. The silent autosave was not seen | 80 |
| Pulse PS2 | Pause save | `MSC_SAVING_PROFILE` and `MC_AUTOSAVING` | 85 |
| Pulse PS2 | Strings | `TRC_SAVING`, `TRC_SAVE_OK`, `TRC_SAVE_PROF_AGAIN` and others read `Not Used`; `MC_SAVE_FAIL_RETRY` is "Save failed, retry?" | 90 |
| Pure | Race end | Lines "Autosaving profile", "Profile autosaved", "Autosaving ghost ship", "Ghost ship saved" | 85 |
| HD/Fury, Omega | Pause and race end | As Pulse's screens | 80 |
| 2048, Omega | Strings | `MSC_PROFILE_AUTOSAVING`, `TRC_SAVE_PROF_AGAIN`, `TRC_SAVE_GHOST_AGAIN`; no screen in the read XML places them | 60 |

No XML read authors a duration or a place for any of it.

2048 draws a picture of its own while a profile save is queued: `ICON_SAVE`, 64x64 at x 800, y 8
on 960x544, pulsing, with no words
([`save-icon.md`](../ghidra/functions/vita-2048-eu-v104/save-icon.md), confidence 90). It is the
one place and motion read from any of the games. Omega loads the same art and no draw of it was
found (checked, differs). HD/Fury ships two pictures, a profile and a ghost ship going to the hard
drive (`Data/FE/Images/saveIcons.gtf`, `_fury` under Fury), and places them on its `Save Warning`
and `Save Photo Icon` screens (85); whether an ordinary save draws them is not established.

2048 and Omega carry the same ids, so one [`SaveWords`](../../crates/title/src/save_words.rs) table
serves them and HD/Fury (checked, applies; ported).

## What the engine does

The model is [`oag_ui::save_notice`](../../crates/ui/src/save_notice.rs): plain state over ticks,
with no thread, clock or file, so another build's writer can feed it. It answers a box and an
alpha for the icon, and each host supplies the picture.

- A save still running after 30 ticks (0.5 s) raises the icon. It stays at least 60 ticks. A
  shorter save shows nothing, and nothing says that a save finished. These times are chosen, not
  measured.
- The icon is raised by the records, ghost, settings and automatic replay writers.
- A failure of those, of the race music's place, of a pilot file or of KEEP shows at once, however
  fast it was.
- A failure is asked about, with two answers, once the menus are on top with no other prompt open,
  never while something is driven. Trying again writes the same data; the other answer and Escape
  leave it. A failure at quit is only logged.
- While something is driven, a failure reads `SAVE FAILED` on a tab at the top edge, centred, low
  enough to clear the split screen pickup icon. In the menus it stands flush in the lower right
  corner, directly above a footer hint or the menu ticker where one reaches it.
- The disc's words are used for the question where the booted title has them (the table above);
  settings, replay, pilot and KEEP failures have no disc wording, and a title with none reads the
  project's own `OAG_SAVE_*` strings.
- Icon and words are part of the live window's overlay, so a headless capture never carries them.
- Writes on the frame thread (settings changed in a menu) cannot show a running icon, only a
  failure. A web build writes inline, so it shows failures only.
- The campaign editor and photo mode keep their own messages.

## The icon

The PSP originals draw their own Memory Stick (below), and Pure and Pulse on the PSP draw it as
measured. HD/Fury, 2048, Omega and Pulse on the PS2 share one size and motion, taken from 2048's
draw: 64/544 of the picture's height, pulsing between 16 and 255 of alpha over 96 pulse frames at
30 a second, starting opaque. The picture is 2048's 960x544 shape fitted into the window, so a 4:3
window puts it inside the band the menus and HUD stand in. In split screen it is drawn once, not
per view.

For those four the top edge is 8/544 down and the right edge 96/960 in, except where that covers
something. These moves are chosen, not measured, from stills of the menus and a race of each game:

| Title | Where | Move | Clears |
| --- | --- | --- | --- |
| Pulse PS2 | Race | top 72/544 | the record time |
| HD/Fury | Race | top 100/544 | the record panel |
| Omega | Menus | right 8/960 | the line under the page title and the tab row |
| Omega | Race | top 76/544 | the record panel |

Each title's picture and places are [`SaveIcon`](../../crates/title/src/save_icon.rs) data:

| Title | Picture |
| --- | --- |
| Pure | The Memory Stick in its program, read from the player's disc (below), RGB(17, 172, 208), 32x32 at (432, 60) of 480x272, the PSP's pulse |
| Pulse PSP | The Memory Stick of its `Data.wad`, entry `0x075EFED6`: RGB(51, 166, 185) over the menus, RGB(16, 172, 208) over a race (read from video), the same place and pulse, no backing |
| Pulse PS2 | The texture of `memory_stick_anim.vex`, its clear shape drawn white on a dark round backing. The inversion is chosen, not measured (below) |
| HD/Fury | The disc's `saveIcons` profile cell, the ghost cell for a ghost, the `_fury` sheet under Fury |
| 2048, Omega | The disc's `ICON_SAVE` |

A picture that does not read leaves our drawing in its place. Our icon shows only for a save
slower than about half a second, and for a failure always.

### What the PSP originals draw (measured in PPSSPP, confidence 85)

Filmed and GE-dumped on `pure-psp-eu`, `pure-psp-usa`, `pulse-psp-eu` and `pulse-psp-usa`.

- Both games draw the same 64x64 4-bit picture with a 16-entry RGBA palette, white with a grey
  edge, with no backing of its own.
- Pure tints it RGB(17, 172, 208). On the boot notice it is a 64x64 quad at (192, 162) of
  480x272. While the card is busy it is 32x32 at (432, 60): the data save at boot, the system
  save dialogs, and "AUTOSAVING PROFILE" after a race.
- Its alpha runs 255 down to 15 and back in steps of 20 at 30 a second, a cycle of 0.8 s (30 s
  filmed, 16 cycles).
- Pulse draws it RGB(51, 166, 185) on the boot notice (32x32 at (107, 104)) and in the profile
  save dialog, and RGB(16, 172, 208) on the after-race autosave screen, with the same pulse. The
  blue is sampled from a video of the USA pressing, not dumped, and its confidence is 65. Its own `Data.wad` holds the picture at
  entry `0x075EFED6` (name not recovered). `memory_stick_anim.vex` was not on the notice or the
  dialog.

Our Pure and Pulse draw the same icon on their boot notices, at the originals' places and with
the same pulse ("Boot notice").

**The PlayStation 2's Pulse is not measured.** Its disc ships no entry `0x075EFED6` and no
picture with those pixels. It ships `data/hud/textures/memstick` (128x128, a white Memory Stick
with a label window, also on the PSP), and its `MC_AUTOSAVING` string speaks of a "memory card
(PS2)", so either stick may be the wrong picture there.

A PCSX2 run of the EU pressing on a fresh memory card (2026-12-28, 100 frames at 2 a second)
showed the autosave warning, the card check, the format, the profile save and "SAVE OK": every
one is text only, with no icon (confidence 80). The silent autosave after a race or an options
change was not seen. `PRERACE.WAD`, which `oag-wad` refuses, is a PS2 voice bank
([ps2-voice.md](../formats/ps2-voice.md)), not an archive. Ours keeps the model's texture.

**Pure's picture is in no file of the disc's archives.** Over the EU pressing, decoded texels of
every entry of `Data.wad`, `FE.wad` and `FEData.wad` (2468 textures, whole pictures and rows) gave
no match, and the raw bytes of all 82 files match in the two `BOOT.BIN` only. `BOOT.BIN` is a
plain ELF on both pressings, `EBOOT.BIN` is encrypted. We read its palette and texels at offset
2638352 (EU), 2664976 (USA, disc version 2.00) or 2639440 (USA, disc version 1.04), 2112 bytes, and
use them only when their CRC-32 matches
([ADR-0136](../architecture/adr/0136-pictures-inside-a-program-are-read-from-the-players-disc.md)).

## The consoles

The PSP and the 3DS write off the frame thread, one file at a time
(`n3ds_drive::saving::Queue`), and draw the same model on a second notice list above the menu,
race or results page. The icon is Pulse's or Pure's stick as the PSP draws it, at its place in
480x272 (the 3DS's 400x240 top screen fits that grid). The PSP reads it from the disc; the 3DS
converter writes it to `save-icon.bin` in the player's folder, and a folder converted before that
draws our own icon and logs one line.

A failed save reads `SAVE FAILED` in a race and asks on the menus, as above; the console
settings and records files are the two sources. Both keep two sealed copies
([persistence.md](../architecture/persistence.md), "A port's records file"), so a full card or a
cut write leaves a whole file to load.

Checked on PPSSPP and Azahar, and on a PSP-3000 and a New 3DS (2026-12-28), Pure on both: a write
held back for 6 to 20 s showed the title's stick, flashing, over the results page and the menu. On
the PSP it cost the race no step, and in Pulse a write made to fail after the race asked its question
on the menu.

## Boot notice

A first start of Pulse or Pure shows the title's own save notice, each disc at its own place
(below), with two answers: **OK**, which the screen starts on, and **OK, DON'T SHOW AGAIN**.
Back (Circle, Escape, the secondary mouse button) is OK. The second is kept per title as
`save-notice:<title>` under `[notices] dismissed` in `settings.toml` (the desktop's and both
consoles'), written off the frame thread, and the screen then leaves the chain. Pad, keyboard,
mouse and touch work on the desktop; on the consoles, the pad. A run nobody answers skips it:
on the desktop the same runs that skip the other boot notices
([menus](../architecture/menus.md#boot-notices)), on the PSP a run with a `quick.txt` (unless it
holds the word `notice`), on the 3DS a test build or a run with a test file (unless a RomFS
`notice` file is there).

The layout is each title's [`SaveNotice`](../../crates/title/src/boot.rs) data on a 480x272 grid,
scaled to the screen; [`oag_ui::storage_warning`](../../crates/ui/src/storage_warning.rs) draws
it, under our own wording (`OAG_STORAGE_*`, one string per sentence). SCREEN SIZE does not move
it.

Both consoles paint the icon at each notice's own place (`NoticeLayout::icon`), and set Pulse's
words in its body face as the desktop does (their plain text is the larger menu face, which
overflows the box).

**Pen rules.** Both consoles lay every menu page and the notice by the desktop's own text rules,
`oag_ui_screens::shell::fonts::text_rules` (Pulse's bearing pen, Pure's snapped pen); the results
pages take none, as in the desktop's window. Without the bearing pen Pulse's apostrophe, one unit
wide, smears into the T of DON'T (seen in PPSSPP). The 3DS draws the 480x272 layout at 400x240,
below one pixel a unit, where Pure's one-unit glyph sprite of the two-texel "I" covers no pixel
centre: there the pens stay snapped and each glyph keeps its fractional size
(`n3ds_drive::shell::rules_at`). Seen in Azahar. **Open on the 3DS**: one unit is less than a
pixel, and Pulse's apostrophe still merges into the T.

### Where each disc puts it

The place in the boot chain is `Title` data: the chain's own order, and for the PlayStation 2
`Ps2Notice::ahead_of` ([`oag_title::boot`](../../crates/title/src/boot.rs)).

| Pressing | Place here | Evidence | Confidence |
| --- | --- | --- | --- |
| Pulse, PSP | after START: `Show Logo`, then the notice, then the menus | `Show Logo`'s only redirect is START to `RemoveMemoryStickWarning` ([`frontend-boot.md`](../architecture/frontend-boot.md)) | 95 |
| Pulse, PS2 | before the logo film and the title | A PCSX2 walk: autosave warning, then the 60 Hz question, then the title ([`pcsx2-debugger.md`](../reverse-engineering/pcsx2-debugger.md), "The walk into a race") | 80 |
| Pure | before its menu, where its chain has `MemoryStickWarning` | The disc's chain | 90 |

With OK, DON'T SHOW AGAIN remembered the screen is out of the chain, so START on Pulse's title
goes straight to the menus. **The consoles have no title page**, so there both notices come before
the menu.

### Where Pulse authors it

| What | Evidence | Confidence |
| --- | --- | --- |
| PSP: screen `RemoveMemoryStickWarning` in `Data.wad` entry `0xa8d4e862` (`Data\Plugins\PI001\GUI\BootScreensNoHeaderBar.xml`), with a `display warning icon` boot item | The XML | 90 |
| PSP: the boot item draws the icon at (107, 104) 32x32, the text `BOOT_AUTOSAVE` and the button `FE_CONTINUE` | `BOOT.BIN` (USA), the task switch at `FUN_088c6438`, case 6, not renamed | 75 |
| PSP: the dialog stands at about x 90..390, y 59..200, its text white from x 155, and one `CONTINUE` under it | A PPSSPP still of the USA pressing | 80 |
| PS2: the same XML is in `WADS2.WAD`, but the language tables' `BOOT_AUTOSAVE` reads `Not Used`; the text is `MC_AUTOSAVE_BOOT`, and `SCES_547.48` names a screen state `AutoSaveBootWarning` whose layout was not found in the archives | The XML, the string tables, the program's strings | 70 |
| PS2: the autosave warning is the first screen, before the title | [`pcsx2-debugger.md`](../reverse-engineering/pcsx2-debugger.md) | 80 |

The dialog's honeycomb art is not drawn: the panel is a flat fill with a light top and bottom
edge (**chosen, not measured**).

**The PS2 disc authors no picture here.** Its screen has no `display warning icon` picture of its
own: entry `0x075EFED6` is not in its archives and no `AutoSaveBootWarning` layout was found. The
engine draws the picture our PS2 saves flash (the disc's memory-card model,
[what the engine does](#what-the-engine-does)) at the PSP layout's place, so the text's "while the icon is
flashing" points at something. The layout is the PSP's, with the text centred in the panel by eye
(**chosen**).

### Pure

Pure warns on the screen `MemoryStickWarning`; the engine draws its own wording there at the
disc's geometry, with the parent screen's white, the icon pulsing at (192, 162) 64x64 and the
answers between the screen's two rules.

### The other titles

| Title | At boot | Waits for the player |
| --- | --- | --- |
| HD/Fury | `Save Warning` (`type="HDDBoot"`), after `FirstPlay`; its `saveIcons` pictures are placed on it | no, it leaves by itself ([`hd-frontend.md`](../formats/hd-frontend.md), measured on RPCS3) |
| Omega | the same chain, declared; `FE_BOOT_AUTOSAVE` is a dialog title in it | not measured ([`omega-frontend.md`](../formats/omega-frontend.md)) |
| 2048 | `Load Save Bootup` (`type="HDDBoot"`), `VITA_AUTO_MSG` | no, it leaves when the save check ends ([`2048-frontend.md`](../formats/2048-frontend.md)) |

Nothing is wired for these three.

## Testing a slow or failing save

A debug desktop build reads three variables; a release build ignores them.

| Variable | Effect |
| --- | --- |
| `OAG_TEST_SAVE_FAIL=settings,records` | The first write of each named source fails |
| `OAG_TEST_SAVE_DELAY_MS=900` | Every writer waits before it writes |
| `OAG_TEST_SAVE_STUCK=records` | The source reads as being written for good |

A console takes words instead: the PSP from `quick.txt`, the 3DS from a file named `save` in the
RomFS root. Only a build with the cargo feature `test-words` reads either
(`ports/psp/README.md`, "Test words"); a player's build saves as it always does.

| Word | Effect |
| --- | --- |
| `saveslow=<ms>` | Each write waits that long first |
| `savefail`, `savefail=records`, `savefail=settings` | The next such write fails, once |
| `savecut=main:<bytes>`, `savecut=new:<bytes>` | That much of that copy is written and the writing thread stops for good, to end the program inside a save |

## Open

- The retry of a pilot file, of KEEP and of the race music's place has no test.
- Whether an ordinary HD/Fury save draws its icon, and where: a run of the original under RPCS3
  reached no screen while its shader cache compiled. To settle it, copy the shader cache of an
  earlier HD run into a fresh profile, change an option, leave the page and grab the frames; about
  20 minutes on an idle machine.

## Pure's boot notice

Pure warns about saving on the screen `MemoryStickWarning` before its menu; the engine draws its
own wording there (`oag_ui::storage_warning`, at the disc's geometry, with the parent screen's
white). SCREEN SIZE does not move it.
