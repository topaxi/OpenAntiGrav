---
status: ready-to-wire
titles: [pulse, pure, hd, 2048, omega]
updated: 2026-12-29
summary: "Our driver cannot turn a craft that stands nose first in a wall; it waits four seconds for the rescue"
size: M (50)
difficulty: medium (50)
---

# A turned craft stays nose first in the wall

Found on a custom circuit: 3 put-backs in 400 races of eight craft (Venom seeds 87 and 89, Flash seed 19), replayed
tick for tick. The same picture is described for `07_Track` in Phantom in `docs/gameplay/ai.md`, "A craft pinned in one
place".

1. A craft is turned by a second one beside it, or by a weapon hit, and ends 54 to 60 degrees off the road against a wall.
2. `crates/ai/src/driver.rs` `steering` asks for a turn rate of curvature times its own speed. At about 2 units a second
   that is almost nothing: 7 to 11 of steering, where the same craft asks for over 100 at speed. The throttle stays full.
3. After four seconds the pinned-craft rescue puts it back, as built.

| Race | Speed | Turned, deg/s | The law's most, deg/s |
| --- | --- | --- | --- |
| Venom 89 | 1.7 | 4.1 | 7.2 |
| Flash 19 | 2.1 | 5.9 | 9.5 |
| Venom 87 | 2.6 | 8.1 | 11.0 |

Confidence 80: read from the code and fits the numbers; not yet proven by changing the law.

## Open

- How often it happens on the disc circuits, per class.
- Whether the original's own driver frees itself: not looked at.

## Next Steps

1. Count put-backs whose craft is more than 45 degrees off the road and slower than 5 units a second, on every circuit.
2. Try a lower bound on the speed in that product while the craft touches a wall; second choice: ease the throttle while
   the nose is far off the road. Both move race hashes and need the full sweep and the race truth test.
