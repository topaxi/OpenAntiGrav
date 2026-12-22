# The start gantry's clock on Omega: the countdown entry and the race manager's windows

2026-12-22 (`gantry-timing`). Static read of the **1.07 patch** eboot
(`/omega/eboot-ps4-omega-eu-v107.bin`). The addresses on this page are that build's and have
no `names.tsv` rows ([patch-v107-addresses.md](patch-v107-addresses.md)). HD's
counterpart, with the live evidence, is [gantry-clock.md](../ps3-hdfury-eu/gantry-clock.md);
2048's is [its page](../vita-2048-eu-v104/gantry-clock.md).

| 1.07 address | What it does | Confidence |
| --- | --- | --- |
| `0x012a16a0` | race manager construction: node, `+0x19908 = 2.0`, `+0x1990c = 4.0` | 85 |
| `0x012af2d0` | the intro's per-frame work (HD's `0x0005e2d8`) | 85 |
| `0x012afb20` | countdown update | 82 |
| `0x0129f470` | the race manager's per-frame update (HD's `RaceManager_Update`) | 85 |
| `0x01759420` | set a `MeshImporter`'s time | 82 |

## The node is billboard slot 8

The constructor reads `[0x021037d0]` into `this+0x19900`: entry 8 of the billboard registry
at `0x02103790` (8-byte entries).

## The countdown entry zeroes it, 3.0 s before the release (confidence 85)

`0x012af2d0` dispatches on the sub-state `this+0x19b24`. Sub-states 3 and 4 both enter race
state 1 and set the slot 8 node's time to 0 (the `VXORPS XMM0` / `CALL 0x01759420` pairs at
`0x012af8fe` and `0x012af970`). `0x012afb20` counts down `floor(max(+0x1990c - +0x19b18,
0))` and releases at 0. The only store to `+0x1990c` found is the constructor's `4.0`, so
the release is 3.0 s after the zero: 180 ticks.

Every mode's update runs both functions. Each is vtable slot 3, mapped to its class by the
`__FILE__` string its constructor writes: Arcade `0x012b5440`, Detonator `0x012b6c70`,
Elimination `0x012bd1f0`, Free play `0x012bf170`, Zone Battle (`SPNitro`) `0x012bfce0`,
Time trial `0x012c43d0`, Tournament `0x012c6710`, Zone `0x012c9110`. The 2048-event
manager (`GameMode_RaceManager`, update `0x015cdb30`) has its own intro, which zeroes the
same node on the same two paths and calls the same countdown update and race manager.

## The lap windows are HD's (confidence 85)

`0x0129f470` runs them in race states 2 to 4: `[3.83, 5.25)` before the first crossing,
`[9.5, 9.9)` on the lap before the last, `[12.35, 13.3)` on the last, else
`[6.017, 9.3)`, each resetting to its `from` through `0x01759420`. A mode board sits in
slot 8 like `3 2 1 GO`, so the windows hold it too.

## Wired

`oag_omega::TITLE.adverts.mode_gantries`: Zone, Zone Battle, Detonator and Combat take
`assembly_ticks` 180 and `race_windows`. The Combat row is new:
`TrackStartup_Load` substitutes `321Go_2048_Combat.vex`
([billboards.md](billboards.md)) and the file builds
(`every_omega_mode_board_resolves_to_an_authored_vex`). No `Mode` of ours selects it.

**2048: ported** ([its own read](../vita-2048-eu-v104/gantry-clock.md)).

The HD-lineage circuit board (`321Go_StartFinish.vex`) is zeroed by the same entry, so
`countdown_assembly_ticks` is `Some(180)` (wired 2026-12-22): frame 0 on tick 93, where its
`.vex` UV keys change to `3`, `2`, `1` and `GO` on ticks 127, 177, 228 and the release 273
(`curve_board_counts_down`). Draw only: a 421-row race trace and the countdown's audio are
byte-identical to the previous build's.

## Open

- Ours draws Omega's Detonator card black on Talon's Junction where HD's shows the
  loop icon, at this timing and the previous one alike. Reproduce with `--race --mode
  detonator --track 'Data\environments\talons_junction\track.vex' --camera-view far
  --ticks 273`. Cause unread.
- Not seen live: shadPS4 draws the card blank.
