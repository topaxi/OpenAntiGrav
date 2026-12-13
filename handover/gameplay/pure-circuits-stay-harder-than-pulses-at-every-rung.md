---
status: measure
titles: [pulse, pure]
updated: 2026-12-12
summary: "Pulse craft on Sebenco Climb and Citta Nuova V: the original field beats a reference ghost at every rung; whose pace is off is unsettled"
size: M (40)
difficulty: hard (45)
---

# Pure's circuits stay harder than Pulse's at every rung

The Pure campaign in Pulse now races its Cell Selection rung, and Pure's circuits race Pulse's
median skill curve (`docs/gameplay/ai.md`, "The original driver's skill off a circuit that authors
none" and "A mod campaign's rung reaches the original driver's skill"). Measured against a
reference ghost (one Pulse craft on this project's driver at Ace), every rung now orders on every
Pure circuit, and Chenghou Project and Blue Ridge sit like Pulse's circuits on Easy. **Sebenco Climb
and Citta Nuova V do not**: on Easy the ghost places 1st to 7th there, where it wins every Pulse
circuit's Easy by 3.9 s or more. Skill moves a Pure circuit's gap 3-5 points against a family
offset of about 12-15 points, so no curve inside Pulse's authored range closes it.

## Open

- **The figures above predate ADR-0113** (a Pulse craft now flies Pulse's laws on a Pure
  circuit). The same board's field best-lap gap against Pure's gold moved: Sebenco Climb Venom
  +5.7/+3.6/+0.6 % to +11.9/+8.3/+5.2 % (Easy/Medium/Hard), Phantom -13.6/-15.0/-16.8 % to
  -8.7/-11.9/-12.6 %; Citta Nuova V within 2 points except Phantom Hard, -5.3 to -10.1 %. The
  reference-ghost placings were not re-measured on those two. Re-measure them first.
- Whose pace is off on those two circuits: the original driver flying them relatively fast, or
  the ghost relatively slow. Evidence either way: the Pure-craft ghost is 5 % (Sebenco) and 15 %
  (Citta Nuova) off Pure's gold over three laps; Pulse Phantom laps Sebenco slower than Pure's own
  Phantom under this project's driver (40.95 s against 35.57 s), and that is our driver.
- Pure's time-trial lap count is unmeasured (`docs/ghidra/functions/psp-pure-usa/campaign.md`),
  so Pure's gold time is no reference lap yet.
- A cross-disc mod event whose cell authors a `skill` still drops it (the cell branch reads
  `FEData.wad` of the booted disc only), and a same-disc mod event with an own `difficulty`
  resolves its cell skill at the screen's rung, not the event's.

## Next Steps

1. Localize the offset with `crates/raceplay/tests/pure_campaign_difficulty_board.rs`
   (`OAG_SWEEP=1 OAG_BOARD_RACING=1 OAG_BOARD_CIRCUITS=pure/sebenco,pulse/05
   OAG_BOARD_SKILLS=ambient=ambient`): log the thrust law's terms per tick (base, formation step,
   rubber-band add and subtract, the 350-unit cap) through `RaceSim::original_ai_field`, and the
   course length in progress units, on Sebenco Climb against `05_Track`.
2. A recorded human lap of Pulse craft on Sebenco Climb would settle the reference: race one by
   hand and keep its replay.
3. Read Pure's time-trial lap count off the executable, then re-check the Pure-craft ghost against
   Pure's gold.
