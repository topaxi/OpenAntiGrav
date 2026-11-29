---
status: measure
titles: [pulse]
updated: 2026-11-29
summary: "PS2 shared Ship Select draws one hull (seat 0's); the second half's craft does not appear"
size: S (30)
---

# The shared Ship Select shows one hull

Seen by the `back-out-tests` lane in `--drive` screenshots of Pulse PS2 EU
(`data/images/pulse-ps2-eu.chd`, `--players 2 --preseat`, `Team SelectionSplit`, 1440x816).

## Open

- **One craft is drawn, in the first half's place; the lower half stays empty** at open, after
  seat 1 steps and after both step.
- **At open that hull is not the first half's team**: it is purple with Qirex lettering (seat 1's
  opening team) while the first half reads Assegai, whose one-player hull is blue and white.
  Seat 1 stepping to AG Systems (`press down@1` twice) leaves it; seat 0 stepping to Feisar
  changes it to Feisar's. Whether the two halves share preview state is not known.
- Which hull a `--drive` shot shows after a step is unreliable
  (`ship-select-preview-one-step-lag.md`, seen on PS2 one-player too), so settle that or use a
  window before reading hull identity off one.
- `docs/ui/selection-screens.md`, "The split screen's Team Selection", says a still draws only
  the first half's craft; the live page was not described. The PSP's borrowed page was not
  looked at.
- A right click reaches both halves in one tick, so both seats' Back run (`picker_pointer` and
  `partner_pointer`). It still lands on Track Select; the Back sound is asked for twice.

## Next Steps

1. Read `PickerStage::draw_preview` for the partner and `Session::picker_previews` (is the preview
   state shared between the halves?), then screenshot the fix.
