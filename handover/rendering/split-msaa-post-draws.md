---
status: measure
titles: [all]
updated: 2026-12-28
summary: "Under MSAA a split screen's later resolve may wipe what earlier views drew after their pass"
size: S (35)
difficulty: medium (30)
---

# A split screen under MSAA and the passes drawn after a view's resolve

The flares, wakes and the borrowed boost zoom of a split view draw into the resolved
target after that view's scene pass. Only the last view resolves, over the whole
attachment ([`msaa-store.md`](../../docs/rendering/msaa-store.md)), and before that
change every later view resolved over it too.

## Open

- Read from the code, not measured: with MSAA on, only the last view keeps those
  effects.

## Next Steps

- Capture a two-view race at a tick with a boost and a flare in view 1, MSAA off and
  4x, on the workstation, and compare view 1.
- If they are lost: draw them after the last view, as the post chains are
  (`Scene::render_viewports`).
