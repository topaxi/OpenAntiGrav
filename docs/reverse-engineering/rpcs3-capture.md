# Capturing a reference frame and its camera from RPCS3

[rpcs3-debugger.md](rpcs3-debugger.md) establishes that RPCS3 can be driven
into a race with no window and read at the Ghidra corpus's own addresses. This
page is what that is *for*: pairing a frame the original renders with the
camera it rendered it from, so this project's own frame can be laid over it
instead of eyeballed at approximately the same place.

    python3 scripts/rpcs3-drive.py display
    uv run --with evdev python3 scripts/rpcs3-drive.py capture \
        --shots 4 --interval 6 --out data/reference/hd-capture/anulpha

Each shot writes `NN.png` and `NN.json`. The JSON carries the circuit, the
camera, and the `oag-game` command line that renders this project from it.
**Nothing else**: the raw memory is game data, so it stays under `data/` behind
`--keep-dumps` and out of everything tracked - see
[legal.md](../overview/legal.md).

**From a restored race (2026-10-20).** With `OAG_RPCS3_ATTACH=1` (a `serve` session from `scripts/emu-restore-state.sh`), `capture` skips the Main Menu wait and the walk and captures from the race the emulator is already in: `capture --shots 2 --interval 0.12 --load 0 --team <team>`. It needs two shots to pick the camera. The `render_with` line it writes is `oag-game --race [--track <circuit>.vex] --camera-pose=<9 numbers> --camera-fov <deg> --screenshot ours.png <image>`.

## Reaching a circuit other than the one every default row leads to

The walk into a race presses cross and takes the highlighted row every time,
which lands on **Campaign**, event 01/08, Talon's Junction - and on a fresh
save every other cell in that grid is padlocked, so Campaign cannot reach a
chosen circuit at all.

**Racebox can.** It is the Main Menu's second tab, so one `right`, and its
`Track Creation` screen is a plain `TRACK SELECT` with a circuit carousel:

    --nav "Main Menu=right" --nav "Track Creation=right"

`--nav SCREEN=BUTTONS` presses those buttons on arriving at that screen and
before the next cross. It is repeatable, and `--nav-shots` photographs every
distinct screen on the way in so the next plan can be written from what is
actually on them - nothing in this tree describes HD's menus, and `TTY.log`
names a screen without saying what is on it.

### The `Track Creation` carousel's order, read off the disc (2026-09-13)

`scripts/rpcs3-drive.py browse --nav "Main Menu=right" --nav "Track
Creation=right" --screen "Track Creation" --button right --steps 26`
photographs every step; reading the screenshots names each `right` count.
The first eleven base-game entries, `N` presses from the default highlight:

| Presses | Circuit |
| --- | --- |
| 1 | Anulpha Pass |
| 2 | Moa Therma |
| 3 | Chenghou Project |
| 4 | Metropia |
| 5 | Sebenco Climb |
| 6 | Ubermall |
| 7 | Sol 2 |
| 8 | Talon's Junction |
| 9 | The Amphiseum |
| 10 | Modesto Heights |
| 11 | Tech De Ra |

Not walked further this session. **Qualified 2026-09-29**: presses 12-24
repeat the same twelve names with the cursor still on the top hex row and no
reverse glyph, so `right` most likely wraps at twelve and the second pass is
not a reverse-direction half (see `docs/ui/campaign-screens.md`, "Wipeout
HD/Fury: `Track Creation`"; confidence 80).
**Moa Therma appears in this list** despite no `Data/Environments/*` folder
on this disc naming it and no `.envsettings` file for it anywhere across all
seven `DATAxx.PSARC` archives (checked: the disc's `.envsettings` count is
exactly 33, matching `envsettings_ground_truth.rs`'s own count with no
Moa Therma-named file among them) - the carousel entry, its preview video and
its wireframe circuit model all render, so *something* on this disc backs it;
what environment folder it actually loads is not read here (a capture with
`--nav "Track Creation=right"` once would answer it for free via `TTY.log`'s
`Loading track model` line, cheap for the next session that needs it).

A plan reaches a chosen circuit by embedding the count directly, e.g. Sol 2:

    --nav "Main Menu=right" \
    --nav "Track Creation=right,right,right,right,right,right,right"

**Walked by hand on a fresh boot, 2026-10-09 (`hd-dark-ref`)**: `serve` with no state, then `rpcs3-drive.py press right cross` (`Main Menu` to `Single Player`, Single Race / Venom / weapons on / Novice), `press cross` (`Track Creation` on Vineta K), and `press right ... --wait 2.5 --shot-dir D` one at a time: 1 Anulpha Pass, 2 Moa Therma, 3 Chenghou Project, 4 Metropia, 6 Ubermall, **7 Sol 2**, 8 Talon's Junction, **9 The Amphiseum** (5 unread, a Fury circuit). `press cross cross` then lands in `InGame` (Team Selection opens on Feisar concept, `080`/`085`), and `TTY.log` named `12_Sol_2` and `Amphiseum` both times. Presses 2.5 s apart, each photographed, landed one step each on both boots; why earlier Racebox counts missed is not established.

`capture`'s own `walk_to_race` fires a screen's whole button list in one
`navigate()` call the one time it sees that screen name as current, then the
outer loop's own `cross` confirms - so this is the 7 `right`s followed by
one confirm, not 7 separate confirms. Verify the result against the
written pair's own `track` field (`TTY.log`'s line, free) rather than
trusting the press count: a confirm dropped mid-transition would leave
`Track Creation` current for a second outer-loop pass and double the
plan's presses, landing on the wrong circuit silently.

### Racebox races the same hull the Team Selection screen does not show

**Qualified 2026-09-29**: the "standard livery highlighted by default on a
fresh save" below was read off a profile that already held a save. On a
genuinely empty `savedata` both Racebox and the Fury campaign open
`Team Selection` on the `concept1` row (`080`/`085` stat digits), and a
profile with a save opened on `normal` - so the screen and the race do not
disagree about the *default*, and what they do when a model was picked
earlier is unread. See `docs/ui/campaign-screens.md`, "Walked on RPCS3
with the input pressed, 2026-09-29".

**Confirmed, 2026-09-13.** Racebox's `Team Selection`/`Ship Select` screen
shows Feisar's standard blue/white/yellow livery highlighted by default, on
a fresh save, with every other slot in the "NAVIGATE TEAM" hull-variant
column padlocked - reading that screen alone says the race will be the
standard hull. It is not: the actual in-race craft in every `sol2-matched`
and `amphiseum-matched` shot is the matte grey/orange `concept1` livery, the
same one `talons-matched`'s own corroboration already established for the
Fury-campaign default walk. So the Ship Select screen's own preview does not
reflect the hull a Racebox race actually spawns with, on either route - a
second, independent instance of the same "screen and race disagree" pattern
`talons-matched`'s section above found once. `--team feisar_c1
--hull-variant concept1` is therefore the right pairing to record for a
Racebox capture too, without needing to select anything in that hex grid.

**A screen must settle before it is photographed.** `TTY.log` names the new
screen at the *start* of its transition, so a shot taken on the name change
catches the animation: the first pass of this photographed two menus mid-flight
and both came back as unreadable red smear. `Session.SCREEN_SETTLE` is the
three seconds that fixed it.

## What a frame's camera actually is

Wipeout HD's shaders take the camera as two named engine parameters:

| Name | `~crc32` | Type | What |
| --- | --- | --- | --- |
| `viewProj` | `0x2e7d5f33` | `float4 x4` | the world -> clip matrix |
| `eyePositionWorldSpace` | `0x3466fc0e` | `float3` | the camera's position |

`viewProj` is the one worth capturing, because it is the one that decides the
frame: position, orientation, field of view, aspect and the near and far planes
are all inside it. Capturing position and angles separately invites a
disagreement about handedness or about how a field of view is derived to be
mistaken for a rendering difference.

### The names are recovered, not guessed

`EBOOT.elf` carries the engine's whole shader vocabulary as a `const char *`
table at **`0x008b7f08`**, 107 entries, one of them empty. Every parameter and
feature-token hash this project had been brute-forcing a wordlist for is in it:
`viewProj`, `view`, `world`, `eyePositionWorldSpace`, `positionBias`,
`positionScale`, `fogColour`, `prelitBias`, `prelitScaleSpecular`,
`directionalLight0DirectionWorldSpace`, `directionalLight0Colour`,
`shadowMatrix`, `paraboloidReflectionTex`, the `zone*` family, and so on.
Confidence 98: each name hashes to a word the shader tables already carry, and
the three that were already known independently - `lightmap`,
`constantAmbientColour`, `Uv1` - land on their own hashes.

**Nothing in the executable points at that table.** No `lis`/`addi` pair builds
its address and the word `0x008b7f08` never appears as a pointer anywhere in the
image, so the runtime location of the *values* is not reachable by a static
cross-reference. That is why the capture hunts for the matrix rather than
reading it from a known global.

## The hunt, and the test that makes a candidate trustworthy

`scripts/ps3_pose.py` scans a dump for sixteen consecutive big-endian floats
that read as a perspective world -> clip matrix. Sixteen arbitrary floats are
not a projection: in the row-vector convention (`clip = v * M`) the clip `w` of
a world point is `x*m03 + y*m13 + z*m23 + m33`, which for a perspective is the
signed distance from the camera plane - so **`(m03, m13, m23)` is a unit
vector**. That is six digits of agreement random data does not produce.

The camera position follows from the same matrix: the frustum's side planes are
the Gribb-Hartmann combinations of its columns, and three of them meet at the
eye. `--self-test` plants a known camera in 256 KB of random bytes and insists
the finder recovers its eye to within 0.05 units; it does, with one false
positive in that much noise, and the false positive has no plausible eye.

Both the matrix and its transpose are tried, and which one matched is recorded
rather than assumed.

## Closing the loop

`ps3_pose.decompose` turns the matrix into the numbers a renderer is set up
from - eye, forward, up, right, vertical field of view and aspect - by
inspection: `c0.xyz` is `right * f/aspect`, `c1.xyz` is `up * f` and `c3.xyz`
is the unit forward. `oag-game --camera-pose` takes the first nine of those and
`--camera-fov` the tenth, so a captured frame and ours can be rendered from one
camera.

## `viewProj` is not in the executable's data, and that is measured

**The first live capture answered this, and it is the thing to know before
spending a boot.** A dump of the whole `0x00860000`+`0xe0000` span - the
EBOOT's initialised data and the BSS behind it - holds **seven** matrices that
pass the perspective test, and every one of them is a static constant: unit
error exactly `0.0`, an axis-aligned basis, an eye within 3.3 units of the
origin. Those are authored cube-face and shadow matrices. The live camera is
in a heap allocation.

So a capture reaches it by pointer chain, and `--region` takes one, with `@` as
a suffix meaning "read the pointer here and carry on from there":

| Chain | What |
| --- | --- |
| `0x860000` | a literal address |
| `r2` | the PPU's TOC pointer, out of the register dump |
| `0x936fd4@` | the pointer stored at `Render_FrameContextPtr` |
| `r2+0x6828@+0x14@` | the `RenderManager` instance |

The last one is free from Ghidra: `RenderManager_CreateInstance`
(`0x002d6190`) is three statements, `instance = alloc(0x4d90)` followed by
`*(*(r2 + 0x6828) + 0x14) = instance`. Reading its 19,856 bytes is **34
packets** against the data segment's 1,556, which is the difference between a
second and a minute.

**A degenerate matrix passes every algebraic test**, which the same first run
also proved by reporting a region of zeroed memory as the camera - eye at the
origin, field of view of nothing. `score` now also requires the basis the
matrix decomposes to be orthonormal (six constraints), the field of view to be
between 10 and 170 degrees, the aspect to be between 0.5 and 4, and the eye not
to be the origin.

### Where the live camera is not

Four places have been dumped from a running race and searched, and the point of
recording it is that each is a boot someone else does not have to spend:

| Where | Chain | What is there |
| --- | --- | --- |
| The EBOOT's data and BSS | `0x860000:0xe0000` | seven matrices, every one a static constant |
| The `RenderManager` | `0x008b3d00@+0x14@:0x4d90` | one, the same 90-degree 1:1 cube face |
| `Render_FrameContextPtr`'s target | `0x936fd4@:0x8000` | eight, all the same cube face |
| 1 MB of heap at `0x30000000` | `0x30000000:0x100000` | **0.3 %** of it changes between two frames five seconds apart, and exactly one changed window parses as a camera - another 90-degree 1:1 |
| libgcm's own data area | `0x008c0854@@:0x20000` | 128 KB with **0.00 %** churn across three shots twelve seconds apart, no matrix and no constant packet |
| The main GCM ring | `0x008c0854@@@:0x8000` | device bring-up commands, static; no `0x1efc` method anywhere in it |

Relaxing the unit-`w` test - in case the projection scales that row - adds
nothing convincing to any of them. The last two rows are the boots this page's
next section spent before it found the right pointer level.

**So the working hypothesis was that no CPU-side copy of `viewProj` is kept**:
the vertex program is fed `c[0..3]` and the engine computes the matrix and
pushes it straight into the command buffer, in which case the only place it
exists is the RSX pushbuffer - where it is *exactly* findable rather than
heuristically, as the operand of a `NV4097_SET_TRANSFORM_CONSTANT_LOAD`.

## `viewProj` is in the pushbuffer, and here is where (2026-09-05)

**Confirmed, confidence 93.** Three boots. What follows is the whole route,
because two of the three were spent on a wrong pointer level and a wrong idea
of what a matrix looks like in a FIFO, and neither is worth repeating.

### The context is two dereferences deep, not one

`g_GcmContext` (`0x008c0854`) is not the address of the `CellGcmContextData`.
It holds `0x013be314`, which is libgcm's own `CellGcmContextData *`, which
holds `0x016a0ccc`, which is the struct:

    0x013be314:  016a0ccc 00000000 00000000 00000000    <- one pointer, then nothing
    0x016a0ccc:  40001000 40007ffc 400013a4 016a0504
                 begin     end      current  callback

Read one level short - which is what `--region "0x008c0854@:0x20"` does - the
context looks like a struct whose `end`, `current` and `callback` are all
**zero**, so every chain built on `+0x4` or `+0x8` resolves to null and is
skipped, and the boot produces nothing at all. At the second level
`begin < current < end` holds and `callback` is a plausible descriptor.

    --region "0x008c0854@@:0x20"        # the context struct
    --region "0x008c0854@@@:0x8000"     # the ring, from `begin`
    --region "0x008c0854@@+0x8@-N:N"    # behind the write head

### That ring is the bring-up buffer; the frame is three JUMPs away

`0x40001000..0x40007ffc`, and it does not change by one byte across three
shots six seconds apart in a live race - `current` is `0x400013a4` in two
separate boots and never advances. It ends in `20010000`, an RSX JUMP
(`0x20000000 | io_offset`) to `0x40010000`; the four 4 KiB auxiliary contexts
there each end in a JUMP of their own, to IO `0x74100` and `0x75100`
alternating. The draw commands are downstream of *those*: **220-394 constant
loads a frame over IO `0x77000..0x9f000`.** Below that, what has actually been
read is the four auxiliary segments (`0x10000..0x14000`) and `0x60000..0x77000`,
and there are none in either; `0x14000..0x60000` has never been dumped and is
not claimed either way. See
[renderer.md](../ghidra/functions/ps3-hdfury-eu/renderer.md).

### A matrix in a FIFO is not sixteen consecutive floats - except when it is

This is the trap that makes a null result meaningless.
`Rsx_UploadVertexConstants` (`0x005c176c`) emits **one packet per `vec4`**:
header `0x00141efc`, an index, four floats. Under that emitter a `float4x4` is
four rows **24 bytes apart** with two non-float words before each, and
`ps3_pose.candidates`, which slides over raw bytes looking for sixteen
consecutive floats, cannot see it at all.

`Rsx_UploadVertexConstantBlock` (`0x005c18d8`) is the other emitter, and it
*does* write the sixteen floats consecutively - header `0x00441efc`, an index,
then the matrix. So during a race both forms are in the stream:

| Header | count | Payload | Registers loaded |
| --- | --- | --- | --- |
| `0x00141efc` | 5 | index + one `vec4` | `c[462..467]`, the material's own block |
| `0x00441efc` | **17** | index + **a whole `float4x4`** | `c[256]` and `c[260]` |

Under `renderer.md`'s `N + 256` rule those two are the shader's `c[0..3]` and
`c[4..7]` - and `c[0..3]` is exactly where the hypothesis said the vertex
program is fed `viewProj`.

### Picking the camera out: multiplicity, not a score

`c[256]` takes **89, 104 and 106 distinct values** in the three frames, so it
is generally a per-object `worldViewProj`. That is the discriminator, and it
is a stronger one than any algebraic test:

| distinct values in one frame | changes between frames | what it is |
| --- | --- | --- |
| many | - | a per-object world matrix |
| one | no | a static constant (a cube face, a bias) |
| one | **yes** | **the camera** |

Exactly one value per frame passes `ps3_pose.score`, and the same matrix is
also written to `c[260]`, eight or nine times a frame:

| Shot | Address | eye | `fov_y` | aspect | unit error |
| --- | --- | --- | --- | --- | --- |
| 00 | `0x40077308` | -143.58, -48.44, -175.13 | 60.0001 | 1.777778 | 7.1e-08 |
| 01 | `0x40077308` | 88.88, -46.39, -178.36 | 68.9974 | 1.777778 | 1.9e-08 |
| 02 | `0x400779fc` | 502.72, -24.36, -61.46 | 64.8137 | 1.777790 | 3.1e-05 |

**Which tests it passed, said out loud**, because this page's own warning is
that a degenerate matrix passes every algebraic one:

1. **No denormal components at all** - the false positive in
   `data/reference/hd-capture/talons/00.json` is ~1e-38 noise with a lone
   `1.0` in the `w` slot, and this has none.
2. **`aspect` is 1.777778**, 16:9 to six digits, which is HD's own 1280x720.
3. **Unit error 7e-08**, against a tolerance of 3e-2 - seven digits, not one.
4. **An orthonormal basis**, with `up` within six degrees of world up: a race
   camera is nearly level and this one banks slightly.
5. **`fov_y` is 60.0001 and then moves** - an authored base value, widening
   and narrowing frame to frame, which is the speed-dependent field of view
   the series has always had.
6. **The eye moves coherently**: 232 units over the first six-second interval
   and 430 over the second, accelerating, with `cross` held down throughout,
   and the height staying between -24 and -48. By shot 02 `forward` has swung
   from `+X` to `(0.80, -0.06, 0.59)`: the ship is in a bend.
7. **It is a command operand**, not an offset that happens to parse, and it is
   re-uploaded eight or nine times a frame.
8. **It goes to both `c[256]` and `c[260]`** - `c[0..3]` and `c[4..7]` - with
   the same sixteen floats. If the engine's convention is `viewProj` in the
   first and `worldViewProj` in the second, those coincide *exactly* on a draw
   whose world matrix is the identity, and a matrix landing in both is evidence
   that it is the camera rather than some object's transform.

**What this does not settle** is which of those two it is. A *translated*
object's `worldViewProj` decomposes to an identical basis, field of view and
aspect, and an eye offset by a constant - the eye is the camera in that draw's
own space and equals the world-space eye only where the world matrix is the
identity. The two are indistinguishable in these numbers, and the way they
differ is the one that misreads as a translation bug rather than a wrong
matrix. Rendering from the pose and overlaying the captured frame settles it.

The four earlier eliminations are explained rather than contradicted: there
need be no CPU-side copy, because the matrix reaches the RSX as a FIFO
operand and nothing else has to hold it.

### Reproducing it

    uv run --with evdev python3 scripts/rpcs3-drive.py capture \
        --shots 3 --interval 6 --keep-dumps \
        --out data/reference/hd-capture/talons-fifo3 \
        --region "0x40010000:0x4000" \
        --region "0x40060000:0x20000" \
        --region "0x40080000:0x20000"

**`capture`'s own finder reports a different and wrong camera for these
dumps** - an eye on the X axis at 11.0 and 34.4 units, `fov` 39 - which reads
like a packet-format problem and is not one: measured below, `ps3_pose`
already finds the real camera in this data without any packet awareness at
all. Read the dumps rather than the JSON until the fix below lands.

## A packet-aware finder exists; the wrong pick was never the packet format (2026-09-05)

**Confidence 95**, three shots of `talons-fifo3` measured directly.
`ps3_pose.packet_candidates` scans for `TRANSFORM_CONSTANT_LOAD_HEADER`
(`0x00441efc`) and scores only the register index and sixteen floats that
follow each one, rather than sliding a `score` call over every four-byte
offset in the dump. On these three shots that is 66-68 candidates instead of
218-241, in 6 ms instead of 180-220 ms - and it recovers the same real camera
(`eye` within 0.01 of the byte-slider's own hit, in all three shots) that
`ps3_pose.candidates` already found. The cost win is real; a packet-format
gap was never why `capture` reported the wrong camera.

**The actual bug is in `describe`'s pick, and it is independent of which
finder runs.** `describe` keeps whichever hit has the lowest `unit_error`
across every blob, and several other packets in the very same dump decompose
to an *exactly* zero error - `eye (-0.0, -0.0, 12.0)`, `(-0.0, -0.0, 30.0)`
and similar, recurring dozens of times a frame. `0.0 < 7.128e-08`, so that
tie always wins over the real camera. Reproduced directly:

    >>> min(ps3_pose.candidates(blob, base=...) for each region, by error)
    (0x40077...c, 'col', 0.0, (11.002091407775879, -0.0, -0.0))

which is bit-for-bit the wrong pose already recorded in
`talons-fifo3/00.json`. Feeding `packet_candidates`' output through the same
`min(unit_error)` rule reproduces the identical class of wrong pick - a
different exact-zero tie, not the camera - so wiring the packet-aware finder
into `describe` as a drop-in replacement would still report a wrong camera,
just with a `"finder": "packet"` label next to it that reads as fixed when it
is not. It is *not* wired in for exactly this reason: an absent camera is an
honest gap, a plausible-looking wrong one is not (the same rule this
project applies to a stand-in asset applies to a stand-in camera pose).

`ps3_pose.packet_candidates` also settles - by absence - the earlier worry
that `talons/00.json`'s recorded pose (`eye` near the origin at `z=-3.3069`,
`fov_y_deg` 92.9, `aspect` 1.9) needed a stricter `score` to reject. It does
not: `score` is unchanged and still accepts that matrix when handed it
directly (`unit_error` exactly `0.0`), because it is one of the seven
authored cube-face/shadow matrices this page already described as
algebraically valid and simply not the camera - not a broken matrix `score`
should catch. What actually keeps it out of a packet-aware capture is that it
lives in the EBOOT's static data segment, where `packet_candidates` finds
**zero** `0x00441efc` headers at all; a region with no packet is never
offered as a candidate in the first place, which is a stronger exclusion than
any algebraic test could give it.

The register index is one concrete gain for the `viewProj`-vs-`worldViewProj`
question this page's previous section left open: every packet hit now
carries which RSX register it loaded (`256` or `260`), which the byte-slider
structurally cannot report. That makes the two hypotheses cheaper to compare
- whether the single recurring value at `c[256]` and the one at `c[260]`
agree frame over frame - but it does not settle which name belongs to which
register; only the overlay render this page already named as the deciding
test does that.

Fixing the pick needs the multiplicity this page's "Picking the camera out"
section already named as the real discriminator - a value single-valued
within a frame and different between frames - which needs at least two
frames' worth of packets in hand at once, not a per-blob `min`. That is
tracked as an open item, not solved here.

## The pick is fixed, and a rendered overlay confirms it (2026-09-13)

**Confidence 96 for a pick once made** - verified against `talons-fifo3`'s
own dumps and independently corroborated by three rendered overlays; coverage
is separately limited, not covered by this number - see the two refusal
modes a few paragraphs down. `ps3_pose.pick_camera`
implements the cross-frame multiplicity discriminator the sections above
name and never solve: build the set of frames each exact matrix value
appears in, keep only the values unique to one frame (throws out every
degenerate constant, which recurs bit-for-bit across every frame it appears
in at all), then require the survivor to be loaded into **both** RSX
registers `256` and `260` in that frame. That second filter is not
redundant - `talons-fifo3`'s frame `01` has a second frame-unique value that
is itself a degenerate (`unit_error` exactly `0.0`), and it differs from the
real camera in exactly this: it is only ever loaded into `260`, never `256`.
Where the two filters do not land on exactly one candidate, `cmd_capture`
writes `"camera": null` plus `"camera_reason"` and `"camera_candidates"`
(the survivor count) - never a plausible-looking wrong pose. Re-run offline
against `talons-fifo3`'s three existing dumps, the pick reproduces this
page's own table exactly (eye, `unit_error`, `fov_y` and `aspect` all match
to the digit), now labelled with the register it came from: `256` **and**
`260` both, in all three frames - so a live camera write updates the shader's
`c[0..3]` and `c[4..7]` identically rather than only one of them, which is
new evidence for "a matrix landing in both is evidence it is the camera"
(the "Picking the camera out" table's last row) without yet settling which
name (`viewProj` vs `worldViewProj`) belongs to which register - that still
needs the overlay to fix a sign/handedness convention, not a register.

`cmd_capture`'s default `--region` is now the pushbuffer set three shots of
`talons-fifo3` used (`0x40010000:0x4000`, `0x40060000:0x20000`,
`0x40080000:0x20000`), not the EBOOT data segment this page's own
measurement showed holds nothing but the seven static matrices.

**The overlay is taken, and it lines up.** `talons-matched` (four shots,
default Fury-campaign walk into Talon's Junction, `--team feisar_c1`
matching the walk's own default - see below) picked a camera cleanly on
three of its four shots and refused honestly on the fourth. Checked directly
rather than left unexplained: shot `02`'s dump does hold a frame-unique,
algebraically clean candidate (`unit_error` 9.5e-08, a plausible eye) - it
just lands in register `256` alone that frame, not both `256` and `260`, so
`CAMERA_REGISTERS`' dual-register requirement refuses it alongside a
different frame-unique but exact-`0.0`-error degenerate that hit `260`
alone. A real, documented limitation of that filter (see its own doc
comment in `ps3_pose.py`), not a wrong pick and not a mystery either -
refusing here is `pick_camera` costing recall to keep its no-wrong-pose
guarantee, on a frame this session happened to catch it doing so. Rendering
`oag-game --race --track
/data/environments/talons_junction/track.vex --team feisar_c1 --size
1280x720 --camera-pose <9 numbers> --camera-fov <fov> --screenshot` from
each of the three picks and blending 50/50 against the matching `NN.png`
(pairs and blends alike under `data/reference/hd-capture/talons-matched/`
and `data/reference/hd-capture/talons-matched-overlay/`, both gitignored)
shows the tunnel's green pipes, the guard rails, the road's lane markings,
the white support pylons and the ship's own silhouette landing on top of
each other in all three, including a fast banked-corner frame (`01`, RPCS3
side motion-blurred at 529 km/h) and a tight loop (`03`). **No mirroring, no
inversion**: the transpose/handedness convention this project already uses
is the right one, so nothing needed bisecting.

`03`'s pair also surfaced a rendering difference, unrelated to the camera: a
road-surface panel a few dozen units ahead renders as flat black in
`oag-game` where RPCS3 shows shaded geometry. Not chased - it reads as the
same gap [rcsmaterial.md](../formats/rcsmaterial.md) and
[renderer.md](../ghidra/functions/ps3-hdfury-eu/renderer.md) already
document for `etched_glass_tech` (Talon's Junction's glass floor): a traced
shading path with "no route to draw it" at all, pending a sampler-routing
decision. This is new corroborating evidence for that existing gap, not a
new one, and is recorded as such rather than reopened here.

**Team and hull variant, verified rather than assumed.** No `TTY.log` line
names either on the walk into a race - checked directly against the
Campaign default walk (Team Selection, Team Launch Transition, Launch Game,
InGame all print nothing about a ship path) and against Racebox's own walk
to a Tech De Ra race, same result. `cmd_capture --nav-shots` photographs
`Team Selection` on the way through regardless, and on two independent cold
boots of the Fury-campaign default walk it shows
**Feisar** highlighted (confidence 92: a direct screenshot read, agreeing
across two boots, but only one measurement *kind*). The hull variant is not
readable off that same screenshot - the ship-model honeycomb's selection
cursor does not show clearly in a still frame - so it leans on
[engine-trail.md](../ghidra/functions/ps3-hdfury-eu/engine-trail.md)'s
already-measured runtime read, "all eight craft of a Fury-campaign event
carry `deref` = `concept1`" (confidence 82 there), and this session adds an
independent visual corroboration: the raced craft's livery in every
`talons-matched` frame is the matte grey/orange "concept" paint, not the
blue/white/yellow standard Feisar scheme `screen-Team-Selection.png` itself
shows. Combined, `--team feisar_c1` **confirms** prior work's own match
rather than assuming it (confidence 88 for the pairing overall, capped by
the single-boot-kind evidence behind the team half).

## What is free, and what costs packets

The circuit costs nothing: HD prints `Loading track model Data\Environments\...`
to `TTY.log` on every load, and the capture reads it there. Everything else is
`m` packets at about 41 ms each, so the defaults read one span - the EBOOT's
initialised data and the BSS behind it, `0x00860000` for `0xe0000` bytes, about
a minute. `--region @addr:len` dereferences a pointer first, which is how a
render context reached through a global costs kilobytes instead of a megabyte.

The frame is trimmed to the emulator's own rectangle before it is written:
the root window is the *display's* size and RPCS3 presents into a rectangle
somewhere inside it, so an untrimmed capture compares a desktop against a
render. The crop is on exactly `#000000` and nothing near it, so a dark scene
keeps its own black.

**The stop comes before the screenshot, deliberately.** `screenshot()` grabs the
virtual root window rather than asking RPCS3 for a frame, so it is unaffected by
the target being stopped - which means the memory read describes the frame that
is on screen rather than one several frames later. Getting that order wrong is a
silent skew in every comparison made afterwards.

**One debugger session per emulator launch**, so the capture loops many poses
inside a single connection rather than booting per pose; the reasons are in
[rpcs3-debugger.md](rpcs3-debugger.md)'s trap list and they are all
unrecoverable.

## A root-window grab is not the framebuffer, and only one of them can measure geometry

**Confidence 92**, measured 2026-09-02 while settling the main menu's tab
corner.

`scripts/rpcs3-drive.py`'s `screenshot()` (a wrapper over `grab_with_clock`, which also writes the world clock to
`<stem>.clock.json`; `docs/tools/compare-page.md`, "The world clock and random craft motion, per title") grabs the X root window, which is what
every capture in `data/reference/` up to now used. What that returns is
whatever the emulator *presented into its own window*, and on a bare Xvfb with
no window manager that window is **1280x720 and stays there** - `Start games in
fullscreen mode` has nothing to fullscreen against, so neither the display's own
geometry nor `Resolution Scale` changes the picture. A 1600x1200 display and a
2560x1440 one both give the same 1278x718 after the black trim. That is enough
to read a colour and not enough to measure a widget corner, and it is why the
strip-tab chamfer went two rounds of eyeballing before it was measured.

**RPCS3's own frame grab is the one to use for geometry.** It goes through the
home menu (`Take Screenshot`, row four) and writes the *framebuffer* to
`~/.config/rpcs3/screenshots/<TITLE_ID>/`, and unlike the root-window grab it
**does honour `Resolution Scale`**: at `200` against a configured `1920x1080` it
writes **3840x2160**, three times the linear resolution of what the window
shows. `scripts/rpcs3-drive.py shot --screen "Main Menu"` drives it end to end.

```sh
# in ~/.config/rpcs3/config.yml, under Video:
#   Resolution Scale: 200
OAG_RPCS3_GEOMETRY=2560x1440x24 python3 scripts/rpcs3-drive.py display
uv run --with evdev python3 scripts/rpcs3-drive.py shot --screen "Main Menu"
```

**Put `Resolution Scale` back to `100` afterwards.** It is a global setting, and
leaving it up silently changes every later capture's resolution and costs frame
rate on a driven run.

Two things this does not buy. The scaled framebuffer renders the *same geometry*
at more samples, so it resolves a shape the game rasterises and says nothing new
about one the game samples out of a texture - which is itself the useful
distinction, since a magnified texture mask shows uniform runs where rasterised
geometry does not. And HD's own output is 1280x720 whatever the scale, so a
scale-100 capture already *is* native; the scaling buys resolution above native,
not a fix to a downscale that was never happening.

## Cell Selection: `DifficultyButton` toggle, per-rung icon shape (2026-09-28)

**Reads a widget's own state across a screen's default `DifficultyButton`
cycle, with no race entered** - `scripts/rpcs3-drive.py browse`, not
`capture`: `capture`'s own `walk_to_race` only stops at `RACE_ARRIVED`, and
`browse` is the one that screenshots a screen's own carousel/toggle at every
step instead. This is what settled `docs/ui/campaign-screens.md`'s "Which
block is which difficulty" section from a reasoned-to mapping to a measured
one.

```sh
# scripts/rpcs3-drive.py's own DISPLAY_NUMBER is hardcoded to :77; this
# session used OAG_RPCS3_DISPLAY (added this pass, defaults to 77 unchanged)
# because the brief assigned this lane :96 - not because :77 was ever in use
# (a concurrent lane's own PPSSPP work runs on :93/:94, a different emulator,
# no actual collision either way).
OAG_RPCS3_DISPLAY=96 uv run --with evdev python3 scripts/rpcs3-drive.py \
  --image data/images/hdfury-ps3-eu-dec.iso \
  browse --screen "Cell Selection" --button triangle --steps 6 \
  --settle-step 3 --max-presses 12 --timeout 300 \
  --out data/scratch/<your-lane>/rpcs3-cellsel-difficulty
```

**No `--nav` plan is needed to reach `Cell Selection` this way**: the
`browse` loop presses `cross` at every screen's own default-highlighted row
until it reaches `--screen`, the identical path `RACE_WALK` already names -
`Main Menu` -> `Campaign Selection` -> `Grid Selection Fury` -> `Cell
Selection`, landing on `grid8_3_1` (`Fury`, `Race`, Talon's Junction, Venom,
weapons on, 3 laps - the grid's own first cell with an authored
`Locked="false"`, `oag_hd::campaign`'s own precedence-resolved order,
`grid_08.xml` read directly off `DATA00.PSARC` confirms the
cell name). **A `--nav "Cell Selection=..."` entry is dead here**: `browse`'s
walk loop breaks out the moment `current_screen() == args.screen`, before
`session.navigate(plan)` ever runs - so reaching a *different* cell (an
`Elimination`/`NitroBattle` one, to check whether its own
`Novice`/`Skilled`/`Elite`-named target triple reads the same icon-shape
mapping) needs a different driver, not an extra `--nav` flag on this one.

Once at `Cell Selection`, `--button triangle` cycles the footer's own rung
one step per press, wrapping `NOVICE -> SKILLED -> ELITE -> NOVICE`;
`square`/`l1`/`r1` were no-ops on this rig on an earlier pass (2026-09-21)
despite the footer's own icon reading `Square` - not re-tested this pass
since `triangle` worked cleanly. `--steps 6` gives two full cycles, two
frames per rung, past the atlas's own "many-frame rotation strip" shape (a
single frame can catch an odd phase).

**Pair each frame to the rung by its own footer text, never by press
count.** Face-button presses drop at HD's own ~9 fps here and produce no
`TTY.log` line to re-synchronise against, unlike a screen transition.
`00.png` - the unpressed frame, taken immediately on reaching the screen
with no settle at all (`browse`'s own `--settle-step` only applies between
*subsequent* presses, unlike `capture --nav-shots`'s `photograph()`, which
does sleep `SCREEN_SETTLE` before its shot - see "A screen must settle
before it is photographed" above) - is a comb-artifact mid-transition
capture on this boot and unreadable. **Its pre-press rung is unknown; do not
infer it from the triangle-cycle's own periodicity against `01.png`** -
that assumes the first press did not drop, which is exactly the reasoning
this paragraph's own first sentence rules out.

**This boot did not run on a fresh profile.** An existing save
(`BCES00664-AUTO-` under `~/.config/rpcs3/dev_hdd0/home/00000001/savedata/`,
left by an earlier HD lane) was on disk, and moving it aside - the
`justfile:700`-documented recipe - was refused by this session's own
permission classifier as a write outside the repository. This turned out not
to matter for the icon-shape measurement above: `Target0/1/2 Medal`'s row is
a live target-threshold indicator keyed on the currently-browsed rung
(`model.difficulty()`), not on any earned/saved state, so that reading is
save-independent - but it does mean `00.png` (unreadable regardless, see
above) says nothing about the fresh-profile default rung either way.

**A separate, pre-existing capture does carry that arrival rung, cleanly.**
`data/reference/hd-capture/talons-matched/screen-Cell-Selection.png`
(2026-09-13, `cmd_capture`'s own `--nav-shots`, which *does* sleep
`SCREEN_SETTLE` before its shot and involves no `DifficultyButton` press at
all on the way in) is the settled arrival state of this exact cell
(`grid8_3_1`) on whatever profile that boot ran on, and it reads `AI
DIFFICULTY (NOVICE)` - see `docs/ui/campaign-screens.md`'s "Which block is
which difficulty" section for the full comparison against this project's
own `Difficulty::Medium` (`SKILLED`) default. Whether *that* profile was
itself fresh is not established either, so this is corroborating rather
than dispositive, but it is a real settled reading, unlike `00.png` above.

**The fresh-profile default is now settled directly, `hd-difficulty` lane,
2026-09-28.** `~/.config/rpcs3/dev_hdd0/home/00000001/savedata/` was
verified empty (`ls -la`, zero entries) immediately before this boot - the
lead moved the existing `BCES00664-AUTO-` save aside for this pass
specifically, so unlike every capture above this one is not merely
"unread", it ran on a save file that did not exist yet:

```sh
OAG_RPCS3_DISPLAY=96 uv run --with evdev python3 scripts/rpcs3-drive.py \
  --image data/images/hdfury-ps3-eu-dec.iso \
  capture --nav-shots --shots 1 --timeout 300 \
  --out <out-dir>/rpcs3-fresh-default
```

`--nav-shots` walks the identical default path (`Main Menu` -> `Campaign
Selection` -> `Grid Selection Fury` -> `Cell Selection`, landing on
`grid8_3_1`) and photographs each screen's own *settled* arrival state -
`SCREEN_SETTLE` sleep included, unlike `browse`'s unpressed `00.png` above -
before pressing on toward the race the rest of `--nav-shots`' own walk
enters. `screen-Cell-Selection.png` reads `AI DIFFICULTY (NOVICE)` and
`TARGET (NOVICE)`, both, with no `DifficultyButton` press anywhere on the
way in - confidence 90 for the default rung (`Difficulty::Easy`), and
independent corroboration of the `Race`-mode `RB_AI_DIF` reading this
section's own icon-shape measurement above already had, from a genuinely
different boot. This project's own `CellSelection::difficulty` now defaults
to `Difficulty::Easy` on HD/Fury to match (`with_default_difficulty`,
Pulse's `Medium` untouched) - see
`docs/ui/campaign-screens.md`'s "Which block is which difficulty" section
for the implementation.

## Reading a live global without a camera hunt (2026-10-05, magstrip-hd-measure)

`capture --region ADDR:LEN --keep-dumps --shots 1` is the whole recipe for reading a known static
address out of a running race: the dump lands as `<shot>-<addr>.bin` (big-endian) beside the
screenshot, the "camera null" lines can be ignored. Two fixes the lane made to `rpcs3-drive.py`:
`capture` ignored `OAG_RPCS3_GDB`'s port (it always dialled 2345, so a member on its own port got
`ConnectionRefusedError`), and `record` crashed on a leftover `args.nav_shots` block from `capture`.
`record --drive 60` writes a 30 fps MP4 under `~/.config/rpcs3/recordings/BCES00664/` (the stock
config's directory, not the lane's); frame it with `ffmpeg -ss S -t 4 -i x.mp4 -vf fps=30`. Used for the
HD magstrip jitter scales and tuning block: `docs/ghidra/functions/ps3-hdfury-eu/magstrip-wake.md`.

## Teleporting the craft in HD (2026-10-07, rpcs3-teleport)

`rpcs3-drive.py place --pose X,Y,Z[,YAW] [--pose ...]` puts the player's craft
at a world position in a running race, settles, and photographs it - the
RPCS3 counterpart of `psp-drive.py place`, with `oag-game --pose` as the
matching render. One boot serves any number of poses.

    uv run --with evdev python3 scripts/rpcs3-drive.py --image <abs>/hdfury-ps3-eu-dec.iso \
        --log-dir data/scratch/<lane>/logs place \
        --track 'Data\Environments\01_Vineta_K\track.vex' \
        --nav "Main Menu=right" --nav "Track Creation=right,right,right,right,right,right,right,right,right,right,right,right" \
        --oag-game <abs>/target/release/oag-game --out <dir> --pose=-839.8,-146.6,215.0

Each shot writes `NN.png` (trimmed, 1600x1058 at the default geometry) and
`NN.json` (asked pose, the pose the game kept, the pose 3 s later, drift).

**The chain (confidence 90, one boot to read it, three boots to reuse it).**
The craft array at `0x0098d7c0` holds eight ship pointers (stride 4); the
player's has `ship+0x7a60 == 0`, the others `0xffffffff`. `*(ship+0x6944)` is
the rigid body, and `*(*(ship+0x5fac)+0x270)` is the same pointer - the
`physics.md` statement that the craft entry and the world's body are one
object, confirmed live. The ships and bodies are on the heap and move between
boots (`0x33fb96e0`, `0x33fbe4e0`, `0x33fce8f0`...), so the chain is walked
every run.

**The body's fields (confidence 88)**, by reading them while driving, then
by writing them:

| Offset | Content | Evidence |
| --- | --- | --- |
| `+0x1d0 +0x1e0 +0x1f0` | basis rows, w 0: row0 = cross(row1, row2), row1 up, row2 forward | orthonormal; row2 equals the direction of travel; the same row order `psp-drive.py place` writes |
| `+0x200` | position, w 1 | slots 0-7 on the grid are `(6.1, -51.9, -195.9)` ... `(-132.3, -51.5, -175.2)` |
| `+0x110 +0x120 +0x130` | 3x3 transpose of the rows, 16-byte stride | equals the rows' columns |
| `+0x190` | linear velocity | 120 along row2 at speed |
| `+0x1a0 +0x1b0 +0x1c0` | three more xyz vectors (w 1.0), zeroed by `place` | changed with steering; role not isolated |

**World coordinates are ours, with no transform (confidence 85).** The eight
grid positions were read off the bodies; only slot 0 was compared with
`oag-game` (the trace gives the player slot alone):
(slot 0: `(6.10, -51.91, -195.92)` live against `(6.075, -50.08, -195.83)`
before our hover settles, forward `+x` in both) - both x and z are
discriminating, so an axis flip or a handedness change would show; none does.
The matched pictures below are the second check.

**The write is a plain paused write, and it is enough (confidence 85).**
The stub stops the whole emulator, so no breakpoint in the craft update is
needed (an async pause could in principle land
mid-step; none of the 11 placements showed it). A body-only
write of position and rows followed in the next tick: of the position triples
within 15 units of the body on the ship (14) and the entry (13), every one on
the entry and 11 of 14 on the ship followed; the three that did not
(`ship+0x160`, `+0x62e0`, `+0x6320`) did not follow, and what reads them is unknown. The hull points and probes on the entry re-derived from the body, and the first frame after a settle shows the camera at the new place. So `place` writes the body only, and the 11 placements below show nothing relying on those three.

**The game accepts it.** Placed with `--speed 0` (11 placements over 5 boots in total, five of them in the table) on Talon's Junction at three
points and Vineta K at the reported one, settled 8 s and re-read 3 s later:

| Pose asked | Kept after 8 s | Drift | Moved in next 3 s |
| --- | --- | --- | --- |
| Talon's `-297.96,-50.5,-172.83` | `-298.0,-49.5,-172.8` | 1.0 | 0.0 |
| Talon's `161.4,-37.9,194.4` | `159.8,-38.1,192.9` | 2.2 | 0.9 |
| Talon's `-200.1,-70.0,77.3` | `-203.0,-70.7,73.5` | 4.9 | 1.4 |
| Vineta K `-839.8,-146.6,215.0` (same on each of 3 boots) | `-840.6,-146.7,214.2` both | 1.1 | 0.3 |
| Vineta K, same with yaw 180 | `-841.0,-146.8,213.6` | 1.8 | 1.1 |

No respawn and no snap-back on any placement, including the 470-unit jump.
Both placements at the Vineta point settle to the same coordinates to 0.1,
so the settle is deterministic from rest. The drift is a slow creep along the
slope of the track at rest, not a correction.

**Two traps that cost a boot each.**

1. **A write during the fly-over does nothing.** The race opens on a `START
   RACE` prompt over a fly-over, and the craft is pinned to its grid slot
   until the countdown ends: the first run read back `-132.3,-51.4,-175.2`
   after all three writes. `place` taps cross and waits `--countdown` (25 s).
2. **A second member's RPCS3 shares everything by default.** Run an own
   instance with `XDG_CONFIG_HOME`/`XDG_CACHE_HOME`/`XDG_DATA_HOME`/
   `XDG_STATE_HOME` under the lane's scratch (copy `dev_hdd0`, `dev_flash` and
   `config.yml`; 3.4 GB, `cp --reflink=auto`), `OAG_RPCS3_DISPLAY`,
   `OAG_RPCS3_GDB=127.0.0.1:<port>`, and **`OAG_RPCS3_PAD_NAME`**: RPCS3's
   evdev profile binds a pad by name, so two instances both naming
   `OpenAntiGrav Virtual Pad` can bind each other's device. `rpcs3_pad.py`
   reads the variable for both the uinput name and the profile
   (`rpcs3_pad.install_input_config` into the lane's own config dir).
   `rpcs3-drive.py stop` is `pkill -x rpcs3` and reaches every instance: never
   use it beside another member.

**Frame size matters.** The 1600x1200 default display clips a 1920-wide frame: the first Talon's and Vineta pictures lost their right edge (the `POS` readout is cut). Run with `OAG_RPCS3_GEOMETRY=2000x1200x24` and `Resolution Scale: 100` and the trimmed shot is 1882x1058, 16:9 and whole; render ours with `--size 1882x1058`. Render ours at the **kept** pose (`render_with` in the JSON does), not the asked one: the settle moves the craft up to 5 units. `--team feisar_c1 --variant concept1` is recorded, the walks' default hull. **Checked 2026-10-09 (`hd-dark-ref`)**: it is the same hull and in-race livery as ours (with throttle held the pylons fold and the stripes match; at the grid the original shows upright side pylons ours does not draw), and its hull read about 3x darker than ours with `Write Color Buffers` on (housing box 0.086-0.100 against 0.297; fixed to 0.110 under the default `original` shadow tier by `hd-hull-bright`, see `docs/rendering/hd-ship-materials.md`, "Finding 3, resolved"); see renderer.md, "There is no darkening regression".

**Camera.** `--camera-shots N` reads the pushbuffer N times per pose and runs the cross-frame pick; on a craft at rest it answered `camera null (no frame-unique value loaded ...)` for both poses on one boot, because nothing varies between frames. A placement with `--speed` above 0 might give it material; not tried.

**Boot repeatability.** The Vineta point kept `-840.6,-146.7,214.2` on each of three separate boots (with and without yaw 180: `-841.0,-146.8,213.6-213.7`).

**Matched pictures.** `data/reference/hd-capture/talons-teleport/` (three
poses, clipped frames) and `data/reference/hd-capture/vineta-teleport/` (the reported
point and yaw 180, whole frames; `pair-00.png` is RPCS3 left, ours right). Talon's
matches in geometry, pad and lane at all three points. At Vineta K the
tunnel's curve and the wall are the same, and the **original shows a lit
floor and a teal hexagonal glass ceiling where ours shows a black water floor and a dark ceiling** - the
report reproduces from the original side. The craft's own yaw in the RPCS3
frame (about 15 degrees) is not explained: the body's rows read back identical
to what was written, and it is **not** the drawn steering lean, which reads input
alone and is `0` with nothing held ([ship-lean.md](../ghidra/functions/ps3-hdfury-eu/ship-lean.md),
2026-10-21; the earlier "visual banking" reading is withdrawn).

**Attitude.** `place` takes the basis from `oag-game --pose ... --trace-out`
row 0 (the same nearest-spline-sample rule our side uses), so both sides
share one attitude rule. The camera is the game's own chase camera, which
snaps with the craft: the first frame after the settle already frames the new
place. The RPCS3 screenshot is 1600x1058 against our 1280x720, so compare
by landmark, not by pixel.

**Omega: not checkable.** No PS4 emulator is in the toolchain, so there is no
live body to read; its executable would need the same chain re-derived by
static reading. **2048:** the Vita3K path is a separate lane. **No `just`
recipe**: every other `rpcs3-drive.py` subcommand is called directly, and the
command needs a per-lane environment a recipe would hide.

## A per-frame craft trace (2026-10-08, `hd-handling`)

`scripts/rpcs3-trace.py` is the PS3 counterpart of `psp-trace.py`: one boot, any number of
`--run name=<script.inputs>[@x,y,z,yaw[,speed]]`, each teleported (the `place` chain above),
settled `--settle` frames with nothing held, then driven from an `.inputs` script while the
player's rigid body, craft object (`ship+0x5fac`, `0x600` bytes) and `PlayerInput` record
are read every frame through `/proc/<pid>/mem` (the no-pause read above). It writes
`<name>-<rep>.csv` (game time, step, throttle, steer, pitch, airbrakes, basis, position,
velocity) and the raw dumps beside it. Results: [hd-handling-ground-truth.md](../physics/hd-handling-ground-truth.md).

    uv run --with evdev python3 scripts/rpcs3-trace.py --image <abs>/hdfury-ps3-eu-dec.iso \
        --out data/scratch/<lane>/<boot> --settle 60 --repeat 2 \
        --nav "Main Menu=right" --nav "Single Player=wait,right" \
        --nav "Track Creation=wait,right,right,right,right,right,right,right,right" \
        --run thrust=verification/scenarios/hd-thrust.inputs@6.10,-51.91,-195.92,90

That walk is **Racebox Time Trial, Venom, weapons off, no AI** on Talon's Junction
(screenshotted per step under `<out>/screens/`; `wait` sleeps 3 s so a screen's entrance
animation does not eat the first tap). The campaign default walk races seven AI craft and
ends when they finish, which froze the player mid-boot on the first attempt.

What it had to learn, each of which produced a wrong-looking result first:

- **Pilot Assist is a save setting and was on.** `*(*0x008b098c)+0x473` (and `+0x474`
  beside it) is the flag `FUN_0022f8c8`, the FirstPlayDialog handler, sets with
  "change to pilotassist enabled". With it on, the throttle reads `92`
  (`<PilotAssistPenalty thrustPercentOnUse="92">` in `/data/xml/handlingstats.xml`) and the
  craft steers itself round a curve. The tool writes `00 00` there at the Main Menu
  (`--pilot-assist off`, the default) before the race is built. This is also why the
  2026-08-20 runs on [physics.md](../ghidra/functions/ps3-hdfury-eu/physics.md) read 100 and
  this lane's first probe read 92.
- **Key the script on the game clock, not on frames.** `craft+0x308` is the game clock and
  the craft integrates each frame's own delta (0.6 to 1.5+ sixtieths; two at a time when
  RPCS3 drops to 30 fps, which happened on one boot of five). The script's state `k` is held
  from game time `k/60`; repeats then agree to a fraction of a degree. Compare in game time,
  never by row.
- **L2/R2 are analog axes.** RPCS3's stock evdev profile (which `oag.yml` leaves in place by
  naming only the device) reads the triggers from `ABS_Z`/`ABS_RZ`; `rpcs3_pad.Pad` now
  writes the axis with the button. HD's airbrakes are L2/R2, so the tool maps a script's
  `l`/`r` there; L1/R1 do nothing in a race.
- **A frame counter.** `find_world` locates an object holding the body in an inline array
  the way this page's physics section describes the world; its `+0x40` counts frames (it is
  not the physics world: vtable `0x00863780`). Each sample is kept only if that counter did
  not move under the reads and the body read back identical; no sample was ever rejected.

**Omega: not checkable**, as for the teleport.

## Capturing one frame's draws (2026-10-07, `vineta-k-fidelity`)

**Index batches (2026-10-08, `hd-leach-bright`).** `0x1824` carries up to 256 indices per argument and
several arguments per method; the register keeps only the last. `rsx-draw-list.py` and the hook now read
every batch (`d["batches"]`, `idx` is their sum), where they showed only the last one before: a 21-segment
strip read as 122 indices and its vertex span as 8 nodes. Dumps taken earlier miss the vertices of the
earlier batches. And a fragment program's address is **not** stable between boots: identify a draw by its
disassembled microcode (`scripts/ps3-microcode.py`'s `fp_code` reads a dumped span), not by `fp 0x00744c41`.

What the pushbuffer holds besides the camera: **every draw of the frame with the state it was issued under** - the fragment
program, the textures on every unit, blend, depth, cull, fog registers, the vertex-constant block, the index and vertex
ranges. `place --dump CHAIN:LEN` writes guest memory beside a shot; `place --hook PY` runs a module
(`scripts/rpcs3_draw_hook.py`) that decides further spans from what was read, while the target is still paused;
`--dump-attempts N` makes the hook ask for a retry when the paused frame is incomplete. `scripts/rsx_fifo.py` walks the stream,
`scripts/ps3-fp-live.py` disassembles a program read out of RAM.

    HOOK_LIGHT=1 uv run --with evdev python3 scripts/rpcs3-drive.py --image <abs>/hdfury-ps3-eu-dec.iso --log-dir <dir> place \
        --track 'Data\Environments\01_Vineta_K\track.vex' --nav "Main Menu=right" --nav "Track Creation=right,right,right,right,right,right,right,right,right,right,right,right" \
        --oag-game <abs>/target/release/oag-game --out <dir> --pose=-839.8,-146.6,215.0 --countdown 35 \
        --dump 0x40000000:0x20000 --dump-attempts 12 --hook scripts/rpcs3_draw_hook.py

**The 31-draw stall (2026-10-27, `hd-bloom-gate-read`).** `hd-draw-dump.py` walked an unseeded ring and stopped at 31 draws on every retry, on a restored state and on a cold boot alike; seeding it with `--dump 0x40000000:0x20000` (now the script's default, `RING_DUMP` changes it) gave a 560-draw frame with 391 fragment programs in 134 s (`HOOK_LIGHT=1 HOOK_NO_HEADS=1 HOOK_NEED_SCREEN=1`, `HOOK_TGT` limits the vertex stages). A fragment program's address is reused between draws (the HUD's `MOV H0, f[COL0]` sat at the resolve's address), so a patched constant is readable only for a program drawn once a frame, as the bloom gate, blurs and downsample are. A render target's bytes (`0x42240000` and its ladder neighbours) read as noise through the stub; the scene target `0x40cc0000` does not. Resize the RPCS3 window to 1280x720 (`xdotool windowsize`) at scale 100 to make a screenshot 1:1 with the swap buffer.

`scripts/rpcs3_draw_hook.py` reads two more knobs (2026-10-21, `hd-hull-colour`). `HOOK_FP_LEN=0x800` dumps each fragment
program to 2 KiB instead of 1.5 KiB: a hull's `diffuse_with_specular_from_alpha_n` block is `0x740` bytes of code behind a
header, so the default cut it at instruction `0x60` and its last constants (the exponent at slot `0x58`, the reflectivity at
`0x6f`) were never read. `HOOK_TEX_RE=unit[45]` is a regular expression over a program's disassembly that picks which draws'
textures stage 3 dumps (the default keeps the normal-map programs); with it the live reflection and irradiance maps
(units 5 and 4, `A8R8G8B8`, main memory) come out beside the frame. With `HOOK_LIGHT=1 HOOK_NO_HEADS=1` a constants-only
frame took about one minute; the full one with textures about seven (`hd-draw-dump.py`, `--pause`d restore).

`lapboard` takes the same `--hook`, `--hook-shots N` (the first N shots of each window or lap), `--dump` and
`--dump-attempts`, so one boot can hook a frame in the gantry's FINAL LAP window (`--window 9.5,9.9`) and its chequered
window (`--window 12.35,13.3`): `HOOK_LIGHT=1 HOOK_NEED_SCREEN=1 ... lapboard --window 9.5,9.9 --window 12.35,13.3 --hook
scripts/rpcs3_draw_hook.py --hook-shots 1 --dump 0x40000000:0x20000 --laps ""` (464 s on 2026-10-18). **A render
target's pixels are not readable this way (a GDB read of its VRAM range is, with `Write Color Buffers` on: `hd-one-pair-moa` read the 512x256 sky reflection map at
`0xc4065380` that way on four cold boots, 524,288 bytes `A R G B`; but not after a hook dump, whose pause came back with a gamma-decoded copy)**: `--dump 0xC2AE0000:0x40000` (a 512 x 256 card) returns all zeros, the RSX keeps
the target on the host side. **Read through the GDB stub on a paused state restore it came back (2026-10-26, `hd-card-panels`)**: 262,144 bytes of big-endian `R5G6B5`, retried after a pause that read zeros (`docs/rendering/start-gantry.md`, "The card is 5-6-5 in linear light").

**What measured here (confidence 90 unless stated):**

- **The guest address of IO offset `X` is `0x40000000 + X`** for the command stream, index arrays and main-memory vertex
  arrays; **VRAM is `0xC0000000 + offset`** and the stub reads it (fragment programs, textures, local vertex arrays). A texture
  format word's low two bits are the location (1 local, 2 main); `SET_SHADER_PROGRAM`'s too. An array offset's bit 31 is the
  location (1 main).
- **The ring is a chain of JUMPs through 4 KiB aux contexts, and the frame is written into whichever buffer the frame
  uses** (`0x74100..0x12d000` and `0x496100..` alternate between frames): follow the jumps and dump the targets you have not
  got. A zero word is a NOP, not the end. 273 to 287 draws and 12,000 packets for Vineta K.
- **A paused frame can be the wrong half of one**: 66 draws, or none, on a pause that caught the main thread mid-write. Resume
  for 0.4-0.7 s and pause again; the hook returns `None` under 200 draws. Two of ten boots were wasted before this.
- **A hook stage that returns nothing ends the loop** (`if not extra: break`): a stage with no spans must fall through to the
  next one in the same call. Two boots were wasted on this.
- **A screenshot's brightness depends on `Write Color Buffers` too (2026-10-09).** The same Talon's corridor pose reads screenshot luminance 0.587/0.589 on two boots with it off and 0.331/0.342 on two with it on (1.77x): the exposure resolve's adapted-luminance readback is not the frame's bytes when the option is off. Never take a brightness reference from a capture with it off. **Confirmed and replaced 2026-10-09 (`hd-dark-ref`)**: with it on, Metropia's grid reads 0.285 against the 0.488 of `metropia-bloom/`, Talon's 0.356 against 0.608, Sol 2 0.416 against 0.649 (1.56-1.71x; resolution scale 100 against 150 changes 2 %). `metropia-bloom/`, `talons-matched/`, `sol2-matched/` and `amphiseum-matched/` are **retired** as brightness references; use `data/reference/hd-capture/{metropia,talons,sol2,amphiseum}-grid-wcb-on-s150/` (Metropia and Talon's also `-boot2`, Metropia `-s100`), each with `rpcs3-used-config.txt`, the two lines read back from RPCS3's own `Used configuration:` dump. A restored state needs `JSON.track` filled by hand (no `Loading track model` line), and a state saved with the option off needs a few seconds for the exposure to re-converge (`hd-grid-capture.py --first-delay 5`). **A second instance, 2026-10-19 (`hd-frame-brightness`)**: the FINAL LAP gantry pose (`lapboard --window 9.5,9.9`, Talon's, Fury Campaign) shot with it off reads whole-frame luma 157, with it on 84 (1.87x); ours at that pose reads 88.9 (ratio 1.06). The "0.63 to 0.66 whole frame, 0.53 to 0.56 panel" of `start-gantry.md` was this artefact, and the panel matches within the glyph flicker. Frames: `data/reference/hd-capture/talons-finallap-wcb-on-s150/`. **A third instance, 2026-10-20 (`hd-hull-brightness`)**: `scripts/emu-env.sh` copies the stock `~/.config/rpcs3/config.yml`, which has the option off, so every member's private tree captured WCB-off; the `hd-hull-normals` and `hd-zone-material` sheets read 1.74x the same camera shot with it on (whole-frame luma 0.602 against 0.347), and the "HD hulls read darker than the original" brief was that artefact. Set `Write Color Buffers: true` in the private `config.yml` and in `custom_configs/config_BCES00664.yml` of the tree before a brightness capture. **Rule: every HD reference capture records its RPCS3 config (the `Used configuration:` lines for `Write Color Buffers` and `Resolution Scale`, as `rpcs3-used-config.txt` beside the frames) and must have `Write Color Buffers: true`; a capture without that record is not a brightness reference.** Any brightness note from `gantry-finish` or earlier with no `Used configuration:` line beside it is WCB-off until shown otherwise.
- **Since 2026-10-20 `rpcs3-drive.py`'s generated config turns `Write Color Buffers` on by default** (`OAG_RPCS3_WCB=0` keeps the stock value), and `scripts/emu-env.sh` sets it in a lane's private tree too. Frames taken with it off read about 1.74x too bright, and several HD comparisons before that date were made against them (`docs/rendering/hd-ship-materials.md`, the probe-map decode).
- **A render target reads as stale noise unless `Write Color Buffers` is on** (`config.yml`, `Video`). The sea's
  paraboloid probe at `0xc4065380` was a dither of DXT-looking blocks until it was turned on, then a smooth image
  (roughness 5.7 against 112). It costs nothing visible here.
- **Naming a bound texture:** DXT and linear `A8R8G8B8` textures sit in VRAM byte for byte as in the `.gtf` (little-endian
  texels), so five 64-byte samples (at 0, 0x400, 0x1000, 0x4000, 0x10000) plus width, height, format and mips identify one of
  the disc's 6,347 `.gtf` in this circuit's four archives. Use only the samples the `.gtf` has bytes for; a flat first block alone
  matched 50 files. Runtime targets (2048x2048, 1280x720 and 640x360 grabs, 32x32 glow cells) match nothing, as they should.
- **The fog pair is in the program.** The patched constant `{0, 0.031373, 0.031373, 0.0045}` is `Fog.Alternate Fog Color` and
  `Density`, `{0.039216, 0.086275, 0.070588, 0.00025}` the primary pair: the engine fills `fogColour` per draw group.
- **What did not work, so as not to repeat it:** projecting every draw into a screen id-buffer. Position is `s16 x scale + bias`
  (`c[466]`, `c[467]`) times the matrix in `c[256..259]` for the draws that use that vertex format and that matrix, and it
  reproduced the sea sheet's outline on the frame; most draws use another format, another projection layer (`c[256]` takes
  six distinct values) or a world matrix, so the buffer is dominated by two sky-layer draws. 32-bit indices
  (`0x1820` bit 4 clear) and triangle strips (`BEGIN` value 6, 64 draws) also need handling.
- **Booting: `rpcs3-drive.py stop` is `pkill -x rpcs3`**: never use it beside another member; end a run with the driver's own
  exit or kill the PID. A private instance needs its own `XDG_*` copy of `~/.config/rpcs3`, `OAG_RPCS3_DISPLAY`,
  `OAG_RPCS3_GDB`, `OAG_RPCS3_PAD_NAME`, `OAG_RPCS3_SCRATCH_CONFIG`, and `~/.cache/rpcs3` created (`TTY.log`'s directory).

**A restored state needs the ring seed widened, and a long program the length (2026-11-17, `water-hdcap`).** On a state restored from a savestate the pushbuffer's frame lives past `0x40020000` (nonzero from `0x24100` to `0x11fffc`): the default `0x40000000:0x20000` seed walked 0 draws on every retry, `RING_DUMP=0x40000000:0x120000` walked 227 to 706. `HOOK_NEED_SCREEN=1` never completed on a frame taken after a placement (no bloom chain at the pause), so leave it off there. `HOOK_FP_LEN=0x900` for HD's sea program (79 to 86 instructions; the default `0x600` reads 78 and the unit 3 sample is gone). `scripts/hd-sea-place-dump.py` places the craft, dumps and grabs the window in one attach, and `scripts/hd-sea-reflect-read.py` reads the planar reflection off the dump ([water.md](../rendering/water.md), "The planar reflection, read off live frames").

**32-bit index arrays (2026-10-22, `hd-hud-alpha-capture`).** The HUD's draws use 32-bit indices (`0x1820 = 1`, `0xFFFFFFFF` restart between strips, vertex data stride 24 with the colour as four normalised bytes at offset 12). `rpcs3_draw_hook.py` stage 1 and 2 read `first*2` and `cnt*2+2` bytes as `>H`, so for these draws each draw's second half and the next draw's first are mixed: read `first*4`, `cnt*4+4` and `>I` and drop `0xFFFFFFFF` before taking the vertex span. A copy of the hook with those three lines changed, run through `scripts/hd-draw-dump.py` with `HOOKPY=<copy> HOOK_TGT=394000 HOOK_NEED_SCREEN=1`, dumped the 27 HUD draws in about 3 minutes on a warm shader cache; a fresh private `XDG_CACHE_HOME` boots 2.5 minutes cold, so copy `cache/` from another private tree first, and start `serve` with `setsid` outside `emu-run.py` (a `serve` started inside an `emu-run.py` that then stalled was gone afterwards). Vertex data, the vertex program (`rsx-vp-names.py`'s replay) and the draw state are all in the dump; see `docs/formats/hd-hud.md`, "The 0.8 is the vertex colour's alpha byte".

**A stereo 3D frame is two streams (2026-12-22, `scripts/rpcs3-hd-stereo-passes.py`).** Under `serve`, `SIGSTOP` on
the emulator gives a consistent read of the IO window with no GDB stub. HD 02.51 writes each eye's flush into its own
ring buffer, entered from IO `0x11000` and `0x12000`; a walk from `0x1000` stops at the write head and holds one eye at
most. Method and results: [stereo](../rendering/stereo.md#which-passes-run-per-eye-0251-2026-12-22).

## Giving the player a weapon and filming its effect (2026-10-07, `hd-weapon-ref`)

Nobody had a held weapon on RPCS3 before this. It needs no pad pickup and no
Ghidra call: **the held weapon is a state word in the craft's pickup slot.**

| Cell | Meaning | How read |
| --- | --- | --- |
| `*(ship + 0x5edc)` | the craft's pickup-slot object (`0x230` bytes apart in one pool, craft 0..7) | eight slots read on one boot, all `-1` at the grid |
| `slot + 0x204`, `+0x208` | the held weapon (`-1` empty); **write both** | a write of `+0x204` alone with `+0x208 = -1` never fired; writing the pair did |
| `slot + 0x210`, `+0x218` | an index that counts up per craft (`0..7`, `1..8`), not touched | AI slots, one boot |

Confidence 85: 12 states written on the player on four boots, each changing the HUD
icon, and the AI craft's own slots carried the same pairs when they held a weapon
(`ai*_state*.bin` in a scratch directory, not kept).

**Buttons** (the virtual pad, measured on the player): **triangle fires**, **circle
absorbs** (state goes back to `-1` and the blue absorb glow plays), square, r1, l1, r2
and l2 do nothing with a weapon held. **States 11 and above crash the game** ("The PS3
application has likely crashed"): the fire and update jump tables have 0..10.

**Which state is which weapon** (the HUD's damage readout beside the pickup hex against
`WeaponStats_Race.xml`'s `damage`, plus what fired). Only the rows with evidence are
named, and a row below 80 says why:

| State | Reading | Evidence | Conf |
| --- | --- | --- | ---: |
| 0 | Rocket | readout 10 = Rocket's `damage`; two trails | 80 |
| 4 | Turbo | readout 0; the boost carried the craft away | 85 |
| 5 | Shield | readout 0; absorb-style blue glow, state spent | 70 |
| **3** | **Cannon** | `Ship_UpdateCannonTrigger` returns unless the state is 3 with rounds and a ready byte, which `CannonManager_ArmSlot` writes; armed so, a held TRIANGLE counts the rounds down and drains a rival ([ship-collision-fx.md](../ghidra/functions/ps3-hdfury-eu/ship-collision-fx.md#the-cannons-craft-hit-against-the-original)). **The state pair alone fires nothing**: use `rpcs3-hd-particle-ring.py --arm-cannon` | **90** |
| 7 | Plasma | readout 60 = Plasma's `damage`; fire handler sets bit `0x4`, the id `Weapon_FirePlasma` uses | 80 |
| **8** | **Mine** | readout 5 = Mine's `damage`, the only weapon that authors it; 2026-12-23, `--teleport-back 30`: a string of mines behind the craft, each under a large green halo. "Machine Gun" at the top left is the music track, not the weapon | 90 |

The green-cyan shell a state-8 shot drew round a resting craft on 2026-11-07 is consistent with the laid Mines' halos under it.
State 8 written alone leaves slot `+0x1ec`, the mines left, at 0: it counts down past it and the craft lays for ever. The script
writes 5 there too (2026-12-23, [mine-halo.md](../ghidra/functions/ps3-hdfury-eu/mine-halo.md)).

| **9** | **Bomb** | readout 15 = Bomb's `damage`; fired, a red-and-white bomb sits on the track, ringed, and detonates | **90** |
| 1 | Missile | readout 15; the later row below (a projectile with five bounces, a hit that fills the explosion pool); 2026-11-27, two films: the shot took 15 off a rival and its entry showed in the Missile pool (vtable `0x00864b38`) | 90 |
| **2** | **Quake** | readout 15; `Weapon_FireFromSlot`'s state-2 handler (`0x0012daa0`) sets slot `+0x200` bit `0x8`, which `QuakeManager_Fire` (`0x00147d18`) clears, and the live `g_quake` block (`0x00ae98c0`) runs (speed `270`, age, amplitude) the moment it is fired. `scripts/rpcs3-hd-quake.py`, `docs/ghidra/functions/ps3-hdfury-eu/quake.md` | **90** |
| 6, 10 | unresolved | readouts 0, 1; the Mine has no known word and has not been filmed (state 3, once listed here as never firing, is the Cannon above) | - |

2026-12-03 (`rpcs3-hd-particle-ring.py`, the weapons-on grid): with the craft held still, states 3
(unarmed) and 6 drew no particle quad after a 60-frame press, and state 8 drew none in a film into a wall or
one flying free. A Mine blast (an AI craft's) was caught anyway about 460 units ahead of a
restored race, so the Mine blast needs no pickup word to be filmed, only luck.

The state is **not** Pulse's craft id: Pulse's Mine is 8 and Bomb 9 by id and 8 and 9 by
bit (`0x2`, `0x100`); here the same bits sit on the other numbers (state 9 sets `0x2`, state 8
`0x100`: `0x0012d970`'s sixteen handlers at `0x0012da48..`), and the readout and the
picture say state 9 is the Bomb.

**A Rocket on the wall (2026-11-27).** From the weapons-on grid state, the player held where the
race left it and turned 35 degrees (`scripts/rpcs3-hd-blast-film.py --weapon rocket-wall --yaw 35`)
bursts its volley on the wall in full view about 14 to 18 ticks after the press, the same on two
restores ([particle-fill.md](../rendering/particle-fill.md#a-rocket-on-the-wall-paired)). `--scout`
keeps frames only, for choosing a yaw and the ages.

### The recorder is the clock

`pause`/`resume` plus `screenshot` costs about a second a frame and has no clock.
RPCS3's own recorder (`Session.toggle_recording`, 30 fps, 1280x720, under
`$XDG_CONFIG_HOME/rpcs3/recordings/BCES00664/`) does, and the **HUD's race clock is the
game's own**: on this host the game ran at **0.59x** real time (HUD 20.2 s to 23.0 s over
144 video frames, three boots' worth of frames agreeing within a frame), so one video frame is
0.0197 game seconds. A mid-recording frame is only decodable from its keyframe: start
`ffmpeg -ss` a second before the event and drop the first frames.

`scripts/rpcs3-hd-weapon.py --state N [--teleport-back D]` is the recipe: boot, walk to
the race, tap START RACE and wait out the countdown, start the recorder, write the state,
press triangle. `--teleport-back` puts the craft D units behind the shot after it, so a
laid Bomb or Mine stays in front of the camera instead of under the craft.

### What a Bomb does in the original (Talon's Junction, the player standing, 0 km/h)

Measured by a scratch directory, not kept (bomb under the craft) and `e12` (craft put 30
units behind it):

- **The bomb tripped on its own owner**, 17 video frames (0.57 s of video time) after it was laid,
  with the player at rest on top of it: a pink dome with a white core, then the blast. (**Read in
  video time since 2026-10-07**: this page first read the film on the HUD clock, 0.35 s; see "Video
  time is the bomb's age" below.)
  `NormalBomb_Update` (`0x001443f8`) loops over every craft in `trigger_radius` (6 in
  `WeaponStats_Race.xml`) with no owner test in the decompile. This engine's trip excludes
  the owner (`force_bomb_trip`'s own comment); **not changed here, the simulation is
  not this lane's**: the difference is in the handover thread.
- **A laid Bomb is drawn as a small red-and-white bomb with a pink ring about three bomb
  widths across, with a second ring that grows outward into it** and a white flash at the
  centre, repeating about every 16 video frames (about 0.3 game seconds, read off 97 frames
  of one boot; `e12/ring.png`). This build draws none of it: **`HD_bomb_halo` is not drawn at all**.
- **The detonation, in the standing case**, camera 7 units behind the craft: the fireball
  fills the screen **pale yellow-white with a marbled texture** for the first 0.9 s (the HUD
  stays on top), recedes to the right of the frame by 1.2 s with the craft flung ahead at
  155 km/h, and leaves white haze by 1.8 s. No brown haze and no orange rim. Frames:
  `pair_bomb_stationary.png` (left original, right ours;
  rows: the armed bomb, then +0.2, +0.67, +1.17, +1.8 s).

### Video time is the bomb's age, not the HUD clock (`hd-bomb-match`, 2026-10-07)

The HUD race clock ran 0.59x of the recorder's time in these boots, and the entity ages follow
the recorder. Measured on `e11`/`e12` with `ffmpeg signalstats` per frame (`yavg.clean`,
`e12c.clean`), in recorder seconds:

| Event | Film | Law (bomb age) |
| --- | --- | --- |
| lay to whiteout (trip) | 6.1 to 6.7 s = 0.6 s | owner exempt until `0.5` (Pulse's `Bomb_InArmingDelay`), plus a frame or two |
| fireball fills the frame | 6.7 to 8.33 s = 1.63 s | fireball phase `0 .. 1.5` |
| white haze ends | 9.7 s = 3.0 s after the trip | `NormalBombBlast` lifetime `3.0` |
| halo flash period (e12 centre crop) | 0.496 s over five periods | `3 + 13 frac(2 age)`: `0.5` |

Every one agrees to a frame in recorder time and none does on the HUD clock, so read a frame
of this capture as `age = (t - t_trip)` seconds and drive our side by `ticks = 60 age`. The cause
of the HUD's 0.59x (a clamped step, or the recorder's own rate) is not established; the
agreement is the finding. Confidence 80 that entity age is recorder time in these boots (four
independent timings), 50 for any reading of why.

### Polling guest memory live, without pausing (2026-10-07, `hd-weapon-fx`)

`scripts/rpcs3-mem-poll.py`. RPCS3 maps the PS3 address space at host `0x300000000`:
`/proc/<emulator pid>/mem` at `0x300000000 + A` is guest address `A`, readable by an
ancestor process under `ptrace_scope 1` (the driver is one). Checked by reading the
instruction word at `0x00155568` (`0x39400010`, `li r10,0x10`) and a slot word that the
GDB stub also returned. A sample costs microseconds and the game never stops, so one
second of effect is sampled a hundred times; the pause-per-read method of the sections
above manages one a second.

- **Find an object class by vtable**: scan `0x30000000-0x40000000` for the vtable word.
  `0x00864b38` (the Missile explosion's) finds exactly **16 objects, stride `0x2760`**
  (`0x34432920 ...`, differing per boot), the pool `MissileManager+0xcc` points at. The
  manager itself is `hit - 0xcc` of a scan for the first two pool pointers
  (`0x30966c80`, `0x3095f4f0`: the heap moves between boots, so rescan each boot).
- **Host time to video time**: a one-second `gdb.pause()` before the first shot freezes the
  recording. Found by mean frame difference (`< 0.02` for 5 frames at 30 fps), the freeze
  sat at video 5.2-6.2 s for host 0.0-1.0 s, so **video = host + about 5 s** in `m4`
  (confidence 60: one boot, the recorder's start latency varies).

Measured with it (`m1..m4`, Talon's Junction, the player
standing on the grid):

| Fired state | What the memory and film show | Conf |
| --- | --- | ---: |
| 1 | a projectile flies for 5.5 s; a counter in the block after the manager (`manager + 0x198`, outside its `0x118` bytes) reads 1, 2, 3, 4 at the bounces and 5 as it ends, at host 2.1, 3.2, 4.2, 4.8, 5.5 s, and the projectile is gone at 5.5 s (the list count `manager + 0xc4` is 1 while it flies, 0 after). The Pulse Missile reads the same: four glances, and 5 at the wall that ends it (`oag_weapons::projectile::missile::Endings`). The end is a small orange-red burst in the film; **the explosion pool is untouched** (`+0x10c` stays 0, all 16 pool objects byte-identical over 40 s) | 70 that state 1 is the Missile |
| 2 | a projectile that ends 3.4 s later in a large yellow-white burst with orange streaks, filling the left half of the frame (`m1`, `m2`); **the explosion pool is untouched** | **the Quake** (2026-10-12: a wave of fire across the road, not a projectile; the burst is the wave) |
| 3, 6 | nothing drawn at the grid within 10 s (3); the craft is flung ahead (6) | - |
| 10 | on the grid alone (`m4`): no byte of the manager or the pool changes in 14 s | - |
| (m5: player 12 units behind the nearest rival, state 1 fired) | **a hit**: list count 1 to 0 and pool count 0 to 1 in the same 10 ms sample, 0.12 s after the press; the count back to 0 0.98 s later; the object's age field `+0x170` ran 0 to 0.967 linearly; film: full-frame white-out at video 9.67-10.0 s with the rival's hull in it, gone by 10.2 s | 80 |
| (m3, state 10 fired after 6) | `manager + 0x10c` goes 0 to 1 at host 43.44 s and back to 0 at 44.4 s: **one pool entry in use for 1.0 s**; the film's luma `> 225` for 13 frames at video 48.57-48.97 s, i.e. the white-out starts at the count's rise (offset +5.13 s), then yellow and orange ring discs | 70 attribution, 55 lifetime |

So `HD_missile_explosion`'s pool is not entered by the Missile ending on a wall (state 1,
5 bounces) and is entered for 1.0 s when a missile reaches a craft: once with a known firer
(`m5`, `--behind-rival 12`) and once with an unknown one (`m3`). `0x001423a8` reads the same way: it runs the pool's `Start` (`0x00155568`) only from
the missile list's *hit-test* branch (`0x00126b78`), a craft hit, and never from the wall
branch.

## Pausing on an effect and reading the frame behind it (2026-10-08, `hd-whiteout`)

`scripts/rpcs3-hd-whiteout.py` pauses the target a chosen delay after the Missile explosion pool's count
(`manager + 0x10c`, found as in "Polling guest memory live") rises, then screenshots and reads the queued
frame (`--no-draws` skips the pushbuffer and reads render targets only; `--bomb` fires state 9 instead and pauses
`--delay` seconds after the press). `scripts/rsx-draw-list.py <dir> <stem>` prints the dumped frame's draws with
blend, depth, colour mask, viewport, render target (`0x210`) and bound textures. Three boots
and what they taught:

- **The pool's age field and the dumped frame differ by about two ticks**: the CPU's `+0x170` read at the pause was
  0.083 s when the frame's own `UV_offset` (`c[464].x`) was 0.05. Read a frame's age off its constants.
- **A retried dump is a later frame than the screenshot before it.** `rpcs3_draw_hook`'s incomplete-frame retry
  resumes for 0.5 s; the script now takes the screenshot after the dump succeeds. The Missile captures (attempt 0)
  were unaffected; bomb frames were retried one to nine times.
- **Render targets are readable only through the GDB stub, with `Write Color Buffers` on.** A read through
  `/proc/<pid>/mem` returned stale or zero data for every target (it bypasses the page protection the write-back hangs
  off). Read that way, the scene target `0x00f50000` and the screen `0x00010000` were all zero and `0x00cc0000` mostly black.
  `Resolution Scale` must be 100 for the pitches below.
- **The scene target `0x00f50000` is A8R8G8B8 with two samples across** (`SURFACE_FORMAT 0x3148`, pitch `0x2800` = 2560
  texels); decoded as fp16 it is `NaN` noise. Averaging pairs of texels gives the 1280x720 picture (before bloom and
  the composite). `0x02300000` (pitch `0x1400`, 320x180) held a bloom-chain image of an earlier frame.
- **Register numbers, read off the stream** (NV4097): alpha test enable `0x304`, alpha func `0x308` (`0x201` LESS,
  `0x204` GREATER), depth func `0xa6c`, depth mask `0xa70`, depth test `0xa74`, cull face `0x1830`, front face
  `0x1834`, **cull enable `0x183c`**, blend `0x310`/`0x314`/`0x318`. `rsx_fifo.py`'s `Walk` drops the subchannel
  bits, so blits on subchannels 3 to 7 land on the same method numbers (`0x300`...); a reader that needs to tell them apart keeps
  `(header >> 13) & 7`.
- **The partial-frame problem is worse for a bomb**: in the second bomb boot two of three dumps never completed in ten
  attempts (42 draws, and 152 seen on one retry), and no bomb tripped in any of its three captures. A bomb frame needs
  more attempts or a longer resume.

The result is in `docs/ghidra/functions/ps3-hdfury-eu/weapons.md`, "`hd-whiteout`".

## Reading which post-chain programs ran, state by state (2026-10-08, `hd-motion-blur`)

`scripts/rpcs3-hd-postchain.py` is the whiteout script's walk with three plan entries
(`rest`, `speed:SECS`, `boost:DELAY`, `bomb:DELAY`) and, at each pause, a read of the
live `FunkLayer` object (`0x00c50ee0`, `+0x50..+0x6c` into the frame's `.json`) and of the
bloom chain's quarter-resolution targets. Result and method:
[funklayer-zoom.md](../ghidra/functions/ps3-hdfury-eu/funklayer-zoom.md). What it taught,
each worth knowing before the next capture:

- **A frame with 200 draws or more is not a complete frame.** A pause that catches the
  main thread mid-write keeps its first 200 to 400 draws (the scene) and loses the post
  chain and the HUD, which are the last passes of a frame, so "program X did not run"
  reads true on a half. `HOOK_NEED_SCREEN=1` retries until a bloom-chain-end draw
  (`0x02240000`) is followed by a screen-buffer draw (`0x00010000` or `0x00394000`);
  a throwaway script, not kept applies the same test offline. Two of ten
  early frames here were halves.
- **Name a live fragment program by its microcode, not its address.** The same address
  (`0x00741f40`, the `FunkLayerBloomDownsample_fp` copy) serves thirteen draws whose constants are
  patched between draws, so only the last patch survives in the dump; compare the
  opcode stream with the executable's blocks after dropping constants
  (`fpmap.py`). A vertex program is named the same way from the `0xb80` uploads and the
  `0x1ea0` start slot (`vpmap.py`); `scripts/ps3-registry.py` gives the name to block
  mapping for 62 programs.
- **Read the live inputs at the pause, do not time them.** The wall clock around a
  retried dump moves by half a second a retry, so "0.5 s after the press" was an
  unreliable label; the `FunkLayer` floats are exact.
- **`HOOK_TGT=cc0000` keeps the vertex stage cheap**: a full non-light dump is every
  index and vertex range of 700 draws; limited to one target it is the one draw read.
- A cross-TOC call from the HUD module goes through a stub (`0x006774d8` for
  `0x003af820`); `scripts/ps3-toc.py toc` shows two TOCs, `0x008bd3c4` for the render
  code and `0x008ad4d8` for the HUD and engine-flare code, and a float constant
  loaded with `lfs d(r2)` in one is a different word in the other.

## Flying a whole race on the original's Autopilot (2026-10-19, `hd-autopilot-law`)

`scripts/rpcs3-hd-autopilot.py` attaches to `serve` on Track Select (class, weapons
and circuit already chosen with `press`), writes Pilot Assist off, enters the race,
presses START RACE until the craft leaves its grid state, then sets the pickup slot's
running bit `0x800` (`*(ship+0x5edc)+0x200`) and holds its timer `+0x158` at 10000.
The original's own player driver then flies the whole race, and every new body
position is a CSV row: engine flags, multiplier, blend, speed, throttle, grounded,
pose, shield and the driver's controls at `craft+0x4c`. From the EndRace menu its
Race Again row restarts it. Two traps: writing held-weapon state `6` before GO
crashed the game, and `craft+0x308` stands still across a whole jump, so a sampler
keyed on it misses every airborne frame. Results:
[ps3-hdfury-eu/autopilot.md](../ghidra/functions/ps3-hdfury-eu/autopilot.md).
**Omega: not checkable** (no PS4 capture path).

## Green noise on Moa Therma's stand glass: no RPCS3 setting removes it (2026-10-21, `hd-reference-artifacts`)

> **Settled the same day (`hd-savestate-glass`, next section): the noise is a savestate-restore artifact, not authored and not an
> RPCS3 setting. A cold boot to the same race draws clean glass. The "runtime paraboloid probe" reading below rests on garbage pixels
> and is withdrawn.**

The HD reference frames were read as carrying texture artifacts (greenish noisy windows on Moa Therma). Measured on
`hd-timetrial-moa-therma-harimau-classic-start`, restored and `Restart Race`d under the compare profile, one setting changed per
boot with `scripts/rpcs3-hd-variant.sh <lane> moa-therma <out> 'Video:Key=value;...'` (overrides through `OAG_RPCS3_EXTRA_EDITS`,
written into the private config and the game's custom config; read the effective value back from `RPCS3.log`).

**What it looks like (seen on every boot, confidence 85).** Smooth, low-resolution colour blobs with a green cast and the window
frames' vertical seams, in the glass band under the grandstand crowd (left of the frame, 0,270 to 640,360 at 1920x1080) and on the
right balcony (1344,0 to 1920,250). Ours draws that band dark blue. It is not a decoded disc texture's look: the circuit's
`glass_reflect` window texture (`and_1cruisewindow.gtf`, 128x64) decodes clean.

**Deterministic, not memory garbage (confidence 80).** The same camera on five boots (the shipped pair, scale 100, strict, CPU blit,
texture flushing, shader precision High) differs inside the band by 1.8 to 8 grey levels mean absolute against noise of about 22
(green-excess standard deviation), and the differences are the clock and the ship's lap-time-dependent pose, not the pattern.

**Settings tried, none changes it (one boot each, so seen once; the noise statistics are within 0.3 of the baseline, green-excess
std 21.4 to 22.1 against 22.1):** `Resolution Scale` 100, `Strict Rendering Mode`, `Shader Precision` High (stock here is Ultra),
`Force CPU Blit`, `Strict Texture Flushing`, `Read Color Buffers`, `Read Depth Buffer` + `Write Depth Buffer`, `Accurate RSX
reservation access`, `Disable On-Disk Shader Cache`, `Multithreaded RSX` off. `Write Color Buffers` off makes it worse (green-excess
std 28 and 38). **OpenGL could not be compared**: on the private Xvfb RPCS3 gets llvmpipe and produced no frame inside the capture
window; not retried. Not tried: an async shader mode other than the stock, `Asynchronous Texture Streaming` off.

**Which pairs show it.** Share of 24 px blocks whose green excess is above 12 in the original and below 5 in ours, over the 13
shipped pairs: Moa Therma 0.090, Anulpha Pass 0.028, Sol 2 0.026, Tech de Ra 0.022, Ubermall 0.021, the others 0.004 to 0.019.
Moa Therma is the one outlier; no other pair carries a patch this large.

**Authored or emulator: not settled.** The shape (a smooth low-resolution picture of the surroundings, window seams) is what a
runtime paraboloid/planar probe sampled by the glass looks like, the engine-supplied `paraboloidReflectionTex` the
[rcsmaterial](../formats/rcsmaterial.md) glass families declare and ours does not draw; the sea's probe at `0xc4065380` read as the
same dither until `Write Color Buffers` was on (above). Which slot paints the band was not pinned: tint renders put it at slot 227
(`mar_diffuse_specular`, `dc_whiteconcretewall_b`), 604 or 460 (`glass_reflect`, `martin_alum_grill`), and skipping `glass_reflect`
changes ours' band by under 1 grey. What would settle it: pause on the frame, read the texture the band's draw binds (the
bound-texture recipe in "Racing a chosen race type" below) and dump its VRAM. A clean probe with a green screen means a sampling or
format problem in RPCS3; a green probe means the original wrote it (or RPCS3 never filled it). Confidence that no profile setting
tried removes it: 75. The profile in `scripts/compare-environment.toml` is unchanged.

## Savestate restore paints garbage on glass; a cold boot does not (2026-10-21, `hd-savestate-glass`)

**Rule (confidence 90): an HD original that will be compared on glass or any reflective surface is captured from a cold boot, never
from a restored savestate.** `scripts/rpcs3-hd-cold-pair.sh <lane> <circuit-index> <out> [oag-game]` boots, walks Time Trial to the circuit
(`scripts/emu-hd-glass-boot.sh`, GDB stub on, savestate modes off), moves and sizes the window, runs `Restart Race` and then
`rpcs3-hd-pair.py`. It costs about 4 minutes a frame instead of about 40 seconds, and the car is at the grid, not 9 s past `GO`.

**What was measured** (Moa Therma, Time Trial, classic Harimau, the maintainer's autosave copied from the compare-page tree so the camera is the Far view the
13 shipped pairs use; same Xvfb, same RPCS3 build, same private config, frames cropped from the root window after one `windowsize 1920 1080 windowmove 0 0`):

| Path | Stand and tower glass |
| --- | --- |
| cold boot, no savestate (4 boots: 3 on Moa Therma, one with the stub off, one with `Suspend`/`Compatible Savestate Mode` on) | clean: opaque teal tower, pale translucent grandstand glass |
| savestate restore (`hd-timetrial-moa-therma-...`), then `Restart Race` (this session, twice) | green and lilac blocks over the glass, as on the compare page |
| savestate restore, no `Restart Race` | the same blocks |

Green-excess standard deviation (G minus the mean of R and B) over the upper-left stand band `(0,60)-(700,300)` of the same frame at the same race tick: **22.4 restored, 12.9 cold**;
over the grandstand's ground-floor glass `(0,270)-(640,360)`: **28.2 restored, 12.7 cold**. Tech de Ra's stand glass (stored restore frame against a cold one, both Far view): the stored one is olive
blocks, the cold one a dark amber crowd seen through glass. Anulpha Pass shows no visible difference (its glass is small; one cold boot).
The crops were read by eye next to the numbers; recapture with the script above.

**The two variables.**
1. **Savestate restore against a normal start: it is the restore** (confidence 90 for the cause, seen on 4 cold boots and 3 restores of Moa Therma, once each on Tech de Ra and Anulpha Pass).
   Restart Race does not clear it, so the bad data lives in something a restart does not rebuild. The mechanism, "a GPU-side render target (the glass's reflection source) that the savestate
   does not carry", is a **hypothesis (confidence 55)**: no VRAM was read.
2. **Xvfb against the real GPU: not a factor** (confidence 90). RPCS3's log under our Xvfb reads `Setting the default renderer to Vulkan. Default GPU: 'AMD Radeon RX 7800 XT (RADV NAVI32)'`, the card the
   maintainer's session uses; `vulkaninfo` lists llvmpipe as a third device, and RPCS3 did not pick it. The cold boot on that Xvfb is clean, so the headless display does not corrupt it.
   The software-device arm of the brief therefore did not apply.

**The settings confound is ruled out.** The `Used configuration:` dumps of a cold run and a restore run (330 lines each, Video section included) differ only in
`Suspend Emulation Savestate Mode` and `Compatible Savestate Mode`, and a cold boot with both on is clean too.

**What the clean frame says about ours.** Moa Therma's grandstand glass in the original is pale and translucent (sky and surroundings reflected, the crowd and the floor behind it visible); ours draws it
nearly black, so the band is still the largest difference on that pair (grey difference over the ground-floor glass 67.9 cold against 73.1 restored: the garbage was not most of it). The tower glass is
opaque teal in both. The pale tone is `dc_windows_a`'s `paraboloidReflectionTex` term (`rcsmaterial.md`, `hd-stand-glass`; weight 0.8, program read); which map that unit holds for a scenery draw is still **open**. Tech de Ra's stand glass, read on the clean frame,
is **warm and dark** where ours carries a **blue sheen** that the original does not; ours is the one with an extra term there (found 2026-10-21, `hd-stand-glass`: the opaque `lambert_spec_mult` panels behind the glass drawn without their `0x6d0178af` tint, `rcsmaterial.md`). Tech de Ra's floor wedge (`rcsmaterial.md`, "Open", (a)) reads the same on restored and cold frames (grey with lilac), so that finding stands.

**Same pair, whole frame, ours rendered at each frame's own camera** (grey difference over the frame, restored against cold): Moa Therma 25.7 against 24.5; Tech de Ra 30.3 cold (33.7 for the stored restored pair, a different ours build); Anulpha Pass 24.6 cold (25.0 stored).
The whole-frame score barely moves: the garbage covers a few percent of the frame. It matters for judging the glass, not for the score.

**Open.** (1) Every current `theirs.png` shows RPCS3's `Press and hold the START button to resume` banner in the top-left corner (restore path and cold path alike, this session): it appears while the GDB stub holds the game for a capture
and is gone once resumed. It sits over the lap-counter HUD, not over glass. The compare-page frames stored before 2026-10-21 do not carry it; what changed was not found (`rerender-all` owns the capture scripts). (2) A one-frame mask or a crop before the compare is the cheap
remedy. (3) The patch for `rpcs3-hd-pair.py`: its `set_window` resizes RPCS3's window to 1920x1080 without moving it, and RPCS3 opens it off-origin, so on a 2000 px Xvfb the window runs off the right edge and the frame trims to 1760x1080
(`size` check refuses). Add `xdotool windowmove <id> 0 0` after `windowsize`, or give the Xvfb 2200 px (`OAG_RPCS3_GEOMETRY=2200x1300x24`) and move the window; `rpcs3-hd-cold-pair.sh` does the move itself.
(4) `compare-hd-batch.sh` and `rpcs3-hd-variant.sh` restore a savestate per circuit; a cold-boot batch is `rpcs3-hd-cold-pair.sh` per circuit (indices on Track Select: Vineta K 0, Anulpha Pass 1, Moa Therma 2, Chenghou 3, Ubermall 6, Talon's 8, Tech de Ra 11; read `Loading World` off `TTY.log`, a dropped press picks the neighbour).

**Cold-pair knobs and indices (2026-10-27, `hd-cold-pair-remake`).** `rpcs3-hd-cold-pair.sh` reads `OAG_HD_TEAM` (ours' `--team`, default `harimau`), and Ship Select is stepped to that hull ("Picking the hull on Ship Select"); it no longer takes a row or column count. On the profile of that date the `down` hull was **locked** (Harimau and Assegai both: the third hex of the team's column showed a padlock) and the Harimau hull picked there matched the stored pairs' crop by eye, but Assegai's did not (the stored Assegai pair is the black `c1` hull, the unlocked one is the narrow blue classic). Track Select indices used for 13 cold pairs, every `--track` checked against `pair.json`: Vineta K 0, Anulpha Pass 1, Moa Therma 2 (`03_Track`), Chenghou 3, Metropia 4 (`02_Track`), Sebenco Climb 5, Ubermall 6, Sol 2 7, Talon's 8, Amphiseum 9, **Modesto Heights 10**, Tech de Ra 11 (the table above, confidence 90). A cold boot to a pair takes 170-220 s; about one boot in six drops a press (retry). The world-clock offset read per capture ran 31.4 to 40.5 s on these 13 boots (Tech de Ra 31.4, Sebenco 35.0, Modesto 40.1).

**Omega: not checkable** (no PS4 capture path); the original-frame artifact is RPCS3's, specific to HD's capture here. 2048 on Vita3K was not tried.

## Picking the hull on Ship Select (2026-11-26, `pair-tooling-fixes`)

**A press count is not a hull.** Which row the screen opens on and which rows are locked differ between saves, so
`emu-hd-glass-boot.sh <lane> <circuit> <hull> <name>` runs `rpcs3-hd-ship-step.py select --hull <hull>`, which presses
and reads until the selected hull is the pair's `--team` (`hd_ship_step.step_to_hull`), then refuses a hull `cross` does not
accept. The read is the one the craft array uses: the selected `PI_TeamModel` is `screen+0x194`, and its `+0x1b4` points at
the hull directory (`Data\Ships\Feisar_c1`, `Data\Ships\Harimau`); a craft holds the same model at `ship+0x6298`.
Confidence 90 (one boot walked by hand plus one end-to-end boot, whose loaded player craft read `Harimau` out of the craft array
after `select` landed on it).

Read on one save (RPCS3 0.0.43-20574, HD Fury EU, Racebox Time Trial):

- Each team column is a list of 7 rows that **clamps** at both ends. Feisar's, top to bottom: `Feisar_c1`, `Feisar_n1`,
  `Feisar_c1`, `Feisar`, `Feisar`, `Feisar`, `Feisar`. The screen opened on the third (`_c1`, the Fury hull), the fourth
  is the standard hull, and the others show a padlock.
- **A locked row names the same directory as an unlocked one**, so a name match alone does not prove the hull is
  selectable. A padlock row has no CONFIRM prompt and `cross` leaves the screen on Team Selection, which the boot checks.
  The stepper stops at the first match on its way out from the opening row, which reaches the unlocked one first.
- **The team list wraps**: the walk reached Assegai from Harimau with `right` alone.
- Not read: whether a saved selection can open the screen below the unlocked rows. If it does, the boot refuses.

## Tech de Ra's glass road is iridescent in the original too (2026-10-21, `hd-rainbow-glass`)

**The "original draws the road light grey" reading was the savestate artifact, not the material (confidence 90).** The 13 stored
HD pairs show Tech de Ra's glass road grey with a white grid; a cold-booted original (`scripts/rpcs3-hd-cold-pair.sh`, circuit index 11,
an unlocked team because a fresh private RPCS3 config has Harimau locked) shows the same road **lilac and blue with a pink band and a
faint rainbow sweep**, the white grid and the hex insets laid over it. Ours (`etched_glass_tech`, the facing-ramp combine in
`mesh/shaders/shade.wesl`) paints the same lilac and blue on the same road, with a stronger yellow-green band at the far end and a
rainbow wedge that the original draws more muted. So the claim "our rainbow is wrong" is **false** as stated: the sheen is authored.

What was read, so nobody retries the obvious fix:

- The fragment program (`ps3-microcode.py fp-file etched_glass_tech.rcsmaterial 7`) samples the ramp at `-R2.w` with
  `R2.w = DP3(-R1, N)`; its vertex program writes `TC0..2.w = c[209] - position` (`c[209]` is `eyePositionWorldSpace`), so `R1` points
  **at the eye** and the coordinate is `+dot(V, N)`, which is what `shade.wesl` already computes. Raw vertex normals on the road are
  `+y` (towards the camera), facing 0.13 to 0.74 near the Tech de Ra grid.
- Flipping the coordinate to `-facing` (wraps to the ramp's black half) makes the road grey: whole-frame grey difference against
  the stored restored frame improved 32.63 to 32.13, and the road crop against the **cold** frame read RMSE 41.5 to 36.4 (near)
  and 53.4 to 45.3 (far) - but the picture is then wrong (no lilac, no pink), RMSE rewards the flatter colour. It was reverted. A grey road
  is a worse likeness, not a better one.
- `dc_iridescent_gradient.gtf` is 512x16: cyan, yellow-green (u 0.09), purple (0.15), blue (0.25), olive (0.34), then fading to black
  by u 0.72; the road's facing spans about 0.13 to 0.3 there, hence the green-purple-blue sweep.

**Open.** Ours' sweep is wider and more saturated than the original's (yellow-green at the far end, a bright rainbow wedge). Candidates not
yet read: the `0x512f8e65` bias and the light term `H7` (lightmap on this variant) scale the ramp; the reflection tint
(`paraboloidReflectionTex`, unit 1, still undrawn); fog (`EX2_SAT` of `TC5.y`) at distance. Talon's Junction's far track was not
cold-captured (only the stored, restored frame, which shows lilac with yellow lines, not grey either). Omega and 2048: the shared
`etched_glass` family is read only for the three HD circuits; not checked on the PS4/Vita files.

### What the sweep found (2026-10-21, `hd-glass-sweep`): no single input found; the grid term is the lead, nothing wired

**Claim: "ours draws the sweep wider and more saturated" is true; "one input explains it" is unknown.** Measured against the cold-boot originals. Tech de Ra road box `(600,480)-(1450,640)`, ours before / ours with `c` on slot 449 (item 1) / theirs: mean HSV saturation 0.31 / 0.26 / 0.24, share of pixels over saturation 0.30 0.53 / 0.25 / 0.25, **share clipped (any channel 250 or more) 0.063 / 0.14 / 0.004**, so the `c` result's lower saturation is partly the road going white, not a hue match. Talon's far wedge `(1005,425)-(1165,475)`: saturation 0.30 theirs / 0.37 ours, share over 0.30 0.46 / 0.76; the original there is a flat pale blue-grey, ours draws a rainbow wedge. In both circuits the original is muted at grazing angles, where ours is most saturated.

1. **Found, held back: `glass_sheen::bias` never gave `c` (`0x512f8e65`, 0.26562 x3) to Tech de Ra's road wedge (slot 449, `0x76fac0`) or slots 436 and 463 (confidence 95, read off the shipped record).** Those slots already point at the default glow entry `tint 1, offset 0`, and `bias` skips a slot with an entry, so `light * (ramp + c)` ran with `c = 0` on the slot that draws the road. A patch merging `c` into a copy of the existing entry moves only Tech de Ra (the other 12 HD pairs and the Talon's pack pair read the same at the printed 0.01 mean grey), but whole-frame mean grey 15.87 to 16.28 (+0.41, budget 0.1), and the road gets brighter (mean RGB 0.46 to 0.50 against 0.41, hot centre clipping). Not merged.
2. **The ramp or the grid is off, not just the light.** Ratios, which survive the reference's exposure skew: at the far pixel `(950,520)` theirs has G/R 1.01; ours' `ramp + grid` has G/R 1.29 and `ramp + c` about 1.5, so no light `L >= 0` reaches neutral. (A uniform scaling of the light by 0.25 to 0.5 matched the absolute levels best on the middle pixels, but those are absolute and the reference's exposure is unproven for this pair, so it is not evidence.) The paired vertex block 7 writes `TC1.xyz = TC2.xyz = 0` and `TC0 = pow(v3.xyz, c207) * c208`, as `shade.wesl` computes; Tech de Ra authors sun `(4, 3.47, 2.04)`, constant ambient 1, prelit power 2.5 (Talon's: 2, 0.4, 2), so the older sections' captured constants are Talon's.
3. **The grid is the lead (unresolved).** Ours' road shows none of `glass_etched_tech.gtf`'s outlines and hex insets, which the original shows clearly; the grid is both an additive term and the output alpha. Raw `lightmap` sampled at `in.texcoord` on slot 449 reads nearly uniform white; sampled at `fract(in.texcoord * 0.37)` the grid cells appear, so the binding holds the real texture. `in.texcoord` there is about 27 in both axes and `sheen_dx/dy` give a footprint of levels 5 to 7 (the readout clips near 8) on the road, so the grid is sampled at its blurred mean. Why a UV derivative that large (a UV discontinuity, the 1-v flip, or what the original does differently) is not established; the earlier routing of this to `hd-lod-bias`'s -1.5 bias is withdrawn, a bias of 1.5 levels cannot restore shapes this size. Check this before the light.
4. **Ruled out:** the sign (flipping to `-V.N` greys the road and drops the near lilac even with `c`); a forced coarse ramp mip (the ramp's own level is about 1 from `dpdx(facing)`; level 6 reads like the original on Talon's far wedge only); removing `c`; the grid being a different file (`glass_etched_tech.gtf` is what the model names, `nova_glass_etched_tech_alpha.gtf` is named by no model).
5. **Untested:** `paraboloidReflectionTex` (`probe * grid.r`, weight 1, undrawn) and fog (density negligible at these depths by the authored `0.001`, not checked on Tech de Ra's own value).

Cross-title: the glass family is not in 2048 or Omega (checked, differs, `omega-status.md`); Modesto's and Amphiseum's sheen slots were not checked against the skip rule.

### The grid's coordinate is right and its mip level is the structure; `c` lands on the road (2026-10-21, `hd-glass-fable`)

**Claim: "ours draws the sweep wider and more saturated than the original" is true; the saturation's cause is found and fixed; the structure's
cause is found and its fix is the held LOD-bias rule; the far band's hue is not fully closed.** Measured against the stored cold-boot originals
(the old scale-150 profile; the brief says to judge hue, saturation and structure, not raw brightness).

1. **The grid is sampled at the program's own coordinate; the earlier "`in.texcoord` about 27" reading is withdrawn (confidence 95).** Tech de
   Ra's lit block (vertex block 7, `vp-file` of `tech_de_ra/materials/etched_glass_tech.rcsmaterial`) writes `MOV o[TC5].zw, v[2].xxxy`, the raw
   `Uv1`, and the fragment block samples the grid at `f[TC5].zw`; ours feeds the same `Uv1` (`hd_glass_vertex_dump`: the start-grid chunk, draw
   1888, spans `u -0.88..3.47` over 172 world units and `v 0..2` across the road's 42, so about two tiles across the width, and a debug render of
   `fract(in.texcoord)` on the road shows 0 to 3 wraps across 800 px). With the grid taken at mip 0 the hex insets and the panel outlines land where the
   original's are (the near band's crop matches cell for cell). What differs is the **mip level**: `u` runs along the road, so under perspective the
   derivative footprint on the road is level 3 to 6 (a binary `dpdx` map: 57 % of the road box over level 2, 19 % over level 4), and at those levels
   the 1024x512 texture's 16-texel cells and 2-texel lines are gone. High-pass energy of the mid band (`(650,540)-(1400,600)`, Laplacian of the 0.7-blurred
   grey): original 0.0345, ours at bias 0 0.0214, at `-1.5` 0.0278, at `-3` 0.0400, at mip 0 0.0462, so the original sits 2 to 2.5 levels finer than
   our derivative level. That is the game's requested `-1.5` (`0x02063e80`, "The LOD bias, wired and held") plus the stored frame's `Resolution
   Scale 150` supersampling (log2 1.5 = 0.58 levels); RPCS3 reported `Anisotropic Filter Override: 0` and `Texture LOD Bias Addend: 0` in the profile's
   runs, and the texture control word `0x80078000` is min LOD 0, max LOD 15, anisotropy 0, so nothing else sharpens it. **Nothing is wired for this
   here**: the sheen's grid tap already goes through `material_sample` (the lightmapped variant's `textureSampleGrad` scales by `exp2(material_lod_bias)`),
   so the held rule in `crates/hd/src/effects.rs` is the fix, to be re-judged against the scale-100 originals as that section already plans; a
   glass-only bias would be a chosen number.
2. **Fixed: `c` was never on Tech de Ra's road because `emissive` claimed the sheen slot (confidence 95).** `Program::accumulates(1)` is true of block
   #7 (its unit 1 is the reflection probe, added as `probe * grid.r` inside the sheen's own combine), so `emissive` wrote the `tint 1, offset 0` entry
   the sweep found on slots 436, 449 and 463, and `glass_sheen::bias` left them alone. `emissive` now skips `FACING_RAMP_SHEEN` slots; `bias` writes the
   material's own `0x512f8e65` (0.26562 on `etched_glass_tech`, 0.22916 on The Amphiseum's `etched_glass_amph`, **0 on Modesto Heights' `etched_glass`**,
   read off the records with `hd_glass_sheen_census --params`). Test: `hd_track_surface_ground_truth::every_glass_sheen_slot_carries_its_c_and_reflection_weight` (the four
   circuits, `ADD_SECOND` clear on every sheen slot). The sheen path ignores the glow add (it replaces `shaded` whole), so nothing else moves.
   Measured, Tech de Ra road box `(600,480)-(1450,640)`, before / after / original: mean HSV saturation 0.310 / **0.259** / 0.241, share over 0.30
   0.529 / **0.250** / 0.254, far pixel `(950,520)` G/R 1.24 / **1.02** / 1.01 and B/G 0.58 / 0.86 / 0.92, mid `(950,600)` G/R 0.81 / 0.85 / 0.88,
   hue histogram (8 bins) `[.07 .13 .05 .11 .25 .19 .13 .07]` against the original's `[.04 .15 .06 .09 .25 .16 .20 .04]`. Talon's far wedge
   `(1005,425)-(1165,475)`: saturation 0.369 / **0.315** / 0.296, share over 0.30 0.755 / **0.509** / 0.463 (its slots had carried the entry too).
   **Brightness**: clipped share (any channel 250 or more) 0.063 / 0.140 / 0.004, road mean RGB 0.458 / 0.497 / 0.406, and the pair's whole-frame mean
   grey difference 15.87 to **16.28 (+0.41)**; the other 12 time trials and the Talon's race pair are unchanged at the printed 0.01. The grey rise is
   the one the sweep held the same change for. It is reported, not hidden: `c` is the material's own constant, the hue and saturation acceptance passes
   with it, and the excess brightness has the separate cause below.
3. **The residual is the ramp's coordinate on the mid and far road, not the light and not the probe.** Ours' light term on the road reads `L` 1.3 to
   2.4 per channel (debug render; sun `(4, 3.47, 2.04)` at `N.L` 0.53 times the vertex sun mask 0.749, prelit `4 * colour^2.5`), the background seen
   through the glass is dark (sheen drawn black: 0.004 to 0.04 linear), and the reflection probe layer is dark too (the per-craft blended reflection map
   at `env_probe_uv(reflect(-V, N))` reads 0.01 to 0.03 linear on the road, times the glass's own tint `{1, 1, 1, 0}`; note the live draw binds a
   512x256 render target there, `tex 04065380` of draw 354, not the baked map). Solving the original's displayed pixel for the ramp texel it implies
   (`ramp = (2 * own - L * c - grid) / (L + 1)`, `own = (displayed - background) / grid.r`): mid band `(0.20, 0.17, 0.00)`, the ramp's olive at
   `u 0.36` (error 0.04); near band `(0.04, 0.01, 0.07)`, its dark purple at `u 0.41..0.52` (error 0.10); ours samples `u 0.10..0.12` (yellow-green,
   sum 1.2) and `0.15..0.20` (purple) there. So the original reads the ramp about 0.25 further along, or 2.5 to 3.6 times further, on this road; with
   the block's own coordinate (`-R2.w = V.N`, `V = c[209] - position` normalised, `N = normalize(f[TC3])`, read again instruction by instruction) that
   means either `c[209]` (`eyePositionWorldSpace`, register 465) or the road's normal is not what ours feeds. The ramp decoded (`dc_iridescent_gradient.gtf`,
   DXT1 512x16, every row identical): cyan 0 to 0.05, green 0.05 to 0.1, yellow 0.1 to 0.13, purple 0.15 to 0.18, blue 0.2 to 0.25, olive 0.3 to 0.4,
   dark from 0.42, black from 0.72.

**Next address**: dump draw 354's vertex constants at the cold pair's tick (`hd-draw-dump.py` with the ring on, the slot of `0x3466fc0e`) and compare
`c[209]` with the view matrix's eye; the earlier dump's ring missed it. If they agree, read the chunk's packed normal against ours. The far band's
`a` is too small for the solve above to hold there (grid.r 0.31 at `(950,520)`), so it is judged on the mid and near bands.

**Cross-title**: the `etched_glass` family is in neither 2048 nor Omega (checked, differs, `omega-status.md`); Modesto Heights and The Amphiseum are
covered by the test above.

## Patching a call out with RPCS3's `patch.yml` (2026-10-22, `hd-hull-shake`)

RPCS3 applies a `patch.yml` entry when it loads the executable, before the PPU interpreter or the
LLVM recompiler sees the code, so one patch holds for both decoders.

The worked example is `scripts/rpcs3-hd-no-hull-shake.py`, which turns HD's `bl HullShake_Apply`
(`0x000ebc84`) into a `nop` for still comparisons:
- **Hash:** the entry is keyed by HD's PPU executable hash, `PPU-b1c6a86617b246b2df74dbe90f8400cd3809d4dc`.
  RPCS3 logs it as `PPU executable hash:` at every boot of BCES00664.
- **Enabling:** the entry is switched on in `patch_config.yml`, which sits at the config root on
  Linux.
- **Check:** `RPCS3.log` shows `PAT: Applied patch (hash=..., description=...) (<- 1)`, where `1` is
  the number of sites written.
- **Lane only:** the lane's `patches` directory is a symlink to the maintainer's (`emu-env.sh`). The
  script replaces it with a private copy first and refuses `~/.config/rpcs3` itself.

A GDB write is not the route. The stub serves one session per launch and the pair script needs
it, and code pages may answer `E03`.

## See also

- [rpcs3-debugger.md](rpcs3-debugger.md) - the stub, and the traps around it.
- [rcsmaterial.md](../formats/rcsmaterial.md) - what the shader tables hold.
- [methodology.md](methodology.md) - observe, hypothesise, verify, document.

### Trap: copying another member's RPCS3 config (2026-10-07)

A scratch `xdg/config/rpcs3` copied from another lane carries that lane's
`input_configs/global/oag.yml` `Device: OAG Pad <lane>` and its `GDB Server`
port. With a different `OAG_RPCS3_PAD_NAME` every press is silently dropped
(the walk stalls at Main Menu or wanders into "Manual Part 1"); fix the device
name and the port in your copy before the first boot.

### Trap: the shared profile flies the Far camera (2026-10-12, `hd-leach-2`)

The `dev_hdd0` every member's private tree copies (`scripts/emu-env.sh`) holds HD's
autosave `savedata/BCES00664-AUTO-/DATA.BIN`, and it carries `CameraP1 = OPT_FAR`
(`strings` finds `CameraP1`, `OPT_FAR`). HD's own default is `OPT_CLOSE`
(`additional_definition.xml` in DATA06), as ours is. So **an HD frame from that profile is
the Far chase view** (the value was read on 2026-10-12; what the file held earlier was not
read, though the 2026-10-07 bomb match already pinned the Far rig): render ours with `--camera-view far` to pair with it. Measured at
rest: the eye at (0, 3.0, -11.5) in the body frame against Feisar's Far (0, 3.0, -11.25)
at the 0.75 scale, see
[leach-beam-strips.md](../ghidra/functions/ps3-hdfury-eu/leach-beam-strips.md), "hd-leach-2".
In-race SELECT does not cycle the view.

**Settled 2026-10-21:** HD's default on an empty profile is Close, measured on two clean boots with the autosave deleted first (`ps3-hdfury-eu/camera.md`, "The default view is `OPT_CLOSE`"). Delete `savedata/BCES00664-AUTO-` from your private tree before a boot to get the default view; keep it only when you want the Far pairs.

**Solving a dumped frame's camera.** `c[256..259]` of a draw are its view-projection with
the clip rows as columns (`M[i][j] = c[256+j][i]`); the eye solves `M[0].p = M[1].p =
M[3].p = 0`, forward is `M[3].xyz` normalised, up `M[1].xyz` normalised, and the vertical
fov `2 atan(|M[3].xyz| / |M[1].xyz|)`. A dump retried after an incomplete frame mixes
frames: take the matrix of the draw you read (the leach draw's own `c[467]` is its eye),
and read poses in the same pause, after the dump.

## An absorbed hit on a shielded craft, with no rival (2026-11-27, `hd-shield-flash`)

Raise the shield (pickup state 5, TRIANGLE), then write a positive float to the
player's pickup slot `+0x120` while the target is paused and step one game
frame: the game's own damage drain answers with `ShipShield_Hit` and zeroes the
word (`ps3-hdfury-eu/shield.md`, "The hit flash, live"). The same word is what a
weapon hit posts. `scripts/rpcs3-hd-shield.py flash` does it.

Traps from that run:

- **A resting craft gives `pick_camera` nothing** (no frame-unique load); take
  `rpcs3-hd-blast-film.py`'s `held_camera` fallback.
- **A START RACE tap that lands after GO thrusts the craft** (one boot of five
  sat 12 units forward). Compare the pose before pairing frames across boots.
- **`serve` needs `OAG_COMPARE_PLATFORM=hd-fury`** or it runs the copied stock
  `Resolution Scale` (150 here, about 1 FPS under load against 21 at 100).
- A `serve` started within a few seconds of a `stop` can fail with
  `Connection refused`: RPCS3 logs `GDB: Failed to bind socket`. Wait a minute.

## Ride height through the flyby, the grid and a straight (2026-10-08, `hd-ride-height`)

`scripts/rpcs3-height.py` samples the player's body, craft entry and ship through `/proc/<pid>/mem`
**before** the cross tap (the fly-over), after the countdown and down a held-throttle straight;
the craft's own ground distance is `entry+0x260`. Results: [hd-ride-height.md](../physics/hd-ride-height.md).
It guards the walk's last cross press (a press on the `START RACE` prompt skips the flyby) and exits
when the first reading says the craft is already at hover height. `rpcs3-drive.py stop` is `pkill -x`:
not used.

`rpcs3-height.py --count-secs N` (2026-10-08, `hd-flyby-hover`) samples the countdown instead of
sleeping through it: phase `count`, each row with `since_tap`, a frame every `--count-shot-every`
samples. Each sample reads the screen name, which costs about 1.3 s with a frame and 0.1 s without;
align on the craft's own clock (`entry+0x348`, game seconds since the grid state ended) rather than the
wall time, and read the entry state `+0x2f8` for the flip. It needs `uv run --with evdev`.

## Racing a chosen race type, and finding which texture a draw binds (2026-10-08, `hd-gantry`)

`rpcs3-drive.py countdown` and `place` take `--nav SCREEN=BUTTONS`. The Racebox `RACE TYPE` row sits on the
`Single Player` screen and `right` steps it: Single Race, Time Trial, Speed Lap, Eliminator, Zone, Zone Battle,
Detonator. **The first `right` was swallowed on this machine**, so Zone took five (`--nav "Main Menu=right" --nav
"Single Player=right,right,right,right,right,cross"`), Zone Battle six, Detonator seven; read the result
off `TTY.log`'s `BackendRoot has g_GameState.GetMode()==N` (Zone 6, Zone Battle 13, Detonator 14, Eliminator 8) rather than
counting. Naming a bound texture needs more than the first 64 bytes: a flat first DXT block matches several
files, so compare the head and the samples at `+0x400`, `+0x1000`, `+0x4000`, `+0x10000`. The main surface word `0x3148` is A8R8G8B8 with 2x MSAA, not fp16.

## Zone Battle: the walk, the buttons and what a race shows (2026-12-21, `zone-battle-capture`)

A frame set of the original's Zone Battle (`GetMode()==13`) is in `data/reference/hd-zone-battle/`
(gitignored, `README.md` indexes each frame by race, camera view and world clock). One boot's worth of
races: Talon's Junction, AI Novice, zone target 30, Feisar (hull variant unread) on an empty savedata,
1920x1080 at scale 100. Nothing here was read from the executable. **Every in-race number is one boot**;
where "2" is given it is two sightings inside it.

`GetMode()==13` was read on two boots (the first boot's `TTY.log` line was lost when the next `serve`
truncated it); the second boot's prints once, and its races 2 and 3 came from `RACE AGAIN`.

**The walk.** `serve`, then `press` one button at a time, 4 s apart: from Main Menu `right cross`
(`Single Player`), then `right` five times to `ZONE BATTLE`, `cross`, `right` eight times on `Track
Creation` (Talon's Junction, confirmed by `TTY.log`'s track-load line), `cross`, `cross`. **Qualified
2026-12-21**: the "Zone Battle six" above did not hold here. On the first boot six landed on Detonator
and one `left` stepped back to Zone Battle; on the second, five landed on it directly (no press swallowed). The row is offered on an empty savedata: no unlock. `WEAPONS` reads OFF
and `SPEED CLASS` NONE for this type; `ZONE TARGET` is a row (30 by default).

**Window size trap.** A copied `GuiConfigs/CurrentSettings.ini` carries `[GSFrame] geometry`, and the
grab then comes out at that size (1668x938 here, not 1920x1080). Set it to `@Rect(0 0 1920 1080)` and
`OAG_RPCS3_GEOMETRY=1920x1080x24`.

**Getting round the track.** Hand driving scraped walls, so the race was flown on the original's own
Autopilot (pickup slot `*(ship+0x5edc)`, bit `0x800` at `+0x200`, timer `+0x158`, as
`scripts/rpcs3-hd-autopilot.py` does), set after GO. Each button test cleared the bit first,
pressed, and set it again; whether the Autopilot blocks those buttons was not tested. **No physics claim is drawn from these runs.**

**The buttons** (default controls):

| Button | Does | Seen | Confidence |
| --- | --- | --- | --- |
| Triangle | BOOST: spends the bar | 2 | 80 |
| Circle | ABSORB: spends the bar | 1 | 70 |
| Square | cycles the camera: default, farther chase, cockpit | several | 80 |

`SELECT` not tried here. R1 and L1 were pressed in the run where BOOST first fired (R1 first, with no
change in the next two grabs, then Triangle), and Triangle alone fired it on the next try.

**What the screen says.** The pre-race card (frame 01), verbatim: "Reach the Zone Target / Zone Pads
build up your Zone Bar / Fire Zone Bar to boost through the indicated number of Zone levels / Boosting
generates a Zone Barrier / Absorb your Zone Bar to activate a shield and regain energy / Whilst shielded
you can pass through Zone Barriers unhindered" (confidence 95 as the game's text, not as verified law).

**What the races showed.**

| Observation | Seen | Confidence |
| --- | --- | --- |
| HUD: energy badge over `ZONE n.n /30`, speed-class name under it, `TARGET ( 30 )` with an 8-racer table (name, zone, place), a bar between `BOOST +x.x` and `ABSORB +x.x` | 3 races | 85 |
| The bar fills from zone pads; full reads BOOST +8.0, ABSORB +100.0 and glows white | 3 races | 75 |
| Passive count: 1.0 to 5.1 over 83.2 s of world clock on the Autopilot with no boost (20.3 s per zone); four rivals 0.9 to 2.4 over 29.7 s (19.8 s per zone) | 2 | 60 |
| BOOST at full bar: zone 3.1 to 11.2 (+7.9 shown) and 13.0 to 21.2 (+8.0 shown); bar empties, white flash, palette changes | 2 | 80 |
| Speed-class names climb with the count: SUB-VENOM, VENOM (2), SUB-FLASH (3), FLASH (5), SUB-RAPIER, RAPIER, SUB-PHANTOM, PHANTOM (bracketed: first reading seen, not the threshold) | 1 | 60 |
| Track palette changes with the class (teal, green, then navy and orange) | 1 | 70 |
| ABSORB at BOOST +6.4 / ABSORB +89.4: energy 57 (read at world clock 596.7, 12 s before; the badge is faded in frame 10) to 100, bar empty, hex shield on the craft, green countdown from at least 4.1 at about 1 per second | 1 | 70 |
| Death: zone minus 5.0 (7.6 to 2.6, 23.4 to 18.4), energy badge reads 0 | 2 | 75 |
| A barrier, a honeycomb hex panel with electric arcs standing on the track (frames 13 to 15) | 3 sightings, 2 races | 70 |
| Race end: `Race End Photo`, `FINAL STANDINGS` with `ZONE` and `PERFECT` columns and loyalty (530 and 310 for 8th), then `RACE AGAIN / RETURN TO MENUS / VIEW RESULTS AGAIN` | 2 races | 85 |
| Winner's zone at the end: 30.0 in race 1, **29.0 in race 2** with the target at 30 | 1 each | 65 |
| `PERFECT LAP!` popup (frame 14) | 1 | 80 |

**Open.** In race 1 the player's count fell from 0.9 to 0.5 between clocks 111.4 and 141.1 with the energy
badge going 44 to 91, an unfilmed loss (a death clamped at zero is one reading, unverified). In race 3 the
badge read 50 at clock 874.6 and 9 at 880.5 with a barrier in view; contact is one candidate, unread; a
0.3 s film through a barrier pass would settle it. Who dropped each barrier, whether a boost causes it and what contact does are unread: the
sightings are an object, not a law. Why race 2 ended with the winner at 29.0 is unread, so "first to the
target" is not established. No frame carries a craft pose, so a same-track-position pair needs one
(`find_player`, body `+0x200`).

**Read 2026-12-21** (`zone-battle-rules-re`): every rule above now has a reader, and the
numbers in this table are explained there (passive 0.1 per 2 s, boost `frac^2 * 8`, death 5.0
floored at 0, barrier 40 energy, and the 29.0 as the live target counting down after 240 s):
[zone-battle-rules.md](../ghidra/functions/ps3-hdfury-eu/zone-battle-rules.md).

### A second look, with the state read from memory (2026-12-21, `zone-battle-capture-2`)

Three cold boots, five Zone Battle races (boot A one race, frozen by an emulator hang at race time
233 s; boot B two races and boot C two, the second of each through `RACE AGAIN`). Talon's Junction, AI Novice, target 30,
Feisar (concept livery on Ship Select), 1920x1080 at scale 100. The HUD frames carry the labels; the
numbers are read live through `serve`'s `/proc/<pid>/mem` at about 10 Hz (50 Hz around a press).
Frames, movies, `clock.json` sidecars and the three telemetry CSVs are in
`data/reference/hd-zone-battle/` (files 24 to 42, `telemetry-boot-*.csv`; gitignored).

**Reading the state** (no breakpoint, no Ghidra): `rm = *(*0x008a6814)` (its first word is
`SPNitro`'s vtable `0x00862af0`); `S = rm + 0x2dd8`; the tuning block `S + 0x154` read back
`DuelStats.xml`'s values (3500, 0.1, 8, 20, 8, 40, 1020) on both boots; live target u16
`*0x008a6e90 + 0xee`; per racer `i = ship+0x6284`: zone `S+0xd4+i*0xc`, bar `S+0x54+i*4`; energy
`ship+0x5fa0`; race time `S+0x8`; barriers in the `LightBarrierManager` (found as the pointer at
`WeaponManager+0x14`: 16 entry pointers at `+0x64`, count `+0xa4`; entry position `+0xb0`, owner
`+0x4c`, age `+0xc8`). The player's bar loss on a hit (below) shows the `0x009389b4` gate open in a race (the word read
non-zero on the grid).

The falsifying result for each claim was written down before the first boot. Laps were flown on the
original's Autopilot; **only the slow is a speed claim, and it is read on held throttle with the
Autopilot off** (boot C: the craft is written 40 units behind a live barrier and driven into it).

| Claim | Law | Read | Verdict | Conf. |
| --- | --- | --- | --- | ---: |
| Absorb | energy `+frac * max`, shield `ShieldTime` 5 s, bar empty | bar 650 (18.57 %): energy 62.85 to 81.42 (+18.571), bar 0; HUD shield timer 4.6, 3.4, 2.2, 1.1, 0.3, expiring 5.0 s after the press; no wall damage until then (frames 29 to 34) | **confirmed**, seen once | 90 |
| Partial boost | `zone += frac^2 * 8` | bar 1525: +1.519 (`(1525/3500)^2*8` = 1.519); bar 1850: +2.235 (2.235). A third spend (boot A, +3.089) is not counted: the frame before it reads BOOST +2.2 (bar 1850), so the 325 pad it needs was never read | **confirmed**, twice | 94 |
| Fresh barrier | at the craft, spawn-in 0.5 s | the player's barrier sits 5.15 to 5.21 units **behind** the craft (along its forward) and **follows it** while its age is under 0.5 s, then stays (two drops, one per boot). It is an offset, not a sample lag: it held while speed rose from 178 to 208. Single odd readings (8, 1.1) are the two reads landing on different ticks | **confirmed** that it drops at the craft; offset and follow are new | 90 |
| Barrier hit, rule values | energy -40, bar `-min(bar, 1020)`, zone -0 | every unshielded hit (both boots A and B, and boot C): energy -40.00, bar -1020 or emptied, zone unchanged; film 35: badge 41 to 1, BOOST +8.0 / ABSORB +100.0 to +4.0 / +70.9, white flash, two panels ahead | **confirmed** | 94 |
| Barrier hit, slow | `slowdown_time` 1.0 s | three held-throttle hits, no wall step in the 1.6 s after: speed 174 to 90, 168 to 90 and 133 to 78 units/s, minimum at +1.02, +0.98 and +1.01 s, then recovers (film 42, telemetry `boot-c`) | **confirmed**, one boot | 90 |
| Shielded pass | the barrier stays, no penalty | not seen | **unseen** | - |
| Count-down | from `target * 8` = 240 s, the live target drops 1 every 5.0 s | `S+0xc` = 240.0; 30 to 29, 28, 27, 26 in both boot-B races; first step 4.99 and 5.09 s after race time 240 (game clock, start taken as `clock - S+0x14`); later steps wrap the 5.0 s timer to within 0.14 s; HUD board and the `/N` turn red (frames 36 to 39) | **confirmed** | 94 |
| Win | first racer at or over the **live** target ends the race | both boot-B races ended at target 26, winners on 26.9 and 26.0 (frames 40, 41). The perfect-zone tie-break and craft-array order were **not** exercised (the two 26.9 racers differ below the shown tenth and crossed on one step) | **confirmed** end condition only | 90 |
| Death | zone -5 floored at 0, bar empty, energy to 100 | 9.827 to 4.827 and 4.64 to 0.0; bar 0; energy back to 100 about 3 s later | **confirmed** | 94 |

**Also read.** `S+0x8` stops at 240.000 once the count-down starts; `S+0x14` (the step timer) is what
advances after that. A consumed barrier stays in the pool for about 1 s before its slot is freed.
AI-dropped barriers hit the player (owners 4 and others, player index 7), and the player's own
barrier left the pool with no cost to the player, so something else consumed or retired it.

**The 29.0 of the first capture** fits the law: a winner reads 29.0 when it reaches the target
between 245 s and 250 s of racing. That race's GO clock is not recoverable from its frames, so that
one race stays unpinned (85); the mechanism is confirmed above.

**Traps.** The first boot on a fresh `XDG_CACHE_HOME` spends over 4 minutes compiling PPU modules
and `serve`'s default boot limit is 240 s: pass `--timeout 540`. A `grab_with_clock` loop is about
0.6 to 1 s per frame on a loaded box, so films were recorded with `ffmpeg -f x11grab` and stamped by
`record_clock` (one clock for the start of the movie). Two processes writing one frame name leave
PNGs that fail their CRC: check before indexing them (six grabs of one race were discarded).

### A third look: the gantry boards and a shielded pass (2026-12-21, `zone-battle-capture-3`)

Talon's Junction, `hd-fury` profile (1920x1080, scale 100, `Write Color Buffers` on: `rpcs3-used-config.txt` beside the frames), private
empty savedata; Zone Battle with AI Novice (Zone has no AI), the player flew a `Feisar_n1`. PNGs 43 to 61 are cut from yuv420p x264 films
(timing and shape, not colour); frame 62 is a lossless `grab_with_clock` still, taken with the HUD patch below.
Frames 43 to 62, films, `clock.json` sidecars and four pass CSVs are in `data/reference/hd-zone-battle/`.
Falsifiers were written before the first boot.

**Shielded pass.** The bar is written to 2000, energy to 80, Circle absorbs (energy 100, bar 0, slot `+0x200` shield bit `0x10`), the two
values are written again, and the craft is placed 40 units behind a live AI barrier (owner 0, not the player's index 7) at 150 units/s
with cross held (slot `+0x200` read `0x10` or `0x0` on every sample, never `0x800`, so the Autopilot was off). Read through the pool at `*(*(S+0x3e4)+0x14)` (`S` as above) without pausing.

| Run | Closest sample | Energy | Bar | Zone | Barrier flags `+0x40` |
| --- | ---: | --- | --- | --- | --- |
| shielded 1 / 2 | 0.44 / 1.43 units | 80 to 80 | 2000 to 2000 | only the passive count | `0x9` on every sample, entry stays |
| unshielded 1 / 2 | 3.20 / 1.44 units | 80 to 40 | 2000 to 980 | only the passive count | `0x9` to `0x89`, entry leaves the pool |

**Verdict: the barrier stays and no energy, bar or zone is charged (seen on one boot: two passes, two controls, confidence 90).** The flag
`0x20` the disassembly reads on a shielded pass was not seen; why is unread.
Slot `+0x21c` read 5.0 on every sample while the HUD timer counted down (4.6, 4.4, 4.1), so it is not the countdown.
Speed: the unshielded runs fall to 83 and, later, 80 units/s (the 1.0 s slow); shielded run 2 decays smoothly from 139 to 126 over the
second after contact, so **no slow is seen on one clean run** (confidence 75). Shielded run 1 has a sharp dip 0.9 s after contact with
energy unchanged, cause unread.

**Gantry boards.** Method: a 30 fps x11grab film, a 12 Hz poll of the race phase (`manager+0x1970`, 1 countdown, 2 racing) and the frame
clock (`*0x00936fd4+0xc4`, seconds of game time, which runs as slow as 0.4x wall time here), and the craft's pose held on the grid after
GO (Zone and Zone Battle craft drive themselves). The countdown reads 3.00 game s in every take. The HUD's own Zone widget draws over the
board after GO, so the clean takes stub `Hud_PrepareDraw` (`0x00084e08`: `li r3,0; blr`) with a lane `patch.yml`, as in
"Patching a call out". The release is the first HUD frame in the HUD takes.

| Reading | Zone (mode 6) | Zone Battle (mode 13) | Confidence |
| --- | --- | --- | ---: |
| First board piece, ticks before release | **178** (one HUD-anchored take; a second, anchored on the poll, gives 182 to 194) | **139 to 145** (two HUD-anchored takes, one poll-anchored: 139) | 75 / 85 |
| Board whole | 0 to 16 ticks before release | chevrons and side triangles animate through the countdown | 70 |
| After GO | **the loop icon is held, no fade**, watched 20 game s; side triangles recur every 87 +- 2 ticks (film autocorrelation peaks at 44, 87, 131, 174 frames at 1 game s per wall s) | **the chevrons stay**, side triangles keep flashing, watched 14 game s with the craft held | 80 (period 70, one take) |
| Design | loop outline with a ship icon at the top | three chevrons between side triangles, its own board | 95 |

Zone's 210-tick reading (an earlier thread) is **contradicted**; the measured onset is the countdown's own length (180).
Both Zone numbers agree with what ours runs (`assembly_ticks` 180, `race_windows` in `crates/hd/src/lib.rs`, the 86-tick pre-lap loop):
**hypothesis, confidence 60, the Zone board runs on the race manager's window like the circuit's board.** Not compared: ours was not
rendered beside these frames, and the loop's brightness is original only.
The loop's pixels read about `(98,148,157)` on a `(0,29,35)` face (frame 62, one still).
Neither board is the circuit's 3-2-1-GO strip, and neither shows digits.

**Traps.** `ZONE TARGET` and `RACE TYPE` survive a quit but not a reboot. The pause menu's cursor wraps: Restart Race is `up up`,
Quit Race is `up`. The mode 6 and 13 pause menus have no
Pilot Assist row, so `session.restart_race()`'s five `down`s land on Quit Race. `grab_with_clock`'s first world-clock read scans memory for about 20 s; a poll thread sharing the serve socket with a
pose-hold loop starves, so keep both light.

## The HD capture profile: 1920x1080 at scale 100, and no native overlays (2026-10-21, `hd-capture-profile`)

**Resolution.** `scripts/compare-environment.toml`'s `hd-fury` is now `Resolution 1920x1080`, `Resolution Scale 100` (it was 1280x720 at 150). The
game's 1080p path draws its scene at a reduced, variable width (1300, 1320 and 1660 of 1920 measured, full 1080 lines) and the exposure readback
(`FunkLayer + 0x25c`) agrees with 1280x720/100 on three circuits within 3.5 percent and exposure 1.0; at 150 it read 9 to 35 percent low and put Anulpha at
exposure 1.22. Numbers and method: `docs/rendering/hd-track-tone.md`, "The capture profile moves to 1920x1080". Reading a scene surface's
size off a frame: the clip registers `0x200` (horizontal, `x | width << 16`) and `0x204` (vertical) in the draw state `scripts/hd-draw-dump.py`
dumps; `scripts/rsx-draw-list.py`'s `SURF` line does not print them. The level behind the width is four bytes at `0x00c81b08` (width `1920 - 20 * level`),
`scripts/hd_scene_width.py <frame.png>` reads the width off a grabbed frame, and clearing the byte at `0x00c81da4` in a loaded race pins 1920
([scene-width-throttle.md](../ghidra/functions/ps3-hdfury-eu/scene-width-throttle.md)).

**Overlays.** RPCS3's `Press and hold the START button to resume` toast fades in a moment after the GDB stub pauses the game and stays until it
resumes (screenshots 0.3, 1.5, 4, 8 and 15 s after the pause: it is there from 1.5 s on); the grey box with a spinner at the bottom left is the PPU/shader
compilation hint. Findings, each on a cold-booted Anulpha Pass in a private config:

| Setting change | Toast while paused |
| --- | --- |
| none | shown |
| `Show PPU compilation hint: false`, `Show shader compilation hint: false` (native interface on) | **still shown** |
| the same two hints plus `Use native user interface: false` | **gone** |

So the toast has no setting of its own: it is a native overlay and goes with `Use native user interface`. The profile carries `native_ui = false` and
`show_hints = false`; `scratch_config` writes them into the private config and the game's custom config. **A run that takes a save state keeps the native
interface on** (the home menu's `SaveState` is a native overlay): `OAG_RPCS3_SUSPEND_STATE=1` exported by the caller, as
`emu-save-state.sh`, `emu-hd-timetrial-state.sh`, `emu-rebuild-states.sh` and `emu-hd-race-walk.sh` do, leaves it on; a restore alone
(`prepare_state_boot` with the variable unset) turns it off. Cold boots (`emu-hd-glass-boot.sh`, `rpcs3-hd-cold-pair.sh`) take it from the profile
through `OAG_COMPARE_PLATFORM`. Corner crops of Anulpha Pass, Moa Therma (cold) and the Talon's race pair (restored state) before and after show no toast and no spinner.

**Private autosave.** A fresh private copy of the maintainer's `~/.config/rpcs3` can have Harimau locked in the autosave, and the cold walk then stops on Ship
Select (`never reached ... Team Selection`); copy a save with Harimau unlocked into the private `dev_hdd0/home/00000001/savedata/BCES00664-AUTO-/` (never write the maintainer's).

**Flakes seen.** `capture has no camera (2 frame-unique dual-register candidates)` on one Moa Therma attempt and one race attempt, both gone on a rerun with nothing
changed but the emulator's moment; a second attempt after such a failure then stopped at `Connection refused` (the emulator of the first attempt was gone), so rerun by hand.

## Sampling HD's antialiased targets

**An emulated primitive past 65,535 vertices wraps, so a frame of one is not a reference.** Stock RPCS3 draws `QUADS`,
polygons and line loops through a 16-bit index buffer whatever the vertex count, and Wipeout HD's Fury backdrop is one
`QUADS` draw of 205,000 to 220,000 vertices. Fury menu frames need the build with 32-bit generated indices (`OAG_RPCS3_BIN`);
race frames do not. Census, patch and method: [rpcs3-index-wrap.md](rpcs3-index-wrap.md). Before trusting a frame's brightness on
a new screen, run `scripts/rsx-large-draws.py` on its ring dump.

**A frame captured at 1280x720 is not a clean reference for a pass that samples an antialiased
target; one at 1920x1080 is.** The Fury backdrop's particle field is a 2x1 target at 720p and a
plain one at 1080p ([menu-backdrop.md](../ghidra/functions/ps3-hdfury-eu/menu-backdrop.md), "The
frame, measured"; a race's scene splits the same way: `0x3148` at 720p, `0x148` at 1080p). A third
party (a static recompilation matched against RPCS3) reports that RPCS3's `sampleTexture2DMS` reads
one sample to the right, leaving the trail about 2.5 percent dimmer and, over 110 s, the backdrop
red -4 and blue -10 to -14 percent. The line they name is in this build's embedded GLSL too:
`icoords = ivec2(normalized_coords * image_size)` with `fract(normalized_coords.x * image_size.x)`
as the weight, no half-texel term. Confidence 85 on the line, single-source on the percentages.

What that means here: **our compare page's HD pairs are 1920x1080 and unaffected, so no scoring
changes.** The 720p backdrop frames (`hd-fury-backdrop-break`, the 2026-09-14 samples on the
backdrop page) do inherit it, so never tune a colour off them. Never emulate the bug in our renderer.
