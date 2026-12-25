---
status: re-first
titles: [pulse]
updated: 2026-12-25
summary: "AnimEnd reader, the +0x5c rate numerator writer and the InGame_Update caller are untraced"
---

# `Anim Transform`: the small unread ends

Read, ported and named: [anim-transform.md](../../docs/ghidra/functions/psp-pulse-usa/anim-transform.md),
[scenery-animation.md](../../docs/rendering/scenery-animation.md),
`crates/render/tests/scenery_animation_ground_truth.rs`. Nothing below changes a picture today.

## Open

- `AnimEnd` is read by the binder and by nothing else.
- The rate multiplier `AnimTransform_Update` can apply is inert: nothing writes its `+0x5c`
  numerator.
- Who calls `InGame_Update` (which advances the clock at `g_ingame+0x40`) is not traced.
- A third reader of the clock at `0890cefc` / `0890cf4c` has no covering Ghidra function and no name.

## Next Steps

1. If one matters: search instructions for a write of a node's `+0x5c` and a read of `node+0x58`
   (`AnimEnd`).
