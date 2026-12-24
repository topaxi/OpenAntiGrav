---
status: ready-to-wire
titles: [2048, omega]
updated: 2026-12-22
summary: "2048 prototypes: Omega's refused-pad flash and prototype HUD, and Omega's Cannon casings, are not wired"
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
- **Omega ejects no casing.** 2048 does (the gift's `WO_SUPER_CARTRIDGE` included); Omega has the
  same law and no per-event mode to gate it on
  ([cannon-casings.md](../../docs/ghidra/functions/vita-2048-eu-v104/cannon-casings.md), "Omega").
- **2048's per-mode Damage default** (launch record `+0xe8`) is unread, so ours takes damage off in
  Time Trial and Speed Lap as Pulse does
  ([prototype-abilities.md](../../docs/ghidra/functions/vita-2048-eu-v104/prototype-abilities.md),
  "The damage-off recovery").
- **Omega draws neither prototype HUD addition.** Checked, applies, not wired: Omega ships the
  widgets, `proto_HUD.gnf` and Feisar's `<SpeedPad>`
  ([proto-hud.md](../../docs/ghidra/functions/vita-2048-eu-v104/proto-hud.md), "Omega"). Wiring
  needs Omega's `Hud_UpdateWidgets` read, then `state_widgets_2048` and `ship_logos` on
  `oag_omega::hud::ART_2048`.

## Next Steps

1. Route the Omega `DenyPickup` flash: read its two sheet positions near the HUD binder
   `0x012b8e90` (the twin of 2048's `0x811963c6`).
2. Eject Omega's casings once it has a per-event HD or 2048 mode.
3. Wire Omega's prototype HUD (above).
