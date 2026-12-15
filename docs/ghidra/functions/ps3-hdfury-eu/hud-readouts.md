# HD's shield hexagon, lap arc and position arc: what the runtime writes

2026-09-23. Opened to answer one question the layout could not: the in-race
HUD draws `DamageBar`, `DamageBarBg`, `ShieldBarText`, `LapBar0`-`6` and
`PosBar0`-`7` differently from what `HUD_damage_indicator.xml`,
`HUD_lap_counters.xml` and `HUD_positions.xml` author (see
[hd-hud.md](../../../formats/hd-hud.md#what-is-not-done)), and every copy of
those files on the disc was already checked. The answer is three per-tick
update functions, found from the widget names outward.

Read [race-hud.md](race-hud.md) for `Hud_LoadDefinition` and
[hud-sight.md](hud-sight.md) for `Hud_BindWidgets` first. Everything here is
below `0x32d5e0`, where Ghidra's own TOC (`0x008ad4d8`) is the right one -
`scripts/ps3-toc.py toc` prints `exact` for `0x000866c8`, `0x0009bb30` and
`0x000cf490`. Disassembly was cross-checked with `llvm-objdump` against the
decrypted `EBOOT.elf` wherever the decompiler's output is quoted below.

## The names

| Address | Name | Confidence |
| --- | --- | --- |
| `0x0009e3d0` | `Hud_Update` | 72 |
| `0x000866c8` | `Hud_UpdateShieldReadout` | 82 |
| `0x00089f60` | `Hud_SetShieldTimer` | 90 |
| `0x00096ef0` | `Hud_UpdateLapCounter` | 80 |
| `0x00096088` | `Hud_UpdatePositionCounter` | 78 |
| `0x00086e88` | `Hud_UpdateSpeedReadout` | 82 |
| `0x00200468` | `Text_SetColour` | 72 |

`Text_SetColour(text, argb, flag)` is four instructions: it stores `argb` at
`text+0xc4` and sets or clears bit 0 of `text+0x80` on `flag`. Every call site
below passes a literal ARGB word a `<Text>` widget is then drawn in - the text
counterpart of `Image_SetVertexColours` ([menu-blocks.md](menu-blocks.md)).

## Finding them: the bind offsets, then who reads them

`scripts/ps3-toc.py attrib` attributes all seven strings
(`DamageBarParent`, `DamageBar`, `DamageBarBg`, `DamageBarShieldBg`,
`ShieldBarText`, `LapBar%d`, `PosBar%d`) to `Hud_BindWidgets` (`0x0009bb30`)
and nothing else. Their TOC slots (`0x008a7a64`..`0x008a7a70`, `0x008a7b90`,
`0x008a7b94`) sit at `-0x5a74`..`-0x5a68`, `-0x5948`, `-0x5944` off the TOC, and
each `lwz r4,<disp>(r2)` in the bind is followed by a call to the
resolve-by-name helper `0x0067e6d0` and a `stw r3,<offset>(r30)`:

| Widget | HUD object offset | Bind site |
| --- | --- | --- |
| `DamageBar` | `+0x1b0` | `0x0009be7c` |
| `DamageBarBg` | `+0x1b4` | `0x0009be90` |
| `DamageBarShieldBg` | `+0x1bc`, **hidden at bind** (bit `0x4` of `+0x34` cleared) | `0x0009bf30` |
| `ShieldBarText` | `+0x1cc` | `0x0009bf64` |
| `nrgBarWo3` | `+0x190` | `0x0009bdf4` |
| `LapBar0`-`LapBar6` | `+0x2b4`..`+0x2cc`, each hidden at bind | `0x0009dc2c` loop |
| `PosBar0`-`PosBar7` | `+0x2d0`..`+0x2ec`, each hidden at bind | `0x0009d9e8` loop |

The same bind reads four floats off `DamageBar` for later: its vtable `+0x60`
getter into `+0x1dc` (the height), the `+0x74` getter into `+0x1d8` (its `y`),
and the widget's own `+0xd0`/`+0xd8` into `+0x1e0`/`+0x1e4` (source `V` and
source height). And it sets `+0x6a0`, a byte the shield colour reads below,
from `+0x6bc` - which it loads from `g_GameState+0xe0`, the mode id
([mode-manager.md](mode-manager.md)):

```
0009d1dc: lwz 0,1724(30)      ; +0x6bc, the mode
0009d1e0: cmpwi 7,0,13 / 21 / 8 / 20 / 14   -> +0x6a0 = 1
0009d208: li 0,0 ; stb 0,1696(30)            otherwise +0x6a0 = 0
```

A byte-offset search over the whole disassembly (`lwz rN,432(`, `436(`,
`460(`, `692(`, `720(`) then leaves exactly one reader of each set outside
the bind: `0x000866c8` for the shield trio, `0x00096ef0` for `LapBar*`,
`0x00096088` for `PosBar*`.

## They run every tick, from `Hud_Update`

All four are called from one function, `0x0009e3d0`, which calls
`Hud_BindWidgets` at `0x0009e454` and then dispatches on bits of `hud+0x44`:

```
0009e81c: rlwinm 0,11,0,30,30   ; bit 0x02 -> bl 0x866c8  Hud_UpdateShieldReadout
0009e828: rlwinm 0,11,0,29,29   ; bit 0x04 -> bl 0x96ef0  Hud_UpdateLapCounter
0009e8b4: rlwinm 0,11,0,25,25   ; bit 0x40 -> bl 0x96088  Hud_UpdatePositionCounter
```

each called as `f(dt, hud)` (`fmr 1,27 ; mr 3,27`). Which modes set which bit
of `hud+0x44` is unread; the three HUD layouts that author these widgets are
the obvious reading, and nothing contradicts it. 72 on `Hud_Update` rather than
higher for that reason: the dispatch is read, the per-mode flag word is not.

## `Hud_UpdateShieldReadout` (`0x000866c8`)

### Constants

All read directly (`scripts/ps3-toc.py u32`, big-endian IEEE-754):

| Slot | Value | Role |
| --- | --- | --- |
| `0x008a75c4` | `100.0` | shield to percent |
| `0x008a75b8` | `0.0` | floor of the percent; "timer idle" |
| `0x008a75bc` | `1.0` | one second; the fill's `1 - f` |
| `0x008a76c0` | `0.01` | percent to fraction |
| `0x008a764c` | `0.5` | half the height, for a centred widget |
| `0x008a7678` | `20.0` | the critical threshold, in percent |
| `0x008a7704` | `8.0` | flash rate: phase is `floor(t * 8)` |
| `0x008a76f8` | `-> "%2.1f"` | the `DamageBarShieldBg` variant's format |

### What it does, in order

`pct = max(p.shield * 100 / p.max, 0)`, `p` being the per-player record at
`hud+0x40` (`+0x48` and `+0x50` the two pool fields; the same record carries
the lap and place the two functions below read), and `f = pct * 0.01`.

1. **`DamageBar` is cropped from the top, bottom edge fixed.** Height
   `+0xb0 = f * H`; `y = y0 + (1 - f) * H * 0.5` through the vtable `+0x70`
   setter (the widget is `Centred`, so moving its centre down half the lost
   height pins the bottom); source height `+0xd8 = f * TH`; source
   `V = V0 + (1 - f) * TH`. `0x00086750`-`0x000867ac`. Not clamped above 1.
2. **A post-hit window.** `+0x10c` holds last frame's percent, `+0x110` a
   timer. If `(int)pct < (int)+0x10c`, or the timer is already above zero, the
   timer gains `dt` and wraps to zero once it reaches `1.0`
   (`0x000869a8`-`0x000869d8`). The comparison is on **`fctiwz`-truncated
   integers**, so a drop inside one whole percent does not arm it.
3. **A ship-side condition, `c`.** `ship` is the viewing player's craft,
   found through `RaceManager_GetInstance`'s eight-slot lookup (the same
   boilerplate [hud-sight.md](hud-sight.md) describes). `c = Ship_AbsorbWindowActive(ship) ||
   ship+0x6958 != 0`, where `0x000cf490` returns `0.0 <= ship+0x6a30 - ship+0x6a80 <= 1.0`:
   within one second of the **absorb** stamp, and `ship+0x6958` is a LeachBeam
   flag. Both are read in [the section below](#what-c-is-the-absorb-window-and-a-leach-flag).
4. **The colour.** `rgb = +0x6a0 ? 0xFFFFFF : 0x1664FF`, computed branch-free:

   ```
   00086a50: lbz 9,1696(31)          ; +0x6a0
   00086a54: lis 0,-234 ; ori 0,0,25856     ; 0xff166500
   00086a60: addi 9,9,-1 ; srawi 29,9,31    ; all-ones iff the byte is 0
   00086a70: and 29,29,0
   00086a78: addis 9,29,256 ; addi 29,9,-1  ; + 0x00ffffff, mod 2^32
   ```

   `0xff166500 + 0x00ffffff = 0x1001664ff`, which truncates to `0x001664FF` -
   the same "HD blue" `zone_hud.xml` authors on its own `DamageBar`. White in
   modes 8, 13, 14, 20 and 21 (SPElimination, 13, Detonator, MPElimination,
   21 - see [mode-manager.md](mode-manager.md) for which of those ids are
   assigned); blue in every other.
5. **Steady or flashing.** Flashing when `pct <= 20`, or the step-2 timer is
   running, or `c`. Flashing advances a second timer, `+0x1e8`, by `dt`; the
   phase is **on** when `(long)(t * 8)` is even, and the timer wraps to zero
   once it exceeds `1.0`. So the blink is 0.125 s on, 0.125 s off. The timer
   keeps its value between flashing episodes; nothing resets it on entry.
6. **The writes** (`0x00086a88`-`0x00086dd8`), `on` being the phase and `A`
   being `0xFF000000` when on and `0` when off:

   | State | `DamageBarBg` | `DamageBar` | `ShieldBarText` |
   | --- | --- | --- | --- |
   | steady | `0xFFFFFFFF` | `0xFF` + rgb | `0xFF` + rgb |
   | flashing, not `c` | `0xFFFF0000` when on, else `0xFFFFFFFF` | `0xFF` + rgb | `A` + rgb |
   | `c` | `0xFFFFFFFF` | `A` + rgb | `A` + rgb |

   `DamageBarBg` is always written `0xFFFFFFFF` first (`0x00086a88`), then
   overwritten red on an "on" frame (`0x00086dc0`:
   `(0xFF000000 | 0x00FF0000) & 0xFFFF0000`). Separately, `DamageBar+0x10c` is
   written `0xFF` in the `c` state and `0` otherwise; what that field is was not
   read.
7. **`nrgBarWo3` overrides all of it** when bound (`+0x190 != 0`, the `wo3`
   skin): `DamageBar` and `DamageBarBg` go to `0`, the bar is tinted
   `0x4CFFFFFF`/`0xBFFFFFFF` and the text white, with red (`0x4CFF0000`,
   `0xFFFF0000`) and green (`0x4C00FF00`, `0xFF00FF00`) variants on the same
   two conditions. Not a default-skin path.
8. **The digits.** When `DamageBarShieldBg` is null or hidden the text is
   `(int)pct` as up to three ASCII digits, **no `%`**, written through the
   string setter `0x00202d28` (`0x00086ba4`-`0x00086c54`, decimal by
   `mulhw` against `0x51eb851f`/`0x66666667`). The other branch formats
   `+0x1c4` with `"%2.1f"` and colours the text white in modes 13 and 21,
   `0xFF30FF30` otherwise. Then `+0x10c = pct`. **The other branch runs while a
   Shield is up**: see [the Shield countdown](#the-shield-countdown). (This
   page used to say the widget is in no shipped copy of the layout; `DATA06`'s
   copy authors it.)

**Confidence 82** on the table in step 6, the colour in step 4 and the crop in
step 1: every constant is a direct read, the branch structure was walked in the
disassembly as well as the decompile, and the three `talons-matched` frames of
the running original agree with the steady row - a full blue hexagon and a
blue `100`/`98`. What stays open: the field meanings behind `c` (step 3), and
the `+0x44` bit that gates the call.

## The Shield countdown

2026-11-27, `hd-gantry-weaponbox`. While a craft's Shield runs, the shield
hexagon's number is the **seconds left**, in green, over a second, slightly
larger green background, and the weapon box is empty. **Confidence 90**: static
read, then two RPCS3 boots.

**`Hud_SetShieldTimer` (`0x00089f60`)**, `(time, hud, show)`: returns when
`hud+0x1bc` (`DamageBarShieldBg`) is null; `show == 0` clears bit `0x4` of the
widget's `+0x34`; otherwise it stores `time` at `hud+0x1c4` and sets the bit.
Its one caller is in `PlayerStatus_Update`, `bl` at `0x000cc504`, which passes
`f1 = slot+0x1c8` and `show = (slot+0x200 >> 4) & 1`, `slot` being
`*(ship+0x5edc)`: bit `0x10` of the pickup slot's flags, the Shield-active bit.
`Hud_UpdateShieldReadout` then takes the `"%2.1f"` branch of step 8. Its text
colour write comes after the flash table of step 6, so the number does not
blink.

**The widget is authored once.** `HUD_damage_indicator.xml` ships on the
Fury disc in `DATA02` (904 B) and `DATA06` (1,192 B); the one difference is a
`DamageBarShieldBg` image between `DamageBarBg` and `DamageBar`, colour
`0xff00ff00`, 260 x 200 around the 254 x 194 hexagon from the same atlas
rectangle ([hd-hud.md](../../../formats/hd-hud.md#two-copies-of-the-shield-layout)).
The original draws it, so it reads `DATA06`'s copy in that race.

**Live**, Racebox Single Race, Talon's Junction, Feisar, the Shield written into
the slot (state 5) and fired with TRIANGLE
(`scripts/rpcs3-hd-gantry-board.py`, RPCS3 0.0.43-20574):

| | boot 1 | boot 2 |
| --- | --- | --- |
| `slot+0x1c8` at shield clock 0.50, 2.0, 3.0, 4.0 s | 4.451, 2.966, 1.954, 0.947 | 4.489, 2.946, 1.942, 0.926 |
| `hud+0x1c4` at the same pauses | (HUD not located) | 4.507, 2.979, 1.958, 0.942 |
| digits on the frame, green | `4.6` `3.1` `2.1` `1.1` | `4.6` `3.0` `2.0` `1.0` |
| `slot+0x200` | 16 | 16 |

In the same pause `hud+0x1c4` is 0.016 to 0.033 s behind the slot (more time
left): the HUD holds an earlier update's value. Ours draws the current tick's
timer; **not wired**, one boot (boot 1 did not locate the HUD). The frame trails RAM, by
about 0.15 s on boot 1 and 0.05 s on boot 2, which is what separates the digits
from the words. Boot 2 found `hud` at `0x329021b0`, `hud+0x1bc` non-null, its
`0x4` bit clear before the shot and set at all four pauses.

**Per title**, what the HUD shows while a Shield runs. The weapon box is empty on
all of them: the fire clears the held pickup.

| Title | Shown | Ours | Evidence | Confidence |
| --- | --- | --- | --- | --- |
| HD / Fury | seconds left in green, green backing | wired (`oag_title::hud::ShieldCountdown`) | above | 90 |
| PSN HD download | the percentage | already right | none of its four archives' XML names `DamageBarShieldBg`, so `hud+0x1bc` is null | 75 |
| Pulse (PSP) | nothing added: empty box, percentage | already right | static: `PlayerStatus_Update` (`0x0883b3b8`) takes the icon from the held id, writes the [`SubWeapon`](../psp-pulse-usa/sub-weapon.md) line for Autopilot and Cannon only, and reads neither the Shield flag nor its timer; [`shield-pickup.md`](../psp-pulse-usa/shield-pickup.md)'s image-wide scan finds no HUD reader | 85 |
| Pulse (PS2) | as PSP | already right | inherited from PSP, its own binary not read | inherited |
| Pure | nothing added: empty box, percentage | already right | static, USA: the fire (`0x0884c8bc`) clears the held id (`+0x1d8`) and the HUD update (`0x0892195c`) draws no icon for id `0`, with a text only for the Autopilot; no reader of the Shield fields (`+0x178`, `+0x17c`) found in it | 75 |
| 2048 | the `ManualShield` outline drains from the top; percentage unchanged | wired (`HudArt::shield_drain_widget`) | static: [2048's `shield.md`](../vita-2048-eu-v104/shield.md#the-hud-manualshield-drains-while-the-shield-runs). The executable also carries this page's countdown, but no layout it loads has the widget | 75 |
| Omega, HD circuits | seconds left | ported, inherited from HD | `data00`'s copy authors the widget and the executable holds `DamageBarShieldBg` and `%2.1f`; its update was not read | inherited |
| Omega, 2048 circuits | the drain | ported, inherited from 2048 | its `2048_hud\` layout authors `ManualShield` and its bind (`FUN_012d1590`) hides it; the update unread | inherited |

Of the comparison pairs, only HD's `shield-raised` and `shield-hit-flash` raise
a Shield. No Pulse, Pure, 2048 or Omega pair gives ours one, so none holds a
drain.

## `Hud_UpdateLapCounter` (`0x00096ef0`)

`lap = hud+0x40 -> +0xc`, `laps = hud+0x40 -> +0x10`; the two `Text` widgets
at `+0x278`/`+0x27c` show `lap` and `laps` (the big digit and the small
"of"). With `laps < 1` every `LapBar` stays hidden and the `+0x280` widget is
hidden too. Otherwise, with `n = laps - lap`:

```
LapBar_k is shown  iff  n < k + 1   (k = 0..6; bit 0x4 of +0x34 set)
```

So `7 - n` segments are up, the **last** ones: `LapBar6` (bottom right) first,
`LapBar0` (top) last, one more lighting as each lap starts. At lap 1 of 3,
`n = 2`: `LapBar2`-`LapBar6`, five segments. Nothing in the function writes a
colour to any of them - **the yellow is the atlas's own**: `HUD_Components.gtf`
holds the segments baked yellow at `U=339`, which the layout addresses with `V`
counted from the top of the image while the decoded rows run bottom-up, so a
sampler that reads `V` as a raw row index sees an empty region instead (see
[hd-hud.md](../../../formats/hd-hud.md#posbar0-7s-lit-count-tracks-place-lapbar0-6s-is-confounded)).

`lap` is 1-based in the frame this was checked against: `talons-matched/00.png`
reads `1` over `3`, and shows exactly `LapBar2`-`LapBar6` yellow, `LapBar0`
and `LapBar1` absent. Confidence 80.

## `Hud_UpdatePositionCounter` (`0x00096088`)

Outside the two head-to-head modes (`+0x6bc` of 9 or 18, which take a separate
two-name path) and the `+0x44 & 0x800` results list:

```
PosBar_k is shown  iff  k <= 8 - place   (k = 0..7)
```

with `place = hud+0x40 -> +0x14`, and **`8` a literal, not the field size**.
So 8th shows `PosBar0` alone, 7th `PosBar0`-`PosBar1`, 1st all eight. Again no
colour write: yellow from the atlas. Checked against `talons-matched/00.png`
(8th: one short yellow segment at the bottom) and `03.png` (7th: two, side by
side along the bottom edge, where `PosBar0` and `PosBar1` both sit at
`y=155`). Confidence 78: two places checked of eight, and `place = 0`, which
the formula would light as nine, is a state the function never meets in the
original and this page does not claim to know.

## What `c` is: the absorb window, and a leach flag

2026-10-02. Names, with the evidence below them.

| Address | Name | Confidence |
| --- | --- | --- |
| `0x000cf490` | `Ship_AbsorbWindowActive` | 75 |
| `0x000e9160` | `Ship_UpdatePickup_q` | 55 |
| `0x0013d7a8` | `LeachBeamManager_Update_q` | 65 |

**`ship+0x6a80` is the time of the last pickup absorb** (`ship+0x6a30` being the
craft's own clock, advanced at `0x000eaeb8`). Its writers are the constructors
(`-10.0`, so the window is closed at the start) and `0x000e9160`, which the
per-tick pickup step `0x000eabd0` calls after `0x000ea0c8` and `0x000e9cd0`.
`0x000e9160` returns at once without a held pickup (`*(ship+0x5edc) == 0`) and
otherwise dispatches on the slot object's state word (`*(ship+0x5edc)+0x204`, `-1`
empty) through two jump tables; four sites store `ship+0x6a30` into
`ship+0x6a80` (`0x000e93c0`, `0x000e9c0c`, `0x000e9c7c`, `0x000e9cc8`), two of
them reached through the `'B'`/`'Q'`/`'D'` network messages
`absorb-feedback.md` already met on the absorb path, and the fall-through that
follows the first calls `Ship_PlayAbsorbFeedback` (`0x000d9398`).

**Measured on the running original (live, AI craft).** Every craft runs
`0x000e9160`, so the eight craft were swept through the GDB stub every ~1.2 s
(`ship+0x6a30`, `+0x6a80`, `+0x6958`, `+0x7a5c`, the slot state) for 150 s and
200 s of a Talon's Junction race, two boots. A stamp appeared **three times**
and each time with `ship+0x7a5c` - the absorb feedback's timer, `1.0` counting
down, idle at `-ship+0x6a30` - at `1.0 - (ship+0x6a30 - stamp)` to within a
sweep (0.783 at 0.2 s after stamp `69.94`; 0.515 at 0.45 s; 0.466 at 0.51 s).
**Twelve other pickup slots cleared (a weapon fired, the state going to `-1`)
without a stamp and without `+0x7a5c` leaving idle.** The craft that stamped
held states 6, 6 and 0, so it is not a weapon type. That is the absorb
feedback starting, 3 of 3 and 0 of 12, not "a pickup was used"; the player's
own craft could not be made to absorb (no pad on the line in 35 s of
thrust - `circle`/`triangle`/`r1`/`l1`/`square` taps with an empty slot
changed nothing). Confidence 75: the correlation is clean and small.

**The visible effect agrees with the table in step 6, row `c`.** Writing
`ship+0x6a30` into `ship+0x6a80` on the player's craft (at 59.9 %) blinked the
fill and the number together for about a second, four frames on and four off,
with the background white throughout - no red in the bracket on any of 36 frames.

**`ship+0x6958` is set by the LeachBeam manager's per-tick update.**
`0x0013d7a8` sits beside `LeachBeamManager_Construct` (`0x0013d520`, 85), walks
the manager's beam list (`param+0x88` of them, each a `0xc9c0`-byte
`LeachBeam`), clears `*(beam+0xc94c)+0x6958` and sets it again to `1` for a beam
whose state word (`+0x4c`) is `4` with bit `0x1` of `+0x40`, while moving shield
between two craft (`+0x120` and `+0x128` of their pickup-slot objects). Which of
the two craft `beam+0xc94c` is - the one firing or the one beamed - was not
read, and so `ship+0x6958` is **not wired**. Confidence 65 for the name, 0 for
the owner.

## What the running original does at low shield

2026-10-02, a private RPCS3 (Recompiler), the Fury campaign's Talon's Junction
single race, Feisar, 1280x720 at 30 fps through the emulator's own recorder, the shield poked through the GDB stub.
The cells, found by scanning for the 140.0 the Feisar's pool starts at and
confirmed by writing 70.0 and reading the HUD's record follow within 0.5 s:

- **The local craft** is the slot of `rm+0xe8..0x104` (plus `rm+0x13e8`, the
  fallback) whose `ship+0x7a60` equals `hud+0x118` (0). `rm` is
  `[[0x008a6814]]`. The shield is **`ship+0x5fa0`** (f32). The HUD's record
  (`hud+0x40`, lap `+0xc`, laps `+0x10`, place `+0x14`, shield `+0x48`, maximum
  `+0x50`) is a mirror of it refreshed every tick, so a write to the record is
  undone within a frame - the first run poked it and saw nothing but a one-frame
  blank of the number.
- **The HUD object** (`hud`) sat at `0x32921a30` in four boots out of four, the
  interpreter's and three Recompiler's; the craft, the record and the shield
  cell moved by a few kilobytes boot to boot. Its `+0x10c`, `+0x110`, `+0x1e8`
  are the previous percentage, the post-hit timer and the flash accumulator.

| Question | Measured | Matches |
| --- | --- | --- |
| Flash rate | cycles per second at 30 fps over 22, 17 and 14 cycles (first boot): 3.95, 3.98, 4.00; over 14, 9 and 9 (second boot, `scripts/rpcs3-hud-probe.py schedule`): 3.96, 3.91, 4.03 | 8 phases a second |
| 20.0 % | flashes without end: red bracket and the number on, pale bracket and an empty plate off; the fill solid blue throughout | `<= 20` |
| 20.5 % | after the drop from 50 %: about 0.97 s of flashing (28 frames; 29-30 in the second boot), then a steady `20` for the rest of the 5 s | the post-hit window, no threshold flash |
| 15 %, 5 % | flashes, the digits `15` and `5` | |
| Rise to 60 % | the flash ends within a frame of the poke (30 fps, a poke freezes the clip, so a tick cannot be resolved) | |
| Post-hit arming | 60.9 to 60.2 %: `hud+0x110` stays `0.0`; 60.2 to 59.9 %: 0.20-0.234 a quarter second on; a rise arms nothing - in each of **three boots**, three reps a boot (first boot `0.2286`, `0.2298`, `0.2330`) | **`fctiwz`-truncated whole percent** |
| Absorb | fill and number blink, background white | row `c` |

`scripts/rpcs3-hud-probe.py arming` reproduces the arming rows (`schedule` films
the rest, `sweep` reads the absorb stamps).

The flash accumulator `hud+0x1e8` was read at 0.9833, 0.9574, 0.9395 and 0.9269
when a flash ended and picked up from there on the next (the values are read; that
a flash starting at 0.98 therefore starts on an "off" phase, `floor(7.9)` being odd,
is arithmetic on them - no recorded frame isolates a flash's first phase), so
**the phase at which a flash starts is the accumulator's, not the race clock's**.

Only the `arming` mode of the probe script has been run end to end three times;
`schedule` once (the second boot above); `sweep` is the `arm2.py` sweep that the
absorb reading comes from, folded into the script and not re-run from it.

## `Hud_UpdateSpeedReadout` (`0x00086e88`), and what `ThrustBar` shows

**2026-10-16, `hd-thrust-bar`.** `Hud_Update` calls it when bit `0x1` of `hud+0x44` is
set (`0x0009e3d0`, after `Hud_UpdateWrongWay`). It reads the same per-player record at
`hud+0x40` the three functions above read: `+0x0` is the speed figure its digits and
the `SpeedBar` crop come from, and **`+0x8` is the thrust percentage**.

    thrust = record[+0x8] * 0.01                      # 0x008a76c0 = 0.01f
    ThrustBar     (hud+0x538): +0xac (width) = thrust * widget[+0x140]    # no clamp, no chase
    ThrustBarText (hud+0x53c): text = (int)record[+0x8] digits, then "%"  # truncating, no leading zeros

`ThrustBar` and `ThrustBarText` were bound by name in `Hud_BindWidgets` (`0x0009bb30`:
`lwz r4,-0x5a30(r2)` and `-0x5a2c(r2)`, the strings at `0x0077f820`/`0x0077f830`, stores at
`hud+0x538`/`+0x53c`). The same function also writes the speed bar (`hud+0x198`, `km/h *
0x008a7708`, a reciprocal of 700, clamped by `0x008a75bc`, zero below 5 km/h) - see
[hd-hud.md](../../../formats/hd-hud.md#hds-speed-bar-fill-is-a-curvebar-and-it-draws) for why that
scale is open against the frames. The HUD does **no smoothing** of the thrust value (2048's
`Hud_Update` chases it at 140/100 per second; HD's does not).

**Where `record+8` comes from, measured on the running original.** `scripts/rpcs3-hd-thrust-bar.py`
finds the record the way `scripts/rpcs3-hud-probe.py` does and samples it with cross held, on the
EU disc (Fury grid, a Venom-class race, Pilot Assist on in the profile):

| Time into the run | `record+8` | Reading |
| --- | --- | --- |
| grid, cross not held | `0.0` | no throttle |
| racing, cross held | `98.99999` | `generalThrustPercentWhenEnabled` 99 for Venom/Flash, as a float: `0.99f * 100` |
| after contact (the assist's penalty window) | `91.99999` | `thrustPercentOnUse` 92 |
| a few samples mid-run | `0.0` | throttle released by the craft (wall contact) while cross stayed held |
| cross released, coasting | `0.0` | no throttle |

That is `Craft_UpdateThrottle`'s `craft+0x30c = target * PilotAssist_ThrustScale`
([pilot-assist.md](pilot-assist.md)), times 100, and it is why the reference frames read **98%**
(stationary on the grid) and **91%** (529 km/h): `(int)98.99999` and `(int)91.99999` truncate,
they do not round. Confidence **85** that the value is the craft's throttle after Pilot Assist's
scale (three measured plateaus matching two authored table values and zero; the writer of the
record itself - the per-tick mirror - was not located, so the link to `craft+0x30c` is by value,
not by a store). With Pilot Assist off the scale is the literal `1.0`, so the bar reads 100 while
the button is held (not measured on the running original). Not measured: the ramp between 0 and
the plateau (samples were 0.8 s apart), and the zero stretches mid-run.

## The time cluster (`Hud_UpdateTimeCluster`, `0x00094598`)

**2026-10-21, `hd-go-board-hud`, confidence 70.** The per-frame update of the top-right `TotalTime` cluster
(`param_1 + 0x1f8` the time text, `+0x1fc` the target text, `+0x200`/`+0x204` the caption and its colour). It reads the
HUD's status record at `hud+0x40`:

| Field | Meaning (read) |
| --- | --- |
| `+0x30` / `+0x6c` | the race clock in seconds (`f32`); `+0x6c` is used when it differs from the sentinel `DAT_008a75b8` |
| `+0x34` | a held time shown while the clock is under 4 s (`(int)(clock * 100) < 400` and non-zero) |
| `+0x3c` | the target's **remaining** time in centiseconds, `0xffffffff` = hidden |
| `+0x38` | a second time (the redden threshold) |

**Measured live (RPCS3, Modesto Heights Time Trial, one boot):** at `+0x30` = `68.606` s, `+0x3c` = `53040`; the sum
`53040 + 6860.6` is `59900.6`, so the target is 599.0 s, HD's `<RaceTimes Venom="599">` (hud.md, "HD's RECORD"). The
record sits where `scripts/rpcs3-hud-probe.py`'s record scan finds a `lap = 1`, `laps = 3`, place word triple at `+0xc`.
`PlayerStatus_Update` (`0x000cb928`) fills the status: for modes `5`, `0x13` and `10` it sums the lap splits
(`craft+0x7030`, 99 words) and the clock times 100, takes the stored best (`FUN_00020118`), and with a track stats
object at `mode+0x1bc` and no ladder (`mode+0x90 == 0`) races `min(best, stats float * 100)` at `+0xb0 + class * 4`
(`+0xc0` for mode `10`): Pulse's `Hud_UpdateTimeCluster_q` law. Not read: the writer of `+0x3c` itself, and what `+0x38`
holds. **Omega/2048: checked, applies, not wired by this page** (same `stats.xml` path; hud.md names the wiring).

### The lap-change branch: the lap hexagon takes the lap number

**2026-10-21, `hd-lap-hexagon`, confidence 85** (disassembly of `0x00095130`-`0x000952d4`, and watched live). The tail
of `Hud_UpdateTimeCluster` after the best-time text (`hud+0x1fc`) is skipped when that text is bound; with it unbound
(`HUD_lap_times.xml`'s layout, Time Trial) and `hud+0xac == 0` (not the Arcade clock layout) it runs the lap row update:

1. `lap = record+0xc`. Nothing happens while `hud+0x294 == lap` (initial value `0xffffffff`, so lap 1 never writes), nor
   unless `lap - 2` is `0..3`, i.e. **laps 2 to 5**, nor unless the three row widgets `hud+0x540+4i`, `+0x550+4i`, `+0x560+4i`
   (`Lap{n}Image`, `Lap{n}Text`, `Lap{n}Time`, row `i = lap - 2`) are all bound. Then `hud+0x294 = lap`.
2. `Time_FormatCentiseconds(record+0x34, buf, 0, 1)` writes the finished lap's time, `"%d.%02d.%02d"`, into the stack buffer.
   The row's image and both texts go opaque (`rgb | 0xff000000`), older rows' texts shift down one row, and the new row-0
   time text (`hud+0x560`) takes the time.
3. The **same stack buffer is then reused as a two-byte string**: `buf[0] = lap + 0x2f` for row 0's label (`hud+0x550`),
   the finished lap's number, and `buf[0] = lap + 0x30` for **`hud+0x298`, `CurrentTimeTxt`, the current lap number** as
   one ASCII digit. The decompiler hides this: it shows `local_118` (the time) passed to all three writes; the
   disassembly (`stb r9,0x78(r1)` at `0x00095298` and `0x000952bc`, each followed by a `0x00202d28` string set) does not.

Live on RPCS3 (Talon's Junction Time Trial, Venom, Feisar, player throttle held, the Autopilot only to reach the line,
`record = 0x306aa57c`, `hud = 0x329021b0`): `hud+0x294` read `0xffffffff` on lap 1, `2` at the lap 1 to 2 line and `3` at
the next; the hexagon read `1`, `2`, `3`. After the race (lap 4 of 3) it stayed `3`. Past lap 5 the guard is false, so the
digit holds at `5`. `Time_FormatCentiseconds` (`0x000835e0`): `r5 == 0` selects `"%d.%02d.%02d"`, otherwise
`"%d.%02d.%01d"`; `r6 != 0` clamps minutes of 10 and over to `9.59.99`; `0xffff` reads as zero. It is the formatter every
HUD clock here uses.

Wired as `oag_hud::draw::text_for`'s `CurrentTimeTxt` arm: the authored literal on lap 1, then the lap number capped at
`lap_splits.len() + 1` (the layout's four rows plus the first lap). The one layout that authors a literal there is the
one with no `BestTime`, so the branch's gate holds without a per-title field. **Omega: not checkable live** (no PS4
emulator); HD's HUD fragments ship in its data and the reader is shared, so the same layout and branch are expected.
2048: `HUD_lap_times.xml` is byte-identical but no played 2048 mode loads it (hd-hud.md, "The per-lap history draws").

## The pickup bar's idle dim (`Hud_UpdatePickupBar`, `0x0008df30`)

**2026-10-21, `hud-leftovers`, confidence 70** (static read; the frames agree, no live probe). The per-tick update of the
top-centre pickup bar. Widgets, from `Hud_BindWidgets`' TOC slots (`scripts/ps3-toc.py resolve 0x0009bb30`): `+0x524`
`PickupDetails` (the group holding the `DAMAGE`/`Absorb` texts and their two bars, hidden at bind, bits `0x6` cleared),
`+0x528` `PickupDamageBG`, `+0x52c` `PickupAbsorbBG`, `+0x530` `PickupAbsorb`, `+0x534` `PickupDamage`; the pickup table
row 0 (`PTR_008a7800 + hud*0x150 + 4`) is `PickupBackground`, the hexagon.

- **Every tick starts white.** `Image_SetVertexColours(+0x528, 0xffffffff)` and the same for `+0x52c`, before anything else.
- **The idle path writes `0x5affffff`** (alpha `0x5a`, 0.35) over `+0x528`, `+0x52c` and, with no pickup held
  (`record+0x58 == 0`), over the hexagon. A held pickup's hexagon takes the faded table colour instead.
- **The details group is shown only with a number to show** (`+0x530`/`+0x534` formatted, bits `0x6` set), the lit `DAMAGE` and
  `Absorb` state of `hd-race/talons-pack`.

**The two numbers (2026-12-01, `hud-held-pickup-prompt`, confidence 85).** After the jump-table stub (`r22` the per-state damage word,
`f27` the per-state float) the common tail at `0x0008e4c8` ends in `0x0008ede4`-`0x0008efc0`: `PickupAbsorb` (`+0x530`) is
`fctiwz(f27 * 100.0 / *(float*)(record + 0x50))`, the `100.0` at `0x008a75c4`, formatted into a three-digit buffer by hand;
`PickupDamage` (`+0x534`) is `fctiwz(r22 as float)`, unscaled. `record + 0x50` is the craft's maximum shield, so the absorb
figure is a percent of the pool and varies with the craft and the difficulty (Feisar Easy 140: Rocket absorb 20 is `14`, Turbo
25 is `17`). [hd-hud.md](../../../formats/hd-hud.md), "The DAMAGE and Absorb pills while a weapon is held". 2048's twin
(`0x81154172`, v1.04) does the same arithmetic for its first figure and prints its second float directly.

The frames: all 13 HD Time Trial pairs show the dim pills and a dim empty hexagon; the Talon's race frame with
`DAMAGE 0` and `Absorb 14` shows them bright. Ours drew every one of them at the layout's white. Wired as
`oag_title::hud::PickupIdle` on HD and Omega (inherits HD's; no Omega executable here to read): the pills dim throughout
(lit with a held weapon's figures since 2026-12-01, see below), the hexagon dim while `Readout::pickup` is `None`. **Not wired:** the held pickup's hexagon fade. What is read of the jump table
(`hd-lap-hexagon`, 2026-10-21, confidence 70, static): the slot `0x008a7808` holds `0x0008e188`, the base of 14 signed
offsets indexed by the pickup state `record+0x58` (`0..13`; case 0 is the idle path above, `0x0008e464`). Cases 1 to 13 are
five-instruction stubs (`0x0008f124`-`0x0008f210`, case 10 at `0x0008f040` not read) that each load an integer `r22` and a float `f27` out of the record at
a case-specific pair of offsets (case 1 `+0x8/+0x2c`, 2 `+0x34/+0x5c`, 3 `+0x64/+0x70`, 7 `+0xc0/+0xe0`, 8 `+0x118/+0x128`, 9 `+0xe8/+0xf8`,
11 `+0x140/+0x144`, 12 `+0x164/+0x174`, 13 `+0x180/+0x1a8`; cases 4 to 6 load `0` and only a float at `+0xa8`/`+0xb0`/`+0xb8`), set
`r25 = 1` and branch to the common tail at `0x0008e4c8`. So the held pickup's own count and timer feed one shared fade;
the tail walks the pickup table rows (`PTR_008a7800 + hud*0x150 + row*0x18`, an ARGB pair at `+8`/`+0xc`), advances a
per-row timer at `hud+0x50+4*row` by `dt`, shapes it with the easing helpers `0x00676fe8` and `0x00677528`, scales the
row colour's channels by it (clamped to `0..1`) and writes it to the hexagon and the pickup text `hud+0x2a4`. The row
colours are read since ([hd-pickup-table.md](hd-pickup-table.md)); the easing constants and what each record field is (ammo, cooldown, heat) are **not read**, and ours has no
per-pickup count or timer in `Readout`, so a held pickup's hexagon stays as authored.

2048: `HUD_pickups.xml` is not this layout, not checked.

## The proximity indicator: the arc under the craft

Lane `hd-shield-follow`, 2026-11-27. The faint arc the original shows on the road
under the craft is HUD art: `ProximityIndicator`, the rear-proximity widget. It is
no part of the shield and no floor geometry.

**Layout** (`HUD_proximity.xml`, loaded under `ForwardHUD` by `arcade_hud.xml`):
a `<Text name="ProximityIndicator" OffsetX="960" OffsetY="906">` holding the
centred `Image` `ProximityBar` (666 x 114, source `U358 V524` of
`HUD_Components.gtf`), which holds `ProxBackground` (`y=100`, 107 x 69,
`U415 V54`) and `Prox4`..`Prox0` (red `0xFFFF0000`, `y` 82 / 92 / 102 / 113 /
124, rotation centres `-764` .. `-806`). Only the arcade and elimination roots
load it (all three HUD styles); time trial, speed lap, zone, detonator and duel
do not. The `DATA00` copy of `elimination_hud.xml` loads `HUD_Elim_proximity.xml`
instead (the same two names); `DATA02`'s loads `HUD_proximity.xml`.

**The draws** (command ring of one frame, two boots, with and without a Shield;
confidence **92**):

| | `ProximityBar` | `ProxBackground` |
| --- | --- | --- |
| quads | 4, x 627 / 793.5 / 960 / 1126.5 / 1293, y 849..963 | 1, x 907..1014, y 952..1021 |
| texels | x 358..1024, y 386..500 (the authored `V524` flipped) | x 415..522, y 901..970 |

Both draw on the composite target (`0x210 = 0x10000`) with the HUD atlas
(1024 x 1024), the common HUD fragment program (`0x01114181`), blend
`SRC_ALPHA` / `ONE_MINUS_SRC_ALPHA` and vertex colour `ffffffcc` (the HUD's
`lit_alpha`). `Prox0`..`Prox4` are not drawn: the player is last on the grid and
nothing is behind. A Shield running changes neither draw.

`ProxBackground`'s rectangle centre is `y = 986.5`, 20 above the authored
`906 + 100 = 1006`: the update's idle lift below.

**Bind** (`Hud_BindWidgets`, `0x0009bb30`): `ProximityBar` `hud+0x5b8`,
`ProxBackground` `+0x4f4`, `Prox0`..`Prox4` `+0x4f8`..`+0x508`.
`ProxBackground`'s authored `y` is read off the widget (vtable `+0x74`,
`0x0009c000`) into `hud+0x290`. `ProximityBar` is one of the status groups
`Hud_ShowStatusGroups` shows and hides ([hud-start-gate.md](hud-start-gate.md)).

**The per-tick law** (`Hud_Update`, `0x0009e96c`..`0x0009facc`; first read statically, then
re-read instruction by instruction on 2026-12-11 with `analyzeHeadless -noanalysis -readOnly` on
`/hdfury/EBOOT-ps3-hdfury-eu.elf`; confidence **88**, the lit state not seen on the running
original):

1. Over every other craft, `FUN_000d0398(player, other, 0)` gives the signed along-track gap
   `progress(other) - progress(player)` (`ship+0x7010`), folded into half a lap either side
   (`0x008a8b04` is `0.5`, the lap length is `*(ship+0x6f64)`). A negative gap is behind.
2. **The side is the wrong-way flag.** The byte `*(hud+0x40)+0x54` is `status+0x54`, the byte
   `Hud_UpdateWrongWay` (`0x00093c48`) drives the `WrongWay` widget off
   ([hud-message-triggers.md](hud-message-triggers.md)). `0x0009ea40`..`0x0009ea50`: byte `0` keeps
   gaps below zero (`blt cr1`), non-zero keeps gaps above it (`ble cr6`). So the indicator watches
   the craft behind, and the craft ahead while the player drives the wrong way. The smallest `|gap|`
   wins, starting from `999.9` (`0x008a7c00`, bytes `4479f99a`).
3. `lit = int((1 - min(|gap| * 0.004, 1)) * 5 + 0.5)` (`0x0009eab0`..`0x0009ead8`: `fabs`, `fsel`
   against `1.0`, `fmadds` by `5.0` and `0.5`, `fctidz`); `0.004` is `0x008a7c0c`, bytes
   `3b83126f`, a range of **250 units**.
4. `lit == 0`: `Prox0`..`Prox4` hidden, `ProxBackground` unrotated at
   `y = hud+0x290 - 20` (`0x008a7678`, bytes `41a00000`).
5. `lit > 0`: `Prox0`..`Prox(lit-1)` and `ProxBackground` visible at their authored `y`, each
   rotated (`+0x12c`, the same field `0x0009fa7c` zeroes) by one angle. **The angle**
   (`0x0009f9d4`..`0x0009fa50`): `v = other.pos - player.pos` (`ship+0x6ff0`, the body position),
   normalised (`vrsqrtefp` with a Newton step), dotted with `*(*(ship+0x6944)+0x1d0)`, which is
   the body's **right row** ([collision-cues.md](collision-cues.md): "dot with body right,
   `+0x1d0`"; [physics.md](physics.md)), then clamped to `[-0.43, 0.43]` (`0x008a7c04` is
   `bedc28f6`, `0x008a7c08` is `3edc28f6`). Bit `0x200` of `hud+0x44` halves it (`0x0009ea94`);
   which mode sets that bit is **not read**.
6. **The pivot is authored.** Every segment and `ProxBackground` carries `RotationCentreOffsetY`
   (`-806`, `-795`, `-784`, `-774`, `-764` for `Prox0`..`4`, `-782` for the marker; Eliminator's
   `HUD_Elim_proximity.xml` `-1700`..`-1656` and `-1682`): the circle's centre sits that far
   above the widget, so a turn slides each along the arc. A craft dead right (`dot = +1`) turns
   them by `+0.43`.

**What is not read:** the rotation's screen direction. `Sprite::rotation` passes the layout's
`RotationTheta` through as clockwise (confidence 60 on that sign, `hd-hud.md`); ours draws the
marker and segments **towards the craft's side** (a craft behind-right moves them right), which
is what an indicator of "which side" has to do, and so takes the original's positive turn as
counter-clockwise. A frame of the original with a craft close behind would settle it:
`scripts/rpcs3-drive.py` with `grab_with_clock` on `arcade_hud`, a craft behind-left.

Wired 2026-12-11 (lane `hd-behind-indicator`): `oag_hud::proximity` (the law),
`oag_title::hud::ProximityIdle::rule` (HD's and Omega's numbers as data),
`RuntimeHud::proximity` drawing the lit state, `Race::proximity_craft` feeding it per view (so each
split-screen seat has its own). Pinned by `runtime::tests` (side, range, lit count, wrong way,
the pivot slide, each with a break-it) and `hd_hud_runtime_ground_truth::the_proximity_segments_carry_the_pivot_they_swing_about`.
Headless HD frames (single race, Autopilot, ticks 300 to 1600, 1920x1080) show no segment with
nothing behind, and the red stack sliding to the right and to the left as the craft behind
changes side. Only the arcade and elimination roots load the widgets; time trial, speed lap, zone,
detonator and duel draw none, which is why those modes show no indicator. The 2097 and WIP3OUT
skins author their own `ProxArrow`/`ProxBar` and draw none of it (`RETRO_ART.runtime` is `None`);
their law is **not read**.

**2048: checked, differs** (confidence 70). 2048's `data/xml/2048_hud/HUD_proximity.xml`
authors its own `ProximityIndicator` and `ProximityBar` with `ProxBackground2048`
and `Prox2048_*` children. Its original frames show no idle arc this build lacks
(the ring under the craft is already in both). Not wired; its law is unread.

**Omega: checked, applies, wired** (confidence 70; no Omega test of its own yet). `data/xml/HUD_proximity.xml` ships the same
names (`Prox0`..`4` included: an Omega HD-mode race frame lit the stack, 2026-12-11) and its original pairs (a native PC build of the same game) show the same
arc; Omega draws HD's `ALWAYS_ON` list. **Its own update function is unread**, so the lit law is
**inherited from HD** there, and the state gate Omega's `FUN_0126b030` puts on the group is not decoded.

## The retro skins (`2097_hud`, `wo3_hud`): what the same updates write over them

2026-12-14, `retro-skin-fixes`. Static reads of `0x00096ef0`, `0x00096088`, `0x00094598`, `0x000866c8`, `0x0009bb30` and
`0x00090608`, checked against frames of the running original in both skins (RPCS3, HD Fury EU, Racebox Single Race,
Venom, Vineta K, `data/reference/hd-retro-hud/`). **Confidence 85** for the lap chain, the time split, the energy bar
tint and the `nrgBarWo3`/`DamageBar` swap (read and seen in the frames); 75 for the flash colours, the `wo3` crop and the
lap history rows' colours (read, not seen live).

**The branch is the layout's own marker.** `Hud_LoadDefinition` (`0x00097be8`) looks up `wo3HUDType` then `2097HUDType`
(both empty `<Item>`s the skin's files author) and sets `hud+0xac` / `hud+0xad`; every update below branches on those two
bytes, not on the `HUD Style` string. Our `oag_hud::retro` keys on the same items.

**Lap counter** (`Hud_UpdateLapCounter`, when `laps >= 1`; two globals `0x00938560` and `0x00938998`, both `0` in a single
player race, skip it when both are set):

| Skin | `Lap` | `OfTxt` | `Lap Outof` |
| --- | --- | --- | --- |
| `wo3` | `x = w(LapTxt) + 10`, scale **1.2** (authored 1.0) | `x = Lap.x + w(Lap) + 10` | `x = OfTxt.x + w(OfTxt) + 10`, scale **1.2** |
| `2097` | authored (right-aligned at 40), scale 1.5 | authored | `x = OfTxt.x + w(OfTxt) + 10`, scale 1.5 |

`w` is the widget's own width (the same ink width the menu uses). The `2097` layout authors `Lap Outof` at `x=0`, on top
of the lap number; the frames read "1 OF 3". Omega's skins author their digits in `2097HUDNUM` / `wo3HUDNUM`, the same
`.fnt` as the skin face.

A Speed Lap has no lap target in our race state, but the original's record holds `99` and the chain prints it: "1 OF 99"
(`data/reference/hd-retro-hud/2097_speedlap.png`, confidence 90 for `2097`; `wo3` runs the same unconditional write,
read only). Wired for the retro skins (`Readout::speed_lap`). The default skin's layout goes through the same function and
its second hexagon is empty in ours: **not wired, not captured**. Zone's HUD composes no lap counter.

**Time** (`Hud_UpdateTimeCluster`; formatters `FUN_00085408` and `FUN_00085530`, unnamed): `wo3` writes `M:SS` and two
hundredths digits to `CurrentTimeTenths`, coloured `0x7f000000`; `2097` writes `M:SS.` and one tenth digit, white, at
`x = w(CurrentTime) + 95` from the parent. Both pin `9:59` from ten minutes.

**Place** (`Hud_UpdatePositionCounter`, `2097` only): `PositionOfTxt.x = Position Outof.x - 10 - w(PositionOfTxt)` and
`Position.x = PositionOfTxt.x - 10`.

**Speed**: the number alone (frames: `0`), the unit being the skin's own `RC_KMH` label (`2097`) or absent (`wo3`).

**Energy** (`Hud_UpdateShieldReadout`, only when `nrgBarWo3` is bound, both skins): `DamageBar` and `DamageBarBg` are
written `0` (so no shield hexagon), and the bar is tinted `0xBF` (`2097`) or `0x4C` (`wo3`) alpha **over white**,
replacing the authored colour, so the atlas's red-to-blue shows. While flashing (percent at or under 20, the post-hit
window, or absorbing) the "on" phase is red, or green while absorbing. `wo3` writes the percentage into
`ShieldBarText` in white (or the bar's colour), `2097` never writes it. `wo3` also crops the bar from the texture's
**left** edge: width `(0.9 f + 0.1) * 356`, source `u = 356 - width + 1`. The `2097` bar crops like any other, never
narrower than its `SlantedOffset` (97), which we do not model (a slanted edge and the floor).

**Lap history, `wo3` only** (`Hud_BindWidgets`, calls to `0x00090608`): with 3 laps the bottom two of the four
`Lap{n}Image` rows, with 4 or 5 the first `laps - 1`, are up from the grid on, each with a `--.--.--` placeholder in
`0x4cffffff` until its lap is set, when the image turns `0xff8ac0ca` and the time white. The `Lap{n}Text` number is
hidden. `2097` shows none at the grid.

**Also drawn that the default skin's allow-list omits**: `wo3`'s `ProximityBlock` under the fraction, `2097`'s nameless
`0x30000000` shade behind the bar, and the two literal `0`s padding `wo3`'s place counter.

**The top-centre block (`PickupBackground`, the yellow grid on `2097`, white slabs on `wo3`) is authored and drawn as
such by the original**: it is in both captures.

**2048 / Omega**: 2048's `2097_hud`/`wo3_hud` files carry the same markers, so the rules apply to it (**ported**; ours
is the one that draws them, 2048 having no `HUD Style` in the original). Omega: **ported** for its `2097_HUD`/`wo3_HUD`
files, checked by the same ground truth; its executable holds `2097HUDType`, `wo3HUDType`, `nrgBarWo3`, `LapTxt`
and `OfTxt` (byte search of `eboot.bin`, base and patch), and its laws were **not decompiled**: confidence that they
match HD's is 60. Its layouts differ in one visible way (`CurrentTimeTenths` authored at `x=328`, a `2097HUDNUM` role),
which HD's rule overwrites; whether Omega's does is open.

**Open**: the `4 s` grey blink on the clock (`0x80808080` in the same function), the `SlantedOffset` floor above, and
`HUD Style P2`.

## Not read

- **Which craft `beam+0xc94c` is** (above), so `ship+0x6958` is not wired.
- **Why the absorb stamp has four writers** - which pickup states reach which,
  and the two jump tables' cases. The player's own absorb was not seen.
- **Which bits of `hud+0x44`** each mode's HUD sets.
- **`0x0067e6d0`'s traversal order** - a hash-cached lookup
  (`0x0016d9a8`) falling back to a tree walk (`0x0016a920`). `arcade_hud.xml`
  composes two widgets named `DamageBar`, and which one this binds was not
  read from here; see [hd-hud.md](../../../formats/hd-hud.md) for why the one
  on `DamageBarBg`'s texture is taken as the bound one, preferring the same
  rectangle ("Detonator's score box").
- **`DamageBar+0x10c`**, written `0xFF`/`0` in step 6.
