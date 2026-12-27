---
status: ready-to-wire
titles: [pure, pulse]
updated: 2026-12-27
summary: "Pure craft cast no shadow, moving circuit hulls cast none, and four Pulse circuits author hulls we do not draw"
---

# Pure's craft shadow, and the circuit hulls still not drawn

Pure's circuits throw their own shadows (`docs/rendering/shadows.md`, "A circuit's own shadows"). The law is read:
`docs/ghidra/functions/psp-pure-usa/shadow-occluder.md`.

## Open

1. **Pure's craft cast no shadow.** Every one authors a hull (`shadowShape`, `0x375`), and the original draws it with
   Pulse's own function, visible under the craft in every Pure pair. `oag_vex::shadow_occluder::Occluder::of_model`
   still names Pulse's class id, and `crates/raceplay/src/scene/frame/shadow.rs` picks the direction and darkness.
   20 of the hulls store a 12-byte vertex that `Occluder::parse` refuses.
2. **Moving hulls.** Chenghou's train and Modesto's monorail cast nothing. They need the craft's per-frame volume.
3. **Pulse.** Four circuit files of the USA `Data.wad` (`00142`, `00144`, `00242`, `00244`) author hulls. The original
   has not been looked at where one falls.
4. **A craft inside a circuit's shadow** is darkened by the original's quad and not by ours.

## Next Steps

1. `Occluder::of_model` reads its class off `vex::classes_of`; `parse` takes the 12-byte vertex.
2. Hand `scene/frame/shadow.rs` the circuit's `TrackShadow` direction and `kept()` in place of Pulse's constants, then
   set Pure's `original_shadows` to `Built`. Compare the shape under the craft on the 72 Pure tour pairs.
3. Capture one Pulse place under a hull of `00142` before turning `Looks::circuit_shadow_hulls` on there.
