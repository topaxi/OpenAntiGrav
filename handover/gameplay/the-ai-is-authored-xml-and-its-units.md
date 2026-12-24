---
status: re-first
titles: [pulse, pure]
updated: 2026-12-25
summary: "The units of the AI XML attributes the parser stores and never uses: their consumer is not identified"
---

# The AI is authored XML, and its units are the only thing blocking a port of the original's numbers

Both games' AI tuning files parse end to end ([ai.md](../../docs/gameplay/ai.md),
[ai-stats.md](../../docs/ghidra/functions/psp-pulse-usa/ai-stats.md),
[weapon-ai.md](../../docs/ghidra/functions/psp-pulse-usa/weapon-ai.md)). Pure's `Position` sign,
its live per-class block and `ControllerPO` were answered on 2026-10-12, and the fire-or-absorb
decision is ported (`oag_ai::weapon_ai`).

## Open

- **The units of the parsed-but-unused attributes** (`AIThrust`, `MaxSpeedChange`,
  `MinSpeedChangeDist`, others): the parser stores each and never uses it, and the consumer is not
  identified (ai.md's open questions, item 1; ai-stats.md, "Read this first").

## Next Steps

1. Identify the consumer of the per-class block's unused offsets (a watchpoint in PPSSPP, since
   the call graph does not resolve there).
