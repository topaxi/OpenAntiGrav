---
status: ready-to-wire
titles: [2048, omega]
updated: 2026-12-21
summary: "2048 prototypes: Omega's refused-pad flash, the absorb share and the damage-off recovery rate are not wired"
size: M (50)
difficulty: medium (45)
---

# 2048 prototypes: presentation and the other authored abilities

Left open by lane `2048-craft-weapon-set` (2026-12-11), which wired the `<WeaponSet>` gate, its
refusal cue and flash, and the [gift Cannon](../../docs/ghidra/functions/vita-2048-eu-v104/gift-cannon.md).

## Open

- **Refused pad on Omega.** The cue plays; the `DenyPickup` flash needs Omega's two sheet
  positions (the twin of 2048's `0x811963c6`, near its `0x012b8e90` HUD binder).
- **Omega's gift in HD-lineage modes.** Whether the grant's mode-class test passes there is
  unread, so ours may arm the prototype where the original does not.
- **2048's other race cues are silent** in ours (`weapons.bnk` is version 5 and only the track,
  engine and refusal paths look names up by hash; `docs/formats/2048-audio.md`).
- **Gift Cannon casing.** `WO_SUPER_CARTRIDGE` (ours ejects no casing at all). The heavy
  sound and the HUD bar are wired ([gift-cannon.md](../../docs/ghidra/functions/vita-2048-eu-v104/gift-cannon.md), "The HUD").
- **Wired 2026-12-12** ([prototype-abilities.md](../../docs/ghidra/functions/vita-2048-eu-v104/prototype-abilities.md)):
  `can_absorb`, `<Misc regenerate_health>` and `weapon_damage_multiplier`. Still open from that page:
  - `weapon_slow_down_multiplier` and `weapon_blast_force_multiplier` are wired since
    2026-12-13 on both titles.
  - `+0x494` is `airbrakes_drain_energy_amount` (a drain, not the prototypes' regeneration);
    unrelated to this thread.
  - The damage-off recovery is 4 a second on both titles where 2048's law is 10 a second to a
    floor of 20.
- An ungifted Cannon's absorb pays the share of the magazine left on 2048 and Omega
  (`Craft_AbsorbHeldWeapon`, `+0xac * rounds / +0xa8`); ours pays the whole figure.

- **Feisar prototype's engine ability.** `craft+0x5e0` (counted by ours since 2026-12-21 for
  the HUD meter, [proto-hud.md](../../docs/ghidra/functions/vita-2048-eu-v104/proto-hud.md))
  also moves the engine amount by `(count - cap / 2) * (2 * range / cap)` (`0x811cf69c`), and
  `FeisarProtoSpeedPad` plays per counted pad (`pad-sounds.md`). Neither is wired. Same on Omega.
- **Omega draws neither prototype HUD addition.** Checked, applies, not wired: Omega ships the
  widgets, `proto_HUD.gnf` and Feisar's `<SpeedPad>`
  ([proto-hud.md](../../docs/ghidra/functions/vita-2048-eu-v104/proto-hud.md), "Omega"). Wiring
  needs Omega's `Hud_UpdateWidgets` read, then `state_widgets_2048` and `ship_logos` on
  `oag_omega::hud::ART_2048`.
- **A lit pad segment has not been seen on the original** (the empty meter and the Qirex badge
  have). Drive the Feisar prototype over a speed pad in Vita3K, or write `craft+0x5e0`.

## Next Steps

1. Route the Omega `DenyPickup` flash: read its two sheet positions near the HUD binder
   `0x012b8e90` (the twin of 2048's `0x811963c6`).
2. Pay an ungifted Cannon's absorb as the share of the magazine left (the law is read, ours
   pays the whole figure).
3. Eject the casings (`WO_SPENT_CARTRIDGE`, and `WO_SUPER_CARTRIDGE` for the gift Cannon,
   `0x811dda50`); ours ejects none, so this needs the ejection itself, not only the heavy one.
