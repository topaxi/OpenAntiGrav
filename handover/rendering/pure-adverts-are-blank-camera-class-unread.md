---
status: ready-to-wire
titles: [pure]
updated: 2026-12-26
summary: "Pure's advert screens are blank: its camera class 0xf1 is not read and oag-pure has adverts off; advert_010 has two cameras"
categories: [rendering]
size: S (60)
difficulty: easy (65)
---

# Pure: the advert screens are blank

Measured account: [billboards.md](../../docs/ghidra/functions/psp-pulse-usa/billboards.md),
"Pure (PSP): the same pass".

## Open

- **Cause A (confidence 90).** `oag_vex::camera::cameras` keeps class `0xf7` only. Pure's
  version-4 files write `Camera` as `0xf1` with the same 48-byte payload, so every advert model
  reads as having no camera, and `crates/pure/src/lib.rs` has `adverts: None` with that (false)
  reason in its comment.
- **Cause B (confidence 90).** `advert_010.vex` authors two cameras with identical payload and
  world transform, and `adverts::card_from` refuses anything but one. That is the blank screen
  left at Citta Nuova 33 %.
- The pairs do not show **which** advert the original puts in a slot: the two moments read at
  Sebenco Climb 17 % differ (LFO, then another card). Animation phase or pool order, unread.

## Next Steps

1. Give `Classes` (`crates/vex/src/vex/classes.rs`) a `camera` entry (V6 `0xf7`, V4 `0xf1`) and
   have `cameras()` use it. **Check the other callers**: Pure's `track.vex` files carry camera
   nodes too, so `raceplay/src/destroy_camera.rs` and `game/src/flyer.rs` start receiving them.
2. Set `Title::adverts` in `crates/pure/src/lib.rs`. Measured on Pure: target 128 x 128, near
   1.2, far about 2017, wrap on, V negated on the track quads, card passes unlit. Not measured
   on Pure: `card_store`, the colour pool's order law, the gantry fields (slot 8).
3. Let `card_from` accept identical duplicate cameras (or take the first).
4. Pictures that must move: `tours/pure/sebenco-climb/lap-17`, `lap-50`, `lap-83`,
   `citta-nuova/lap-33`, `lap-50`, `sinucit/grid`, `lap-83`, `modesto-heights/lap-33`.

Pulse: not affected (version 6). HD, 2048, Omega: not applicable, their camera class is read.
