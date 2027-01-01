# Look back: the held button, the backward rig, the HUD

Lane `look-back-camera`, 2026-12-01. Static read of Pulse PSP (USA) as the reference,
corroborated instruction for instruction by Pure PSP (USA), and the button's consumer read on
HD/Fury (PS3 EU), Omega (PS4 EU) and 2048 (Vita EU v1.04). No live capture was taken; the
recipe is under "Open".

**The law in one paragraph.** While the look-back action (action 3, `OPT_CTRL_LBACK`,
TRIANGLE: [input-bindings.md](input-bindings.md)) is held, the player's per-frame status
update swaps the published camera to the craft's `player backward tripod`, hides the
player's own hull, and (on Pulse and Pure) hides the HUD. Releasing it hands the frame back
to the normal view cycle, which re-selects the saved view's tripod. Both changes are a
tripod pointer swap: a **snap**, not a blend. The backward rig is rigid: its eye sits
`<BackwardCamera length>` behind the craft and a code literal `5.0` up, and it looks `10.0`
units further back. **Nothing in the simulation reads the button**: it is a camera input
only.

## `PlayerStatus_Update` (`0x0883b3b8`): the look-back branch

Already named at 92 on [race-progress.md](race-progress.md). The look-back branch, read at
instruction level (`s0` the player-status object, `s0+0x40` the craft entity, `s0+0x44`
the player-input controller):

```c
if (Ship_State(craft) == 1 || Ship_State(craft) == 0) {        // 0x0883b3d8..0x0883b424
    if (controller->look_back /* +0x5c */ == 0                 // 0x0883b430 lbu 0x5c(a0)
        || (g_scripted_camera_q && (g_scripted_camera_q->flags /* +0x2c */ & 2))) {  // 0x0883b43c..0x0883b45c
        craft[0x6e] = 0;                                        // 0x0883b4c0
        Camera_UpdatePlayerView(status, 1);                     // 0x0883b4c4: the SELECT cycle and the saved view
    } else {
        if (status->tripod_index /* +0x3c */ != 3) {           // 0x0883b46c
            FUN_08885e84(g_camera_controller /* 0x08ab10ec */, "player backward tripod");  // 0x0883b480
            status->tripod_index = 3;                           // 0x0883b488
        }
        craft[0x6d] = 1;                                        // 0x0883b490: the hide-own-hull byte
        craft[0x6e] = 1;                                        // 0x0883b49c
        craft->model_node /* +0x8b0 */->flags &= ~4;            // 0x0883b4a4..0x0883b4b4: the hull's visible bit
    }
}
if (!(g_hud->flags & 2))         g_hud->flags &= ~4;            // 0x0883b4cc..
else if (status->tripod_index == 3) g_hud->flags &= ~4;         // 0x0883b4e8..0x0883b50c: HUD hidden while looking back
else if (!g_force_fixed_30_hide_hud) g_hud->flags |= 4;         // 0x0883b510..0x0883b52c
```

- `controller+0x5c` is the record field `+0x18` that `PlayerInput_Update` fills with
  `Input_IsHeld(Options_ButtonForAction(3))` ([cannon-quake-leachbeam.md](cannon-quake-leachbeam.md),
  the input record table, 90). Held, not pressed: the view lasts exactly as long as the button.
- `tripod_index` (`+0x3c`) is the same field `Camera_UpdatePlayerView` keeps for its three
  rigs (`0` internal, `1` close, `2` far; [camera.md](camera.md)); `3` is the backward rig.
  On release `Camera_UpdatePlayerView` finds `+0x3c` no longer matches the saved setting and
  re-selects that rig with the same `FUN_08885e84`, which only swaps the pointer the
  publisher reads ([camera.md](camera.md), "`FUN_08885e84` selects a rig and does nothing
  geometric"). So both directions are cuts.
- `Ship_State` 0 and 1 are before the start and racing; at 2 (finished) the branch does not
  run.
- `craft+0x6d` is the byte [camera.md](camera.md) reads as hide-own-ship (the cockpit view
  sets it): the hull, and everything else keyed on `+0x6d` (the cockpit shield sphere, the
  cockpit-owned flares), goes as in the cockpit.
- `g_hud` (`0x08ab0838`) `+0x2c` bit 4 is the visible bit the HUD widgets use
  ([hud-incoming-warnings.md](../psp-pulse-usa/hud-incoming-warnings.md)); bit 2 is its
  enabled bit. On Pulse the HUD is off while looking back.

Confidence **88** for the branch (every store read as an instruction; Pure's copy below is
the same code), **75** for "the HUD is hidden" (the bit's meaning is read off the widgets
and HD's sibling, not off `g_hud` itself).

### The multiplayer tags stay on

Read 2026-12-27 in `/pulse/BOOT-psp-pulse-usa.BIN`, confidence **80** (static; a multiplayer race was not
seen running). The branch clears the visible bit of `g_hud` alone. The name tags are another object:
`MPRace_Construct` (`0x08821f98`) attaches the `Arcade_HUD` object and the `MPTag_HUD` one
(`MpTagHud_Construct`, `0x0881b86c`) side by side under the race, so hiding the first does not hide the
second, and `Hud_UpdateMultiplayerTags` (`0x0881ba58`) tests no look-back state. So in a multiplayer race a
craft behind the player carries its name in the look-back view, by the tags' own law
([hud-game-options.md](hud-game-options.md)): fading from 20 units and gone at 60, and only in a visible
track section. There is no distance figure. A single-player race builds no tags.

Pure does the same, with a longer reach (full to 200 units, gone at 300) and three letters of the name:
[hud-multiplayer-tags.md](../psp-pure-usa/hud-multiplayer-tags.md).

**Ours** does the same: the look-back is each view's readout (`Readout::hud_bare` on these two titles), which
draws no HUD and keeps the name tags. `Race::hud_shown` does not ask about it, so the touch buttons and the
other views of a split screen stay (`tests::look_back`, `tests::viewpoint`).

### The refusal: `0x08ab10d8`

The look-back is refused while the object at `0x08ab10d8` exists and has `+0x2c & 2` set.
Its constructor `FUN_08882bfc` stores itself there and its destructor `FUN_08882c58` clears
it; `RaceMode_UpdateIntro` (seven reads) and `PhotoMode_Update` (`FUN_08814014`, two reads)
read it. It is a camera that takes the frame over during the intro and photo mode; which
class it is was not read. Named `g_scripted_camera` at **55** (so `_q`). Ours treats every
camera that takes the frame over (the intro flyby, the finish director, photo mode, an
imposed pose, the destroy camera) as that refusal.

## `Ship_UpdateBackwardCamera` (`0x0883f7b8`): the rig

Named at 80 on [cannon-quake-leachbeam.md](cannon-quake-leachbeam.md) for its Quake lift;
read here in full; the law below is **88**. Called once a frame from `Ship_UpdateEntity`
(`0x088418e0`), so the rig is posed every frame whether or not it is published. `fwd` is
`*craft[0x374]` and `up` `*craft[0x378]` (the same two rows `Ship_UpdateCameraRigs` scales
`lookat_length` and `lookat_height` by), `params` the team's stats block, whose
`<BackwardCamera>` fields are `+0x24` fov, `+0x28` height, `+0x2c` length, `+0x30` pitch
([camera.md](camera.md), the five parameter blocks, 92).

```c
eye    = shipPos - fwd * params[0x2c /* length */];  // 0x0883f7f8 lwc1 0x2c, 0x0883f83c vsub.q
eye.y += craft[0x870];                               // 0x0883f858..0x0883f864: the Quake lift, world y
eye   += up * 5.0;                                   // 0x0883f8ac lui 0x40a0, 0x0883f8fc vadd.q
tgt    = eye - fwd * 10.0;                           // 0x0883f920 lui 0x4120, 0x0883f968 vsub.q
tgt   += up * params[0x30 /* pitch */];              // 0x0883f990 lwc1 0x30, 0x0883f9d4 vadd.q
craft[0x7a0] = eye;                                  // 0x0883f9f4
fov = (craft[0x860] & 4) ? lerp(params[0x24], craft[0x868], craft[0x86c]) : params[0x24];  // 0x0883f9f8..0x0883fa5c
craft[0x838] = fov + craft[0x790];                   // 0x0883fa60..0x0883fa80: the speed widen
Tripod_LookAt_q(craft + 0x150, &eye, &tgt, hullNode->world + 0x10);  // 0x0883fa7c: up is the drawn hull's
craft[0x1a0] = craft[0x838];                         // tripod fov
```

- **`<BackwardCamera height>` is never read.** No load of `params+0x28` exists in the
  function; the rise is the literal `5.0`. With `headtilt` already parsed and dropped
  ([camera.md](camera.md)), two of the element's five attributes are dead.
- **Up is the hull display node's** (`craft+0x8b0`, its world matrix refreshed at
  `0x0883f88c` when dirty, row `+0x10`): the matrix `Ship_UpdateEntity` rolls by
  `steer_lean * 0.5 + roll * 6.28`, so the view rolls with the barrel roll and the
  steering lean. The eye and the aim stay on the unrolled body rows.
- **The fov chain is the chase rigs'**: the same `+0x860 & 4` override lerp and the same
  `+0x790` speed term ([camera.md](camera.md), the fov chain).
- [cannon-quake-leachbeam.md](cannon-quake-leachbeam.md)'s table writes this eye as
  `shipPos - up * params+0x2c`: the row is `craft+0x374`, the **forward** row, as above.
  That page stays as written.

The default team (Assegai) authors `fov 65, height 0, length 3, pitch 0` on Pulse PSP,
Pure PSP and HD/Fury alike (`oag-game <image> --race --dry-run` with `RUST_LOG=debug`
prints `<BackwardCamera> (look back): fov 65, eye 3 back and 5 up, pitch 0 over 10 units;
the authored height 0 is not read`, with `0 up` on HD, 2048 and Omega). With `height` read the eye would sit on the craft's
centre; the literal puts it 5 units over the tail.

## The simulation never reads the button

- `lbu`/`lb` with operand `0x5c(`: one hit on the input controller, `PlayerStatus_Update`
  `0x0883b430`. `Ai_PlanLane` `0x0885568c` reads `+0x5c`/`+0x5d` of `(s0+4)->+0x1e4` and
  divides both by `127.0` (`0x42ff`): signed lane bytes of a track record, not the input.
  `Node_TestSectionVisible` and `FUN_0892b7cc` read a scene node's.
- `lbu`/`lb` with operand `0x18(` (the record field, through `craft+0x78`): no hit on the
  input record. `0x08842270` in `Ship_UpdateEntity` reads `s4+0x18` where `s4` is the
  object whose `+0xb8` it compares with `0x11` (not the `0x28`-byte record); `Ship_Damage`
  `0x08843a68` reads the global at `0x08b30f90`; `AI_ResolveSkillScale` `0x08834eb0` a skill
  table. `FUN_088abaf4` (`0x088abaf8`), `FUN_088ad998` (`0x088adb54`) and `FUN_088ae914`
  (`0x088ae99c`) are front-end code: the first is a vtable method that ends in
  `FrontEnd_TransitionTo(..., "GameLobby")`.
- `craft+0x6e`, the second byte the branch writes: no `lbu` reader; the one `lb 0x6e(`
  (`0x088315b4`, `FUN_0883158c`) reads a signed byte of a 16-byte-vector track record.
- The record is copied whole (`0x28` bytes) into the autopilot blend buffer by
  `Ship_UpdateCraft`; that is a copy, not a read of the field.

On Omega, `+ 0xa5]` (the held byte) has three writers, all in `PlayerInput_Update`
(`0x012e93e7`, `0x012e94b5`, `0x012e94c0`), and one reader in game code, the status update
(`0x012e56f4`); `FUN_010ead80` and `FUN_0113ed20` read `+0xa5` of a pooled object
(`+0x10` id, `+0x14` count, an index into `+0x30`).

Confidence **85** that the button is camera-only. So ours keeps it view-side, outside
`InputSnapshot`, with no determinism or replay consequence.

## Pure PSP: the same code

Pure's `0x0028a28c` and `0x002889d4` below are Ghidra's unrelocated reads of two globals
(Pure's image is based at `0x08804000`); the roles are read from the code, the addresses are
not the globals'.

| Pulse | Pure | |
| --- | --- | --- |
| `PlayerStatus_Update` `0x0883b3b8` | `FUN_0892195c` | controller `+0x48`->`+0x5f`, the same refusal (`0x0028a28c` `+0x2c & 2`), `"player backward tripod"` (`0x08a7a210`), `+0x40 = 3`, craft `+0xe5 = 1`, hull node `+0x9ec` bit 4 cleared, HUD (`0x002889d4`) bit 4 cleared while `+0x40 == 3` |
| `Ship_UpdateBackwardCamera` `0x0883f7b8` | `FUN_08924e1c` | `- fwd * stats+0x2c`, `eye.y += craft[0x9a0]`, `+ up * 5.0` (`0x08924f04`), `- fwd * 10.0` (`0x08924f3c`), `+ up * stats+0x30`, fov `stats+0x24` with the override lerp plus `craft[0x8b0]`, tripod `craft+0x270` |

Pure ships the same law: two independent binaries agree at instruction level, which is what
lifts the rig to 88 without a live run.

## Other titles: HD/Fury, Omega, 2048

Each has `<BackwardCamera>`, a `"%s backward tripod"` per craft and a
`"local player%d backward tripod"` the status update selects (split screen picks the seat's
own), with `OPT_CTRL_LBACK` in its options:

| Title | Status update | Held byte | Refusal | Hull | HUD while looking back |
| --- | --- | --- | --- | --- | --- |
| HD/Fury | `PlayerStatus_Update` `0x000cb928` (72, [autopilot.md](../ps3-hdfury-eu/autopilot.md)) | controller `+0x69` | `+0x34 & 2` | `+0x5f43 = 1`, two nodes' bit 4 cleared | `ForwardHUD` off, `ReverseHUD` on: `Hud_SetLookBackLayer_q` `0x0008fb18` |
| Omega | `FUN_012e5470` | controller `+0xa5` | `0x01a16a68` `+0x60 & 2` | `+0x648b = 0x0101`, two nodes' bit 4 cleared | `ForwardHUD` off, `ReverseHUD` on: `Hud_ShowLookBackLayer` `0x01276d20` |
| 2048 (v1.04) | `Player_UpdateHudData` `0x811b2674` | controller `+0x69` | `0x8152032c` `+0x30 & 2` | `+0x55e7 = +0x55e8 = 1`, two nodes' bit 4 cleared | `ForwardHUD` off, `ReverseHUD` on: `FUN_8115e04a(hud, 1)` |

**The HUD differs.** Where Pulse and Pure clear the HUD's visible bit, the HD-family titles
keep the HUD drawing and call a per-player HUD function with `1`. Omega's (`0x01276d20`,
read in full) sets `hud+0xac4`, hides the group at `hud+0x868` and shows the one at
`hud+0x870`. Its HUD bind (`FUN_0126c020`, `0x0126c102`/`0x0126c18a`) fills those two from
`"HUD->ForwardHUD"` and `"HUD->ReverseHUD"`: `ForwardHUD` wraps every ordinary widget of a
mode's HUD ([hd-hud.md](../../../formats/hd-hud.md)) and `ReverseHUD` is
`HUD_reverse_view.xml`, eight rows of `ReverseShipPos<i>` (a 130x67 box),
`ReverseShipPosDistance<i>` (`HUDSmall`, right and bottom aligned) and
`ReverseShipPosWeapon<i>` (a 74x67 icon). So the ordinary HUD goes on every title; the HD
family shows the rear layer in its place. For each craft `i` the function:

```c
hide(ReverseShipPos[i]);
if (craft[i] != viewer) {
    gap = craft[i].lap_distance - viewer.lap_distance, wrapped into half a lap either side;
    // no progress on either: gap = a whole lap (never behind)
    if (reverse_track ? gap > 0 : gap < 0) {                 // behind on the circuit
        (x, y, d) = project(craft[i].position);              // FUN_01272b20, d the distance
        if (x != 0 && y != 0) {
            a = 1 - min(d * 0.0013333, 1);                   // gone at 750
            box  at (x, y - box.height), colour (1, 1, 1, a), shown;
            text "<d as integer> M" at (x + box.width, y - box.height), colour a;
            icon at (x - 19.2, y - box.height + 16), colour a, shown iff craft[i] holds a weapon;
        }
    }
}
hide(ForwardHUD); show(ReverseHUD);
```

HD's `0x0008fb18` swaps the same two groups (`+0x4ec`/`+0x4f0`) through `FUN_0008bef0`; 2048's
`0x8115e04a` is called at the same point. Confidence **80** for the layer and its law (one
function read in full, the widgets named by the disc's own XML), **60** for the text's
placement (the label's fields `+0x114`/`+0x118` read as absolute).

**The button on the HD family.** Omega's `PlayerInput_Update` sets the held byte from the
player's binding slot at `+0x5c` of a `0x144`-byte per-player table (the virtual `+0x58`
"is held" test, `0x012e93c5`/`0x012e94aa`), or from an analog value at `r14+0xcd8` past the
constant at `0x018016d8` (`0x012e93d8`). Which pad button that slot defaults to was not
read; ours binds TRIANGLE on every title. 2048 and Omega also carry a `-lookback` string
(`0x8141a72c`, `0x0182d881`), not followed.

## The rig's per-title terms

**The HD family's rig** (2026-12-17, static: 2048 85, HD and Omega 82) **is not the PSP's.** The tripods exist and are
selected the same way, and the team files author `<BackwardCamera>`. 2048's `Ship_UpdateBackwardCamera` (`0x811be958`),
HD's (`0x000d4310`) and Omega's inline copy (`0x012eca5b`..`0x012ecb41`) all pose it as:

```text
eye = body - forward * length + quakeOffset        ; length  +0x38, quakeOffset = normalize(craft up) * y
aim = eye - forward * 10 + up * pitch              ; pitch   +0x3c
fov = params.fov + ship[widen]                     ; fov     +0x30 (2048's parser 0x811acc18; height +0x34 not read)
```

Against the PSP law: **no literal `5.0` rise along the ship's up**, and the Quake's lift goes along the craft's up
where Pulse's goes on world `y`.

**The field widens by the same per-craft term the chase rigs add** (2026-12-17):

| Title | Backward rig | Chase rigs | Confidence |
| --- | --- | --- | --- |
| 2048 | `0x811be958` writes `+0x6078 = params+0x30 + ship+0x5f48` | the tail of `0x811bd89a` adds `+0x5f48` to `+0x6090` and `+0x608c` | 85 |
| HD/Fury | `0x000d4448`..`0x000d4454` writes `+0x6a38 = params+0x30 + ship+0x6900` | `0x000d8834`..`0x000d8874` adds `+0x6900` to both | 82 |
| Omega | `0x012ecaf6` adds `[craft+0x7080]` to the block's `fov` (`+0x30`), stored `+0x71c8` and `+0x66f4` | `0x012f4b4b`..`0x012f4b57` add `+0x7080` to both | 82 |

Which value the field holds was not read on any of the three; ours widens by Pulse's speed term
([projection-vs-the-original.md](../../../rendering/projection-vs-the-original.md)), as it does for their chase views.

Omega's addresses are the base v1.00 `eboot.bin`, disassembled from the file; the v1.07 program in
Ghidra has them elsewhere.

**What leaves the picture with the hull** (2026-12-17):

| Part of the own craft | HD/Fury | 2048 | Omega |
| --- | --- | --- | --- |
| Hull | `PlayerStatus_Update` (`0x000cb928`) clears bit 4 on `craft+0x6adc` | `Player_UpdateHudData` (`0x811b2674`) on `ship+0x612c` | `0x012e5a6d` on `craft+0x7280` |
| Engine flame | the same on `craft+0x6af4` | the same on `ship+0x6148`, the `engineflare.vex` node (`Ship_CreateEngineFlare`, `0x812c9630`) | the same on `craft+0x72b8`, the `engineflare.vex` node (`0x01303c24`) |
| Magstrip arcs | `MagstripWake_UpdateRibbons` (`0x00109858`) draws the pool only while `+0x5f43 == 0` ([magstrip-wake.md](../ps3-hdfury-eu/magstrip-wake.md)) | a particle system there, gate not read | not read, inherited from HD |
| Absorb burst | not drawn, live | alpha 0 while `+0x55e8` is set (`0x81298362`) | not read, inherited from HD |
| Absorb shell | the cockpit shell while `+0x5f42` is set ([absorb-feedback.md](../ps3-hdfury-eu/absorb-feedback.md)) | not read | not read, inherited from HD |
| Weapon shield | not read, inherited from 2048 | the cockpit variant while `+0x55e7` is set ([shield.md](../vita-2048-eu-v104/shield.md)) | not read, inherited from 2048 |

Confidence: HD 90 (live), 2048 80, Omega 82 for the flame node.

**Live on HD** (2026-12-17, RPCS3, Talon's Junction, R1 held while thrusting): `+0x5f42`/`+0x5f43` read
`01 01`, bit 4 of `+0x34` cleared on both nodes, and the frames show no own hull, flame, trail, glow or
smoke, the eye low at the craft's height. A Missile absorbed there set the shell's timer (`+0x7a5c`) and
drew no burst; the same absorb from the chase view did.

Chosen, not measured: the original starts no absorb burst on a craft that is off screen at the time;
ours starts it and leaves it out of the looking view, so releasing the button mid-burst shows the rest.

**Up vector: inherited from Pulse.** 2048's tripod takes its up from a node at `ship+0x612c` `+0x34`, refreshed
when `+0x30 & 0x1000` is set, the shape of Pulse's hull-node refresh, but what rolls that node was not read.

## Ours

- `oag_mesh::camera::backward`: the rig, the aim `AIM_DISTANCE` behind. The rise and the widen are
  `oag_title::look_back::LookBackRig` (Pulse and Pure `5.0`; HD, 2048, Omega `0`); the Quake's lift axis is
  `QuakeHit::rides_wave`, the one the chase views take.
- The same data carries what else leaves with the hull: `hides_hull_fx` (the flame, and the magstrip arcs)
  and `hides_absorb` (HD, 2048, Omega; Pulse and Pure draw them, not read).
  `RaceView::hides_hull_fx_of` and `hidden_bursts` apply them to the
  view looking back from that craft alone, so the cockpit view and the other seat of a split screen keep both.
  The engine trails and the wingtip vortices are not gated (see "Open").
- `oag_raceplay::Race::set_look_back`, `looks_back`, `hides_own_hull`;
  `RaceView::looking_back` gates it on no imposed camera, no destroy camera and the
  player's craft not finished. Each press and release counts in `camera_cuts`, so the
  between-ticks blend, the motion blur and a temporal upscaler cut instead of sweeping.
- `oag_raceplay::load::cameras` reads `<BackwardCamera>` and prints it in the load report.
- `oag_title::RaceDefaults::look_back_hides_hud`: Pulse and Pure `true` (no HUD but the multiplayer tags), HD,
  Omega and 2048 `false` (the HUD draws, swapped to its look-back layer).
- `oag_hud::reverse_view`: the look-back HUD. A view's `Readout::looking_back` draws only
  its `rear_markers` from the layout's `ReverseShipPos*` widgets, so a layout without them
  (Pulse, Pure) draws the bracket marker below instead. `oag_raceplay`'s `rear_markers`
  projects every active craft behind on the lap through the view's own look-back camera, out to the law's
  750 units (`oag_hud::reverse_view::FADE_DISTANCE`), not the reticle's 250.
- **`REAR MARKERS` (ours; on by default; Pulse and Pure, against the computer only).** The originals draw
  nothing over a craft behind in a single-player race. Ours takes the HD family's law above (behind on the lap,
  faded to nothing at 750, distance as `"<n> M"`, an icon only while the craft is armed, never which weapon) in
  the title's own art, white and 0.75 opaque: the four lock-on brackets as the box, the tags' face for the
  distance, and under the box the empty pickup slot: Pulse's `PickupBackground` hexagon, Pure's
  `weapon_icon_grid` as a white mask of its alpha (`reverse_view::white_mask`, its own colour is dark and
  translucent). Box size, placement, opacity and the choice of picture are ours. Tests:
  `rear_marker_tests`, `rear_markers_ground_truth`.
- **The PSP and 3DS ports draw the same markers**, from the same list and law
  (`Race::rear_markers_over`, `oag_hud::reverse_view`) and the same `REAR MARKERS` row. They project
  through the port's own look-back camera onto the HUD's grid (`n3ds_drive::field`). The 3DS draws them
  in the screen plane with the rest of the HUD, so in 3D they do not sit at their craft's depth. Ports
  load Pulse and Pure alone, so 2048 and Omega are not concerned. Tests: `n3ds-drive`'s `rear_markers`.
- **Each seat of a split screen looks back on its own view** (`Race::set_seat_look_back`,
  `RaceView::seat_looking_back`), as the HD family selects each seat's
  `local player%d backward tripod`: its own camera, its own hull, its own HUD, its own cuts.
  `oag-game` feeds each local seat's own snapshot; a networked race feeds the player's seat.
- `oag-game` reads TRIANGLE held each frame (`session::frame`), refuses it in photo mode, a
  demo and a benchmark; `--look-back` holds it for a headless `--screenshot`.
- The CONTROLS, BUTTONS page has a LOOK BACK binding row (`assets/ui/menu.toml`, `OAG_CONTROLS_LOOK_BACK`).

Chosen, not measured: an extra seat looking back drops its own shield shell and draws no
cockpit sphere; the Quake lift the rig reads is this tick's where the original's is the previous
frame's, as the cockpit's.

## Names

| Address | Name | Confidence |
| --- | --- | --- |
| `0x08ab10d8` | `g_scripted_camera` | 55 |

`Ship_UpdateBackwardCamera` (`0x0883f7b8`) keeps its row at 80 from
[cannon-quake-leachbeam.md](cannon-quake-leachbeam.md); the rig's law on this page is 88.

Pure PSP (USA), recorded in `psp-pure-usa/names.tsv`:

| Address | Name | Confidence |
| --- | --- | --- |
| `0x0892195c` | `PlayerStatus_Update` | 85 |
| `0x08924e1c` | `Ship_UpdateBackwardCamera` | 85 |

Omega (PS4 EU), recorded in `ps4-omega-eu/names.tsv`:

| Address | Name | Confidence |
| --- | --- | --- |
| `0x012e5470` | `PlayerStatus_Update` | 80 |
| `0x01276d20` | `Hud_ShowLookBackLayer` | 75 |

HD/Fury (PS3 EU), recorded in `ps3-hdfury-eu/names.tsv`:

| Address | Name | Confidence |
| --- | --- | --- |
| `0x0008fb18` | `Hud_SetLookBackLayer` | 65 |

2048 (Vita EU v1.04), recorded in `vita-2048-eu-v104/names.tsv`:

| Address | Name | Confidence |
| --- | --- | --- |
| `0x8115e04a` | `Hud_SetLookBackLayer` | 60 |

## Open

- **A live check on PPSSPP** (Pulse PSP USA): in a race hold TRIANGLE and (1) screenshot it
  (HUD and hull gone, the view backwards), (2) read `g_camera_fov_degrees` (`0x08b34310`)
  against `<BackwardCamera fov> + 0.075 * forward speed`, (3) break at `0x0883fa7c` and read
  the eye at `a1` against `shipPos - fwd * length + up * 5`. That would take the rig from
  88 (static, two binaries) to measured.
- **Own engine trail and wingtip vortices in the HD family's view**: not read whether the original hides
  them. HD's live frame shows no trail; ours is seen edge on (about 100 changed pixels on Omega, 3 on HD).
- The reverse-track flag the marker test reads (`hud->+0x78->+0x54` on Omega): ours takes the
  forward case on every circuit.
- The look-back layer's art and placement against the running HD: the live frame had no craft behind, so
  it drew no marker.
