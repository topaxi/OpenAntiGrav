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

- **One craft is drawn, in the first half's place.** Seat 1 stepping its team (`press down@1`
  twice, to AG Systems) changes its name and stats but no hull appears in the lower half, and the
  hull above does not change. Seat 0 stepping to Feisar changes that hull.
- **At open the hull above carries the second seat's team** (Qirex lettering) while the first
  half reads Assegai. Whether this is a shared preview slot or the lag in
  `ship-select-preview-one-step-lag.md` is not known.
- `docs/ui/selection-screens.md`, "The split screen's Team Selection", says a still draws only
  the first half's craft; the live page was not described. The PSP's borrowed page was not
  looked at.
- A right click reaches both halves in one tick, so both seats' Back run (`picker_pointer` and
  `partner_pointer`). It still lands on Track Select; the Back sound is asked for twice.

## Next Steps

1. Read `PickerStage::draw_preview` for the partner and `Session::picker_previews` (is the preview
   state shared between the halves?), then screenshot the fix.
