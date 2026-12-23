# The four weapon pad sets: which a race arms, and what each class hands out

2026-12-09 (`2048-pad-classes`). WipEout 2048 EU v1.04 `eboot.elf` (image base `0x81000000`),
static, headless Ghidra; Omega base `eboot.bin` (image base `0x01000000`) for the twin. Every
name here is in [names.tsv](names.tsv) (Omega's in
[`../ps4-omega-eu/names.tsv`](../ps4-omega-eu/names.tsv)). Implemented by
`oag_vex::pads::PadSet`, `oag_title::weapon_pad::WeaponPadSets` and
`oag_raceplay::Options::weapon_pad_mask`; the behaviour is told in
[`docs/gameplay/pickups.md`](../../../gameplay/pickups.md#2048s-pad-sets).

| Address | Name | Confidence |
| --- | --- | --- |
| `0x8129e91c` | `WeaponPad_ClassifyByName` | 84 |
| `0x8121e676` | `WeaponPads_ArmSets` | 84 |
| `0x8120d03e` | `WeaponPickup_DrawAi` | 65 |
| `0x8120d732` | `WeaponPickup_DrawPerson` | 65 |
| `0x811c826c` | `Craft_HasOffensiveWeapon` | 80 |
| `0x811c82a4` | `Craft_HasDefensiveWeapon` | 80 |
| `0x811abb4e` | `Handling_ReadWeaponSet` | 80 |
| `0x81001b6e` | `GameMode_WeaponAllowed` | 70 |
| Omega `0x0172ded0` | `WeaponPad_ClassifyByName` | 84 |
| Omega `0x01397bf0` | `WeaponPads_ArmSets` | 84 |

The confidences are decompilation only (rubric ceiling 84). What makes the two 84s: Omega's
functions are the same law line for line, and the bit meanings agree with two independent
readers of the same field, `CampaignEventCard_DrawWeaponCallout` (`pads & 5`, `pads & 10`,
[weapon-callout.md](weapon-callout.md)) and `GameTip_Pick` (bit 0 or 2 offensive rows, bit 1 or 3
defensive rows, [race-load.md](race-load.md)). No frame of the original has been compared.

## The class, off the node's name: `WeaponPad_ClassifyByName`

A `WeaponPad_Importer` object's setup (`0x8129e91c`) reads its node's name (`*(this+0xc8) + 0x10`)
with `strstr` (case-sensitive):

```c
this+0x1c8 = strstr(name, "offensive") ? 0 : strstr(name, "defensive") ? 1 : 2;
this+0x1cc = strstr(name, "elim_") != 0;
```

The same function picks the light-bar colour table ([`pads.md`](../../../rendering/pads.md),
"2048 and Omega"). Omega's `0x0172ded0` writes the same two fields at `+0x1a8`/`+0x1ac`.

## Which pads a race arms: `WeaponPads_ArmSets`

Called from the track load (`0x8121bce2`) and the world build (`0x8121e862`, every mode). It builds the
three pad lists, then the weapon pads (`world+0x1dc`, count `world+0x36c`):

```c
if (!g_weapons_enabled) {                       // DAT_8153fc58
    for each pad: pad+0x30 &= ~6;               // hidden and inert
    world+0x36c = 0;
} else if (mode = GameMode_Current()) {
    for each pad p:
        m = mode+0x1f0;                           // m_activeWeaponPads
        if (p+0x1cc == 0) off = !(m & 1) && p+0x1c8 == 0 || !(m & 2) && p+0x1c8 == 1;
        if (p+0x1cc == 1) off = !(m & 4) && p+0x1c8 == 0 || !(m & 8) && p+0x1c8 == 1;
        if (off) p+0x30 &= ~6;
}
```

So bit 0 arms the offensive pads, bit 1 the defensive, bits 2 and 3 their `elim_` twins; a pad of
class 2 (neither word in its name) is never switched off. A disabled pad stays in the list with
bits `0x2` and `0x4` clear: `WeaponPads_TestCraft` skips a pad without `0x2`
([weapon-pads.md](weapon-pads.md)), and `0x4` is the bit the weapons-off branch above clears too,
Pulse's visibility bit ([`psp-pulse-usa/pads.md`](../psp-pulse-usa/pads.md), "A weapons-off race
neither draws `Weapon Pad`s nor can trigger them"). That the pad objects are what draws on this
lineage is the Detonator measurement: deleting them leaves no circuit pad on screen
([`ps3-hdfury-eu/detonator-emp.md`](../ps3-hdfury-eu/detonator-emp.md)). Hidden is therefore
confidence 70, inert 84.

**Detonator keeps every pad.** In the world build the call comes right after
`padReplacement.vex` is loaded; then, when the mode is `0xe` (the branch that loads
`Data\New_Mode_Pads\Detonator_Pad\Detonator_Pad.vex`), a `Detonator_Pad` is built and placed at
every entry of the speed pad list (`world+0x48`, count `world+0x1d8`) and the weapon pad list
(`world+0x1dc`, count `world+0x36c`), without
reading the mask or the pads' `0x6` bits; before it, modes `0xd`, `0xe` and `0x15` call every pad's
vtable `+0x28`. The arming leaves a disabled pad in its list, so a Detonator pad stands at all of
them. Ours keeps every pad in Detonator (confidence 75).

Omega `0x01397bf0`: the same loop over `world+0x3b0` (count `+0x6d0`), the mask at
`mode+0x2a8`, classes at `+0x1a8`/`+0x1ac`, flags `+0x60 &= ~6`.

**The mask's value.** `GameModeBase_Construct` (`0x812afd9e`) writes `0`;
`GameMode_ArcadeRace` (`0x812bb914`) and `GameMode_EliminatorRace` (`0x812be628`) write `3`
([weapon-callout.md](weapon-callout.md)); `SP.xml` authors `ActiveWeaponPads` per event. Omega:
`0x0159c890` writes `0`, four constructors (`0x015ad8b0`, `0x015aeaf0`, `0x015b3060`,
`0x015b3340`) write `3`. Omega's free play goes through HD's front end, and which path writes its
free Eliminator's mask was not read. Ours gives Omega 2048's free-play values (`3` and `12`) by
lineage, unmeasured (**checked, applies** for the law; the free Eliminator's value is open).

Over `SP.xml`'s events (`the_weapon_pad_masks_per_event_kind_are_pinned`):

| Kind | Mask | Events |
| --- | --- | --- |
| Elimination | `12` | 24 (the campaign's and the `MP_*_Eliminator_flash` templates) |
| Elimination | `3` | 1 (`MPElimination`) |
| Elimination | `4` | 1 (`2050 - Event 3-2`) |
| Race | `3` | 42 |
| Race | `1` | 8 |
| Race | `0` | 55 (Speed Lap, Time Trial, the two with `m_bDisableWeapons`) |
| Zone | `0` | 10 |

**Free play: the lobby's generated event.** 2048's front end has no single-player quick race.
Outside an authored event, a mode object comes from the lobby's generated event `0x812ba9b6`,
called from the ad hoc and online lobby (`0x81246d3e`, `0x81246dc0`, `0x812477da`,
`0x8124783a`, `0x81247cfa`, the last reading `ONL_CRJ_PLAYER`; `0x810ecb94` reading `LOB_VOTE`).
It does three things, twice (once for this event, once for the next):

- `0x812ba7f8` draws the kind by a seeded weight and constructs `GameMode_EliminatorRace` or
  `GameMode_ArcadeRace`.
- `0x812ba404` writes `mode+0x1f0`.
- Every other mode constructor is reached only through the typed factories that `SP.xml`'s
  instances build (`0x812be122`, `0x812c377a`).

`0x812ba404`'s rule:

```c
elim = FUN_812b0880(mode, 1);                // the mode is an elimination
kind = seeded pick over weights mode+0x14, +0x1c, +0x18, +0x20;   // 0..3
if (elim) kind = 0;
if (kind == 0) pads = elim ? 0xc : 3;
else if (kind == 1) pads = elim ? 8 : 2;     // unreachable for an elimination
else if (kind == 2) pads = 3;
else if (kind == 3) pads = 1 or 3, with a one-weapon set at +0x198;  // a second seeded pick
```

So a free Eliminator always arms `12`, both elimination sets. That is also the value 24 of the 26
authored Elimination events carry. A free race arms `3` unless the seed picks a one-class or
one-weapon variant; ours takes kind 0's `3`. Confidence 80 (decompilation, every caller of the
builder read; no frame). The constructors' `3` is never what a played Eliminator sees: the
builder overwrites it, and an `SP.xml` instance authors its own.

## A downloadable campaign's race binds no event

2026-12-23, `altima-vineta-originals`. `WeaponPads_ArmSets` only switches pads off when
`GameMode_Current()` returns an object:

```c
if (!g_weapons_enabled) { ...hide every pad... }
else if ((mode = GameMode_Current()) != 0) { ...apply mode+0x1f0... }
// no mode: every pad stays as the track loaded it, armed
```

Neither `HDCampaignNode_Select` nor `FuryCampaignNode_Select` sets the current mode
([race-hud-selection.md](race-hud-selection.md), "Neither ... calls it"; they write
`g_HdFuryCampaignNode` `0x8153fcd4`). So an HD or Fury Campaign race with `Weapons="on"` (the cell's
own attribute, in `data/plugins/grids/grid_NN.xml`) arms **every** weapon pad, the elimination
twins included: an effective mask of `15`.

**Read live** (Vita3K, one boot, the HD Campaign's Vineta K Race cell on DLC1, during the race):
`g_CurrentGameMode` (`0x81965b58`) is `0`, the weapons flag (`0x8153fc58`) `1`, `0x8153fcd4`
non-zero. A frame of an Altima pose (the circuit renamed into that cell) shows the elimination pads,
and ours now draws the same three there ([water.md](../../../rendering/water.md), "The orange marks
are pads"). Confidence 90 (the branch is static, the pointer read once, one frame).

A mode object left from an earlier event would apply instead: `FUN_81124414` clears it on the
front-end exits read, and no path keeping it into a DLC race was found (same page, confidence 75).

**What a player sees differ.** Nothing in an authored HD or Fury event: the cells race HD and Fury
circuits, whose pads name neither word and are never switched off
([pickups.md](../../../gameplay/pickups.md#2048s-pad-sets); read again on DLC1's Vineta K, Anulpha
Pass, Moa Therma and Sol 2, 7, 9, 8 and 8 pads armed even under mask `12`; DLC2's not re-read).
It shows where such a race runs a circuit with sets, which the Altima frame did by substitution.

Ours: `oag_title::AddOn::arms_every_weapon_pad` (both 2048 add-ons), read by
`oag_raceplay::Options::weapon_pad_mask`; test `tests::add_on_pads`. **Omega:** checked, differs in
form: its HD campaign is HD's own front end, which has no 2048 map node or `AddOn`; which mask its
cells arm is not read.

## The speed pads: `m_options` bit 0

2026-12-13. `WeaponPads_ArmSets` ends by switching the speed pads off too:

```c
if (!DAT_8153fc59) {                            // speed pads enabled
    for each speed pad: pad+0x30 &= ~6;         // list world+0x48
    world+0x1d8 = 0;
}
```

`GameModeBase_Apply` (`0x812b0d52`) writes the flag as `(mode+0x1a0 & 1) == 0`, `mode+0x1a0`
being `m_options`. It is all of a race's speed pads or none; no rule looks at where a pad stands.
The track loader's sibling `0x81030dde` passes mask `4` to `0x81032b0e` when the flag is clear, as
it passes the unarmed weapon sets' bits (`0x40` to `0x200`). `0x81032b0e` clears the visibility
bit of every draw group whose flags meet the mask, in every `.pvs` cell (`0x81021044`), so these
pads are not drawn either (confidence 84, which also settles the drawn half of the weapon pads
above).
Omega: `0x0159d360` writes `~(mode+0x22c) & 1` to `0x01f99909` and `WeaponPads_ArmSets`
(`0x01397bf0`) clears the speed list at `world+0x3a8` when it is zero: **ported**. Confidence 84
(decompilation on both binaries, no frame of either original compared).

**Who sets the bit.** 15 of `SP.xml`'s 26 Elimination events (13 author `1`, the two P Ship
Challenges `17`) and no event of another kind
(`fifteen_elimination_events_switch_the_speed_pads_off`). The lobby's generated event
(`0x812ba7f8`) writes `5` for an Elimination and `4` for a race, so a free Eliminator has no speed
pads. Every elimination weapon pad that stands on a speed pad (a box holding the other's centre,
eight of the ten native circuits) is only armed in an elimination.

**The HD and Fury campaigns keep them.** Their cells race without a `GameModeBase`
([race-load.md](race-load.md)), so no `m_options` reaches the flag, and their circuits author no
elimination pad set. Ours applies the free-play switch only on a circuit that authors one, so an
HD-lineage circuit keeps its speed pads in every mode, free play included. The free-play half is
a narrower reading: the lobby builder `0x812ba9b6` draws its circuit at random from the list at
`0x819656a0`, taken to be the track definitions of `SP.xml`, which name the ten native circuits
and no other (`MP.xml` names none), so its `5` never meets an HD or Fury circuit (confidence 60:
who fills the list was not read).

**Omega's free play keeps them.** `0x013e3550` writes `0x01f99909 = 1` and overwrites it from the
event object's `+0x22c` only where one is held (`0x01e31910`); the same function reads the front
end's `Weapons` parameter only where none is, which is the HD front end's free race. So a free
Omega Eliminator has its speed pads (confidence 75: the path is read, not run). On that reading the
same free race also arms every weapon pad set, `WeaponPads_ArmSets` skipping its masks with no
event object; ours still gives Omega 2048's free-play masks `3` and `12` (**open**).

**Ours.** `oag_2048::campaign::RaceTerms::speed_pads`, `Options::speed_pads`,
`WeaponPadSets::eliminator_speed_pads` for a free race; the load drops the trigger list and
`HidePads::SpeedAndUnarmed` the drawn pads. Omega's events follow their own bit and its free
Eliminator keeps the pads.

## What a pad hands out: the two draws

On a grant `WeaponPads_TestCraft` stores the pad in the slot (`slot+0x214`) and raises
`slot+0x200`; the slot update (`0x8120e608`) then calls `0x8120d03e` when `slot+0x208` is clear,
else `0x8120d732`. Both start the same way:

```c
class = slot+0x214 ? *(slot+0x214)+0x1c8 : 2;
off_ok = class == 0 || class == 2;
def_ok = class == 1 || class == 2;
```

and then, per weapon `k`, keep its weight only when `GameMode_WeaponAllowed(k)`, the craft's
handling set has bit `k` (`+0x4a8`), and its class flag holds: `off_ok` for Rocket, Missile,
Quake, Cannon, Plasma (bits `0 1 2 5 7`) and bits `11`, `12`; `def_ok` for Turbo, Shield,
Autopilot, Bomb, Mine, Leach Beam (bits `3 4 6 8 9 10`). A weapon that fails is subtracted from
the total before the roll, so its weight leaves the draw rather than passing on. Confidence 75
for the class gate (both functions, read), 65 for which draw is whose: `0x8120d732` reads three
weights per weapon and `0x8120d03e` one, which fits a person's place-blended columns against an
AI's single one, unconfirmed.

**Omega**: `0x01372ee0` (named `WeaponManager_DispatchFire` on
[`../ps4-omega-eu/weapon-instance-limits.md`](../ps4-omega-eu/weapon-instance-limits.md); the
name is that page's, the pickup draws are inlined in the same function) holds both draws inline (the one-weight and the three-weight loop,
the pad from `slot+0x348`, class `+0x1a8`, 2 when there is no pad). The offensive weapons need
`(class | 2) == 2`, the defensive ones `class - 1 < 2`, and an excluded weight is summed and taken
off the total before the roll (`total - excluded`), the same law as 2048's. Confidence 75; ported.
Omega's `WeaponPads_TestCraft` (`0x01304c50`) has the same craft gate, with the offensive bits
`0x27` (Plasma's bit 7 tested apart through the sign of the low byte) and the defensive `0x358`.

**The craft gate before the grant.** `WeaponPads_TestCraft` grants a class-0 pad only when
`Craft_HasOffensiveWeapon` (handling bits `0 1 2 5 7`) and a class-1 pad only when
`Craft_HasDefensiveWeapon` (bits `3 4 6 8 9`, Leach Beam left out); otherwise the hit is
dropped, the loop over the pads ends and the pad is not stamped. `+0x4a8` is the craft handling
file's `<WeaponSet>`.

**The set.** The handling record is constructed with `0x1fff`, every bit on (2048
`0x811ab7e0`; Omega `0x01485b60`, `[R15+0x714]`). `Handling_ReadWeaponSet` then sets (`"true"`)
or clears (any other value) the bit of each attribute the file writes: `rocket`, `missile`,
`quake`, `turbo`, `shield`, `cannon`, `autopilot`, `plasma`, `bomb`, `mine`, `leechbeam` are
bits `0..10`. An attribute left out keeps its bit, so most native files, which omit `shield`,
still hold the Shield. Confidence 85.

### The refusal

For a person's craft (`craft+0x58dc == 0`) the dropped hit calls `0x812b4306` ->
`Hud_RefusePickup` (`0x811963c6`), with `1` for a class-0 pad and `0` for a class-1 one.
Confidence 85. Only while the flash timer `hud+0x6e4` is below zero it:

- plays `NGP_DenyWeapon` once, dry, at full volume;
- shows the layout's `DenyPickup` widget with the sheet position `(399, 301)` for a class-0 pad
  (`DAT_81489160`) or `(886, 201)` for a class-1 one (`DAT_81489150`);
- sets the timer to `1.0`.

`Hud_UpdatePickupIcon` then counts it down, drawing the widget white and alpha `0x64` on the odd
eighths of the time left, and sets it to `-1.0` while a weapon is held, so the flash gives way to
the icon.

**Ours.** `oag_raceplay`'s `pad_refusal`, `oag_title::SoundBanks::pad_refused` (2048:
`Weapons_NGP.bnk` by name hash) and `oag_title::HudArt::pad_refused_uv`. **Omega: the cue is
ported** (`NGP_DenyWeapon__Weapons_NGP`; its `0x01304c50` posts it); **the flash is checked,
applies, not wired**: Omega's two sheet positions are unread.

### The census

2026-12-11. Every `handlingstats.xml` of the 2048 EU and USA packages and of Omega's. Only the
twenty native craft author `<WeaponSet>`; the HD teams both titles reship, and every Pulse,
Pure and HD team, author none and hold everything. 2048 and Omega agree craft for craft
(`two_title_2048_sources_ground_truth::rocket_and_mine_counts_per_craft`).

| Craft (folder) | Clears |
| --- | --- |
| Fighter (`1`), all five teams | Mine |
| Agility (`2`), all five teams; AG Systems prototype (`4`) | Bomb |
| Speed (`3`), all five teams; Feisar and Piranha prototypes | Quake, Bomb |
| Auricom prototype | Turbo, Shield, Autopilot, Bomb, Mine, LeachBeam |
| Qirex prototype | all eleven |

So the Auricom prototype is refused every green pad, and the Qirex prototype every classed pad;
the Qirex is armed by the [gift Cannon](gift-cannon.md) instead.

**Ours.** `oag_tables::handling::WeaponSet` on `CraftArmament`; `RaceSim::pad_answers` before
the stamp, and in the opponents' pad seeking; the draw leaves out what the set clears. The set
follows the craft's file, so a cross-disc race gates by the craft's title. **Omega: ported**
(the same gate at `0x01304c50`, the same default and the same files).

**`GameMode_WeaponAllowed`** (`0x81001b6e`): for a racebox mode id below `0x17` the bit of
`DAT_8153fc40+0xea` (Quake refused in mode 2), else the bit of `+0xec` with Quake refused when
the current mode's vtable slot `+0x60` says so. The event's own `m_weaponSet` reaches it; ours
carries that as `SimSetup::allowed_weapons`.
