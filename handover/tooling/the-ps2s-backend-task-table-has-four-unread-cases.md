---
status: re-first
titles: [pulse]
updated: 2026-12-25
summary: "PS2 BackendController task cases 0-3 (Launch, Kill, Pause, Run) unread; search WADS2.WAD for another route in"
---

# The PS2's backend task table: four unread cases

`g_refresh_mode` and the two read cases, `Switch50` and `Switch60`, are on
[refresh-mode.md](../../docs/ghidra/functions/ps2-pulse-eu/refresh-mode.md). Nothing here blocks: we
already play the 60 Hz cut, and do not reimplement the switch.

## Open

- **Cases 0-3 of the task table are unread**: `Launch` (`0x00186f20`), `Kill`
  (`0x0018701c`), `Pause` (`0x001870e8`) and `Run` (`0x00187128`). Unlike
  `Switch50`/`Switch60`, none of the four appears anywhere in `WADS2.WAD`, so
  either they are driven from somewhere that is not the front-end screen tree or
  they are unused. Which of those two it is has not been checked - the archive
  was searched for the names, not for another route into the dispatcher.
- **Whether the player's 60 Hz answer is persisted, or asked on every boot.**
  The `Switch` menu on `SwitchRefreshMode` carries no `save` attribute, where
  the Aspect Ratio list carries `save="true"`, which suggests it is asked every
  boot. That is a suggestion from one absent attribute and is deliberately
  unscored on `refresh-mode.md`. It matters only if this project ever wants to
  reproduce the boot chain's shape, not its picture.
- **What a PAL raster actually does with the 448 lines.** Inherited unchanged
  from [aspect-ratio.md](../../docs/ps2/aspect-ratio.md)'s own Open section,
  and now with the numbers attached: `0x00216d70` adds `(+640, +52)` at 60 Hz
  and `(+680, +72)` at 50 Hz to the per-mode screen offsets.

## Next Steps

1. Search `WADS2.WAD` for another route into `BackendController` - an element
   that constructs one without a `task`, or a `task` value that is not one of
   the six - before assuming cases 0-3 are dead. `just wad extract` the archive
   and grep for `BackendController`, which is one command.
2. If they are reachable, read `0x00186f20`, `0x0018701c`, `0x001870e8` and
   `0x00187128`; case 2 and case 3 both touch `0x0027a5c0` and a `+0x2c` flag
   bit, so they are probably a pair.
3. Only if step 1 or 2 turns up something that needs it: a PCSX2 boot with
   `just pcsx2-read 0x0027a85c` before and after answering the 60 Hz question
   settles the persistence question directly. Note the disc is PAL-only, so the
   *default* is the 50 Hz side and the 60 Hz side is only reachable by answering
   yes.
