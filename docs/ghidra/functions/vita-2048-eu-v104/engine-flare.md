# 2048's sprite flare: its own fade law, its own tuning file

Read 2026-12-14 (lane `2048-rival-engine-glow`), statically, from `/2048/eboot-vita-2048-eu-v104.elf` (EU v1.04) and the
base package's `data.psarc`. The flame geometry and the engine light are on [engine-light.md](engine-light.md) and
[hull-colour.md](hull-colour.md). This page is the camera-facing sprite, the red glow the original draws on the
opponents ahead on the grid. HD's sprite is a different law
([engine-trail.md](../ps3-hdfury-eu/engine-trail.md), "Ninth session"); 2048 had been given HD's by lineage, which drew
nothing past 30 units.

## Functions

| Address | Name | Confidence | Evidence |
| --- | --- | ---: | --- |
| `0x812700d4` | `EngineFlare_Construct` | 85 | Stores vtable `0x81514e48`, the source tag `System/Render/EngineFlare_Importer.cpp`, zeroes `+0x100` (`+0x104` is set to `FLT_MAX` by `EngineFlare_ResetStart`, below), and registers a `g_VisQuery` slot (`+0x1a8`, size 1.0). |
| `0x81270228` | `EngineFlare_Init` | 80 | Loads `data/Tex/EngineFlare/Engine_Flare_Rich.gxt` into the batch at `+0x1a4`; initialises the four vertices' UVs. |
| `0x8127143c` | `EngineFlare_Update` | 80 | Vtable slot. Advances the time `+0x100`, the thrust blend, the alpha walk `+0x198` toward `+0x19c` once per 60 Hz substep at the chase speed `+0x4ac`, and writes the visibility-query centre ("Where the query sits"). |
| `0x81271e94` | `EngineFlare_DrawSprite` | 90 | Vtable slot (`0x81271e95` at `0x81514e48`). Reads every `Enable Flare Sprite` setting, builds four vertices `pos +- 4*half*right +- half*up`, submits through the batcher with the colour `0xffffff | alpha << 24`. Disassembled in full. |
| `0x81299d98` | `ShipEffectsTweaks_Construct` | 90 | Registers 41 `Ship Effects.Engine Trails.*` settings into an object of `0x4c4` bytes and names the file `app/psp2/data/Ships/ShipEffectsTweaks.txt`. |
| `0x815249a0` | `g_ShipEffectsTweaks` (data) | 88 | Written once, by `FUN_8102becc`, with the object above; every reader of the flare settings goes through it. |

The registered offsets (names from the registration strings): `+0x47c` Flare Radius, `+0x480` Flare Radius Min, `+0x484`
Start Dist, `+0x488` Fade In Dist, `+0x48c` Range, `+0x490` Fade Out Dist, `+0x494` Max Radius Jitter, `+0x498` Max
Chromatic Dispersion, `+0x49c` Enable Flare Sprite, `+0x4a0` Slow Alpha Noise Timer, `+0x4a4`/`+0x4a8` Min/Max,
`+0x4ac` Chase Speed, `+0x4b0` Opacity Max, `+0x4b4` Occluder Radius, `+0x4b8` Size Clamp, `+0x4bc` Depth Bias.

## The draw (`0x81271e94`)

```text
return unless ship+0x5638 not in {4, 5, 6} and Enable Flare Sprite
occlusion = VisQuery_GetRatio(flare+0x1a8); return if <= 0.1            (skipped when FUN_81021ef6 or FUN_81022d48
                                                                         is non-zero; what they test is not read)
show = ship+0x5578                                                      ; the AI flag, 0 on the player
if a camera is active on this ship:   show = mode not in {2, 6, 7, 9, 12}   ; camera+0x3c
full_walk = camera mode 3 or 4
return unless show
facing = dot(normalize(camera row 2), -normalize(flare node row 2)); return unless facing > 0
d = |node position - camera position| * view_scale[view] - Start
window = d / FadeIn                                clamped 0..1         if d < FadeIn
         1                                                              if FadeIn <= d <= FadeIn + Range
         1 - (d - FadeIn - Range) / FadeOut        clamped 0..1         past that
walk   = alpha walk (+0x198), or 1.0 when full_walk
ramp   = clamp((time - +0x104) * 5, 0, 1)                               ; +0x104 = FLT_MAX until the craft chooses a start (below)
alpha  = min(walk * occlusion * window * facing * ramp, Opacity Max)    ; return unless > 0
half   = Radius Min + jitter * Max Radius Jitter + Radius * clamp(alpha, 0, 1)     ; jitter = flare+0x248.w
corners = position +- 4 * half * camera right +- half * camera up
if the quad's screen width in NDC > Size Clamp: scale it to Size Clamp
colour = 0xffffff with alpha byte 255 * alpha
submit(dispersion = (1 - facing) * Max Chromatic Dispersion, the Engine_Flare_Rich texture, 4 vertices)
```

**What raises it: distance and view angle, not thrust or speed.** There is no throttle, speed or boost term, so an idle
craft on the grid shows it as much as a moving one. `Flare Highlight Power` (`+0x470`) is registered and authored 32 but
**never loaded by this draw** (the disassembly reads `+0x47c` to `+0x4b8` only), so the view term is linear, not HD's
`cos^32`.

`view_scale` is `0x818af200[view]`, written each frame by the view update (`FUN_8121076a`) as `tan(fov / 2) / tan(32.5
degrees)` of the camera that frame (`FUN_812116d8` stores `tanf(0.5672)` at `0x818af298`). The field of view is the
vertical one, speed widening included (confidence 92, "In the race"): 0.906 at rest (60 degrees), up to 1.49 at full
speed. It is 1 at 65 degrees.

## The tuning file: which copy, and what it says

`data.psarc` ships two: `data/art/published/Ships/ShipEffectsTweaks.txt` and `.../hdships/ShipEffectsTweaks.txt`. The
executable holds one path, `app/psp2/data/Ships/ShipEffectsTweaks.txt` (and the psarc spelling beside it), and one
global, so **the `Ships` copy drives every craft**, HD-derived ones included (confidence 82; that the `hdships` copy is
never read rests on there being no second path string). This matters: the `hdships` copy says `Enable Flare Sprite` = 0.
The HD-lineage grid frames below show the glow on HD craft, which the `hdships` copy could not have drawn.

| Setting | `Ships` (used) | `hdships` |
| --- | ---: | ---: |
| Radius / Radius Min | 3 / 2 | same |
| Start Dist / Fade In / Range / Fade Out | 12 / 20 / 100 / 120 | 8 / 35 / 300 / 150 |
| Max Radius Jitter / Chromatic Dispersion | 0.5 / 0.3 | 0.5 / 0.25 |
| Enable Flare Sprite | 1 | 0 |
| Slow Alpha Noise Timer / Min / Max / Chase | 10 / 0.7 / 1.0 / 0.1 | same |
| Opacity Max / Occluder Radius / Size Clamp / Depth Bias | 0.75 / 1.2 / 0.55 / -0.46 | 0.55 / - / 0.4 / - |

So the sprite is at full window from 32 to 132 units and gone at 252, against HD's 15 to 30.

## Sprite, not light

`Engine_Flare_Rich.gxt` (512 x 128, base package) is a white core in a red-orange ring with a long blue horizontal
streak. That is the shape and colour on the opponents in the original grid frames of `2048-vita/moa-therma` and
`sol-2` (HD-lineage craft) and `empire-climb` (native 2048 craft): a red-orange core with a faint horizontal blue
streak. The engine light ([engine-light.md](engine-light.md)) lights the road and hull from `(3, 0.5, 0.1)` and draws no
quad, so it cannot produce a streak.

## The visibility query read live (Vita3K, Mall, 2026-12-14)

Two boots of the Mall grid (campaign event 2), the query object behind `g_VisQuery` (`*0x815249a8`, twelve `0x38`-byte
slots, ratio at `+0x30`) read after every burst grab (`vita-2048-pair.py --ram-read 'vq=[0x815249a8]+0x0:hex672'`).
Slots 1 to 8 are the eight flares: their centres match ours' engine-flare locators within 0.05 units across (along the
node they do not: "Where the query sits"), and their size is the authored `Flare Occluder Radius` 1.2. The **ratios are not 1**: at the
grid frame of the two boots, by rival from 126 units to the player's own at 6: 0.59, 0.20, 0.61 and 1.00, 0.26, 0.60,
0.59 and 1.00, 0.97, 1.00. So the alpha of a rival partly hidden behind its own hull or a neighbour is multiplied down to
a fifth in the original; ours multiplies by 1 (chosen: no query on this path).

**One gap stayed open here, closed below ("The start delay").** The centre rival straight ahead (46 units) shows the glow in some grabs and none in others of the
same boot, while its ratio reads 1.00 in one boot (grabs 5 to 30 off, on from 31) and 0.6 in the other (on from grab 12).
The stored `2048-vita/mall` frame is an off grab, so ours draws a glow there that it does not. Neither the ratio nor any
term of the law above accounts for it. The flare objects themselves were not found by a scan for their vtable word, so
their alpha at `+0x190` is unread.

## The start delay: why the glow comes on late and at random (2026-12-16, lane `2048-vita-captures`)

**The Mall's "on-off centre glow" is a one-time, per-craft random switch-on, not a flicker.** The `ramp` term of the draw
(`clamp((time - +0x104) * 5, 0, 1)`) is not zero-from-construction as read above: `+0x104` is the flare's **start time**, and
it has two writers, found by a scan of `0x8126f000`-`0x81275000` for stores to `+0x104` and then by their callers.

| Address | Name | Confidence | Evidence |
| --- | --- | ---: | --- |
| `0x81271dae` | `EngineFlare_ResetStart` | 85 | Stores `1.0` to the walk `+0x198` and target `+0x19c` and `0x7f7fffff` (`FLT_MAX`) to `+0x104`. One caller, `0x812c9630`. Live: every flare reads `FLT_MAX` there until a start is chosen. |
| `0x81271dc8` | `EngineFlare_ChooseStartDelay` | 85 | `+0x104 = +0x100 + rand() * 2^-31 * 3.8` (decoded: `0x30000000` is `2^-31`, `0x40733333` is `3.8`; `rand` is the libc import `0xC0883865`). One caller, `0x812cb4da`. Live: `+0x104 - (the age at which it appeared)` fell between 0 and 3.3 s in every case. |
| `0x812c9630` | `Ship_CreateEngineFlare` | 80 | Formats `"%s\\engineflare.vex"`, builds the `0x2040` node and the `0x2c0` flare (`FUN_813d7764`), stores the flare at `ship+0x5614`, calls `EngineFlare_ResetStart`. Live: `ship+0x5614` is the flare whose `+0x1a8` is the query slot of that craft. |
| `0x812cb4da` | `Craft_Update` | 65 | Named on [prototype-abilities.md](prototype-abilities.md). The per-tick update: a `switch` over the state `FUN_811bb4c6` (`ship+0x5638`) calling one function per state. Case 0 holds the start-delay draw, below. |

```text
Craft_Update, state 0 (the grid and the countdown; ship+0x5638 reads 0 until GO, then 1):
    flare = *(ship + 0x5614)
    if flare:
        FUN_81271d6a(flare)                                  ; the node pose
        if flare+0x104 == FLT_MAX and (mode word [*0x8189bf3c + 0x11d50] == 1  or  rand() % 60 == 0):
            EngineFlare_ChooseStartDelay(flare)              ; +0x104 = +0x100 + rand * 2^-31 * 3.8
```

So on the grid each craft, once per update, has a 1 in 60 chance of choosing its start, and the start is then a further
0 to 3.8 s on (the flare's own clock `+0x100`, which runs from the flare's creation at the race load). The glow's ramp
begins there and takes 0.2 s. **Nothing resets it again** (`EngineFlare_ResetStart` has the one caller that builds the
craft), so once on it stays on until the other terms (window, facing, the query) take it down. It is **not periodic**.
What the mode word `[0x8189bf3c + 0x11d50] == 1` is, is unread: with it the choice would be made on the first update, so
every craft would start together; the Mall single-race grid is not that case (starts were staggered in all three boots).

**Live evidence** (Vita3K, `2048 - Event 2` Queens Mall single race, own profile, `flare_probe.py`: after the Retry's HUD
the guest memory is read before every burst grab, `+0x190` alpha, `+0x100`, `+0x104`, the query slot's ratio, `ship+0x5638`;
the flare objects are found by the word `0x813d774d` at `+4` (the vtable the builder `0x813e6854` stores after
`EngineFlare_Construct`, which is why a scan for `0x81514e48` found nothing), one per craft, 8 per grid):

| boot | load avg at start | `+0x104` per slot 1..8 (slot 6 is the centre rival, 39.7 units ahead) | centre rival: first grab with `+0x190 > 0` | its nozzle box (20 x 14 at x470 y203) mean red |
| --- | ---: | --- | --- | --- |
| 1 | 12 | 5.36 4.90 4.71 2.10 2.28 2.25 4.39 4.29 | `t100` 2.41 (frame 20) | 3.1 (frame 19), 12.3 (20), 32.9 (21) |
| 3 | 1.8 | 4.35 3.37 1.93 0.87 3.68 3.79 3.31 3.59 | `t100` 3.85 (frame 30) | 3.4 (29), 25.2 (31), 37.5 (32) |
| 4 (a bracketing read after each grab too) | 6 | 1.84 for slot 6 (others not tabulated) | `t100` 1.96 (frame 16) | 3.0 (frame 15), 20.5 (16), 62.7 (17) |
| 5 (`high-accuracy: true`) | 4 | not tabulated | `t100` 2.0 (frame 21: `+0x190` 0.39) | 8.7 (frame 20), 17.7 (21), 45.7 (22) |
| 2 (guest stopped for each read, see below) | 11.7 | slot 6 at 0.53, others 1.34 to 3.34 or still unset | on from the first grab | glow present |

The pixel and the term switch **in the same grab** in both boots (`+0x190` is 0.00 at the last dark grab and 0.13 to 0.43
at the first lit one; the red in the box goes from 3 to 25 to 33 over the next two grabs, the 0.2 s ramp). The GO moment
is `ship+0x5638` 0 to 1 at `t100` 5.1 in both; all sixteen flares of boots 1 and 3 had a start chosen before it, the
latest at `t100` 5.36 (slot 1, the craft 140 units away, whose glow therefore came on 0.3 s after GO). A rival that has not
chosen by GO never would (the draw only happens in state 0). How likely that is depends on the update rate, below:
about 1 in 13 per craft (none seen in 16, which at that rate happens about 28 % of the time).

### The update rate: 30 a second (confidence 80)

The draw is per call of `Craft_Update`, a vtable slot the main loop reaches once per rendered frame: the frame step
`0x8100014a` measures the elapsed time, caps it at 1/15 s and passes it down as a variable `dt`, with no fixed-step
loop around it, and the game races at 30 frames a second ([vita3k-capture.md](../../../reverse-engineering/vita3k-capture.md)).
The flare's clock `+0x100` is the sum of those `dt`s from the craft's first update, and GO fell at 5.1 s on it
(boots 1 and 3). So the original draws `rand() % 60` about 5.1 x 30 = 153 times before GO, and:

| Draws a second | mean `choice + rand * 3.8`, chosen before GO | no start chosen, per craft | at least one of 7 rivals dark |
| ---: | ---: | ---: | ---: |
| 30 | 3.48 s | `(59/60)^153` = 7.6 % | 43 % |
| 60 | 2.87 s | 0.6 % | 4 % |

The sixteen `+0x104` values of boots 1 and 3 in the table below average **3.45 s**, which fits 30 and not 60. A
rival whose glow never comes on is therefore common in the original, not rare. Every boot was entered through Retry:
a first entry, with the intro cameras, may leave a longer state-0 window; not read.

**Where it does not apply: the HD Campaign's Modesto Heights grid (one boot, 2026-12-16).** The same probe on the HD Campaign's
first node with the track renamed to `modesto_heights` (the route of `ai-locate.md`'s Modesto read; HD-lineage craft, Feisar
HD) reads `+0x104 = 0.0` on all eight flares, the value `EngineFlare_Construct` leaves, and `+0x190` is 0.70 to 0.75
from the first grab: every glow is on from the start of the grid, with no delay, because `EngineFlare_ResetStart` and the state-0
draw never set a start there (the state is 0 on that grid too, so the draw's own gate is not what differs; it is
that the flare was made without `Ship_CreateEngineFlare`, whose `engineflare.vex` is a per-craft file). So the staggered
switch-on is the **native 2048 craft's** (Queens Mall, `2048 - Event 2`, four boots); whether it is the craft's lineage or the
campaign that decides is not separated (one boot of each; a native craft in the HD Campaign, or an HD craft in the base
campaign, would). Confidence 60 for "native craft", 85 that the two grids differ.

**A second static look did not separate them either.** `Ship_CreateEngineFlare` is called from the craft's model load
`0x812c9a00` when `ship+0x7b58` has bit `4`, and the one writer of that word found (`0x812c7eca`, in `0x812c7e2c`,
called from `0x812b47e2`, `0x812c1e8c` and `0x812c8164`, none of them read) sets bits `1`, `2` and `4` together; no write that clears bit `4` was found. The ship's
constructor `0x811b8806` also stores a flare into `ship+0x5614`, found by type in the loaded tree
(`0x813d7764`). Both lineages ship an `engineflare.vex` per craft, so the file does not decide it. What keeps the HD
Campaign's craft at `+0x104 = 0` is unread.

**Why the player saw the grid as static.** The grid lasts a few seconds and, per craft, the glow is off for a random 0 to
about 9 s of it, differently each race. Ours ramped every rival from the race load, so all of them were lit from the
first frame and never changed; it now draws the start delay ("What ours does with the start delay"). What the glow does
after GO is under "In the race".

### What ours does with the start delay (2026-12-16, lane `2048-flare-start`)

`Title::flare`'s `SpriteLaw::Window` carries a `StartDelay` (30 updates a second, 1 in 60, 3.8 s, GO at 5.1 s on the
flare's clock, the native `Ships` roster). `oag_raceplay::flare_start` turns it into one start time per craft when the
race starts: up to 153 draws off a stream of its own from the race seed and the slot, then `+ rand * 3.8`; no choice
means never. The flare's clock is the sim tick, `5.1 + (tick - 272) / 60`, so ours' shorter countdown (272 ticks, 4.5 s)
keeps the original's timing against GO (matching GO to GO is **chosen**: the flare's clock at the HUD's first frame is
unread), and a seek, a restore and every split-screen view agree. It never touches the
simulation's `Rng`, the state hash or a replay. Over 1,000 race seeds, 539 of 7,000 rival craft never light (7.7 %) and
445 grids have at least one such rival; on the 272-tick window without the 0.57 s lead it would be 710 craft and
541 grids.

Where no grid runs:

- Time trial and Zone have one craft, whose own sprite is not drawn.
- A posed capture at tick 0 (`--pose-from`, `--field-from`, `--pose`) stands for a moment mid-race, so every glow is on.
- A respawn resets nothing, and a replay seek lands on the same clock as playing through: a craft that never chose
  stays dark for the race, as the original's does.
- HD-derived craft have no delay: on from the first frame, as measured on the HD Campaign grid.

After GO: see "In the race".

**A second effect, whole-frame dropouts, and it is not the query.** In steady, lit grabs of the centre rival (before GO) the
glow is missing from the whole picture for a single grab, every rival's at once: boot 1 frame 27 (1 of 23), boot 3 frame
38 (1 of 18), boot 4 frames 25 and 33 (2 of 19; frame 34 is the GO frame, also dark). Looked at, the dark grab also loses the
bloom haze around the lights and the hull reads sharper, which is a frame presented before the sprite and glow passes, not a
lower alpha. The game state at the dark grab is the lit one: `+0x190` stays at 0.75 (the clamp) or 0.5, so the draw ran and
stored its alpha. **The query ratio does not explain it**: all eight slots read zero together in about 1 read in 6 (boots 1
and 3) or 1 in 10 (boot 4), and in boot 4, where the read was bracketed (one before and one after each grab), the three dark
grabs read 1.00 on both sides, while the zero reads around frames 21 and 22 belong to grabs with the glow at full strength (red
70). So the zero is a read of the query buffer between its clear and its fill, not a frame without a glow, and the
dropout is on the presentation side (confidence 60, a probable Vita3K capture artefact: three boots, 5 dark grabs of about
60; a fourth boot at `high-accuracy: true` had none in 22 lit grabs, which at a rate of 1 in 12 happens about 15 % of the
time, so it neither supports nor refutes a dependence on that setting; not separated from the game by a second emulator; no
second circuit was read for it, the Modesto frames were not examined for it).

**Omega: checked, differs in its constant.** The v1.07 `eboot.bin` holds no `3.8` anywhere, neither as `f32`
(`33 33 73 40`, which would show inside an x86 immediate too) nor as `f64`, while the same file's code and data are
plain (`ShipEffectsTweaks` strings; `59.999996f`, the substep constant of `EngineFlare_Update`, 8 times). So the start
delay with these numbers is not in Omega's executable (confidence 70); whether it staggers its
craft some other way is unread (its flare draw and update are unread, and shadPS4 gives no memory readout). Ours keeps
HD's law there.

## Not read

- The `Ships`-copy claim has no live memory read; a Vita3K read of `g_ShipEffectsTweaks+0x47c..+0x4bc` would settle it.
- Whether a RAM patch over the submit at `0x8127260c` removes the glow: the A/B that would take this past static reading.
- The batch's fragment program (class 6 of the quad batcher): whether it squares the texel the way `LensFlare_fp` does
  ([lens-flare.md](lens-flare.md)).
- The `full_walk` camera modes 3 and 4 never occurred in "In the race" (every read was mode 11).
- Which camera modes are which. The draw hides the followed craft only in modes {2, 6, 7, 9, 12} and shows it in every
  other; the AI flag only hides non-followed human craft. Ours always skips the followed craft (chosen). In a chase view
  its window is 0 below 12 units either way; finish, replay and photo cameras could differ.
- Whether the camera rows (`FUN_81018768`) are unit: ours keeps HD's 0.75 craft scale on the half-height (chosen).

## In the race (2026-12-16, lane `2048-flare-after-go`)

**The alpha law above is complete: nothing in it reads thrust, speed or the craft's state after GO, and the one term
ours lacks is `view_scale`** (confidence 92). Recomputed from the guest's own memory, `walk * ratio * window * facing *
ramp`, capped at 0.75, gives the stored `+0x190`.

Method: `scripts/vita-2048-flare-probe.py` (`FLARE_NO_RETRY=1`, `FLARE_HOLD=1` for the held runs), Vita3K, own profile
copy, `2048 - Event 2` Queens Mall single race, the walk's own first grid (no Retry), from about 1.3 s before GO to 10 to 15 s after, one read of every term
before and one after each of 110 grabs. A pair is used when both sides draw (ratio above 0.1, facing above 0) and agree
(`+0x190` within 0.03, ratio within 0.05). The draw returns before its store when the ratio is 0.1 or less, so `+0x190`
of a hidden or off-screen rival is stale: the same return skips the walk's retarget, so a hidden flare's walk settles
and stays. Camera rows `0x815cbd80` (position in the fourth), view index `0x815192b4` (-1, read as 0), scales
`0x818af200`. Raw captures (guest memory, so never in a repository): `data/saves/2048/flare-after-go/run{A,B,C}.jsonl.zst`.

```sh
FLARE_NO_RETRY=1 FLARE_HOLD=0 python3 scripts/vita-2048-flare-probe.py OUT.jsonl --out DIR --walk --dismiss-popup \
    --node 295 60 --burst 110 --ram-read x=0x81000000:u32 --oag-game /bin/true --skip-craft-offset
```

under the private-profile environment of [vita3k-capture.md](../../../reverse-engineering/vita3k-capture.md). The save
must have "2048 - Event 1" passed, or Queens Mall is not open (a fresh profile has one node).

| Run | Player | Lit pairs after GO | Within 0.03 of `+0x190` | Same with `view_scale` 1 (ours) | In a window ramp: with / without | `view_scale` |
| --- | --- | ---: | ---: | ---: | --- | --- |
| A | stands | 28 | 28 | 25 | 3 of 3 / 1 of 3 | 0.906 |
| B | accelerator held | 150 | 148 | 81 | 73 of 75 / 8 of 75 | 0.906 to 1.454 |
| C | accelerator held | 153 | 153 | 101 | 57 of 57 / 5 of 57 | 0.906 to 1.493 |

**The centre rival with the player standing** (run A, one run; 43.6 units at GO, ratio 0.51 to 0.65). Ours is the same slot's
terms on `main`, every start forced on, query not computed (it is on the GPU):

| Seconds after GO | Original distance | window | facing | `+0x190` | Ours distance | window | facing | before the ratio and the cap |
| ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| 0 | 44 | 1.00 | 0.98 | 0.50 | 43 | 1.00 | 0.98 | 0.85 |
| 0.5 | 59 | 1.00 | 0.98 | 0.52 | 55 | 1.00 | 0.97 | 0.90 |
| 1.0 | 109 | 1.00 | 0.95 | 0.53 | 93 | 1.00 | 0.98 | 0.80 |
| 1.4 to 1.5 | 172 | 0.80 | 0.97 | 0.39 | 152 | 0.83 | 0.97 | 0.58 |
| 1.85 to 2.0 | 244 | 0.26 | 0.97 | 0.14 | 222 | 0.25 | 0.97 | 0.23 |
| 2.3 to 2.5 | 312 | 0.00 | 0.97 | 0.00 | gone | 0 | - | 0 |

So the original holds about 0.5 for a second after GO and then falls with the distance window. It is not a straight line
from GO, as this page said before. The timing was seen before (boot 3 of "The start delay": 0.55 at GO, 0 at `t100` 7.15
with GO at 5.1; run A reads 0.50 at GO and 0 by 7.38). The two sides time the fall within a few tenths of a second (ours' 1 scale and
slower rival partly cancel here). What differs is the level: the original's ratio of 0.6 keeps the product under the
cap, where its walk shows, and ours reads 1.00 for this slot ("Ratios on the Mall grid") and sits on 0.75.

The nozzle pixel follows the term (run A, 12 x 8 box at the projected flare): mean red 13 to 19 while `+0x190` is 0,
102 to 119 at about 0.5.

**With the accelerator held** the original's field of view widens with speed, `view_scale` reaches 1.49, and a rival's
window moves with it: the far ramp starts at `132 / view_scale` units (89 at 1.49) and the near one ends at
`32 / view_scale`. Across the lit pairs of runs B and C the alpha's standard deviation is 0.23 to 0.26, with 46 to
55 % of them on the cap. Ours' own run held on `main` (not the same trajectory, so context only): its camera widens from
60 to 83 degrees while the distance is taken unscaled.

**The size jitter is -1 to 1, not 0 to 1** (confidence 92). `EngineFlare_Update` draws `+0x254` (the fourth word of
`+0x248`) from its third random-range call, with the bounds -1.0 and 1.0, on every update; 1,760 reads a run span
-1.00 to 1.00 with mean 0.006. The draw's half-height is `2 + 0.5 * jitter + 3 * alpha`, so the original's quad
breathes by half a unit either way every frame. Ours draws 0..1 (HD's): a quarter unit larger on average and half the
swing. `+0x248` and `+0x24c` hold -0.2 to 0.2 and the sprite draw does not use them. Near rivals do not show it: the
`Flare Size Clamp` sets their size.

**Wired 2026-12-16** (lane `2048-flare-view-scale`). `SpriteLaw::Window` carries the 32.5 degree reference and the
jitter's low end as title data. `Race::sprite_flares` takes `tan(vfov / 2)` off the view's own projection
(`1 / p11`), so speed, the player's FOV setting (ours; the original has none) and each split view's shape all reach the
window. HD and Omega keep `Falloff`: nine race pairs of theirs re-render with 0 changed pixels.

Ours' chase view, same event, 960 x 544: the scale reads 0.906 on the grid, as the original's, and 1.39 (83 degrees)
at the top of a held-accelerator run against the original's 1.49 (87 degrees). The two runs are not aligned by
position or speed, so that does not separate a different widening law from a slower craft; ours' gain is the one read
on Pulse PSP and 2048's own is unread.

**Omega: not checkable live (shadPS4 gives no memory readout).** Statically, neither v1.0 nor v1.07 `eboot.bin` holds
32.5 degrees, its tangent or its cotangent as `f32` or `f64`. That does not rule out a scale computed another way; its
flare draw is unread.

## Where the query sits (2026-12-16, lane `2048-flare-view-scale`)

**The original's query centre is inside the hull, not behind the flare** (confidence 90: `FUN_8127035e`,
`EngineFlare_Update` at `0x81271700`-`0x8127176c`, and the live memory of the three runs above).

```text
+0x1f0 = node position + 1.5 * node row 2          ; FUN_8127035e; row 2 has length 0.75 and points to the nose
centre = +0x1f0 - 0.75 * (row 2).x * (1, 1, 1)     ; one component, taken off all three axes
```

On the Mall grid the nodes face -z, so the centre is 1.125 units from the flare toward the nose; with row 2 at
`(-0.75, 0, 0)` the offset from `+0x1f0` reads `(0.562, 0.562, 0.562)`. 1,038 to 1,099 of about 1,760 records a run
match it within 0.01. The rest differ by `speed / 30` (median 0.0332 to 0.0333 units per unit of speed): "The query is
drawn one update late". Two branches no capture took: the flare's `+0x2bc` byte makes the factor
2.0, and the ship's `+0x55e8` byte, with no camera flag `& 6`, takes a further `1.9 * node row 1`
off `+0x1f0`. The draw's own distance and quad use the node position, so only the query (and the block copied to
`+0x200`) takes this offset.

**Wired 2026-12-16** (lane `2048-flare-query`) with the primitive and the lag below, all three together:
`oag_fx::exhaust::hd::sprite_query_centre`. The centre alone, under the flat disc ours drew before, hid three of the
four lit grid rivals.

## The query's primitive: the near face of a sphere (2026-12-16, lane `2048-flare-query`)

Read statically on v1.04, then tested against the captures before it was wired.

| Address | Name | Confidence | Evidence |
| --- | --- | ---: | --- |
| `0x81524974` | `g_RenderPrimitives` (data) | 85 | The `0x328`-byte object `0x81296cf0` constructs (called from `0x81296ecc`); `VisQuery_DrawAll` and the debug draws pass it as `this`. |
| `0x81296a1a` | `RenderPrimitives_BuildMeshes` | 80 | Builds six meshes twice at tessellation 16: a smooth-normal set at `+0x4` and a flat set at `+0x94` (vertex buffers) / `+0x9c`, stride `0x18`. Mesh 1 is 480 vertices and 672 indices. |
| `0x81295336` | `RenderPrimitives_BuildSphereFlat` | 88 | Mesh 1 of the flat set: 16 longitudes by 8 bands of a sphere of **radius 1**, poles on +-y. Its smooth twin is `0x81294b9a`. |
| `0x81297558` | `RenderPrimitives_DrawSphere` | 88 | Builds the matrix `diag(size, size, size)` with the centre as its translation and calls `0x81297020` with mesh index 1. |
| `0x81297020` | `RenderPrimitives_Draw` | 82 | Picks the program from the flags (8 here: the constant-colour one) and the mesh from the index. The word at `+0x30` is of the GXM context and selects the fragment program by multisample mode; it is **not a shape kind**, as this page said. |
| `0x8129e0f2` | `VisQuery_SwapBuffers` | 85 | `g_VisQuery_WriteIndex = 1 - g_VisQuery_WriteIndex`. One caller, the per-frame swap `0x8129417c`. |
| `0x8194c244` | `g_VisQuery_WriteIndex` (data) | 88 | `VisQuery_Set` writes the centre and size into this one of two buffers; `VisQuery_DrawAll` reads `1 -` it. |

So the size a slot holds is a **radius**: `Flare Occluder Radius` 1.2 draws a sphere 2.4 units across. The state, with the
enum values of vitasdk's `psp2/gxm.h`:

- `VisQuery_DrawAll` culls clockwise faces and leaves two-sided off, so the **near** face is rasterised (90, with the test
  below).
- No depth write, and no depth bias: the executable imports no bias call.
- Query `2i` counts with the depth function `ALWAYS` (`0x1c00000`), `2i + 1` with `LESS_EQUAL` (`0xc00000`), and
  `VisQuery_Resolve` divides: **ratio = sphere fragments in front of the scene / all of the sphere's fragments**. What the
  frame clips is in neither count.
- It runs at the end of the pass with layer id 7, after `LensFlare_Draw`, into the native target with 4x multisampling.
  The opaque scene is in the depth buffer by then: track, the craft's **own hull** and every other craft.

**The test, with none of our renderer in it.** A ray caster over the disc's own hull and track meshes, posed from the
guest memory of runs A, B and C, with the camera, the centre and the radius above and no free constant. AG Systems' ships
differ in where the nozzle sits (the memory gives ship 3 apart from 1 and 2, which share it), so each slot's ship is known up
to that:

| Grid slot | A: original | A: predicted | B: original | B: predicted | C: original | C: predicted |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| 1 (145 units) | 0.60 | 0.61 to 0.62 | 0.60 | 0.61 to 0.62 | 0.64 | 0.61 to 0.62 |
| 2 (124) | 0.23 | 0.28 to 0.30 | 0.23 | 0.28 to 0.30 | 0.25 | 0.28 to 0.30 |
| 3 (106) | 0.62 | 0.60 to 0.62 | 0.65 | 0.60 to 0.62 | 1.00 | 1.00 |
| 4 (84) | 0.25 | 0.25 to 0.28 | 0.63 | 0.66 | 0.28 | 0.26 to 0.29 |
| 5 (67) | 0.99 | 0.99 | 0.99 | 0.99 | 0.60 | 0.60 to 0.62 |
| 6, the centre rival (45) | 0.61 | 0.60 to 0.61 | 0.60 | 0.60 to 0.61 | 0.61 | 0.60 to 0.61 |
| 7 (31) | 0.97 | 0.97 | 0.59 | 0.59 to 0.60 | 0.97 | 0.97 |
| 8, the player (4.5) | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 | 1.00 |

The far face is excluded (0.31 to 0.48 where the original reads 0.60 to 0.99). Without the other craft slots 2 and 4
would read 0.62, so they are in the depth buffer. **The ratio is the ship's**: AG Systems 3 shows its whole sphere, 1 and 2
three fifths of it.

### The line-up moves the centre rival

All three runs hold the seven rivals the event authors, two of them AG Systems 3, in a different slot order each time: the
event sets `M_BSHUFFLEGAMEMODEGRID` ([2048-grid-field.md](../../../gameplay/2048-grid-field.md), "The shuffle"). When these
runs were read ours kept the authored order, so ship 3 was always in slot 6, the centre rival, and read
1.00 there; since 2026-12-17 ours deals the order too. No captured run had ship 3 in slot 6 (it was 1 or 2 each time); in slots 3, 5 and 7 the original
reads that ship at 0.97 to 1.00, and at 0.63 in slot 4 behind another craft. Comparing a slot across the two games needs the same ship in
it; the tables below give ours the original's order with a throwaway override.

## The query is drawn one update late (confidence 88)

`VisQuery_Set` writes one buffer and `VisQuery_DrawAll` reads the other, so the sphere sits where the craft was one update
ago, against the scene and camera of now. An update is 1/30 s ("The update rate"), and that is the `speed / 30` above.
Over 127 moving samples of run C the centre of now predicts the ratio 0.23 too low on average, the lagged one 0.015 too
high with a median error of 0.000. At 150 units a second the sphere trails by 5 units, clear of the hull: that is why a
ratio of 0.6 on the grid climbs to about 1 in the second after GO.

About 8 % of the reads in steady flight still fall near 0.6. Whether that is an update the emulator skipped is open.

Ours subtracts `linear_velocity / 30`. Nothing else lags: ours reads the ratio on the frame it draws, the original one or
two frames later.

## The jitter's cadence (confidence 88)

`EngineFlare_Update` draws the jitter once per update, so 30 times a second. Ours holds each draw for two 60 Hz ticks on
2048 (`SpriteTuning::jitter_ticks`) and one on HD. The held tick still takes its number from the craft's exhaust stream, so
everything else drawn from that stream is unchanged.

## Omega has no such query (checked, differs; confidence 72)

Omega is not open in the shared Ghidra project window, so this is a census of both `eboot.bin` files (v1.0 and v1.07).
`RenderPrimitives.cpp` and `EngineFlare_Importer.cpp` are compiled in. The only writers of the PS4's occlusion packets
(`EVENT_WRITE` with events `0x38` / `0x39`) are two copies of the graphics library's query functions (v1.07 file offsets
`0x1fe670`, `0x1fe8e0`, `0x246c20`, `0x246df0`), and **nothing calls them**: no direct call or jump and no address-taking
`lea`, while functions beside the first copy have up to 17 callers. What scales Omega's engine flare instead, if anything, is
unread, and its sun uses a depth-only target of its own ([lens-flare.md](../ps4-omega-eu/lens-flare.md)). Ours keeps HD's
law there.

## The ratio, ours beside the original (2026-12-16, lane `2048-flare-query`)

`2048 - Event 2`, the grid, ours at 960 x 544 with the original's line-up per run, read back from the occlusion target with
a throwaway debug copy. Slots 1, 2, 5 and 7 hold no lit glow of ours at that moment, so ours does not query them.

| Slot, run | `main` before | ours now | original |
| --- | ---: | ---: | ---: |
| 3, A (ship 1 or 2) | 0.87 to 0.90 | 0.64 to 0.67 | 0.62 |
| 3, C (ship 3) | 1.00 | 1.00 | 1.00 |
| 4, A (behind slot 6) | 0.45 to 0.56 | 0.26 to 0.33 | 0.25 |
| 4, B (ship 3) | 0.64 to 0.71 | 0.59 to 0.67 | 0.63 |
| 5, B (ship 3) | 1.00 | 0.99 to 1.00 | 0.99 |
| 5, C (ship 1 or 2) | 0.87 to 0.94 | 0.59 to 0.75 | 0.60 |
| 6, A, B, C: the centre rival | 0.89 to 0.95 | 0.61 to 0.64 | 0.60 to 0.61 |
| **6 with the authored order (ship 3)** | 1.00 | **1.00** | not captured with ship 3 |

**With the authored order the centre rival read 1.00.** AG Systems 3, in slot 6, hides none of the
sphere with its hull; the 0.61 to 0.64 above it needs the original's line-up ("The line-up moves the centre rival").

Slot 5 is lit only near GO; the top of its range, and slot 3's in a longer run, are the first moments of the launch. The
centre rival reads 0.61 to 0.65 at 1080p, 0.62 to 0.64 at 4K and 0.62 to 0.65 at 1080p with the render scale at 50 (a 953 x 540
picture). In a split race, either cut, it reads 0.61 to 0.66 in both views. A rival partly behind another craft differs by up to
0.09 between the two cuts; the cause is not traced.

## The alpha, ours beside the original (2026-12-16)

Lit flares only (ratio above 0.1), every frame. The original is every agreeing before/after pair of the same run. Same
line-up (the override above), accelerator held; not aligned trajectories.

| Grid, the centre rival | mean | sd | on the 0.75 cap |
| --- | ---: | ---: | ---: |
| `main` before | 0.750 | 0.000 | 100 % |
| ours now | 0.552 | 0.014 | 0 % |
| original, runs A, B, C | 0.505, 0.565, 0.510 | 0.005 to 0.015 | 0 % |

| Held after GO, all rivals | n | mean | sd | on the cap |
| --- | ---: | ---: | ---: | ---: |
| `main` before, line-up B / C | 1249 / 1295 | 0.523 / 0.504 | 0.228 / 0.219 | 24 % / 14 % |
| ours now, line-up B / C | 1375 / 1421 | 0.502 / 0.486 | 0.237 / 0.243 | 26 % / 24 % |
| original, run B / C | 150 / 153 | 0.529 / 0.599 | 0.258 / 0.227 | 46 % / 55 % |

The grid agrees. After GO the spread does too, and ours is on the cap about half as often. That is the opposite of "too
static", and it is not the query: the ratio is above 0.95 on 39 to 40 % of ours' reads, up from 16 to 23 %. Where the rivals are,
how far ahead and how often hidden by one another is the races' own; it is not separated here.

**Pairs.** Sixteen 2048 race pairs re-rendered on a copy, `main` against this: 924 to 10,433 pixels change on each, mean grey
by 0.04 at most. The error on the changed pixels falls on 7 and rises on 9, by 1.1 at most (`mall` 28.9 to 27.8): the rivals in
a pair are not the original's ships slot for slot, so a pair does not test this. The ten Zone pairs and the pickup pair, five HD and Fury pairs and four Omega pairs change by 0 pixels.

**Frame cost.** Full Mall grid, 1920 x 1080, RX 7800 XT, two interleaved runs each, the sum of the timed GPU spans: 1.75 ms
before, 1.59 ms now (load average 23 to 60, so GPU timestamps only). With 32 x 32 rays a sphere it was 1.85 ms: that loop runs
after the sun's in the same wave. In a two-player split the two scene passes are unchanged (1.249 and 1.245 ms, load 38 to 62);
the bench does not time the query pass there.

## What ours does, and the pairs (2026-12-14)

`Title::flare`'s `sprite_law` is `Window` on 2048 (`crates/raceplay/src/load/flare_sprite.rs`) and `Falloff`
on HD and Omega; `oag_fx::exhaust::hd::SpriteTuning` reads the constants off the disc. Pinned by
`vita_2048_sprite_flare_ground_truth` and the window-law unit tests; reverting 2048 to `Falloff` turns the first red.
Not implemented: the chromatic dispersion and the depth bias. The occlusion ratio and the 0.2 s ramp are below.
`Flare Size Clamp` is drawn (the bottom edge's NDC length, `0x812724c6`..`0x8127265e`).

Sixteen race pairs re-rendered on a copy of the set, main against this change, mean grey: fourteen fall (by up to
0.21, `tech-de-ra` 12.72 to 12.57), `empire-climb` rises 0.03 and `mall` 0.10 (the open centre glow). The `flares`
column of the ranked thread (the original brighter by 50 or more at x0-720 y140-245, the other boxes excluded) is below
0.2 on 9 of the 13 HD-lineage pairs and `mall`'s set (`talons-junction` 0.11 to 0.02, `moa-therma` 0.23 to 0.11):
`amphiseum` 0.21 and `ubermall` 0.20 sit on the line, `dlc-vineta-k` 0.98, its speed pad 0.75 and `mall` 1.02 are
dominated by other bright differences in the same box. Before the size clamp the far-left rival box ran 9 to 11 grey
bright; with it the rival boxes are at or below main.

## The visibility ratio and the ramp (2026-12-16, lane `2048-flare-occlusion`)

**Why the glow looked static.** `alpha = min(walk * window * facing, 0.75)`: the walk is 0.7 to 1.0 and a rival inside
the window and roughly facing the camera multiplies by about 1, so the product sat on `Opacity Max` for most of the walk
and the noise never showed. On the Mall grid (tick 178 to 298, rival 3 at 106 units, rival 4 at 84, rival 6 at 43) the
old alpha was 0.75 on 37 of 39 readings (the other two 0.72 and 0.73). The walk itself advanced every tick (it never
reset); the clamp hid it. With the query's ratio in the product the value drops below the ceiling and moves.

| Mall grid, rival 4 (84 units) | tick 178 | 198 | 218 | 238 | 258 | 278 | 288 | 298 |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| old alpha, `min(base, 0.75)` | 0.75 | 0.75 | 0.75 | 0.75 | 0.75 | 0.75 | 0.75 | 0.75 |
| ratio read | 0.61 | 0.66 | 0.63 | 0.64 | 0.63 | 0.64 | 0.52 | 0.41 |
| new alpha, `min(base * ratio, 0.75)` | 0.53 | 0.51 | 0.54 | 0.56 | 0.55 | 0.57 | 0.48 | 0.39 |

**How the ratio is found** (shape, place and lag as of lane `2048-flare-query`). The sun flare's occlusion pass (`oag_fx::sun_flare`, shader `sun_occlusion.wesl`) writes one
texel per craft slot next to the sun's, in the same pass, on the frame it is drawn. A 16 x 16 grid spans the sphere's own
silhouette, cut to the view. Each ray that meets the sphere tests the depth of its near face against the scene; the texel is
passes over rays that met it. **So the ratio is a share of the sphere's picture and not a pixel count**, whatever the window,
render scale or split: a test reads one wall at 960 x 544, 1080p, 4K and both split cuts, all within 0.05 of 0.75. The
original's count is of 960 x 544 with 4x multisampling. Nothing is read back to the CPU and nothing waits for the GPU. 2048's
sprite quads leave the shared mesh pass for the sun flare's pass over the resolved scene, depth-tested there against the
same depth (less, no write): `sun_flare.wesl` takes `alpha = min(base * ratio, Opacity Max)`, draws nothing at a ratio
of 0.1 or less, then sizes the quad by `Radius Min + jitter * Max Radius Jitter + Radius * alpha` and the `Flare Size
Clamp`. The CPU hands over `base = walk * window * facing * ramp` (`Sprite::base_alpha`), the jitter and the constants;
every other title keeps its law and its path (the HD grid shots are 0 changed pixels, `anulpha-pass` and
`chenghou-project`). A circuit that clears `Use Lens Flare` still gets the pipeline, with no sun quads.
The ramp is `clamp((time - +0x104) * 5, 0, 1)`; `+0x104` is a random start per craft ("The start delay").

**Ratios on the Mall grid with the flat disc ours drew first** (superseded by "The ratio, ours beside the original"; tick 178; ours read back from the occlusion target
with a throwaway debug copy, not kept):

| rival, distance | ours | original boot 1 | original boot 2 |
| --- | ---: | ---: | ---: |
| 146 | 1.00 | - | - |
| 125 | 0.51 | 0.59 (at 126) | 0.26 |
| 106 | 0.87 | 0.20 | 0.60 |
| 84 | 0.61 | 0.61 | 0.59 |
| 67 | 0.90 | - | - |
| 43 | 1.00 | - | 0.97 |
| 31 | 1.00 | - | 1.00 |

The original's two boots disagree with each other by as much as with ours (0.20 against 0.60 for the same slot), the
grid poses differ, and the original reads a hardware occlusion query that counts raster samples, ours a 32 x 32 grid of
depth probes. The pattern holds: the far rivals are partly hidden, the near ones whole. No constant was fitted.

**What did not move.** The sixteen pairs re-rendered on a copy, main against this change: 0 to 0.2 grey lower in mean
(`mall` 17.20 to 17.19, `empire-climb` 13.42 to 13.41), a few hundred pixels changed on each. The `flares` column
(theirs brighter by 50 or more, x0-720 y140-245, as a share of the box) moves by 0.00 to +0.08 points on every pair: our
glows are slightly dimmer where the original's are brighter, so the column does not close. The remaining gap at the
grid is the long streak across the road: on `mall` the original's line is a dim red (mean red 114 on the line row, 34
over the row six pixels above) and ours a saturated red-orange (160 and 104), about three times the excess with the same
sprite positions and widths. The ratio does not account for it: ours multiplies the same alpha to the same ceiling in
both. Open and unmeasured on this page: whether the batcher's fragment program squares the texel as `LensFlare_fp` does
(see "Not read"), the chromatic dispersion, and the depth bias.

## The fragment program and the batch (2026-12-16, lane `2048-flare-brightness`)

Read statically from `/2048/eboot-vita-2048-eu-v104.elf` (and `patch-v104/eboot.elf` for the instruction streams). Nothing
live: no Vita3K translation of the 0x19f bytes was run, so the confidence figures stay below 85.

| Address | Name | Confidence | Evidence |
| --- | --- | ---: | --- |
| `0x81524930` | `g_SpriteBatcher` (data) | 85 | Written by `FUN_81289d0e` (`DAT_81524930 = param_1`); the first argument of `EngineFlare_Init`'s registration call. |
| `0x81289d0e` | `SpriteBatcher_Construct` | 80 | Builds seven classes of `0x6c` bytes from `manager + 0x8100c` (vertex and fragment program, `kWorldViewProj`, `kDiffuseTexture`, a blend-mode word at class `+0x50`). Class 6 holds `0x819481d8` / `0x819481f0` and looks up `kDepthBias` and `kDispersion`. |
| `0x8128b108` | `SpriteBatcher_RegisterBatch` | 80 | Resolves a texture by path and returns the index of a batch keyed by (texture, blend index, flag, class, flag). `EngineFlare_Init` passes class 6, path `Engine_Flare_Rich.gxt`, blend index 2. |
| `0x8128a9b6` | `SpriteBatcher_Submit` | 80 | Copies the vertices into the class's ring and queues a record `(first vertex, count, batch, dispersion float, tweaks float)`. Callers: `EngineFlare_DrawSprite`, `FUN_811dd33a`, `FUN_8126f3d0`. |
| `0x8128aa8c` | `SpriteBatcher_Flush` | 80 | Per record: binds the class's vertex program (`class + 0x8100c`) and fragment program (`class + 0x81010` is the `SceGxmProgram` of `*(class + 0x81010)`), writes the matrices, `kDispersion` from the record, `kDepthBias` from `g_ShipEffectsTweaks + 0x4bc`, picks the blend variant by the batch's blend index, draws. |
| `0x8128b36a` | `Shaders_RegisterFixedPrograms` | 75 | Registers by name `psys_normal`, `psys_simplegeom`, `cloudshader`, `engineflare_vp` (`0x8152808c`) / `engineflare_fp` (`0x8152a90c`) and `lineshader`, besides the material-pass name hashes. |
| `0x8152808c` | `EngineFlare_vp` (data) | 88 | The registered program, `eboot.elf` program #23 (`vita-gxp.py grep ... kDispersion`). |
| `0x8152a90c` | `EngineFlare_fp` (data) | 88 | The registered program, `eboot.elf` program #52 (`vita-gxp.py grep ... kDepthBias`), 0x19f bytes. |

**The fragment program** (`python3 scripts/vita-usse.py disasm <eboot.elf> 52`):

```text
1  add.f32 r0.x, sa0.x, pa6.x              the interpolated depth plus kDepthBias ...
2  depth r0.x                               ... written as the fragment's depth
5  add.f16 pa4.x, pa2.w, pa8.w              the three texel alphas, summed
6  add.f16 pa4.x, pa4.x, pa10.w
8  pck.f16.f16 pa10.xy, pa2.xw              R from the interpolant-1 texel, G from interpolant 0, B stays interpolant 2
9  mul.f16 pa2.---w, pa4.---x, sa2.---z     alpha = sum * a literal (0x3554 = f16 0.333)
10 mul.f16 pa2.xyz, pa10.xyz, pa10.xyz      the square; alpha is not in the mask
11 mul.f16 pa0.xyzw, pa2.xyzw, pa0.xyzw     times the vertex colour
```

So the colour is `(R1^2, G0^2, B2^2) * vertex colour`, the alpha the mean of the three texels' alphas times the
vertex alpha: **`LensFlare_fp`'s channel layout and square, plus an averaged alpha** (confidence 78: the instruction
stream is read, the operand mapping comes from `vita-usse.py`, which was derived from Vita3K's translator; the literal
`0x3554` as the third literal is read from the program's literal region at file offset `0x52ba50`, which words belong
to `sa2` was not checked). The vertex program raises the vertex RGB to a power read from its literal region (a literal
of `2.2` is there) and writes the dispersion split: the `u` of the three interpolants are `uv`, `uv - split`,
`uv + split`. Both are identities for what the draw submits: the vertex colour is `0xffffff` (any power of one is one),
and the split is `(1 - facing) * 0.3`, zero face-on.

**The blend.** Variant 2 of `FUN_81289bbc`'s table, `0f 11 14 10`: add, `SRC_ALPHA` / `ONE`
([fragment-programs.md](fragment-programs.md), "One blend table that is readable"); the batch's blend index 2 selects it
(confidence 75: the index-to-variant step in `SpriteBatcher_Flush` is read from the decompile, not run). The added colour
is `texel^2 * (alpha_mean * vertex alpha)` per channel at zero dispersion.

**What ours does, and the verdict.** `sun_flare.wesl`'s `SPRITE` branch adds `decode(texel.rgb) * (alpha * texel.a)`
with `decode` the square on 2048 (`square_decode`): **the same colour law at zero dispersion**, so the program is not
the source of the 3x. The claim "our colour follows the original's program" is **true** for the colour and the blend;
the three-fetch dispersion, the mean alpha across them and the depth bias are the program's other terms
(see "Not wired"). The brief's `mall` streak does not come from this draw, below.

**Mips.** The flare texture is loaded through the resource system's GXT loader ([gxt-loader.md](gxt-loader.md): linear,
mip filter on, bias -1.5, for every texture it makes) and the batch only adds clamped address modes
(`SceGxm_8699ECF4`/`FA22F6CC`, argument 2 in `FUN_812aaf58`). `Engine_Flare_Rich.gxt` is 512 x 128 BC1 with 6 levels
(header at `+0x3c`, 43,744 bytes). Ours bound the base level alone with no mip filter; the sprite pass now binds the
file's levels and samples under the title's bias (`Looks::every_texture_lod_bias`), the same chain the other effect
textures take (`lod_bias::finish_effects`). Confidence 80 (the loader is the only `SetLodBias` call site and the flare is
not among the render-target and Zone exceptions). `a_sprite_reads_its_mip_chain_under_the_titles_lod_bias`
(`crates/fx-render/tests/sun_flare_draw.rs`) pins it: binding the base alone turns its first assertion red, ignoring the bias its
last. Effect on the 16 pairs: about 1,000 pixels a frame change (mostly 8 grey levels or less) and the `flares` column
does not move; HD's two grid shots are 0 changed pixels.

### The `mall` streak is not this draw (measured)

The brief's long horizontal streak on the `mall` grid (ours row y 175, red 160, against 104 six pixels above) is on
screen with **every flare draw removed**. One edit at a time on a copy, the row's red at x 560-700 read after each
(76 on the row, 47 to 49 beside it, in the unedited render too):

| Edit (temporary, reverted) | Row y 175 |
| --- | ---: |
| sprite quads discarded in the fragment stage (the glows beside it drop 47 to 44) | 76, unchanged |
| the sprite pass's sun quads (glow, rings, disc, H ray, fan) moved off screen as well | 76, unchanged |
| the H ray alone zeroed | 76, unchanged |
| `lens_flare` (HD-style pass) not encoded | 76, unchanged |
| the PS2-style flare quad (`queue_flare`) off | 76, unchanged |
| the old HD sprite quad (`hd_sprite_quad`), the five spike shapes, the `EF_Main` body each off | 76, unchanged |
| the mag-strip wake off | 76, unchanged |
| **every craft undrawn** (`ship_drawn` false) plus the whole sun pass and the sprites off | 76, unchanged |

So by elimination the line is a scenery draw in ours (a mesh-pass draw that is not a craft), a track-side strip about 140 px wide with a white-pink core and blue ticks, drawn
thin and bright where the original's `mall` frame shows a dim red-purple band about five rows tall (rows 166 to 170,
red 86 to 106 against 75 to 76 beside it). It sits in the grid's far end, which is a different lane's material read
(whatever the track draws there), not this lane's. The summed excess over the row is about the same in both pictures
(ours about +28 on one row, the original about +10 to +15 over five): a thinner, brighter draw of the same light, not
three times the light. That is the lead's number explained as a measurement of the wrong object, not a flare error.

### The `flares` column and the pairs

| Pair | `flares` before | after | mean grey ours before | after |
| --- | ---: | ---: | ---: | ---: |
| amphiseum | 3.02% | 3.02% | 32.35 | 32.35 |
| anulpha-pass | 2.72% | 2.72% | 31.80 | 31.80 |
| chenghou-project | 4.15% | 4.15% | 31.75 | 31.75 |
| dlc-vineta-k | 12.72% | 12.72% | 44.19 | 44.19 |
| dlc-vineta-k-speed-pad | 9.88% | 9.88% | 26.51 | 26.51 |
| empire-climb | 3.77% | 3.78% | 82.60 | 82.59 |
| mall | 5.19% | 5.19% | 61.09 | 61.09 |
| mall-speed-pad | 3.06% | 3.06% | 77.48 | 77.48 |
| metropia | 2.76% | 2.76% | 37.86 | 37.86 |
| moa-therma | 3.88% | 3.88% | 92.27 | 92.27 |
| modesto-heights | 3.05% | 3.06% | 66.72 | 66.72 |
| sebenco-climb | 2.99% | 2.99% | 61.92 | 61.92 |
| sol-2 | 4.18% | 4.18% | 56.98 | 56.98 |
| talons-junction | 0.48% | 0.48% | 48.51 | 48.51 |
| tech-de-ra | 3.05% | 3.05% | 41.39 | 41.39 |
| ubermall | 4.92% | 4.92% | 102.20 | 102.20 |

(Fresh renders of `main` against this branch on copies of the sixteen pairs; the column is the share of x 0-720, y
140-245 where the original is brighter than ours by 50 grey or more. It does not move: the bright half the maintainer
sees is not in the sprite's colour.)

### Not wired

- **Dispersion:** `(1 - facing) * 0.3` as a horizontal uv split of the three fetches, and the mean of the three alphas.
  The VP's secondary program computes `d` and `0.5 d` from `kDispersion` and a literal; which literal register is which
  was not checked, so the second axis of the split is open. Identity at zero, tiny on a rival seen nearly face-on.
- **Depth bias:** the program writes `depth = interpolant + kDepthBias` (`-0.46`); the interpolant is unproven and the
  bias would pull the glow toward the camera, the opposite of this lane's direction.
- **A Vita3K translation of program #52** (`vita3k -s`) to lift the 78 above 85: not run (no Vita3K session in this
  lane); `vita3k -s <program.gxp>` on the 0x19f bytes would do it.

### Cross-title

- **Omega: checked, applies, not wired.** Its `ShipEffectsTweaks_*` names the same settings and the textures are BC7 sRGB
  (the texture unit decodes; [lens-flare.md](../ps4-omega-eu/lens-flare.md)), so the squaring is by the sampler there
  and its own batch program was not read (shadPS4 and the eboot are reachable; no pass of this lane covered it).
- **HD: different law**; two grid shots, 0 changed pixels.

## Cross-title (earlier)


- **Omega: checked, applies, not wired.** The pipeline is shared (`oag_fx::sun_flare`), so a title that gets the `Window` law
  and a tweaks file with `Flare Occluder Radius` gets the ratio with no new code. Its executable registers the same `Flare Start Dist` and `Fade In Dist`
  settings and names two tuning files (`app/data/ShipEffectsTweaks/ShipEffectsTweaks_HDFURY.txt` and `..._2048.txt`);
  which craft reads which, and Omega's own draw function, are unread, so ours keeps HD's law there.
- **HD: different law** (fade out 15 to 30, `cos^32`), measured.
