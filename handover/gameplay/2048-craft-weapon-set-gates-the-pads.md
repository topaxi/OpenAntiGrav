---
status: ready-to-wire
titles: [2048, omega]
updated: 2026-12-09
summary: "2048's craft handling <WeaponSet> gates which pads a craft collects and what it draws; ours reads no <WeaponSet>"
size: M (55)
difficulty: medium (45)
---

# 2048's craft `<WeaponSet>` gates the pads

Left open by lane `2048-pad-classes` (2026-12-09). That lane wired the event's
`m_activeWeaponPads` mask and the class-gated draw
([`pickups.md`, "2048's pad sets"](../../docs/gameplay/pickups.md#2048s-pad-sets)). The
craft's own weapon set is the third gate, and nothing of ours reads it.

The law and the addresses are in
[weapon-pad-sets.md](../../docs/ghidra/functions/vita-2048-eu-v104/weapon-pad-sets.md),
"The craft gate before the grant". In short:

- Craft `+0x4a8` holds the handling file's `<WeaponSet>` bits (`Handling_ReadWeaponSet`
  `0x811abb4e`).
- `WeaponPads_TestCraft` drops the hit on an offensive pad unless `Craft_HasOffensiveWeapon`
  is true, and the same for a defensive pad with `Craft_HasDefensiveWeapon`.
- Both draws then keep only the weapons whose bit the craft holds.
- Omega has the same gates (`0x01304c50`; offensive bits `0x27`, Plasma tested apart).

Recorded on the evidence page as **checked, applies, not wired**.

## Open

- A census of `<WeaponSet>` across 2048's and Omega's handling files. Is any craft's set not
  all-on? If none is, the gate never fires on the disc and this thread is a no-op to close.
- If some craft's set is not all-on:
  1. Parse the set into the craft handling table.
  2. Add the gate to `SimRace::test_weapon_pads`: skip the stamp, then filter the draw.
  3. Write a test that fails when the gate is dropped.

## Next Steps

1. Read the census through the archives. The handling XML is inside the PSARCs, so a plain
   `grep` over `data/extracted/` finds nothing. Use `oag_2048::open` or `oag_omega::open` and
   `read_name` in a scratch `OAG_SWEEP` test. About 30 minutes.
