---
status: ready-to-wire
titles: [all]
updated: 2026-12-15
summary: "Desktop add-a-game is built; Android picker, a way back to the chooser, DLC packs and runs on real Windows, macOS and portal Linux are open"
size: M (50)
difficulty: medium (50)
---

# Adding a game: what is left after the desktop flow

Built: the first screen (ADD A GAME, OPEN GAMES FOLDER, QUIT), the system file window, a dropped
file, copy or move with the space shown first, and `.zip` read by content
([launcher](../../docs/ui/launcher.md), "Adding a game"; `oag-install`).

## Open

- **Android**: a document picker feeding `oag_install::Source` (a stream, not a path), the same
  question screen, and the `adb push` text on the not-found screen replaced.
- **A way back to the chooser** from a running game (CHANGE GAME row): deferred.
- **DLC and update packs** (Pulse and Pure DLC, 2048 patch and DLC `.vpk`, HD updates) are not
  added by this flow; a pack is judged as a game and refused.
- **Not run on a real Windows, macOS or desktop-portal Linux**: the file window (`rfd`), the
  folder opener and the Windows console attach were type-checked (MinGW) and the PE subsystem read,
  never seen on those systems. A Linux with no portal returns from the dialog at once; the screen
  then says the window would not open (a 200 ms heuristic).
- **No picture of the progress and no-room screens from a real run** (a real copy of a game
  image is not made in tests); both are unit-tested on their text.
- Omega's two `.pkg` files added together were not run on a real pair.
