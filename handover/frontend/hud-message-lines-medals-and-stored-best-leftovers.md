---
status: re-first
titles: [pulse, pure, hd, 2048, omega]
updated: 2026-12-24
summary: "HUD: no live frame of a lap line or stored best; HD trophy model, 2048 gap routine, CONT_ELIM and IG_HUD keys open"
---

# HUD message lines, medal targets and the stored best

Evidence, one page per executable:
[Pulse](../../docs/ghidra/functions/psp-pulse-usa/hud-message-triggers.md),
[Pure](../../docs/ghidra/functions/psp-pure-usa/hud-message-triggers.md),
[HD](../../docs/ghidra/functions/ps3-hdfury-eu/hud-message-triggers.md),
[2048](../../docs/ghidra/functions/vita-2048-eu-v104/hud-message-triggers.md),
[Omega](../../docs/ghidra/functions/ps4-omega-eu/hud-message-triggers.md),
[slot law](../../docs/ghidra/functions/psp-pulse-usa/hud-messages.md),
[hud.md "Medal messages"](../../docs/ui/hud.md#medal-messages-2026-10-06) and
["Medal targets"](../../docs/ui/hud.md#medal-targets-closed-2026-09-28). Lap lines and gaps are
`Title` data (`oag_title::lap_hud::LapHud`); voices are `LapVoices`.

## Open

- **No live frame** of the slot law or of a lap line on PPSSPP (Pulse, Pure) or RPCS3 (HD): flash
  phases, 3.5 s hold, 0.8 s gate, Pure's outline staying opaque while the text fades (70).
- **The medal target's stored best is chosen**: keyed by circuit, mode and class, where the
  original's is per team. No live frame has a stored best on it.
- **HD's Speed Lap trophy** 3D model is not drawn (`hd_gold.vex` and silver, bronze `<ImageModel>`s,
  208 x 150 at (1600, 200)); `oag-hud` has no `<ImageModel>`. The medal line and voice are wired.
- **Voices**: 2048 (both spellings in the bank, hashed; the unread `FUN_81000930(&DAT_8153fc40,-1)`
  global picks), Omega (Wwise event names), HD's gate byte `0x00938560`, Pulse's `FINAL_LAP` and
  `RACE_COMPLETE`.
- **`CONT_ELIM` unwired**: what `Craft_Construct_q`'s roles 2 and 3 are is at 60. HD
  `Ship_ApplyDamage_q` and 2048 are unread (Pulse's page has the law).
- **HD**: cap widening past 240 px; the retro skin's halved alpha (`hud+0x6a0`); what
  `hud+0x44 & 0x20` and profile byte `0x009384e1` are; writers of `IG_HUD_INVALID_LAP`,
  the queue and `IG_HUD_TARGET_ATTAINABLE` (flags `0x1000`, `0x2000`, `0x4000`).
- **2048 and Omega**: 2048's gap routine, both split tables (thirds as on HD?), `MSC_RACE_ENDS`,
  `HUD_Message_Ship_Destroyed`; lap-function writers are assumed HD's.
- **Unraised bits** `PERF_ZONE`, `PERF_BOOST`, `NEW_ZONE_RECORD`, `NEW_SCORE_RECORD`: no setter on
  Pulse, Pure, HD (75); 2048 and Omega writers not searched (`docs/gameplay/race-modes.md`,
  "What a Zone run records").
- **Split screen**: the PS2 split's own message drain per view is unread; split gap and pace stay
  primary-only; a craft bump spoiling a lap is a static read on Pulse PSP (82), Pure and HD
  unchecked.
- **25 of Pulse's 38 `IG_HUD_*` keys** appear in no layout and have no read mechanism.
- Elimination (kills against gold) would raise through the same hook. Zone, Eliminator, `<Mode3D>`
  and text outlines are scoped out (`hud.md`).

## Next Steps

1. Capture a lap line on PPSSPP (Pulse, Pure) and RPCS3 (HD) and compare.
2. Finish a Time Trial on the original, then read `PLAYER_HUD+0x30`/`+0x34` on the next run
   ([race-progress.md](../../docs/ghidra/functions/psp-pulse-usa/race-progress.md#the-stored-best-fun_088091a0-and-the-record-branch-closed-2026-09-30)).
3. Read 2048's gap routine and the 2048 and Omega split tables.
4. Settle `Craft_Construct_q`'s roles 2 and 3, then wire `CONT_ELIM` (green for a human
   attacker, red otherwise).
5. Read the 2048 voice global; draw HD's trophy model.
