---
status: re-first
titles: [pure]
updated: 2026-12-25
summary: "No verified caller for Pure's rocket and collision fx functions; its LeachBeam spark branch unread"
---

# Pure's rocket and collision effect triggers have no verified caller

Effects decode and play and the triggers are read by name and tag
([rocket-and-collision-fx.md](../../docs/ghidra/functions/psp-pure-usa/rocket-and-collision-fx.md)).

## Open

- No caller is verified for any of the four functions there (`jal` targets print unrelocated). The PSP
  relocation patch landed 2026-09-07 across all four PSP databases (`HANDOVER.md`, "Traps that are
  live"), so `get_function_callers` may work now.
- Whether Pure has an equivalent of Pulse's `WO_SHIP_SPARK_DAMAGE_LEACHBEAM` branch (`kind==1` in
  `ShipCollisionFx_Trigger`) is unread.

## Next Steps

- `get_function_callers` on `Rocket_Update` or `ShipCollisionFx_Trigger`; if empty,
  `search_byte_patterns` on the raw `jal` encoding (recipe on that page).
