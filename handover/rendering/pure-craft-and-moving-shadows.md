---
status: ready-to-wire
titles: [pure, pulse]
updated: 2026-12-27
summary: "Moving circuit hulls cast no shadow, four Pulse circuits author hulls we skip, a craft in a circuit's shadow stays bright"
---

# The circuit shadow hulls still not drawn

Pure's circuits and craft throw their own shadows (`docs/rendering/shadows.md`, "A circuit's own shadows" and
"Pure's craft"). The law is read: `docs/ghidra/functions/psp-pure-usa/shadow-occluder.md`.

## Open

1. **Moving hulls.** Chenghou's train and Modesto's monorail cast nothing.
2. **Pulse.** Four circuit files of the USA `Data.wad` (`00142`, `00144`, `00242`, `00244`) author hulls. The original
   has not been looked at where one falls.
3. **A craft inside a circuit's shadow** is darkened by the original's quad and not by ours, and its own shadow
   there darkens the road twice.
4. **Pulse `orcus-white/lap-50`**: the original shows no craft shadow, ours draws one.
5. **Every craft's shadow is gathered every tick, in view or not** (`docs/rendering/shadows.md`, "What the craft
   shadow costs"). Leaving out a craft no view can see needs the views' cameras where `scene/frame/hull_cache.rs`
   gathers once a tick for all of them, and a blend between two ticks that saw different craft. A redesign, not a
   filter; not measured how many craft it would save.

## Next Steps

1. Cast a moving hull each frame through `oag_mesh::craft_shadow`, with its node's animated matrix.
2. Capture one Pulse place under a hull of `00142` before turning `Looks::circuit_shadow_hulls` on there.
