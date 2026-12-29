# Menu input: the left stick and a held direction

What the pad does in every front-end screen (menu lists, value rows, ship, team,
track and class pickers, HD's hex grid, 2048's map, the pause menu and the end of
a race) beyond a single press of the d-pad. One layer, `oag_core::repeat`,
runs in `Controls::player_snapshots` for the keyboard slot's pad while a menu
has the input (`Session::menu_has_the_pad`); no screen has a timer of its own.
A screen that reads each device apart (split-screen Ship Select, LAN and online:
`Controls::device_presses`) gets the same for every pad, each with its own timer
(`repeat::DeviceNav`).

| Behaviour | Value | Source |
| --- | --- | --- |
| A held pad direction fires again after | 0.4 s | Omega's `pad+0x10d0`, static reading (confidence 84), `docs/ghidra/functions/ps4-omega-eu/campaign-map-pad.md` |
| and then every | 0.12 s | Omega's `pad+0x10d4` (84) |
| The left stick presses its dominant axis past | 0.5 of the deadzoned axis (about 0.55 raw) | **chosen, not measured** |
| and lets go below | 0.35 of the deadzoned axis | **chosen, not measured** |

## What the original does

- **Omega** (and so 2048's map, by lineage): the d-pad auto-repeats at 0.4 s then 0.12 s and the
  left stick never reaches `Button` (`campaign-map-pad.md`).
- **Pulse**: `ListWidget` carries an `AutoRepeat` flag (`+0x108`) that defaults off
  and the lists measured author none (`docs/ghidra/functions/psp-pulse-usa/music-list.md`, "A press is
  one step"; `docs/ui/pause-menu.md`). Holding a direction to cycle is this build's
  addition on Pulse and Pure, not the original's behaviour.
- **HD/Fury**: one RAM observation (`right` held 1.1 s stepped at 0.05, 0.56 and 0.88 s) and an
  input layer "about 0.5 s then 0.3 s" under the picker's own 0.2 s cooldown
  (`docs/ghidra/functions/ps3-hdfury-eu/ship-select-ring.md`, "The key repeat is not read"). Not
  enough for a delay and a period (confidence 25), so HD takes Omega's constants here; the picker's
  0.2 s `step_gate` still drops steps that arrive inside it.

Every title therefore runs one measured pair (Omega's, **inherited** by 2048 and HD, **chosen** on
Pulse and Pure). A title's own pair, once measured, is `Title` data (ADR-0058); nothing needs it yet.
The d-pad hold was not measured on PPSSPP or RPCS3 for this change: neither original repeats a
Pulse list, and HD's constants need the decompile of `FUN_006770c8`.

## Rules

- **Pad only.** A keyboard direction takes no part: the operating system repeats a held key and a
  second repeat would double it.
- **A repeat is one more press edge**, never a held bit, so a screen that reads `take(Down)` or
  `is_pressed(Down)` needs no change and none of them can step twice in a tick. `Any` is not raised by
  a repeat, so a held direction never retriggers a "press any button" screen.
- **The stick** presses the direction of its dominant axis (a diagonal never steps a row and a
  value together), and the stick's direction holds like a d-pad bit, so it repeats the same way. Up is
  `+y`. The thresholds are on the axis after `pad::resolve`'s deadzone and rescale, so a stick
  resting inside the 0.1 deadzone, or drifting short of 0.5, never steps.
- **The consoles** run the same rule: each port feeds its menus through `MenuNav::feed`, one tick a
  picture, so the 3DS and the PSP repeat as the desktop does.
- **The name page** (`oag_ui_screens::tag_entry`) counts its own hold on Up and Down: the first
  repeat after 10 ticks, then every 2, which is the original widget's
  ([menu-sounds.md](../ghidra/functions/psp-pulse-usa/menu-sounds.md), confidence 88). That goes for
  a keyboard too, and the rule above adds no step to it.
- **Where it is off**: a running race (the stick steers, a direction is a held button), photo mode and
  the replay viewer (their own sticks and repeat, `oag_raceplay::photo`). The pause menu and the
  end-of-race screens have it.
- **Only the keyboard's slot**: the front end has one cursor, read off that slot's buttons.
- **Pointer, touch and the keyboard are unchanged.** A rebinding capture reads key events and
  never these edges.

## Checks

- `oag_input::tests::repeat`: a held direction presses at once, then near 24 ticks, then every 7;
  nothing repeats outside a menu or on a keyboard direction; releasing restarts the delay; a stick
  inside the threshold steps nothing, one across it steps once then repeats, a diagonal presses
  one axis, and in between the two thresholds the press holds.
- `oag_ui` `map_focus`: a press edge moves the 2048 map's focus one event and a hold adds none.
- `--drive`: `lstick 0 -1 100` on the main page of Pulse (EU) moved the focus row 0 to 1 at the
  press, to 2 24 ticks later, then every 7 to 8 ticks; `lstick 0 1 100` walked it back the same way,
  wrapping at the ends. On the Race Box Ship Select the focus ran Assegai, Qirex (press), Feisar (+24),
  then one ship every 7 ticks.
