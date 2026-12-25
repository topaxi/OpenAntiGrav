---
status: measure
titles: [all]
updated: 2026-12-24
summary: "80 ms frame stalls outrun the 60 ms audio ring (unheard on the affected machine); loop start is not modelled"
categories: [audio, rendering]
---

# Audio dropouts: stalls against the ring, and what is not modelled

Design: [ADR-0032](../../docs/architecture/adr/0032-render-ahead-into-a-ring.md) (a thread renders the
mixer ahead into a ring of `oag_audio::MIN_BUFFER`, 60 ms; PipeWire ignores a requested buffer
size). The search for a reported skip and why the jump counter does not show one:
[`psp-audio.md`](../../docs/formats/psp-audio.md#a-reported-skip-was-not-found-in-the-rendered-mix-2026-09-15).

## Open

- **HD race stalls of 40 to 80 ms** outrun the 60 ms ring. Raising the depth also delays collision
  cues, so the fix is the stall (a renderer question). Whether the ring silences the lateness on the
  machine that had it was never listened to.
- **The ring is sized from the configured frame cap, not the achieved rate.** Resizing live would
  mean rebuilding the stream; nothing has shown it is needed.
- **The hardware loop start is not modelled.** `Mixer::render` wraps to sample 0 where the hardware
  loops to the block flagged `6` (block 1 on all 18 looping waveforms): a `loop_start` on `Sound`
  and `Voice`, the wrap and its interpolation partner, and `Mixer::seek`. Fidelity only.
- `frame: N ms` fires on the frame that loads a race (183 ms seen), which `Session`'s `stalled` flag
  should exclude. Cosmetic; not rechecked.

## Next Steps

1. Race HD and read the `audio:` line: `0 dropped` with late callbacks means the ring covered it;
   climbing `dropped` means 60 ms is not enough.
2. If a skip is heard again, tap it (`--race --autopilot --tap-audio <file>.wav --tap-seconds 30`,
   windowed) and correlate its offset with the tick log.
3. Add `loop_start`.
