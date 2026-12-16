# 2048's engine flame, exhaust ribbon and wingtip contrails

Read 2026-12-16 (lane `2048-exhaust-and-contrails`), statically, from `/2048/eboot-vita-2048-eu-v104.elf`
(EU v1.04), and checked against live reads of the running game in Vita3K. HD's side of each comparison is
[engine-trail.md](../ps3-hdfury-eu/engine-trail.md). The sprite glow on rivals is
[engine-flare.md](engine-flare.md) and is another law.

**2048 updates this at 30 Hz**, HD at 60 Hz. Most of what differs follows from that: the code is HD's, but a
quantity that moves "per update" moves at half HD's rate per second.

## Functions

| Address | Name | Confidence | Evidence |
| --- | --- | ---: | --- |
| `0x812707dc` | `EngineFlare_PlaceShapes` | 85 | Called once from `EngineFlare_Update` (`0x8127143c`). Runs the two blends, writes the scales of `EF_Main`, `EF_Boost` and their spikes from `g_ShipEffectsTweaks`, as HD's function of the same name. |

## A native craft

2048's own craft (`GameVersion="2048"`, the `Ships\` roster) and the HD-derived ones (`hdships\`) run the same update
and take different branches of it on one byte, `ship+0x73fd`.

- **Set when:** ship setup writes it 1 where `*(*(ship+0x58e4) + 0xb0) == 1` (`0x811b9b18` to `0x811b9b34`), the team's
  game version. It is Omega's `ship+0x8ba1`, which the [engine light](engine-light.md) reads for the same choice.
  Live, all eight craft of a Queens Mall campaign race hold 1 (confidence 92).
- **The flame:** set, `EF_Main`'s width scale is 1.0 whatever the throttle and the boost do; its length and `EF_Boost`
  are untouched (`EngineFlare_PlaceShapes`, 85). Omega's `0x017366c0` has the same test (88).
- **The trail:** set, the trail importer registers no ribbon. See "The trail of a native craft".

**Wired** as `oag_title::flare::NativeCraft`, by roster directory, on 2048 and Omega.

## The flame

```text
n      = int(dt * 59.999996)                    substeps: 1, or 2 on a tenth of the updates, see below
thr    = craft throttle * 0.01                  analogue; 1.0 in Zone
n times: s += (thr - s) * 0.2
if timer > 0.2:  b = 1.0
n times: b *= 0.8                               in the same update, so a held boost is drawn at 0.8
EF_Main   xy = lerp(1.0, 1.5, s) + 1.4 b        z = lerp(0.25, 1.5, s) + 2.0 b
          xy = 1.0 on a native craft
EF_Boost  z  = 2.0 b
```

| Quantity | HD | 2048 | How read | Confidence | Equal |
| --- | --- | --- | --- | ---: | --- |
| `EF_Main` width, rest to full throttle, native craft | 1.0 to 1.5 | **1.0 throughout** | code, "A native craft" | 85 | **no** |
| `EF_Main` width on an HD-era craft | 1.0 to 1.5 | 1.0 to 1.5 | `Data/ships/shipeffectstweaks.txt` and the code; rest drawn at 0.75 x 1.0 live | 92 | yes |
| `EF_Main` length, rest to full throttle | 0.25 to 1.5 | 0.25 to 1.5 | the same; rest drawn at 0.75 x 0.25 live | 92 | yes |
| What a boost adds to `EF_Main` | 1.4 wide, 2.0 long, times `b` | the same; **no width on a native craft** | file and code | 88 | HD-era craft only |
| `EF_Boost` length | 2.0 `b` | 2.0 `b` | file and code | 88 | yes |
| `b` while the boost runs | 1.0 | **0.8** (0.64 on a double step) | code; live, every sample with the timer above 0.2 read 0.8 (about nine in ten) or 0.64, none read 1.0 | 92 | **no** |
| Chase and decay per second | 120 steps of 0.2 | **33 steps of 0.2** | code and the clock below; live 0.54 to 0.56 steps per 1/60 s against 0.552 computed | 90 | **no** |
| The throttle `s` chases | on or off | **how far it is open** | code; live, rivals read part-open values and up to 1.12 | 88 | **no** |
| When the boost side shows | timer above 0.2 | the same | code, live | 90 | yes |
| Blend | `SrcAlpha`, `One` | `SrcAlpha`, `One` | RenderDoc pixel history, [hull-colour.md](hull-colour.md) | 90 | yes |
| Colour | `flame_test` | `tap^2 * rgb_Scale * vertex alpha` | [hull-colour.md](hull-colour.md), "The program, closed" | 80 | no, wired before |

So on a full boost `EF_Main` peaks at 3.1 long against HD's 3.5 and `EF_Boost` at 1.6 against 2.0, and both take
about four times as long to fade once the timer runs out. At rest the two games draw the same size.

**Why 33 and not 60.** `dt` is measured, on a clock that ticks every 512 us: the flare's own time (`+0x100`, the sum
of every `dt`) moves by 33.279 ms an update, or by 33.79 ms (335 intervals of three runs; over four updates it is
133.12 or 133.63 ms, never between). 65 ticks truncate to one step and 66 to two. At 30 updates a second 10.4 % read 66
ticks, so 1.104 steps an update, which is what the live blends show (8 to 13 % at 0.64). A 59.94 Hz panel would read 66
ticks on 17 % of the updates, 35 steps a second; no console has been measured. Confidence 90 for the rate on the emulator,
75 for the console.

**Wired** as `oag_title::flare::FlameLaw`: one step of `1 - 0.8^0.552` per 60 Hz tick, the boost held at 0.8, the
throttle analogue. HD keeps its own.

**Omega: ported.** Its `EngineFlare_Update` (`0x017366c0`, 1.07) is the same code: `int(dt * 59.999996)` steps, the
blend set to 1 and decayed in the same update, `throttle * 0.01`. Omega updates at 60 Hz, so its law is one step of 0.2 a
tick with the boost held at 0.8 (static, 65: how its `dt` is clocked is unread, and at 60 Hz a `dt` just under 1/60 truncates to no step).
