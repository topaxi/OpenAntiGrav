# The title chooser

The screen a run shows when nothing names a source and the search path holds
more than one image, or when `--launcher` asks for it. This project's own screen:
no title ships one. When it appears, and what a row that will not open says, is
in [oag-game](../tools/oag-game.md). This page is how it looks and where its
pictures come from.

On a window taller than 480:272 the heading is on the top edge and the key hints on the bottom
edge, with their click rects; the cards or list stay put and the on-screen keyboard is not moved
([taller-windows.md](taller-windows.md)).

## Cards (the default)

One card per title, drawn from the title's own system art: the picture the
console shows for the game, read at run time from the player's own files.
Nothing is copied out of an image, cached to disk or shipped, except by the one action a player asks for: **Add to Steam** ([steam.md](../tools/steam.md)) writes the picture, cropped, into the player's own Steam folder.

- **One card per title and platform**, however many images of it there are: Pulse
  on PSP and on PS2 are two cards, and a copy whose platform is unknown (an
  extracted install) joins its title's card. Cards run oldest release first, by
  each title's `released` dates in `oag_title::Title` (European release): Pure,
  Pulse PSP, HD, Pulse PS2, 2048, Omega. Every image of the title is one of the
  card's *variants*, drawn with that image's own picture: one picture per image.
- **The disc** (a plain CD shape) at a card's top right, shown only when there is
  more than one variant, steps through them. The caption under the card is the
  title's name and the shown image's serial (the file's name where it has none),
  with the variant's place (`2/3`) at its right, at three quarters of the
  screen's text size. A title too long to fit beside them is cut with `...`, so
  the image stays readable. When a title has cards on two platforms, each
  carries its platform (`PSP`, `PS2`) in a badge at its bottom right.
- **The choice is remembered** in `settings.toml`, `[launcher.pictures]`, keyed
  by title. Before the pictures are read, confirming still boots the remembered
  pressing. With nothing remembered, a card shows its first variant with a
  picture.
- **A source with no picture**, or one that will not decode, is a plain card
  with the title's name. No stand-in art is drawn.
- **The same pressing twice** (an encrypted PS3 image beside its decrypted copy:
  one serial) is one variant. An encrypted copy of a title that already plays gets
  no card and no note.
- **An image that will not open as a title** has a card of its own: one that
  cannot be selected, and a line under the cards says why (an encrypted PS3
  image is refused with "This PS3 image is encrypted. OpenAntiGrav needs a
  decrypted image or extracted game folder from your own disc."). At most two such lines are drawn; the list shows
  them all.
- Every card fits on the screen at once, so nothing scrolls and a hover only
  moves the focus.

| input | move | boot | next variant | quit |
| --- | --- | --- | --- | --- |
| pad | d-pad | cross, start | square | the footer hint |
| keyboard | arrows | Enter, X | C | Escape |
| mouse | hover; wheel steps | click the card | click the disc | click ESCAPE QUIT |
| touch | | tap the card | tap the disc | tap ESCAPE QUIT |

On Linux, where a Steam install with an account is found, **V** or **Triangle** (or a click on the hint at the top right) adds the focused title to the Steam library, or removes it when it is already there; a card in the library wears an `IN STEAM` badge. Steam must be closed ([steam.md](../tools/steam.md)).

The disc's hit area (24x24 of the 480x272 grid) is larger than the glyph.

## Adding a game

With nothing on the search path a desktop run opens the first screen (NO GAME YET):
**ADD A GAME**, **OPEN GAMES FOLDER**, **QUIT**, each by pointer, touch, keyboard
(up and down, Enter) and pad (d-pad, cross). A file dropped on the window, on this
screen or on the chooser, starts the same flow; on native Wayland no drop event
arrives, so ADD A GAME (the system's file window: the desktop portal on Linux, no
GTK) is enough on its own. The games folder is the per-user `<data dir>/oag/images`
that the search path always reads, made before the window opens.

The flow, in `launcher/add.rs` (state and screens), `app/launcher_stage/adding.rs`
(the workers) and the `oag-install` crate (the copy):

1. **Checked before anything is written**, on a worker, as one batch with the
   launcher's own `examine`: a file that is not a game, an encrypted PS3 image, a damaged
   or unknown `.vpk` is refused with the reason the chooser already gives, and nothing
   is copied. A compressed `.vpk` is a game (it is prepared when started, as before). An
   Omega update `.pkg` is accepted beside its game or when the folder holds one, and
   refused alone. A file already in the games folder is not copied: it is listed.
2. **The question**: the game's name, the file and its size, the space needed and the space
   free, then COPY (the original stays) or MOVE (the original is removed). Where the file is
   on the same volume a move is a rename and needs no space. Without room for a copy the
   screen says so before starting and offers the move only if it fits.
3. **The copy** shows its percentage and CANCEL (Escape, the pad's back or a click).
   `oag_install::add`: a move on one volume is judged where the originals lie and renamed
   straight to their final names, so an original never leaves the player's folder before the game
   is recognised. Otherwise each file is copied into `.oag-adding/` in the games folder (which
   no scan lists), judged again, renamed into place (a `game.vpk.zip` becomes `game.vpk`; a name
   in use gets ` (2)`), and only then, for a move, is the original removed. A cancel, a failure or
   a refusal removes the staging folder and leaves the original as it was. A start whose
   only files are refused is this first screen too, with the reasons above its buttons.
4. **Done**: OK starts the game when it plays, else returns to the chooser.

Nothing here reads or writes a file on the frame thread (`just check-frame-thread-reads`).
A `Source` trait in `oag-install` stands for the file, so a platform whose files are not
paths can add its own: Android's is `oag_install::StreamSource` over a picked document.

**On a phone** the same first screen has one button, ADD A GAME (OPEN GAMES FOLDER, QUIT and
the drop line are hidden), drawn at 1.5 times the desktop size, and the picker is Android's own
(`docs/tools/android.md`, "Adding a game"). A picked document has no path, so the question
carries its file name and size instead of the title, offers COPY and CANCEL and never MOVE, and
whether it is a game is judged on the staged copy, before it is placed. A start also removes a
`.oag-adding/` that a killed copy left (`launcher::clean_leftovers`). Scripts reach each step with `--launcher --drive`: pages
`launcher-add`, `-picking`, `-checking`, `-ask`, `-working` and `-report`, and the
`drop <path>` step.

## The list

One row per disc image, with its title, platform, serial and file name. It is
the view for debugging, and `just launch` uses it. Opt in with
`--launcher-list` (one run) or:

```toml
[launcher]
style = "list"
```

The not-found screen looks the same in both.

## Where the art comes from

Read by `oag_source::art`, which goes by what the source *is*, not by which title
it turns out to be:

| source | picture | drawn over it | size | page |
| --- | --- | --- | --- | --- |
| PSP disc (Pulse, Pure) | `PSP_GAME/PIC1.PNG`, wordmark included | | 480x272 | [PSP disc layout](../psp/pulse-disc-layout.md#system-art) |
| PS3 disc (HD/Fury) | `PS3_GAME/PIC1.PNG`, no wordmark | `PS3_GAME/ICON0.PNG`, the logo | 1920x1080, 320x176 | [PS3 disc](../formats/ps3-disc.md#system-art) |
| installed PSN folder (HD) | `PIC1.PNG` | `ICON0.PNG` | 1920x1080, 320x176 | [HD PSN](../formats/hd-psn.md#system-art) |
| Vita folder or `.vpk` (2048) | `sce_sys/pic0.png`, wordmark included | | 960x544 | [Vita packages](../formats/vita-package.md#system-art) |
| PS4 `.pkg` (Omega) | header entry `pic0.png`, else `pic1.png` | | 1920x1080 | [PS4 packages](../formats/ps4-package.md#system-art) |
| unpacked PS4 folder | `sce_sys/pic0.png`, else `pic1.png`, at the folder's root (placed by `just omega-art`); else the same read out of the title's `.pkg` if one is still on the search path | | 1920x1080 | [PS4 packages](../formats/ps4-package.md#system-art) |
| PS2 disc (Pulse) | none; composed, below | | 480x272 | |

### The PS2 card

A PS2 disc carries no system picture, so Pulse's card is its title screen's own
parts: `Data\FE\Images\pulse_logo.mip` centred at its texels' size on a 480x272
frame, over frame 30 of the menu backdrop movie (`BG640.IPF`, else `BG512.IPF`;
[IPF](../formats/ipf.md)) resampled to the same size. The frame, one with the
backdrop's rays in view, and the centring are this screen's own choice. The frame
is decoded in process by [`libavcodec`](../formats/atrac3plus.md#libavcodec-in-process);
a build that links none leaves the logo on black.

- The HD logo is drawn as the opaque rectangle it is (`ICON0.PNG` is RGB with no
  alpha): no colour is keyed out. It sits over the left of the picture, at half
  the card's width; the position is this screen's own.
- The `.vpk` read is checked on the stand-in packages
  `scripts/make-test-vpk.sh` zips from the extracted folders, not on a NoNpDrm
  dump.
- The 2048 demo's extract folder has a picture only when `sce_sys/pic0.png` is
  linked beside its archive ([installing](../overview/installing.md)).
- An unpacked Omega folder keeps no system art of its own (the extraction is the
  package's file system, and the pictures are header entries outside it). Run
  `just omega-art` once, with the `.pkg` on the search path: it writes
  `pic0.png` and `pic1.png` into the folder's `sce_sys/`, which the card reads
  first, so the folder shows its card on a machine that never had the `.pkg`
  (a Steam Deck that was sent the unpacked folders only). Without either, the
  card shows the name.

## How it loads

The art is read, decoded and packed on a worker (`oag_game::launcher::art`,
`oag_thread::Task`) once the chooser is up; cards show names until it lands. A
picture wider than 800 pixels is averaged down to 800 before it goes into the
sprite sheet, which has no mip maps. A dropped disc starts another read.

## Scripting and tests

`oag-game --launcher --drive` walks the chooser with no window: `page` is
`launcher-cards` or `launcher-list`, and `focus` is the focused card's title slug
or what it shows (`<file name>:<picture>`, `none` for a name card). A step waits
while the art is being read.

| claim | test |
| --- | --- |
| each source shape offers its picture, at this size; an Omega folder's own `sce_sys/` is read before a package and the command places it | `crates/source/tests/system_art_ground_truth.rs`, `crates/source/src/art/tests.rs` |
| the art reaches the screen, a switched picture survives a restart, the flag and the setting bring back the list | `crates/game/tests/launcher_cards_ground_truth.rs` |
| grouping, input, the name fallback, layout | `crates/game/src/launcher/cards/tests.rs` |
| the first screen, the question, the copy's screens, back and pointer | `crates/game/src/launcher/add/tests.rs` |
| a dropped game is moved in and found on the next start; the Omega pair is judged | `crates/game/tests/launcher_add_ground_truth.rs` |
| stage, cancel, refusal, rename and copying moves | `crates/install/src/tests.rs` |

## Open

- Looked at headless only, at 1280x800, 1440x816, 1920x1080 and 3840x2160. Not
  seen on a phone or in a browser, where nothing here was run.
- More than six cards shrink to fit; past about a dozen they would be small. No
  set of real images here reaches that.
