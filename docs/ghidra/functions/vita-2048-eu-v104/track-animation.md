# A circuit's animation: the clip, its triggers, its visibility, and the pit bots

`eboot.elf` (WipEout 2048, Vita, `PCSF00007` patch v1.04), image base `0x81000000`, Ghidra program
`/2048/eboot-vita-2048-eu-v104.elf`. Read statically 2026-12-21, no run. What it means for a Zone race is
on [2048-animation.md](../../../formats/2048-animation.md) and
[2048-zone-growing.md](../../../rendering/2048-zone-growing.md).

| Address | Name | Confidence | What it does |
| --- | --- | --- | --- |
| `0x8102f0a2` | `TrackAnim_Load` | 85 | Loads `\track.rcsskeleton` and `track.rcsanimclip`, or `\trackZone.rcsskeleton` and `trackZone.rcsanimclip` when both `0x816a4d80` and `0x816a4d84` are set, builds the circuit's animator (`0x816a3f04`, its skeleton at `+4` = `0x816a3f08`) and its heap `AnimationOutput` (`0x816a3ef8`, the mesh visibility mask at `+8`), and fills one `f32` per clip track at `0x816a3efc` (count `0x816a3f00`) with `-1.0` |
| `0x8102ec74` | `TrackAnim_ResetTrackTimes` | 80 | Writes `-1.0` into every per-track time |
| `0x812fd44e` | `Animator_DoSimpleAnimation` | 90 | `(animator, times, output, passes)`: pass bit 1 samples the clip (`0x812fc59a`), bit 2 computes visibility (`0x812fbfbe`), bit 4 a third pass (`0x812fbbd6`, unread). Its own error string: `"AnimationOutput object doesn't match with Animator, failed to DoSimpleAnimation."` |
| `0x812fbfbe` | `Animator_ComputeVisibility` | 90 | Per node: its visibility channel sampled at its track's time if the clip has one, else the skeleton's bind value; then hidden inherits down the hierarchy; then one bit per mesh in the output's mask (`+8`), and `+0x11` set. Error string `"ERROR: Failed to ComputeVisibility, found unmatched AnimationOutput."` |
| `0x813e5b88` | `AnimationTrigger_Create` | 85 | Allocates a `0x300`-byte object with vtable `0x815149e0` and the tag `"System/Render/AnimationTrigger_Importer.cpp"`; clears the track list, `+0xe8 = 0`, `+0x2f0 = 1` |
| `0x81268d6e` | `AnimationTrigger_Import` | 75 | Reads a 40-byte payload: `f32` radius (kept squared at `+0xe4`), a byte at `+4` (kept at `+0x2f0`), and up to eight node ids from `+8`; collects the clip tracks of those nodes and their descendants |
| `0x81268cfc` | `AnimationTrigger_CollectTracks` | 75 | Recursive: appends to `+0xec..` (count `+0x2ec`) the track index of a node and of every child |
| `0x81268e00` | `AnimationTrigger_Update` | 80 | The vtable's `+0xc`. Writes its clock `+0xc0` into each collected track's time; until triggered, tests each craft's distance squared against the radius and latches `+0xe8` (with `+0x2f0` set, only a craft whose `+0x58dc` is 0 counts); once latched, `+0xc0 += dt` |
| `0x81040d98` | `StartGrid_LoadPitBots` | 80 | `(link, circuit path, sp)`: loads `\trackpart_startgridanims.rcsmodel`, or `_SP` when `sp`, with its `.rcsskeleton` and `.rcsanimclip`, builds its own animator (`0x816c4240`) and output (`0x816c423c`), and links it into the scene |
| `0x8121e4a8` | `TrackAudio_LoadEmitters` | 75 | Reads `%s\track.audio`: per record a node id, an `f32` (kept at emitter `+0x40`, `0.3` times it at `+0x44`), 8 bytes and a 16-byte cue name; finds the node's index in the circuit's skeleton and posts the cue on an emitter |

## Each frame

The render update (`FUN_8101bc7a`, `0x8101beac`..`0x8101bf1e`) runs, when the animator exists:

```c
for (i = 0; i < track_count; i++)
    if (times[i] < 0) times[i] = race_clock;       // [0x8153fb10] + 0xc4
Animator_DoSimpleAnimation(animator, times, output, 3);
TrackAnim_ResetTrackTimes();
```

So a track nothing claims plays on the race clock, looping; a track an `animationTrigger` claims plays from
`0` once a craft has come within the trigger's radius, held at `0` before. A trigger only retimes tracks; it
cannot show a node the clip does not.

## Visibility comes from the skeleton's slot 3

`Animator_ComputeVisibility`'s fallback for a node with no visibility channel is
`*(u8 *)(*(*(*(skeleton + 0x14) + 4 + 8 * node) + 0xc) + 4)`: the property block at header `+0x14`, the
node's `{ table, 9 }` entry after the block's slot count, entry `+0xc` of the table (slot 3), and the first
byte of that property's value. That is the layout `oag_rcs::rcsskeleton` reads (`+0x14` property block,
`{ u32 offset of u32[9]; u32 9 }` per node, slot 3 visibility, a `u32` `0`/`1`). A node is drawn only when
its own value and every ancestor's are set; the result is one bit per mesh (`output + 8`). This raises the
visibility reading of [2048-animation.md](../../../formats/2048-animation.md) to 88: it is now read out of
the executable.

**The track draw honours the mask** (confidence 88). In `FUN_8101bc7a`, `FUN_812fb1ec(output, 1)`
(`0x8101c9b6`) returns the mask at `output + 8` once `+0x11` is set, and the loop over the model's mesh
objects (count `model + 0x28`) skips one whose bit is clear (`0x8101ca6c`..`0x8101ca7c`: `byte[i >> 3] &
1 << (i & 7)`, else on to the next mesh) before it looks at the vertex class. The output's other readers
(`FUN_813b21c0`, `0x813b289c`, `0x813b32ac`, `0x813b3990`, `0x813b3fb0`, `0x813b53f8`, `0x813b6b74`,
`0x813b7fc4`, `FUN_8121f5d4`) take its matrix table (`FUN_812fb1ec(output, 0)`), not the mask; whether one of
them draws a mesh the mask hides is not read. No writer of the mask but `Animator_ComputeVisibility` was found.

## The pit bots never load in a Zone event

`StartGrid_LoadPitBots` has one caller, the track loader `FUN_8121bce2` at `0x8121ca6a`, and its block at
`0x8121ca4c` has exactly three incoming jumps (`0x8121bf94`, `0x8121bfa2`, `0x8121bfb0`). The gate, after
`Environment_Load` (`0x8121bf3e`) and three more set-up calls:

```c
mode = GameMode_Current();                             // 0x812b5890
if (mode && !GameMode_IsHdLineage(state, -1)) {         // 0x81000930: mode id >= 0x17, a CRC id
    if ((GameMode_IsKind(mode, 2) && state[0] == 8)     // 0x812b0880, mode[0x190] == kind
        || GameMode_IsKind(mode, 3)
        || GameMode_IsKind(mode, 1))
        StartGrid_LoadPitBots(link, circuit, GameMode_IsKind(mode, 3));   // 0x8121ca5e..0x8121ca64
}
```

`mode[0x190]` is the class ordinal each `GameMode_*` constructor writes
([campaign-event-card.md](campaign-event-card.md), "`GameModeObjective_FormatText`"): `0` Zone,
`1` Elimination, `2` race, `3` Speed Lap. So the pit bots load for an Elimination (the full model), a Speed
Lap (the `_SP` model, which ties the short clip to the one-craft mode), and a race only when the state
block's first word is `8`. That word's meaning is inferred, not read: `AnimationTrigger_Update` loops over
it as the craft count. **A Zone event (`0`) never reaches the load** (confidence 85: every jump into the
block read, the class ordinals read from the constructors). A racebox Zone (`GameMode_IsHdLineage` true)
is refused one step earlier.

2026-12-21: [zone-audio.md](zone-audio.md) calls the same `+400` field "the selected item's pack id"; the
constructor table makes it the class ordinal, and `GameMode_IsKind` ([zone-craft.md](zone-craft.md)) reads it
that way. Where the pit bots draw and when their clip plays in the three modes that load them is not read
(the next reads are the readers of `0x816c423c` and `0x816c4240`). The branch at `0x8121be5a` that jumps to
`0x8121ca72` builds `%s\start_grid.vex` and is unrelated.

## Omega

Checked, applies, not wired (string search and one xref each, `/omega/eboot-ps4-omega-eu-v107.bin`):

- The importer exists (`AnimationTrigger_Importer.cpp`, `0x018978fd`; class name `animationTrigger`,
  `0x01898722`).
- Both pit-bot paths are read by `FUN_013bc180`, which picks `_SP` when `r12d == 3` (`0x013be550`), the
  same kind test. The gate before it is not traced.
- Ours passes Omega's `trackZone` over and loads no pit bots on either title.
