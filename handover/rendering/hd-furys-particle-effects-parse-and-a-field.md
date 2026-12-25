---
status: re-first
titles: [hd]
updated: 2026-12-25
summary: "HD particle triggers still unread: Zone variants, death plume, LeachBeam launch/hit/break, WO_DEBRIS_FIRE"
---

# HD particle effects: the triggers still unread

All 88 HD `.pob` parse. The census of every effect, its HD trigger and whether it fires is
[particle-triggers.md](../../docs/ghidra/functions/ps3-hdfury-eu/particle-triggers.md), "Census".

## Open

- **Zone variants** (`WO_DAMAGE_ELECTRIC`, `WO_SHIP_COLL_SPARK_DAMAGE_ZONE`) need the map from
  HD's mode ids (`mode < 22 && (1<<mode) & 0x206040`) to ours.
- **`WO_SHIP_DEATH_DAMAGE_PLUME`** is the `param_4 != 0` branch of `ShipDamageFx_Update`
  (`0x002a17e8`), unwired.
- **Damage smoke:** the decrement site of the 3.3 s hold (`+0x240`) is unread.
- **LeachBeam:** `WO_LEACHBEAM_LAUNCH`, `_HIT_TARGET` and `_BREAK` have spawn functions but no
  code xref (OPD `0x00875a90`, `0x00875a80`, `0x00875a78`), so the caller is a vtable or table not
  found. The hit spark is not yet seen in a frame.
- **`WO_DEBRIS_FIRE`:** one load, `0x0010c958`, unread. The wreck trio stays Pulse-gated
  (no HD trigger).
- **`0x00875800` reaction table** (index 11 is the Cannon's craft hit): its key is unread
  ([ship-collision-fx.md](../../docs/ghidra/functions/ps3-hdfury-eu/ship-collision-fx.md)).

## Next Steps

- Find the mode-id map (HD `zone-sky.md`), then wire the two Zone variants.
- Find the table or vtable that reaches the LeachBeam's three spawn functions.
