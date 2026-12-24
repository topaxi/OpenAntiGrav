# Steam: your titles as non-Steam games

Each installed title can be a separate entry in your Steam library, started
from Steam (Gaming Mode on a Steam Deck included) with no chooser in between.
There is no Steam AppID and no Steamworks: the entry is a *non-Steam game*,
the same thing "Add a Non-Steam Game" makes by hand. Linux only; the code is
`oag-steam` (the file format and safety rules) and `oag_game::steam` (titles,
artwork and the program to start).

## Add a title

Close Steam completely first (see [Steam must be closed](#steam-must-be-closed)).

- **In the chooser:** put the cursor on a title's card and press **V** (keyboard),
  **Triangle** (pad), or click or tap the hint at the top right of the screen.
  The hint reads `ADD TO STEAM` or `REMOVE FROM STEAM` for the focused card.
  A card that has an entry wears an `IN STEAM` badge. The action appears only on
  a title that opens, and only when a Steam install with an account is found.
- **On the command line:**

  ```sh
  oag-game --steam-list                      # ids, and which are in Steam
  oag-game --steam-add wipeout-pulse-psp
  oag-game --steam-remove wipeout-pulse-psp
  oag-game --steam-add all                   # every installed title, one run
  ```

`just deploy deck` runs `--steam-add all` on the Deck after copying the AppImage (`--no-steam` skips
it, `--steam-force` writes while Steam runs). It adds the titles whose game data is already there, so
`just push-data deck` first. A refusal does not fail the deploy.

Then start Steam. The entry is in the library under the title's name (Pulse
carries its platform in brackets, because PSP and PS2 are two entries).

Add is safe to repeat: it updates the entry that is there and never makes a
second one. Remove deletes that one entry and the artwork this feature placed.
It never touches the title's files.

## What the entry runs

The executable is this program (the AppImage file when run from one, never its
temporary mount), the start directory is the AppImage's folder (or, for a build you run from a checkout, the folder you added it from, since `data/images/` is found relative to it), and the launch
options are

```
APPIMAGE_EXTRACT_AND_RUN=1 %command% --launch-title wipeout-pulse-psp
```

(`APPIMAGE_EXTRACT_AND_RUN=1 %command%` only for an AppImage; a build run from its
own folder gets just `--launch-title <id>`, because Steam ran an entry whose
options began with `%command%` as `--launch-title ...` itself and failed with
`command not found`. The AppImage form puts something before `%command%`, as
the Deck's own instructions do: the Deck's 64-bit client
starts shortcuts in a container where an AppImage cannot mount itself,
[packaging.md](packaging.md#what-is-bundled).)

`--launch-title <id>` finds the image of that title the way a plain run would
(the search path, [installing.md](../overview/installing.md)) and starts it with
no chooser. The id is the title's name and platform (`wipeout-pulse-psp`,
`wipeout-pulse-ps2`); it does not depend on where the disc image is, so moving
the image or updating the program keeps the entry working. An id that names
nothing installed exits with an error that lists the ids that work, and the log
file says the same. Steam tracks the game's process, so its overlay and the
exit button work as for any game. After a graphics device loss the game starts
itself again with the same arguments, as it does without Steam.

Entries are found by that `--launch-title` option, not by their name or path:
renaming the entry in Steam or moving the AppImage keeps it ours. Adding again
after moving the AppImage rewrites only the executable, start directory and
launch options. The entry's number (`appid`), name, tags, play time and every
field this feature does not own are kept, so collections and artwork stay.

## Where Steam is looked for

| Place | Notes |
| --- | --- |
| `$XDG_DATA_HOME/Steam` | when set |
| `~/.local/share/Steam` | the usual native install, Steam Deck |
| `~/.steam/steam`, `~/.steam/root` | usually links to the one above; counted once |
| `~/.var/app/com.valvesoftware.Steam/...` | the Flatpak |

The first install that has an account folder under `userdata` is used. The
account is:

1. the only folder under `userdata`, else
2. the one `config/loginusers.vdf` marks `MostRecent`, if exactly one is, else
3. one you name: `--steam-account <number>` (the folder's name). The chooser
   cannot ask; it reports a failure and the log lists the numbers.

The shortcut list is `userdata/<account>/config/shortcuts.vdf`, a binary VDF.
It is parsed completely and written back completely: every other entry, key
spelling, field and value survives, and a file with a value type this program
cannot size is refused and left as it was. A missing file is a list with no
entries. The first change makes a copy beside it, `shortcuts.vdf.oag-backup`,
and never replaces that copy. Writes are atomic (the old file or the new, never
half) and keep the file's permissions.

## Steam must be closed

Steam reads the list at start and rewrites it from memory when it exits, so a
change made while it runs is lost or overwrites Steam's own. This program
therefore **refuses** while Steam runs (a Steam process, a live pid in
`~/.steam/steam.pid`, or `SteamAppId`/`SteamGameId` in this program's own
environment, which means Steam started it) and writes nothing. It never stops
Steam for you and does not queue the change.

`--steam-force` writes anyway, for when closing Steam is not an option (Gaming Mode):
Steam may then overwrite the change when it exits, so afterwards exit Steam from its
menu, start it again and check the library. Whether Steam keeps a forced write was not
tested.

After a change, **restart Steam** to see it. Steam reads the list only at
start.

### Steam Deck

Gaming Mode always has Steam running, so add titles from **Desktop Mode**:

1. Switch to Desktop Mode, and exit Steam from its menu (Steam, Exit).
2. Open the program, put the cursor on the title, press V (or run
   `--steam-add` in Konsole).
3. Start Steam, or return to Gaming Mode. The entries are in the library.

The pad's own layout, the Deck's own, is what the game expects
([Gamepad](packaging.md#gamepad)).

## Artwork

When you add a title, the picture the console shows for the game, the same one its chooser card
draws, is read from your own copy and written, cropped to each size, into
`userdata/<account>/config/grid/`:

| File | Size | Steam draws it as |
| --- | --- | --- |
| `<appid>_hero.png` | 1920x620 | the library background (cropped) |
| `<appid>.png` | 460x215 | the wide capsule (cropped) |
| `<appid>p.png` | 600x900 | the portrait capsule, which Big Picture and the Deck's library show: the whole picture across the middle on a darkened, blurred enlargement of itself |
| `<appid>_icon.png` | 256x256 | the shortcut's icon (also set in the entry) |

A console logo that is drawn over a picture (PS3, installed HD) is drawn over the picture. The
artwork is made on your machine from your files at the moment you ask, and goes only into your own
Steam folder. A title with no picture, or any trouble writing it, adds the entry without
artwork. A file of the same name that you put there yourself is never overwritten or deleted;
remove deletes only the files this feature wrote (it lists them in `grid/<appid>.oag-art`), and a
re-run replaces what it wrote earlier. The list keeps a checksum of each, so a picture you set
over one of ours, under the same name, counts as yours too. To use a cover of your choice, put it in `grid/` as
`<appid>p.png` (or `.jpg`): the `appid` is in the entry's `shortcuts.vdf` record, and your file is
kept. Artwork is named by the `appid` stored in the entry, never by one recomputed.

A new entry's `appid` is the CRC-32 of the quoted executable path and the name
with the top bit set, the value Steam ROM Manager and BoilR give a new
shortcut. **That formula comes from those tools, not from a measurement of
Steam here.** It only matters for a *new* entry; an existing one keeps what it
has. If your Steam shows no artwork for a new entry, set it once in Steam and
file a bug saying what Steam did.

## Touchscreen

The game reads the touchscreen itself (winit touch events, `app/touch.rs`), but on a Deck Steam
Input turns the screen into a mouse before the game sees it unless the layout says otherwise.

"Touchscreen Native Support" is a controller **action** (`ts_n`) bound in the entry's layout.
Read off a Deck where it had been set by hand: Steam keeps each non-Steam entry's layout in
`~/.local/share/Steam/steamapps/common/Steam Controller Configs/<account>/config/<key>/controller_neptune.vdf`,
with `<key>` the entry's name in lowercase and its dots removed, lists `<key>` in
`configset_controller_neptune.vdf`, and the action is the binding `controller_action ts_n` on the
layout's `switches` group. Layouts belong to the entry's *name*, so every title needs its own.

`--steam-add` therefore writes a layout for every title: Valve's own gamepad template
(`controller_base/templates/controller_neptune_gamepad_joystick.vdf`, shipped with every Steam)
with that one binding added to its `switches` group, saved under the entry's key and listed in
the config set. It needs nothing set up beforehand, and works the same on a fresh Deck and any
other Steam. A layout an entry already has is never replaced, and removing a shortcut removes only
a layout folder this made. Re-running `--steam-add` (or `just deploy deck`) gives existing
entries theirs. Restart Steam afterwards.

**Not verified:** that the key is the lowercase name with dots removed is from one folder name
(`openantigrav-x86_64-portableappimage` for an entry called `OpenAntiGrav-x86_64-portable.AppImage`)
and the others beside it (`wipeout 2048`, `ppsspp (emulator)`); the generated file's layout of the
binding matches the hand-made one, but Steam loading it was not tested; a name with other punctuation may
file differently. Whether Steam keeps a layout written while it runs is untested, so exit Steam
first. If an entry still gets mouse input, bind the action in its layout by hand and tell us.

## Troubleshooting

| What you see | Cause and fix |
| --- | --- |
| No action in the chooser | No Steam install with an account was found. Start Steam once and sign in; check the table above. |
| `STEAM IS RUNNING` | Exit Steam completely, from its menu. Closing the window may leave it in the tray. |
| `STEAM SHORTCUT FAILED` | The log (`docs/architecture/logging.md`) has the reason: several accounts (use `--steam-account`), a `shortcuts.vdf` that is not safe to rewrite (it was left alone; your copy is `shortcuts.vdf.oag-backup` from the first change), or a permissions error. |
| Entry added but not in the library | Steam was not restarted, or you looked at another Steam account. |
| `--launch-title: command not found` in `~/.local/share/Steam/logs/console-linux.txt` | An entry from an early build, whose options began with `%command%`. Exit Steam and add the title again: it rewrites the options. |
| Entry starts and exits at once on a Deck | The launch options lost `APPIMAGE_EXTRACT_AND_RUN=1` ([packaging.md](packaging.md#what-is-bundled)); add the entry again, which rewrites them. |
| Log says `no playable image was found on the search path` | The start directory does not hold your images; add the title again from the folder that has `data/images/`, or put them beside the program or in the data folder ([installing.md](../overview/installing.md)). |
| Wrong title starts | Two images of one title: the first the search finds wins, as for a plain run. |

## What was and was not checked

The tests (`cargo nextest run -p oag-steam`, and `steam` in `-p oag-game`) build
`shortcuts.vdf` files byte by byte in the documented layout, in both key
spellings Steam has used, and cover round trips, unrelated entries, new,
repeated and updated entries, removal and renumbering, several accounts,
every install location, no install, a running Steam, damaged files, file
modes, artwork and the `--launch-title` command line. **No file came from a
live Steam client**: the machine this was written on had no `shortcuts.vdf`.
Nothing was run against a real Steam or a Deck.
