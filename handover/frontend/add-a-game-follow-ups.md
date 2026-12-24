---
status: ready-to-wire
titles: [all]
updated: 2026-12-24
summary: "Desktop and Android add-a-game are built; a way back to the chooser, DLC packs, a phone pad and runs on real Windows, macOS and portal Linux are open"
size: M (50)
difficulty: medium (50)
---

# Adding a game: what is left after the desktop flow

Built: the first screen (ADD A GAME, OPEN GAMES FOLDER, QUIT), the system file window, a dropped
file, copy or move with the space shown first, and `.zip` read by content
([launcher](../../docs/ui/launcher.md), "Adding a game"; `oag-install`).

## Open

- **Android, landed** ([Android](../../docs/tools/android.md), "Adding a game"): the picker, a stream `Source`,
  the same question screen at 1.5x on a phone, the first screen in place of the `adb push` text. Left:
  - The question names the file, not the title (a document cannot be read before its copy); a game's
    name appears on the done screen. A prefix read would need `oag-disc` to open a stream, not a path.
  - The failure reasons the phone prints are English text built in code (copy proposals are in the
    lane's report); they have no string ids yet.
  - Not run on the phone: a full disk, a revoked grant (only a document removed before its copy), the
    pad's buttons (no pad was paired), Omega's two `.pkg` files and a `.vpk`/`.zip`, the Android 8
    to 10 devices. A copy has no foreground service, so a phone that kills the app in the background
    ends it mid-copy; the next start cleans up, the player starts again.
  - Key 66 (ENTER) sent with `adb shell input keyevent` did nothing on the add screens, while 23
    (DPAD_CENTER) and 96 (BUTTON_A) operated every button; not investigated (a hardware keyboard on a
    phone is untested).
  - ~~ADD A GAME exists only while no game is installed~~: the chooser has the button now, labelled
    ADD GAME, DLC OR MOD (a second game on a phone is the same tap; no phone was used, `cargo ndk check`
    only).
- **A way back to the chooser** from a running game (CHANGE GAME row): deferred.
- **DLC and mods** are added by the same button now (Pulse and Pure DLC zips, mods, texture packs).
  Still open: 2048 patch and DLC `.vpk` go through the game path as before; a loose `.edat` and a
  mod folder are refused.
- **HD's update cannot be added** ([launcher](../../docs/ui/launcher.md), "HD's update"): plan,
  not built (more than half a day):
  1. `oag-install` adds a whole folder: a tree walked into the staging folder, renamed into place,
     with the same cancel, space check and move rules as a file (`stored_name` flattens `/`, so
     today's `Run` cannot).
  2. A disc update (`PARAM.SFO` `CATEGORY` `GD`) goes beside the images, where `ps3_updates`
     reads it; an installed PSN folder goes under `extracted/ps3/`.
  3. Adding an HD disc image takes its release's `GD` folder lying beside it along, and the
     space question counts it. This is the case that needs no new control.
  4. A dropped folder reaches the screen only where the window takes drops (not Wayland), and the
     file window returns files, so picking a folder needs a second button and its wording.
- **Not run on a real Windows, macOS or desktop-portal Linux**: the file window (`rfd`), the
  folder opener and the Windows console attach were type-checked (MinGW) and the PE subsystem read,
  never seen on those systems. A Linux with no portal returns from the dialog at once; the screen
  then says the window would not open (a 200 ms heuristic).
- **No picture of the progress and no-room screens from a real run** (a real copy of a game
  image is not made in tests); both are unit-tested on their text.
- Omega's two `.pkg` files added together were not run on a real pair.
