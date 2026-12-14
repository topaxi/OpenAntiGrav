---
status: re-first
titles: [omega]
updated: 2026-12-14
summary: "Omega's Subway and Square screens show videobillboard stubs; it ships no movie and what it draws on them is unread"
size: S (30)
difficulty: hard (40)
---

# Omega's track screens show their stubs

Evidence: [2048-status.md](../../docs/formats/2048-status.md), "Video screens". 2048's play their
movie; this is what is left.

## Open

- Omega draws stubs on 5 screen draws (Subway 4, Square 1). No movie file ships in its archives
  and its executable holds no `bb2048`/`videobillboard` string.
- Unread on 2048, not blocking: the executable's frame-to-screen bind and the loop flag
  (`vtable+0x1c(1)` in `FUN_8102f41c`). This build loops, chosen.

## Next Steps

1. Read what Omega's `Track` load binds to those materials, only when Omega work is in scope
   through 2048 work.
