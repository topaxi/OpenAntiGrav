---
status: re-first
titles: [hd, omega, 2048]
updated: 2026-12-01
summary: "HD, Omega and 2048 look back through Pulse's backward rig (inherited); read their own, starting at Omega's <BackwardCamera> parser"
categories: [rendering]
---

# The HD family's look-back camera is Pulse's, inherited

Holding TRIANGLE looks back on every title. On Pulse and Pure the rig is read
(`Ship_UpdateBackwardCamera`, `docs/ghidra/functions/psp-pulse-usa/look-back.md`). HD, Omega
and 2048 select their `player backward tripod` the same way, but the function that poses it
was not located in any of the three, so ours poses it with the PSP law there:
**inherited, chosen, not measured** (the maintainer's call, 2026-12-01).

## Open

- The HD-family backward rig's eye, aim, roll and field, and whether `<BackwardCamera height>`
  is read there (Pulse ignores it and rises a literal 5.0).
- The reverse-track flag the look-back HUD's "behind" test reads (Omega `*(hud+0x78)+0x54`):
  ours takes the forward case on every circuit.
- A frame of the running HD with TRIANGLE held, to compare the rig and the `ReverseHUD`
  markers' placement against ours (`--look-back` screenshots).

## Next Steps

1. Omega: `FUN_012d8e30`, branch `0x012df9ee`, parses `<BackwardCamera>` into the team stats
   at `+0x20`, `+0x24`, `+0x28`, `+0x2c`. Find their readers (`get_xrefs_to` will not see a
   struct offset; scope `search_instructions` to the operand, e.g. `+ 0x2c]`, inside the
   camera code near `FUN_012e5470`, which selects the backward tripod).
2. Port the reader's law to HD (`PlayerStatus_Update` `0x000cb928` selects it; mind the PPC
   TOC trap) and 2048 (`Player_UpdateHudData` `0x811b2674`), each checked against its own binary.
3. If it differs from Pulse's, give `oag_render::camera::backward` a per-title law through
   `oag_title` data, and a test that fails without it.
