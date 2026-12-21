# `SubWeapon`: the line under the pickup's icon

One text widget, `SubWeapon`, is written by the player's status update **every frame**. It
prints the Cannon's rounds left and the Autopilot's seconds left, and is empty otherwise. Read
in all five titles' executables on 2026-10-26 (`cannon-ammo-hud`); the Pulse reading is also
watched live in a frame of the original. Ours draws it as `oag_hud::SubWeapon`
(`Readout::sub_weapon`, `oag_hud::draw::text_for`).

| Address (Pulse USA) | Name | Confidence |
| --- | --- | ---: |
| `0x0883b3b8` | `PlayerStatus_Update` (named, [race-progress.md](race-progress.md)) | 92 |
| `0x0885776c` | `WeaponPickup_ArmCannon` | 85 |

## What `PlayerStatus_Update` writes

For the local player, with a pickup object (`*(entity+0x4c)`) and `g_game_mode != 0xc`
(`AI Race`; or the debug override), it builds one string in a stack buffer and hands it to the
widget. The buffer starts as the empty string (`0x08a7b5a8`, one NUL).

| Step | Instructions | What |
| --- | --- | --- |
| 1 | `0x0883be08..0x0883be48` | `pickup+0x1b8 & 0x800` (the Autopilot's running bit, [autopilot.md](autopilot.md)): `sprintf(buf, "%1.2f", (double)pickup+0x148)`, the format at `0x08a7b5ac` |
| 2 | `0x0883be54..0x0883be98` | the same branch's compare of the timer with `1.0` feeds `Craft_SetAutopilotBlend` (`0x08848664`): **it is the controls' blend, not a restyle of the text** |
| 3 | `0x0883bed0..0x0883bedc` | with the running bit set and the icon id (`+0x90`, from the held id) still `0`, the icon id becomes `6`: **the Autopilot's own icon stays up while it runs** |
| 4 | `0x0883bf60..0x0883bf8c` | `pickup+0x1bc == 3` (the Cannon): `sprintf(buf, "%d", pickup+0x154)`, the format at `0x08a7b5b4`, **over** whatever step 1 wrote |
| 5 | `0x0883bfc4..0x0883c01c` | the widget is `g_hud+0x248` (cached by `Hud_BindWidgets`) or found by name `"HUD->" + "SubWeapon"` when `g_hud+0x169` is clear; `FUN_088ccf6c(widget, buf, 0)` copies the buffer into the widget's text |

Confidence **92** for the Autopilot half: seen live as well as read - `pulse-psp-race/talons-alongside`
shows `5.00` under the Autopilot's hexagon, at the widget's authored place
(`Arcade_HUD.xml`: `x=240 y=45`, `HUD` font, scale `0.6`, centred), and ours draws the same
glyphs in the same place (`2.67` in the same crop). Confidence **94** for the Cannon half, **seen
live with the counter poked** (2026-10-26, PPSSPP v1.20.4 software renderer, the saved state
`race-talons-venom-alongside`): the player's pickup object (`*(entity+0x4c)`) got `+0x1bc = 3`,
`+0x1c0 = 3`, `+0x154 = N` and the Autopilot's running bit cleared, and the HUD showed the
Cannon's hexagon with `30`, `17`, `9` and `1` under it for `N = 30, 17, 9, 1`, in the Autopilot
timer's place and glyphs; with `+0x1bc = -1` the icon and the line both went. **A natural fire was
not reproduced**: the pad's Square did not reach the restored state's `Cannon_UpdateReload` (the
counter stayed `30` under a held button), so the live frames prove the print, its place and its
font, and the decrement is the already-recorded `Cannon_UpdateReload`.

## The Cannon's counter is armed when the pickup is granted

`WeaponPickup_Grant` (`0x08861d20`, the only caller) calls `FUN_0885776c` for the Cannon:

```c
void WeaponPickup_ArmCannon(void *unused, Pickup *pickup) {   // 0x0885776c
    pickup->held      = 3;                                     // +0x1bc
    pickup->held_copy = 3;                                     // +0x1c0
    pickup->shots     = ActiveCannonStats()->rounds;           // +0x154 <- stats +0x70
    cannons_granted++;                                         // DAT_08ab0ee8
}
```

So the HUD reads the full `<Stats rounds>` (`30`) the moment the pickup is taken, and
`Cannon_UpdateReload` ([cannon-quake-leachbeam.md](cannon-quake-leachbeam.md)) decrements it per
round. Held by id `-1` after the last round (`shots == 0`), the line goes empty. Ours arms its
counter on the first round instead (`Held::cannon_rounds`, chosen), so the readout shows the
authored count while that counter reads `0` - the same number the original has in it.

## The `1000000000.00` on the capture frames is this line

`zone-speed-class.md` recorded a `1000000000.00` in `SubWeapon`'s buffer as "a leftover ... the
writer was not found". The writer is step 1. `scripts/psp-autopilot-rail.py`,
`psp-postrace.py` and `psp-ai-thrust.py` arm the Autopilot pickup's timer at `1.0e9` so a saved
state keeps flying, and the HUD prints that timer: `%1.2f` of `1e9`. The Time Trial grid state
(no Autopilot) reads empty, which is step 0. `psp-pulse-pair.py` now puts the authored `5.0` back
before the screenshot, so a pair shows `5.00`.

## Cross-title

| Title | Where | Reading |
| --- | --- | --- |
| HD/Fury | `0x000cb928` (`PlayerStatus_Update`, [autopilot.md](../ps3-hdfury-eu/autopilot.md)) | **ported**. Timer `%1.2f` at `pickup+0x158` (`0x000cca84`), running bit `pickup+0x200 & 0x800`; Cannon `pickup+0x204 == 3`, `"%d"` of `pickup+0x164` (`0x000cca40..0x000cca50`, strings `0x00781b40`, `0x00781b48`); text written with `FUN_00202d28(widget, buf, 0, 0)` at `0x000cc124`, the widget `hud+0x2a4`. Authored in every pickup layout (`hud_pickups.xml`: `HUDSmall` scale `0.9`, centred, `y=22` under the icon). Wired and drawn |
| Omega | `FUN_012e5470` | **ported**, read in the PS4 executable. Timer `%1.2f` at `pickup+0x158` (`0x012e665f`), Cannon `pickup+0x218 == 3`, `"%d"` (`0x0183cb92`) of `pickup+0x164` (`0x012e66d4..0x012e66f1`), text write `0x014d2ff0(widget=hud+0x418, buf, 0)` at `0x012e67ea`. The `"SubWeapon"` string (`0x01814c84`) has no resolved reference, so the widget's identity is inferred from the neighbouring strings (the same three as Pulse's cluster) - confidence 78 |
| 2048 | `FUN_811b1ee2` (v1.04, `Player_UpdateHudData`) | **ported** (2026-12-21, confidence 85, static). The same writer: `%1.2f` of `pickup+0x148`, `pickup+0x1f8 == 3` then `"%d"` (`0x814925ec`) of `pickup+0x154`, `FUN_810e33d4(widget, buf, 0, 0)`; the `0x800` bit and `g_game_mode != 0xc` as on Pulse. Where it sits: "2048's line rides `PickupParent`", below |
| Pure | around `0x08921a18..0x089224c8` (`PlayerStatus_Update`'s twin, unnamed) | **Autopilot half only**. The running flag (`lbu +0x154` of the status block's pickup object) selects `sprintf(buf, "%1.2f", pickup+0x15c)` (`0x08922340..0x0892236c`) and `SubWeapon` is looked up by name after it (`0x08922484..0x089224c8`). **No Cannon**: no `"%d"` in the function's string cluster (Pulse has `"%1.2f\0%d"`; Pure has `"%1.2f"` then `"SubWeapon"`), and the roster has none ([weapon-stats.md](../../../formats/weapon-stats.md)). Drawn. **The forced icon id differs in the number only**: Pure writes `7` (`0x089223f4`) where Pulse writes `6`, after its own switch on the held id (`pickup+0x1d8`, eleven cases, `0x08922170..0x08922288`); which held id Pure's Autopilot is, and so that `7` is its Autopilot icon, is unread |
| Pulse PS2 | - | **not investigated** beyond the strings: the PS2 executable carries `SubWeapon` in its layout-name pool and is open in Ghidra, but nobody has looked for its writer. Ours is shared across the two pressings |

## 2048's line rides `PickupParent`

2026-12-21, WipEout 2048 EU v1.04, static (`Hud_BindWidgets` `0x81192cd0`,
`Hud_UpdatePickupIcon` `0x81194f9c`), confidence 85. `SubWeapon` is a child of
`HUD_pickups.xml`'s `PickupParent` (`OffsetX=480 OffsetY=60`, the line at `(0, 63)`), which the
binder caches at `hud+0xa0`; `PickupIcon` is `+0xa4`, `PickupText` `+0xac`.

- **Ungifted craft.** The held branch sets the parent visible on every frame and moves it (its
  `+0x3c`/`+0x40`): authored position during the grant announcement, then the 1800 px/s fly, then
  the slot (`PickupBgFrame`'s centre, 2 px right). The not-held branch hides it once the icon has
  collapsed. So the count is under the icon for as long as a Cannon is held.
- **Gifted craft** (the Qirex prototype). The binder moves the parent to the slot at bind and the
  gifted arm never moves or hides it, so the count sits under the ring at once. `(144, 510.5)`
  in 960x544, where the original's grid frame reads `10`
  (`data/reference/2048-proto-hud/theirs-qirex-grid.png`): **seen**.
- **Not prototype-specific**: the writer tests only the held weapon (`3`) and the Autopilot bit.
  No frame of an ungifted 2048 craft holding a Cannon was taken on the original; the ungifted
  path rests on the reads above.

The DLC campaign's `Elimination_HUD_HD.xml` and `TimeTrial_HUD_HD.xml` include the same
`HUD_pickups.xml` and `HUD_damage_indicator.xml` (read in the files), so ours draws the line at
the slot there too; that the original runs the same update on them is inferred from the widgets
being found by name, not seen. **Omega: ported** (`FUN_012e5470` writes, `FUN_012bba20`
moves the parent, both already read; `gift_cannon_ground_truth.rs` draws the Omega prototype's
count; no PS4 frame).

Ours: `oag_hud::dialect_2048::placed_sub_weapon`. In a split screen `SubWeapon` and
`GiftCannon*` are in the icon's group of `SplitHud_2048.toml`, since both are placed from the
icon's rect.

## What ours does not do

- **`g_game_mode == 0xc` (`AI Race`)** prints nothing in the original; ours has no such mode.
- **Pure's held icon draws in `--race`** (Turbo and Quake measured, box within 1 px of the original's:
  [pickups.md](../../../gameplay/pickups.md), "The held box against the original"). Whether it stays up while the
  Autopilot runs is not checked.
- **A craft holding the Cannon while an Autopilot runs** shows the Cannon's count (step 4 over step
  1), and ours matches; whether the original lets the two coexist was not read.
