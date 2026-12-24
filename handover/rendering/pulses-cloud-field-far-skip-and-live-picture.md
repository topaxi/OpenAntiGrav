---
status: measure
titles: [pulse]
updated: 2026-12-25
summary: "Cloud mask by difference not obtained; the original's visible-set rule differs from ours"
categories: [rendering]
---

# Pulse's cloud field: what is left

Built and matched against PPSSPP (RMSE 0.0053 over the patch):
[clouds.md](../../docs/ghidra/functions/psp-pulse-usa/clouds.md).

## Open

- The texel-by-colour combine (`FUN_0891e988(0xfdb2, 0x3e9)`) is matched by tone only: zeroing or
  greening the vertex colour word at `Gu_CallList` changed nothing, so no mask was obtained.
- Our visible set is the craft and camera rows with adjacency padding; the original uses the one row
  of the craft's section. They differ at section edges.
- The original advances `phase` per rendered frame, ours per simulation tick.

## Next Steps

1. If the combine matters: take a save state just before a group's draw, load it twice and difference
   the cloud-free frame against a normal one.
