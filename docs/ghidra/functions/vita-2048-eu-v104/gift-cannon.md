# The gift Cannon: a heavy magazine on a timer

2026-12-11 (`2048-craft-weapon-set`). WipEout 2048 EU v1.04 `eboot.elf` (image base
`0x81000000`) and Omega's base `eboot.bin` (image base `0x01000000`), static, headless Ghidra.
No frame of either original was compared. Implemented by `oag_raceplay`'s
`weapons::gift_cannon`, `oag_weapons::armament::CraftArmament` and
`oag_tables::weapons::GiftCannonStats`.

Only the Qirex prototype (`qirex2048\4`) authors `<BespokeStats><Weapons gift_cannon_time>`
(`3.0`). Its `<WeaponSet>` clears every weapon, so no pad ever answers it
([weapon-pad-sets.md](weapon-pad-sets.md)): this is how it is armed at all.

| Address | Name | Confidence |
| --- | --- | --- |
| `0x811abe80` | `Handling_ReadWeapons` | 85 |
| `0x81010502` | `WeaponStats_ParseGiftCannon` | 85 |
| `0x812cfec2` | `Craft_UpdateCannonReload` | 80 |
| `0x811e0e1c` | `WeaponPickup_ArmCannon` | 80 |
| `0x812d0000` | `Craft_AbsorbHeldWeapon` | 70 |
| Omega `0x0176b880` | `Craft_UpdateCannonReload` | 80 |
| Omega `0x0176bbe0` | `Craft_AbsorbHeldWeapon` | 70 |

## The two inputs

- `Handling_ReadWeapons` stores `gift_cannon_time` at handling `+0x4c0` (default `0`). Every
  reader asks first whether it is above zero.
- `WeaponStats_ParseGiftCannon` reads `<Weapon type="GiftCannon">` into the weapon stats:
  `rounds` `+0xd0` (integer), `absorb` `+0xd4`, `rate` `+0xd8` (stored as `1 / rate`),
  `damage_per_bullet` `+0xdc`, `slowdown_time` `+0xe0`, `num_clips` `+0xf8` (integer). The
  Cannon's own are `+0xa8..+0xb8`. Both `_2048` tables author the block: `absorb="30"
  rounds="30" rate="30" damage_per_bullet="6" slowdown_time="0.03" num_clips="3"`.

## The grant, in the craft update `0x812cb4da`

Confidence 80. Run in craft state `1` (racing) for driver types `0` and `2`, the same test
`WeaponPads_TestCraft` makes, and only when the game mode's class `mode+0x190` is `1`, `2` or
`4` (the Eliminator classes `{1, 4}` of [weapon-ai-fire.md](weapon-ai-fire.md) and `2`, the
arcade race):

```c
if (handling+0x4c0 > 0 && (slot->rounds < stats+0xd0 || slot->weapon == -1)) {
    craft->gift_timer += dt;                       // craft[0x4715]
    if (craft->gift_timer >= handling+0x4c0) {
        craft->gift_timer = 0;
        have = slot->weapon == -1 ? 0 : slot->rounds;
        WeaponPickup_ArmCannon(slot);              // weapon = Cannon, reload timer kept
        slot->rounds = min(have + stats+0xd0 / stats+0xf8, stats+0xd0);
    }
}
```

**No weapons-off test.** The block reads neither the global weapons flag `WeaponPads_TestCraft`
reads (`DAT_8153fc58`) nor the event's `m_bDisableWeapons`, so on a static reading an arcade race
that turns its pads off still arms the prototype (confidence 70; no such event was run). Ours does
the same: such an event arms no pad set and leaves weapons on.

So the prototype gains 10 rounds every 3 s and banks at most 30. The timer does not advance on
a full magazine and is not reset by one.

## What a gifted craft's Cannon does differently

Every reader tests the **firer's** `+0x4c0 > 0`.

- **Rate.** `Craft_UpdateCannonReload` reloads with `+0xd8` (30 rounds a second) rather than
  `+0xb0` (20). Confidence 80. The base class's method at `0x811ca626` reads `+0xb0` alone and
  is overridden in the craft vtables.
- **Damage and slowdown.** The two Cannon hit paths (`0x811e062c`, `0x811e126a`) take `+0xdc`
  and `+0xe0`, both multiplied like the Cannon's by the firer's `weapon_damage_multiplier`
  (`+0x4c4`). Confidence 80.
- **Absorb.** `Craft_AbsorbHeldWeapon` pays `+0xd4 * rounds / +0xd0`; for an ungifted craft
  `+0xac * rounds / +0xa8`. Confidence 70 for the
  gifted arm, 80 for the ungifted one (the case re-read 2026-12-22: the float product and quotient,
  no truncation of the result). Ours pays both on 2048 and Omega
  (`oag_title::weapons::Weapons::cannon_absorb_by_magazine`); the other titles keep the whole figure.
- **Presentation.** The firing sound is `NGP_CannonHeavy` instead of `NGP_Cannonfire` (wired),
  the ejected casing `WO_SUPER_CARTRIDGE` instead of `WO_SPENT_CARTRIDGE` (wired on 2048,
  [cannon-casings.md](cannon-casings.md)), and the HUD draws the gift cluster below (wired).

## The HUD

`Hud_BindWidgets` (`0x81192cd0`) and `Hud_UpdatePickupIcon` (`0x81194f9c`), both read in full
for this arm, confidence 85. Every reader tests the firer's `+0x4c0 > 0`.

- **Bind.** `PickupParent` (the container of `PickupIcon`, `GiftCannon`, `PickupText` and
  `SubWeapon` in `HUD_pickups.xml`, authored at (480, 60)) is moved to the pickup slot
  (`PickupBgFrame`'s centre, 2 px right), `PickupIcon` is hidden and `PickupBgFrame` gets its
  full width. An ungifted craft hides `GiftCannon` instead. `DenyPickup` is a sibling of
  `PickupParent`, so it stays at the top centre.
- **Update.** The gifted arm runs instead of the whole pickup arm: no grant announcement, no
  icon, no fly, and the frame keeps its authored colour. With nothing held `GiftCannon`'s
  alpha is `0x64` and its blink timer is zero; with a weapon held it is `0xff`, dropping to
  `0x64` while `(t * 8)` truncated is odd for the first second (`t < 1`). Rgb is the authored
  one. A top-up of a magazine already held does not blink again.
- **Count.** `SubWeapon`, a child of `PickupParent`, carries the rounds under the ring
  ([sub-weapon.md](../psp-pulse-usa/sub-weapon.md), "2048's line rides `PickupParent`"), the
  one part of this cluster with an original frame (`10` on the Qirex prototype's grid).
- **Segments.** `GiftCannonBullet0`-`14` (children of `GiftCannon`, the first one lowest) are
  shown while something is held and `i < rounds * 15 / magazine`, an unsigned divide
  (`0x813b1320`) by the weapon stats' `+0xd0`. A 30-round magazine is two rounds a segment.

Ours: `oag_hud`'s `gift_cannon` module, `Readout::gift_cannon` filled by `oag_raceplay`'s HUD
telemetry, selected by the layout authoring `GiftCannon`. No pair of the
widget was measured; `data/reference/2048-proto-hud/theirs-qirex-grid.png` shows it lit beside
the count. Size and colour are the layout's and the law above.

**Checked against Omega: ported** (read, confidence 85). Omega's binder (`0x012b8e90`) caches
`GiftCannonBullet0`-`14` at `+0x178`, `GiftCannon` at `+0x1f0` and, gated on `+0x4c0`, moves
the parent and hides the icon the same way; its update (`0x012bba20`) has the same alpha
(`0x64`/`0xff`), blink timer and `rounds * 15 / +0xd0` segment test. Its `2048_hud\` set
authors the same widgets (purple segments where the Vita's are white); Omega's HD-named
layouts author none, so on an HD-lineage circuit the prototype draws the ordinary pickup
display (chosen: the original's behaviour there is unread). Omega posts `NGP_CannonHeavy`
(`0x01353df0`, beside `WO_SUPER_CARTRIDGE`); this loader reads no sound from its every-emitter
event and two voices from the player's `_PC` event, so ours plays the player's heavy shot. Any
other emitter plays the plain Cannon: **chosen**, the standing fallback for a title that loads
no heavy shot, not a reading of what the original plays there.

## Omega

**Ported.** Omega's craft update (`0x01762e80`) runs the same grant: the same mode class at
`+0x21c` in `{1, 2, 4}`, `handling+0x4c0 > 0`, `+0xf8` clips. `Craft_UpdateCannonReload`
(`0x0176b880`) picks `+0xd8` over `+0xb0` and `Craft_AbsorbHeldWeapon` (`0x0176bbe0`) picks
`+0xd0/+0xd4` over `+0xa8/+0xac`. Omega's `data00` ships the same block in
`WeaponStats_Race_2048.xml` and `WeaponStats_Elimination_2048.xml` and in neither HD-named
table.

**The absorb share in v1.07, for each game's ship (confidence 95).** Both pay `absorb * rounds left / rounds`, in floats with
no truncation: HD's ship at `0x01317de0` (`slot+0x164` over the table's `+0xa8`, times `+0xac`), and 2048's at `0x017bcaa6`
with the same three numbers, or at `0x017bd51c` with `+0xd0` and `+0xd4` for a gifted craft. HD's ship has no gifted arm. In an Eliminator HD's pays
nothing: the held weapon becomes a Shield (`0x01317acf`). 2048's ship has no such arm.

Which table a race reads is on [weapon-tables.md](../ps4-omega-eu/weapon-tables.md).

The original reads the `_2048` tables only under its 2048-lineage modes (`>= 0x17`). So ours takes the block from Omega's own
`_2048` race table (`oag_title::weapons::Weapons::gift_cannon_table`): **chosen**, so that the
prototype is not left unarmed.

## Ours

| Piece | Where |
| --- | --- |
| Grant, absorb, heavy figures | `oag_raceplay`'s `weapons::gift_cannon` |
| Heavy damage on impact | `oag_weapons::projectile::cannon::apply_impact` through `Craft::heavy_cannon` |
| Off in a race with weapons off | `oag_raceplay`'s `start` clears the craft's gift time |

**Open on Omega.** The grant's mode test is on the game mode object's class; what that class
holds in the HD-lineage races ours launches on Omega was not read.

`weapon_damage_multiplier` is ported since 2026-12-12 ([prototype-abilities.md](prototype-abilities.md); the Qirex authors `1`, so its gifted rounds are unscaled). Chosen:
the incoming-fire warning of a gifted Cannon announces once per clip, and a slot holding
another weapon (only `--give` or a mod can put one there) is not topped up.

Tests: `tests::gift_cannon`, `a_round_hurts_by_the_firers_block` (`oag-weapons`),
`gift_cannon::tests` (`oag-hud`) and `gift_cannon_ground_truth.rs` (the prototype's own files
on 2048 and Omega, the drawn HUD included).

## The five prototypes

What each `<BespokeStats>` authors beyond the counts, read off the 2048 package; Omega's files
are the same byte for byte ([2048-status.md](../../../formats/2048-status.md)). Web write-ups
(search snippets of wipeout.fandom.com and TV Tropes) were used as leads only; the files are
the evidence.

| Prototype | `<WeaponSet>` clears | Other weapon attributes | Wired |
| --- | --- | --- | --- |
| AG Systems | Bomb | `weapon_damage_multiplier` 0.8 | set |
| Auricom | Turbo, Shield, Autopilot, Bomb, Mine, LeachBeam | `can_absorb="false"`, `weapon_slow_down_multiplier="0"`, `weapon_blast_force_multiplier="0"`, `lockon_speed_multiplier` 2, `<Misc regenerate_health="1.0">` | set |
| Feisar | Quake, Bomb | `weapon_damage_multiplier` 0.8 | set |
| Piranha | Quake, Bomb | `weapon_damage_multiplier` 0.85 | set |
| Qirex | everything | `gift_cannon_time` 3, `lockon_speed_multiplier` 2 | set, gift |

Since 2026-12-12 `can_absorb`, `regenerate_health` and `weapon_damage_multiplier` are read and
wired ([prototype-abilities.md](prototype-abilities.md)); `weapon_damage_multiplier` is authored
by **all twenty** crafts, not only these five (the table above lists the prototypes' only).
`weapon_slow_down_multiplier` and `weapon_blast_force_multiplier` are wired since 2026-12-13
(same page); `lockon_speed_multiplier` is still not read by this engine.
