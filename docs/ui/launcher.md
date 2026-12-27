# The title chooser

The screen a run shows when nothing names a source and the search path holds
more than one image, or when `--launcher` asks for it. This project's own screen:
no title ships one. When it appears, and what a row that will not open says, is
in [oag-game](../tools/oag-game.md). This page is how it looks and where its
pictures come from.

On a window taller than 480:272 the header and title are on the top edge and the key hints on the
bottom edge, with their click rects; a page's text, rows and buttons follow the title up, and the
on-screen keyboard is not moved ([taller-windows.md](taller-windows.md)). Phones run in landscape.

The chooser itself (rows, cursor, input, cards, the route look and its draw list)
is `crates/ui-screens/src/shell/launcher.rs`, which builds without `oag-game` and
without a disc, so a console port shows the same screen from rows it finds itself.
`oag_game::launcher` wraps it with what needs files: the search, reading art and
adding a game.

## The look

Every screen here has one look, the cards': a light ground, a header (the mark, the program's name,
the build), one title in Unbounded ExtraBold and a purple line, the route, with a stop for each
thing that can be chosen. The cards are stops along it (`route/draw.rs`). A screen of text and
buttons is a `Page` (`shell/launcher/page.rs`): the line comes in under the title, turns down the
left side and has a stop at each button or row. The first screen, the add flow, the list and the
not-found screen are pages. The classic cards share the colours, the header and the buttons, not the line.

- **The focus** is told by shape as well as colour: the large ring sits on its stop, or at the
  corner of a button that is not on the line.
- **An error** is red, with a square red mark on the line beside its first row.
- **A copy's progress** is a second line with the ring at its head.
- **A page with nothing to choose** (checking, not found) has the line running straight across.
- **Titles**: at most 36 letters. A longer file name is cut before its extension
  (`WIPEOUT PULSE (EUROPE) MY VERY...TXT`) and told in full in the text. A report whose first line
  is no title is called by the name the copy had, else by the add button's words. Accents are the
  face's own (`route/unbounded.txt`, `mark` and `accent` lines, from Unbounded 1.701 at weight 800,
  whose other letters are the same as the ones already there); a title with one is set smaller
  where it would reach the header or the line. A letter the face lacks shows as `?`. An
  underscore is a gap in a title; the small text keeps it.
- **Until the sheet is read** a page shows its text and plain buttons, and no title or line.

### Colours, and a second theme

All colours are one value, `theme::LIGHT`, of the plain struct `Theme` (`shell/launcher/theme.rs`).
Its fields are named by role (background, text, error, focus, ...), and no drawing code has a colour
of its own; only the games' pictures and the classic cards' disc are drawn as they are. Each text
stands out from its ground by at least 4.5:1.

There is one theme and no setting. To add another: write a second `Theme` value and choose between
them in `Chooser::new`, the one place that picks one (`Chooser::set_theme` changes it while running).
Nothing else needs a change: fades go to the theme's background, and the sheet holds shapes, letters
and the closed cards' prints as white masks, tinted when drawn.

## A port's own rows

A port hands the chooser rows it found itself. `oag_source::survey::folder` looks
at the files of a folder and of the folders in it: the image's volume and
`UMD_DATA.BIN`, then the title its serial is listed for
(`oag_source::title::by_serial`), so no archive is mounted. Only an image with no
listed serial is opened with `open_source`. On the four PSP images naming one
costs 14 to 42 KiB (`crates/source/tests/survey_ground_truth.rs`). CSO files are
counted, not read, so the port can say so. A row whose image then will not start
is marked with `Chooser::mark_failed`.

A port that draws the cards reads each picture itself and packs them with
`shell::launcher::art::build`, telling the chooser the same pixels per grid unit
(`with_art_pixels`) and that the art has landed (`set_stage`).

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
- **The look is a route**: one line crosses the screen and every card is a stop on it. The focused
  stop is open and shows its picture in full colour; the others are narrow slices in two flat inks,
  a mask of the picture's figure over a tint. The focused title stands at the top, set in Unbounded
  ExtraBold ([`licences/Unbounded-OFL.txt`](../../licences/Unbounded-OFL.txt), on the LICENCES screen);
  when it changes, letters that stay keep their place and the others turn into the new ones. Everything
  drawn from the pictures fades in together once they are read (`crates/ui-screens/src/shell/launcher/route/draw.rs`).
- **More than one image** on the focused card: the footer offers the next one (`C OR SQUARE
  NEXT IMAGE`, clickable like every footer entry) and the new picture fades over the old one.
  Under the open card are the shown image's serial (the file's name where it has none), its
  platform and the variant's place. When a title has cards on two platforms, each closed card
  carries its platform. The classic look also has a disc on the card that does the same.
- **Starting a game** grows its picture from the card to the whole window (0.45 s, no input), holds it
  over the boot, then fades it out over the intro's first picture (`app/session/cover.rs`). A boot
  NOTICE lifts it at once, and so do 6 seconds on the loading screen, so its progress is seen. A source
  that will not boot returns to the cards. A card with no picture starts at once.
- **Pictures are kept up to 1,600 pixels wide** for that, fewer pixels each past eight of them and
  never below 800 (`crates/ui-screens/src/shell/launcher/art.rs`, `full_width`).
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
- **The corner names the build**: a release its version (`0.6.0`), or its commit while the
  pointer is on it; any other build its commit and date
  ([releases.md](../tools/releases.md), "Tags and versions"). The list says the same.

| input | move | boot | next variant | quit |
| --- | --- | --- | --- | --- |
| pad | d-pad | cross, start | square | the footer hint |
| keyboard | arrows | Enter, X | C | Escape |
| mouse | hover; wheel steps | click the open card (classic look: any card) | click the footer's NEXT IMAGE (classic look: also the disc) | click ESCAPE QUIT |
| touch | tap a closed card | tap the open card (classic look: any card) | tap the footer's NEXT IMAGE (classic look: also the disc) | tap ESCAPE QUIT |

On Linux, where a Steam install with an account is found, **V** or **Triangle** (or a click on the hint at the top right) adds the focused title to the Steam library, or removes it when it is already there; a card in the library wears an `IN STEAM` badge. Steam must be closed ([steam.md](../tools/steam.md)).

The classic look's disc has a hit area larger than the glyph.

### The classic look

`[launcher] style = "classic"` in `settings.toml` draws the same cards as upright pictures of one
size, with no title row and no growing picture. **The disc** (a plain CD shape) at a card's top right, shown only when there is more than one variant, steps through them. The caption under the card is the title's name and the shown image's serial (the file's name where it has none), with the variant's place (`2/3`) at its right, at three quarters of the screen's text size. A title too long to fit beside them is cut with `...`, so the image stays readable. When a title has cards on two platforms, each carries its platform (`PSP`, `PS2`) in a badge at its bottom right.

## Adding a game

With nothing on the search path a desktop run opens the first screen (NO GAME YET):
**ADD GAME, DLC OR MOD**, **OPEN GAMES FOLDER**, **QUIT**, each by pointer, touch, keyboard
(up and down, Enter) and pad (d-pad, cross). A file dropped on the window, on this
screen or on the chooser, starts the same flow; on native Wayland no drop event
arrives, so no line there offers one (the display handle of the live window decides, so
XWayland keeps it), and ADD GAME, DLC OR MOD (the system's file window: the desktop portal on Linux, no
GTK) is enough on its own. The games folder is the per-user `<data dir>/oag/images`
that the search path always reads, made before the window opens.

**The same button is under the cards and the list** once a game is installed (the same label,
at the bottom right, beside the footer's keys: by pointer or touch, and by down from the last card or
row on keys and pad; down again goes back to the first game). A file dropped on the chooser starts the
same flow. It takes three kinds of file and tells them apart **by what the file holds**, never by its
name, because a `.zip` can be a Pulse DLC pack, a mod, a texture pack or a zipped `.vpk`
(`launcher/add/recognise.rs`; each kind is read by the reader the engine already has for it):

| Kind | Recognised by | Goes in | Found by |
| --- | --- | --- | --- |
| Game | the launcher's own `examine` (a disc image, a `.vpk`, an Omega `.pkg` with its update) | `<data dir>/oag/images` | the chooser's scan |
| DLC pack (Pulse, Pure) | `oag_source::dlc::probe`: a zip whose members are WAD archives; `pi.wad` marks Pure | the DLC folder | `oag_source::dlc::packs_from_defaults`, on the next title open |
| Player skin | `oag_livery::user_skin::add::addable`, the checks Ship Select's own scan makes: a picture whose info names a team, or a zip with such pictures or team folders | `<data dir>/oag/skins/wipeout-pulse/<team>`, a zip beside the team folders | the next Ship Select |
| Mod, texture pack | `oag_mod::Mod::open` (an `oag-mod.toml`, or a pack's `textures.ini`), else each entry of `oag_mod::candidates` (a download of several packs) | the mods folder | `oag_mod::search`; its fallback entries are mounted at once (`register_mods`) |

The order is mod, then skin, then DLC, then game, so a `.zip` is judged on its contents. Several files may be
added together when they are one kind (and, for DLC, for one game). A file that is none of them is
refused with its name. An encrypted Pure DLC pack is refused with the sentence the boot NOTICE gives
and nothing is read past its header; nothing decrypts it. A DLC pack whose game is not installed is
accepted and the question says which game it is for. A mod's question says it is a mod, with the name
its manifest gives it; one that carries code says it runs its own code in the sandbox. A mod goes in
the state a mod put in the folder by hand has (`default_enabled` and the player's switches decide);
this flow changes no mod permission or default.

Each kind goes to the folder its own search list names: the per-user `<data dir>/oag/dlc` and
`<data dir>/oag/mods` when the list holds them, else the first folder the list names (a `--dlc`
argument, `$OAG_DLC` or a setting, `$OAG_MODS`; `Folders::resolve`). All three are staged in the
games folder's `.oag-adding/` first and renamed into place (`oag_install::add_into`), so the staging
folder is never inside a folder a scan reads, and the DLC, mod and asset scans skip a dot-named
folder as well. A mod **folder** is not added (the file window returns files, and the copy is one file
at a time): zip it first, and the screen says the file is not usable.

### Player skins

The team comes from the picture's info ([player skins](../gameplay/player-skins.md), "The info
file"), never from the folder it was picked from. An info file of the same name beside the picture
is added with it, and a taken name is given ` (2)` on both, the name cut to stay within a skin's 32
characters. Pictures of several teams are added at once, into the title's
folder beside the team folders, each listed for the team it names.

A square PNG of an allowed size, or a zip holding only skins, that names no team gets "Which team
is this skin for?" with a button for each team, before MOVE or COPY is asked, and goes into that
team's folder. Several such files are asked about one at a time, each under its name. Back ends the
questions: the files already answered for are added, the others are left where they are, and the
done line counts what was added. When more than one title takes skins, the game is settled first:
the info's `game`, else the only title with the named team, else the only one of them in the
chooser, else "Which game is this skin for?" (`launcher/add/skin.rs`). A phone's picked document cannot be read before the copy, so it is asked
about once the copy is staged, and a file backed out of is removed from the copy.

A skin under the skins folder that names a team, or lies in a team's folder, is already placed.

### Texture packs

A download that holds several packs ([mods.md](../tools/mods.md), "Pack collections") is one file:
it is recognised through `oag_mod::candidates`, the reading `oag_mod::search` does, added whole
with nothing extracted, and the question and the report name every pack in it. A collection with no
pack this build reads is refused like any other file.

A pack called `textures.zip` is named by the folder it lies in, and only one per folder is listed,
so ADD GAME gives it a folder of its own under the mods folder, named for the games its
`textures.ini` names serials of ("Pulse and Pure textures"), else `TEXTURES`, then `TEXTURES (2)`
(`launcher/add/packs.rs`). The folder the player's file lay in is never used: it is where a browser
left it.

Run on 2026-12-25, headless, through ADD GAME: the two reTokyo repositories zipped as a code host
serves them (one top folder), NR74W's whole download (4.2 GB, moved, about a second to add),
its `textures.zip` alone and its PCSX2 zip alone. Each was listed under MODS for its own platform.

### HD's update

A patched Wipeout HD is a second folder beside the disc image (`CATEGORY` `GD`,
[HD update chains](../formats/hd-updates.md)). **Adding the image takes that folder along**: where a
folder right beside the image has a `PARAM.SFO` of `CATEGORY` `GD` with the image's serial, COPY
copies both and MOVE moves both. The question says "Includes the update." and its space counts
both. Nowhere else is searched, and there is no new button.

| Case | Games folder | Originals |
| --- | --- | --- |
| Both go over | the image and the update folder | COPY keeps both, MOVE removes both, only once both are placed |
| CANCEL, or the game fails | nothing new | both kept |
| The update alone fails (unreadable, disk full, a link or special file inside, more than 4096 entries or 8 levels) | the game only, never part of a folder | both kept, **also on MOVE**; the screen says the game is ready and "The game was added without its update.", the log says why |
| The games folder already holds an update of that serial | the game; the update there is not touched | the one beside the image stays |
| Another serial, not `GD`, deeper than beside, or a linked folder | the game only | untouched |

A taken folder name gets ` (2)`; the engine reads the serial, not the name. A MOVE that cannot go
over whole becomes a COPY, so it needs the game's size in free space.

**The update on its own cannot be added.** ADD GAME takes files: a dropped or picked update folder,
one of its files or a Sony update `.pkg` is refused with "This file is not a game, DLC or mod
OpenAntiGrav can use." (test `hds_update_folder_and_files_are_refused_with_the_not_a_game_words`).
For a game already added, the player copies the update folder into the games folder by hand. A
phone's picked document has no path, so nothing lies beside it.

A broken update beside an image (an archive that does not read) makes the image itself refuse to
open, added or not: the engine mounts it with the disc.

Tests: `crates/game/src/app/launcher_stage/adding/tests/update.rs` (a generated PS3 image),
`crates/install/src/folder/tests.rs` (each row of the table).

### Omega's update

Omega's update is a second PS4 package (`CATEGORY` `gp`) with the base package's `TITLE_ID`.
**Adding the base package (`gd`) takes each such package right beside it**, by the same rules as
HD's folder above: the same line in the question, a failed update never costs the game, and a patch
the games folder already holds for that title stays. Both are read from each package's own
`PARAM.SFO`; a file name decides nothing, and a linked file is not taken. Picking both files works
as before. Tests: `adding/tests/update.rs` (real packages, hard linked), `crates/install/src/folder/tests.rs`.

If the file window will not open on a chooser that already lists a game, a report says so and to drop
the file on the window instead, or only to try again where no file can be dropped (the first screen keeps its note and OPEN GAMES FOLDER).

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
   is recognised. Otherwise each file is copied into `.oag-adding/` in the folder its kind goes in
   (the games, DLC or mods folder, which no scan lists inside it; the question prices and
   counts that folder's drive), judged again, renamed into place (a `game.vpk.zip` becomes `game.vpk`; a name
   in use gets ` (2)`), and only then, for a move, is the original removed. A cancel, a failure or
   a refusal removes the staging folder and leaves the original as it was. **A destination on
   another drive** than the staging folder (a picked document, whose kind is known only once it
   is staged; a rename that fails with a cross-drive error, as on a bind mount) is copied to again,
   into `.oag-adding/` on the destination's own drive, and renamed from there, so the file is whole
   before it has its final name; the original is removed only after that. The percentage counts
   both copies (`Progress::total`), CANCEL stops either, a failure or cancel removes both staging
   folders, and the room is looked at on the destination's drive before its copy starts. A start also
   clears a killed copy's staging folder in the DLC and mods folders, not only the games folder. A start whose
   only files are refused is this first screen too, with the reasons above its buttons.
4. **Done**: OK starts the game when it plays, else returns to the chooser. A DLC pack or a mod
   has nothing to start: OK returns to the chooser.

Nothing here reads or writes a file on the frame thread (`just check-frame-thread-reads`).
A `Source` trait in `oag-install` stands for the file, so a platform whose files are not
paths can add its own: Android's is `oag_install::StreamSource` over a picked document.

**On a phone** the first screen has one button, ADD GAME, DLC OR MOD (OPEN GAMES FOLDER, QUIT and
the drop line are hidden), drawn at 1.5 times the desktop size (1.25 or 1 where the last button would leave the page), and the picker is Android's own
(`docs/tools/android.md`, "Adding a game"). A picked document has no path, so the question
carries its file name and size instead of the title, offers COPY and CANCEL and never MOVE, and
what it is (a game, a DLC pack or a mod, and so which folder it goes in) is judged on the staged copy, before it is placed; the picker offers every file (`*/*`) and a name that is none of the kinds' extensions is refused first. A document is only read after its copy, so its question cannot say what it is: when the staged copy turns out to be a mod or a DLC pack, the worker asks again (heading and sentences as on the desktop, **OK** and **CANCEL**) and waits, the frame never does. Only OK places it; CANCEL, back, a closed app or a window the platform took away (`Session::window_away`) leave nothing in any staging folder. A game is asked about by name and size alone. A start also removes a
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
picture wider than the width it is kept at ("Cards" above) is averaged down before it goes into
the sprite sheet, which has no mip maps. A dropped disc starts another read.

## Scripting and tests

`oag-game --launcher --drive` walks the chooser with no window: `page` is
`launcher-cards` or `launcher-list`, and `focus` is the focused card's title slug
or what it shows (`<file name>:<picture>`, `none` for a name card). A step waits
while the art is being read.

| claim | test |
| --- | --- |
| each source shape offers its picture, at this size; an Omega folder's own `sce_sys/` is read before a package and the command places it | `crates/source/tests/system_art_ground_truth.rs`, `crates/source/src/art/tests.rs` |
| the art reaches the screen, a switched picture survives a restart, the flag and the setting bring back the list | `crates/game/tests/launcher_cards_ground_truth.rs` |
| every colour is the theme's; text fits in four languages at 16:9, 16:10, 4:3, 21:9 and on a phone; every page has a title; a long file name | `crates/game/src/launcher/tests/look.rs` |
| contrast; accents and missing letters in a title | `theme.rs` and `route/face.rs` in `crates/ui-screens/src/shell/launcher/` (tests) |
| grouping, input, the name fallback, layout | `crates/game/src/launcher/tests/cards_screen.rs` |
| the first screen, the question, the copy's screens, back and pointer; the chooser's button by pointer, keys and pad | `crates/game/src/launcher/add/tests.rs` |
| each kind recognised and each refusal, with made-up files; a download of several packs | `crates/game/src/launcher/add/recognise/tests.rs` |
| a bare `textures.zip` is named for its games, and two are two packs | `crates/game/src/app/launcher_stage/adding/tests.rs` |
| a DLC pack and a mod added end to end and listed by the engine's own scan; a cancel leaves nothing | `crates/game/src/app/launcher_stage/adding.rs` (tests) |
| a real Pulse DLC zip, a real mod and a real second game added from the populated chooser | `crates/game/tests/launcher_add_ground_truth.rs` |
| a dropped game is moved in and found on the next start; the Omega pair is judged | `crates/game/tests/launcher_add_ground_truth.rs` |
| stage, cancel, refusal, rename and copying moves | `crates/install/src/tests.rs` |
| a game read where it is: the question, the folder button, the gone row and its removal, the own copy winning | `crates/game/src/launcher/add/shared/tests.rs`, `crates/game/src/shared_games.rs` (tests); [on Android](../tools/android.md#playing-a-game-where-it-is) |
| a folder that goes along with a game | `crates/install/src/folder/tests.rs`, `crates/game/src/app/launcher_stage/adding/tests/update.rs` |

## Open

- Looked at headless only, at 1280x800, 1440x816, 1920x1080 and 3840x2160. Not
  seen on a phone or in a browser, where nothing here was run.
- More than six cards shrink to fit; past about a dozen they would be small. No
  set of real images here reaches that.
