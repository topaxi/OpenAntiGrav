# Pulse PSP functions

Functions from `PSP_GAME/SYSDIR/BOOT.BIN` (Wipeout Pulse, PSP, UCUS-98712),
image base `0x08804000`, language `Allegrex:LE:32:default`.

An unencrypted ELF, so no decryption step is needed. See
[workflow](../../workflow.md), and read
[Allegrex and the VFPU](../../../psp/allegrex-vfpu.md) first.

| Page | Covers |
| --- | --- |
| [WAD subsystem](wad-subsystem.md) | Name hash, lookup, mount, read, LZSS and zlib decoders |
| [Main loop](main-loop.md) | Frame pacing, timestep, state machine |
| [Input](input.md) | Pad polling, the abstract button layer, deadzone and gain |
| [Ship parts](ship-parts.md) | The `Airbrake` flaps' hinged subtree, `<AirbrakeGraphics>`'s units, and why a tagged part has no per-class handler to find |
| [Input bindings](input-bindings.md) | The eight abstract actions, the novice/veteran schemes, the default mapping, both sideshift gestures and the barrel roll |
| [Collision](collision.md) | Triangle soup, sweep and prune, surface types |
| [Rigid body](rigid-body.md) | Construction, force application, the integrator, the contact resolver |
| [Contact response](contact-response.md) | Where the contact friction comes from, and the frame order that hides it |
| [Reset relocation](reset-relocation.md) | Where a reset puts a craft back: the ring of grounded positions, the no-crumb flag the disc authors around pits, and the launch speed |
| [Camera views](camera.md) | The player-selectable in-race views and how SELECT cycles them |
| [Engine, brakes, steering, pitch](engine.md) | The craft update frame, every control force term, and the complete handling parameter block |
| [Video and the Movie widget](frontend-video.md) | Intro sequence, sceMpeg playback, XML-driven playback, the START skip |
| [XML reader](xml-reader.md) | The one parser behind the front end, handling stats and camera blocks, and its exponent-blind float accessor |
| [Texture animation](texture-animation.md) | The GU texture offset/scale primitives, their callers, and what is still unknown about the global scroll clock |
| [Particle size over life](particle-channels.md) | The particle update steps a size channel one baked segment per update; read live |
| [Caustic pass](caustic-pass.md) | The second draw of batches flagged `0x04` with a 16-frame ripple texture projected from above: Vostok Reef only, PS2 disc data |
| [Loading screen](loading-screen.md) | The screen type field, the `loading` plugin's tip table, and the procedural heartbeat wave that is not a movie |
| [Emitter range](emitter-range.md) | The radius each race cue is heard in, and what a playing sound does out of range |
| [Sound engine](sound.md) | Cue dispatch by name, and the 32-entry SAS voice table the waveform address and length are committed from |
| [Audio levels](audio-levels.md) | The group/master volume chain to the DAC, and the finding that the original reserves no headroom |
| [Billboards](billboards.md) | `TrackStartup.xml`'s element walker and the two billboard constructors, live-traced through a PPSSPP watchpoint - the transform they write is a hardcoded identity matrix, not a computed placement |
| [Import stubs](imports.md) | The 335 library calls, 306 of them resolved by NID |
| [Lap counting, lap timing and race positions](race-progress.md) | The counter behind the HUD's `Lap` widget: the spline's authored `t` field unwrapped, line crossings counted, sub-tick lap times, the 154-unit start-line rule, and the position sort |
| [State machine and game modes](state-machine.md) | Where the front end's states come from (XML, loaded per screen), the twelve literal states and their triggers, the unlock-everything code, and the 19-entry game-mode enum with its factory and setup rules |
| [Resource loading](resource-loading.md) | How a WAD entry becomes a live object: the VFS device chain, the refcounted resource cache, the scene-graph node with its child/update/draw chains, and the per-frame deferred-destroy list |
| [Memory management and the heap layout](memory.md) | `Mem_Alloc`'s front door, the two small-block bitmap pools, the guarded free-list heap, the main and data heaps' sizes, and how the front-end archive is steered into its own heap |
| [The two random number generators](prng.md) | libc `rand` for gameplay, clock-seeded per race; a 17-word RANROT-B for particles and clouds, seeded with a constant and reseeded by every cloud group |
| [The `00000030` halt](bad-memory-access-halt.md) | Why setting the LeachBeam fire bit by hand kills PPSSPP, localized to one `lv.q` and one null pointer |

## Renames

**Applied.** 846 symbols: 540 from the pages above, collected in
[names.tsv](names.tsv), plus 306 import stubs derived from the binary itself.

```sh
just apply-names        # into whichever program the Ghidra bridge has open
```

The Ghidra database is not committed, so that command is how a fresh import
gets the names back.
[`scripts/apply-ghidra-names.py`](../../../../scripts/apply-ghidra-names.py)
enforces the two rules of
[ADR-0005](../../../architecture/adr/0005-ghidra-conventions.md) rather than
trusting them: it refuses any row whose address and name are not both still on
its evidence page, and it applies the `_q` suffix below 70 confidence itself.

Nothing in this set scored below 70, so no `_q` names exist yet.

## Highest-confidence findings

| Address | Name | Conf | Why it matters |
| --- | --- | ---: | --- |
| `0x08940d0c` | `Wad_HashName` | 97 | Unblocked all asset work; entry names are recoverable |
| `0x08807244` | `Game_MainLoop` | 95 | Names itself via a profiler string |
| `0x08804978` | `Game_UpdateFrame` | 92 | Showed the timestep is variable, not fixed |
| `0x089411e8` | `Wad_Open` | 93 | Hash plus rotating linear scan |
| `0x0894f1cc` | `Input_IsPressed` | 92 | Abstract button layer, fully mapped |
| `0x088ba284` | `Movie_ParseAttributes` | 95 | The front end is XML-driven |
| `0x0883a2f0` | `Handling_ParseStats` | 88 | Placed all 32 handling parameters and found four are pre-scaled at load |
| `0x08849618` | `Ship_UpdateCraft` | 82 | The craft frame: what order the force terms run in, and which read stale groundedness |
| `0x0883c0cc` | `Camera_UpdatePlayerView` | 88 | The three player views, the SELECT cycle, and the sign convention of the on-disc camera offsets |
| `0x0895379c` | `Xml_AttributeAsFloat` | 95 | The float accessor every handling and camera parameter goes through cannot read exponent notation, on this build as well as the PS2 |
