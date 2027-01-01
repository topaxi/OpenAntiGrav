---
status: blocked-hardware
titles: [pulse]
updated: 2026-12-26
summary: "A real PSP has to confirm the savings of a race step and its picture; by the model one second on 07_Track is still over 16.6 ms"
size: S (40)
difficulty: medium (40)
---

# A race step and its picture on a PSP

Figures, method and what was changed: [`docs/psp/original-frame.md`](../../docs/psp/original-frame.md),
"After the savings". The tool: [`ports/psp/tools`](../../ports/psp/tools/README.md).

## Open

No real PSP has run this build. By the model lap 1 runs at 59.6 pictures a second on `07_Track` and
59.8 on `03_Track`, and the worst second's work is 16.8 ms on 07, 15.6 on 03.

What is left, in microseconds of one step and one picture on 07 by the model:

| Part | Cost | Idea, same bits and pictures |
| --- | ---: | --- |
| HUD (`oag_hud::draw::list` and the painter) | 2,150 | the list is built again each picture and finds its widgets by name; look the names up once at load. The painter copies every corner into the list each picture though most stay |
| Flat shadows (`HullShape`, `floor_above_in`) | 900 before each point was laid once | the rays onto the road are what is left |
| `CageTrack::locate`, eight craft | 320 | start from the last tick's run |
| `f64` in `sincosf`, `exp2f` (`__muldf3`) | 250 | software on a PSP; the engine pitch's is sound and may be `f32`, the simulation's may not change |

## Next Steps

1. Run `07_Track` and `03_Track`, eight craft, on a real PSP and read the parts table and the worst
   second of the result file against the model's.
2. If a second still misses 60: the HUD's names, measured with `psp-model ... clock=3330`; the
   `.lists` of both builds must stay equal.
