# Pure's Zone update: laps cleared, perfect laps and the 2000-point bonus

**Binary:** `psp-pure-usa` `BOOT.BIN`, Ghidra `/pure/BOOT-psp-pure-usa.BIN`. Read 2026-12-02
(`pulse-zone-laps` lane), decompile only. The Pulse law this checks is on
[zone-mode.md](../psp-pulse-usa/zone-mode.md), "Laps cleared and perfect laps".

| Address | Kind | Name | Confidence |
| --- | --- | --- | --- |
| `0x0881c7e4` | function | `Zone_Update` | 78 |

`Zone_Update` (`0x0881c7e4`, its one caller `FUN_0881c12c`) is Pulse's `Zone_Update` in Pure's
layout: `+1` score per call (`+0x21d0`), a zone step each 10 s of `+0x21d8` worth 500 unconditionally (the
same as Pulse's `0x0882f6bc`, wired as `zone::ZONE_STEP_SCORE`) and 500 more for a clean zone (`+0x21dc` clear; `+0x21c6` the perfect-zone count), 100 for a new speedup pad,
the top speed `u16(speed * 100)` in `+0x21ce`. Two differences from Pulse inside it: the zone
timer **subtracts** 10.0 where Pulse stores 0.0, and the step test is `10.0 < t` where Pulse's is
`10.0 <= t`.

The lap rows:

```c
craft = mode->0x13c;
if ((craft->0xa31 & 1) && craft->0xaa8 > 2) {     // crossed this tick, a lap completed
    mode->0x21c8 += 1;                            // laps cleared
    if (!mode->0x21dd) {                          // the lap's own dirty byte
        mode->0x21d0 += 2000;                     // 0x0881c954: addiu a1,a1,0x7d0
        mode->0x21ca += 1;                        // perfect laps
    }
    mode->0x21dd = 0;
}
for each contact record r of craft->0x8b4 (count +0x3b0, stride 0x40):
    if (r->0x1e0 > 0) mode->0x21dc = mode->0x21dd = 1;   // zone and lap dirty together
```

**Checked, applies:** laps cleared, perfect laps and the 2000 are Pulse's law. **Differs in one
part:** Pure keeps the lap's dirty byte on the mode object and sets it from the same contact
test as its perfect-zone byte (any contact record with a positive `+0x1e0`), with no shield
exception visible here; Pulse reads the craft's `0x20` bit. This build runs Pure's Zone on
the shared `oag_race::RaceState` and therefore on Pulse's predicate (`RaceState::spoil_lap`). How
Pure's end screen shows the counts was not checked.
