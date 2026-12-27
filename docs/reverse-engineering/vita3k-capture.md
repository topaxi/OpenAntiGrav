# Capturing a frame of Wipeout 2048 from Vita3K

The first time this project drove the Vita title. Measured 2026-09-16 with
`Vita3K v0.2.1 4095-84184a36` (the Arch package `vita3k r4095.84184a363-1`,
the Qt build) and Wipeout 2048 **EU `PCSF00007` v1.04** with both DLC packs
installed into Vita3K's `ux0/`. That is the same build `data/extracted/vita/
PCSF00007` is extracted from and the same one the Ghidra program
`/vita-2048-eu-v104` is, so a frame captured this way is directly comparable
with the layouts read off the package and with the executable's reading. The
USA base `PCSA00015` v1.00 is installed beside it and runs the same way
(`-r PCSA00015`); it was not used.

What it produced: `oag_2048::hud::ALWAYS_ON` and the Vita coordinate space
`oag_display::space::Space::VITA` - see [2048-hud.md](../formats/2048-hud.md).

## The one thing that did not work, and the fix

**Xvfb cannot present a Vulkan swapchain from a real GPU.** Vita3K creates its
Vulkan device fine on an Xvfb display (it enumerates the Radeon), then fails
`Failed to select proper Vulkan queues. This is likely a bug.` and shows a
`Failed to initialise the renderer.` dialog. The Mesa line above it in the log
is the real cause:

```
MESA: info: vulkan: No DRI3 support detected - required for presentation
```

Xvfb has no DRI3, so radv has no way to present. The OpenGL backend under
Xvfb would be llvmpipe, and lavapipe would be the Vulkan equivalent - both
software, both far slower than the title needs.

**The fix is a headless Wayland compositor on the real GPU with a rooted
Xwayland on top.** Weston's headless backend renders through EGL on the
Radeon, Xwayland speaks DRI3 to it over dmabuf, and Vita3K's X11 window on
that Xwayland presents at full speed - 60 fps in the front end, 30 fps in a
race, on an RX 7800 XT. Nothing touches the user's own session: it is a
separate Wayland socket and a separate X display, so the user locking their
screen mid-capture (which happened) changes nothing.

```sh
# 1. Headless weston on the GPU, its own socket, GL renderer.
weston --backend=headless --renderer=gl --width=1280 --height=800 \
    --socket=wayland-oag94 --idle-time=0 &

# 2. A rooted Xwayland :94 on it. Unset DISPLAY so it does not nest itself.
env -u DISPLAY WAYLAND_DISPLAY=wayland-oag94 Xwayland :94 -noreset -geometry 1280x800 &

# 3. Vita3K on :94 through X11. Both SDL spellings, and WAYLAND_DISPLAY
#    unset: with it set, SDL picks Wayland, connects to the *user's*
#    compositor, and dies with `xdg_surface: must ack the initial configure`.
env -u WAYLAND_DISPLAY DISPLAY=:94 SDL_VIDEODRIVER=x11 SDL_VIDEO_DRIVER=x11 \
    vita3k -c ~/.cache/oag/2048-hud/config.yml -w -r PCSF00007 &
```

`-c <file>.yml` reads a configuration file from elsewhere and `-w` keeps
Vita3K from writing it back, so the user's `~/.config/Vita3K/config.yml` is
copied once and never modified. The copy differs from the user's in five
lines only: `log-level: 2` (the user's `0` is TRACE and floods),
`discord-rich-presence: false`, `show-compile-shaders: false` (that overlay
would land in the frames), `validation-layer: false`, and
`check-for-updates-mode: 0`. `pref-path` stays the user's, which is where
the installed title and its shader cache live.

The log goes to `~/.cache/Vita3K/vita3k.log` and to stdout. Thousands of
`Unhandled SIGSEGV at rip ...` lines on stdout are Vita3K's guest-memory
fault handler doing its job, not a crash - `grep -v SIGSEGV` and read what is
left.

## The game window, and reading it at 1:1

Vita3K's Qt window is 1280x720 with an app list and a log pane; the emulated
screen is a child window of its own, titled

```
WipEout® 2048 (PCSF00007) | Vulkan | 30 FPS (34 ms) | 960x544 | Bilinear
```

and sized exactly 960x544 at `resolution-multiplier: 1` (check with `xdotool
getwindowgeometry`). Capture **that** window, not the root:

```sh
WID=$(DISPLAY=:94 xdotool search --name 'PCS[AF]000' | head -1)
DISPLAY=:94 import -window "$WID" frame.png
```

The PNG is then the Vita's own 960x544 pixel grid with its origin at the
window's origin, so a HUD widget's authored `x`/`y` can be read straight off
it. There is no `xwininfo` on this machine; `xdotool` does the same job.

## Input: three kinds, and two of them need care

- **Buttons** are keyboard keys per the config (`cross=x circle=c square=z
  triangle=v start=Return select=Shift_R`, d-pad the arrow keys, left stick
  `w/a/s/d`, `L1=q R1=e L2=u R2=o`). Send them with XTEST after focusing the
  game window: `xdotool windowfocus --sync $WID; xdotool key x`.
  `xdotool key --window` uses `XSendEvent`, which SDL ignores.
- **Touch** is the mouse on the game window, and **a plain click is too short
  to register.** `xdotool click 1` did nothing on the Game Mode grid twice;
  `mousedown 1; sleep 0.3; mouseup 1` at the same spot opened it. Every menu
  in this title is touch-first - the Game Mode grid, the campaign nodes, the
  Play/confirm buttons - so almost all navigation is taps.
- **Accelerate is R1 (`e`), not cross.** Holding `x` for eighteen seconds on
  the grid left the craft where it was; holding `e` moved it. Square (`z`)
  did **not** fire the held weapon - what does is unmeasured.

A held key is `xdotool keydown e` ... `keyup e` around a screenshot loop.

## Walking into a race on a fresh save

Touch coordinates are in the 960x544 game window, which is at the display's
origin, so they double as root coordinates.

| Step | Screen | Action |
| --- | --- | --- |
| 1 | intro movie, then the title's 3D attract scene | `key Return`, then `key x` |
| 2 | "Access to online features ... requires a PSN account" | `key x` |
| 3 | GAME MODE grid | tap `(295, 162)` Single Player Campaign |
| 4 | welcome text | tap `(882, 480)` the checkmark |
| 5 | campaign map, "TOUCH TO START" on the first node | tap `(487, 270)` |
| 6 | event card (Empire Climb, No Weapons) | tap `(882, 480)` Play |
| 7 | mode description card | tap `(882, 480)` |
| 8 | ship intro | tap `(882, 480)`, wait ~20 s for the load |
| 9 | the race, HUD up, craft on the grid, clock running | `keydown e` |

The first event is a **no-weapons** race. Finishing it (8th is a pass -
"finish the event") unlocks a weapons race (Queens Mall, offensive weapons
only), and after that a time trial (Metro Park, beat 2:10, which Extreme
assist passed at 2:02.95). The fourth event needs 5th place, which assist-only
driving does not reach, so the single-player campaign's Zone event was not
reached. **The HD campaign (DLC) opens its first group at once**: Game Mode,
tap `(477, 162)` HD Campaign, and the `Uplift` group has a Race and a **Zone**
event on Vineta K (`(505, 345)` and `(600, 395)`) with nothing to unlock
first - that is where the Zone frames came from. **Confirm the craft on Select Team before the first Play** (the wrench button `(622, 480)` on the event card, its check mark `(882, 480)`, then the node again):
without it the load stalls at 56 to 75 percent and Vita3K wedges in a loop of `Unhandled SIGSEGV` that ignores `SIGTERM` (`kill -9` by pid), five boots out of five (2026-10-26, `2048-dlc-pair`).

**Pilot Assist: Extreme** is what makes an unattended lap possible. Pause
(`key Return`), tap `(139, 192)` Options, `(296, 322)` Pilot Assist, the
right arrow `(910, 243)` once (Normal to Extreme), `(880, 477)` confirm,
`(880, 477)` resume. With it, holding `e` alone gets the craft round every
circuit tried at about 1:30 a lap, hitting walls for a few percent of shield
each. It also puts the `PilotAssist` HUD icon up, which is why that widget is
recorded as state-gated rather than always-on. Zone needs no input at all.

Pause menu: `(620, 477)` quits (then `(402, 312)` confirms), `(880, 477)`
resumes. Post-race summary: `(710, 480)` accepts.

## Cleanup

`scripts/vita3k-drive.py stop` does this now - Vita3K first so it saves its
pipeline cache, then Xwayland, then weston, and only the pair this tooling's
own `display`/`boot`/`race` started (the same ownership-marker idiom
`scripts/xvfb_display.py` uses for `Xvfb`, never a bare `pkill`). Nothing
persistent is left behind except the campaign save on the user's own
`pref-path` (the events above are now completed on it) and the pilot-assist
option, which is stored in that save.

## `scripts/vita3k-drive.py`, on the model of `scripts/rpcs3-drive.py`

Written 2026-09-20, replacing the twenty-line-each `launch.sh`, `xwayland.sh`,
`shot.sh`, `key.sh`, `tap.sh`, `hold.sh`, `race.sh` this recipe's own pass
used by hand (still under `~/.cache/oag/2048-hud/` beside the frames, and
`strip.sh` still has no Python equivalent - it tiles a capture sequence for
eyeballing, which this recipe's own steps already do one shot at a time).
Subcommands: `display`, `stop`, `boot`, `race`, `shot`, `tap`, `key`, `hold` -
see the script's own module docstring for each.

**`display`/`boot`/`stop` are solid, checked end to end.** `tap`/`key`/`hold`/
`shot` are the same primitives the shell scripts used, individually checked
by driving a real race by hand: `python3 scripts/vita3k-drive.py boot`, then
`tap`/`shot` in a loop watching each frame, reached Metro Park's Time Trial
on this machine's own (already-progressed, not fresh) save and `hold e 6`
moved the craft for a real ~10 seconds (`TOTAL 0.00.00` to `0.10.29`, `XP 0`
to `20`).

**`race`'s own fixed menu walk is not proven reliable unattended**, even
though every primitive it is built from is. It targets Empire Climb the way
this page's own walk-in table does, from a save this fresh - but on this
machine's actual save (already three events in, from this same recipe's own
prior pass), the campaign map's pan position no longer matches the
coordinates, and even the Game Mode grid's own two-tap select-then-confirm
did not reproduce back-to-back inside an unattended run the way driving it
by hand did. `FIRST_EVENT_TAPS`'s own doc comment in the script has the
measurement. `race --hold-seconds N --screenshot out.png` is still the
one-command path to try; `boot` then `tap`/`key`/`hold` by hand for whatever
a session's own save and map actually show is the reliable fallback, no
different in kind from a human adapting the recipe above by eye.

## Reading and writing guest memory, and the 2048 craft teleport (2026-10-07, vita3k-teleport)

**Verdict (2026-11-18, `vita-teleport`): the memory mechanism works (confidence 90) and `place` is built
(`vita-2048-pair.py --walk --track ... --place X,Y,Z,YAW`, "The teleport that works" below). The October
negative below (the ship-index-7 body is not the camera's) was the grid hold, not a wrong body.**

### The mechanism that works: `/proc/<pid>/mem` on a child process

- **Guest address = host address - `0x400000000`** (confidence 90, read on two boots).
  The guest's 4 GiB window is one host reservation; `/proc/<pid>/maps` shows the
  eboot's `rw-p` segment at `0x481000000` for the guest `0x81000000`, and a read of
  `0x481000000` returns the eboot's own first bytes (`30bd10b54ff60030`, the same as
  the file). Heap and data are the `rw-p` ranges inside `0x4605fa000-0x488be8000`
  (about 330 MiB, 240 ranges).
- **Only an ancestor may open it.** `ptrace_scope` is 1 here, so a Vita3K started by
  an earlier command and re-parented to init cannot be read. A tool has to start
  Vita3K itself (`launch_vita3k` in `scripts/vita3k-drive.py`, as a `subprocess`
  child) and keep running; the lane's probe was a small daemon that did exactly that
  and served `R`/`W`/`STOP`/`CONT`/`DUMP` on a unix socket. `place` therefore has to
  be one run: boot, walk to the race, place, photograph.
- **Pause with `SIGSTOP`/`SIGCONT`.** A stop-the-world dump of all 328 MiB takes
  0.5 s, so two consistent dumps a second apart are cheap. A `W` while stopped is
  seen by the guest after `SIGCONT`. A harmless write (rewrite a float with itself,
  then a 3-unit y offset on a body) was read back exactly.
- `scripts/vita3k-drive.py` now honours `OAG_VITA3K_CACHE` and `OAG_VITA3K_CONFIG`
  so a second instance has its own pid file, frames and config.

### The gdbstub does not do this (negative, confidence 85)

`gdbstub: true` in the config opens port 2159, **accepts one connection and then the
listener is gone**. `?` answers `S05`, `m<addr>,<len>` reads guest memory and `g`
returns zeros. After `vCont;c` (plain `c` is unsupported) the stub never answers again:
`m`, the `0x03` interrupt and an empty packet all time out for the rest of the race, so
there is no way to pause a running guest. With the stub enabled the guest also starts
halted until a client sends `vCont;c`. Use `/proc/<pid>/mem`.

### Traps

- **A `:95` that already answers is not yours.** `xdpyinfo -display :95` succeeded on
  this machine because the user's `xwayland-satellite` session accepts any number;
  `display` reported "already up" and would have put Vita3K on the maintainer's
  desktop. Use a number that gives `unable to open display` first (`:96` here).
  Since 2026-11-18 `vita3k-drive.py`'s `bring_up_display` refuses a display that answers
  without its own ownership marker (exits with the reason) instead of reusing it;
  `OAG_VITA3K_FOREIGN_DISPLAY=1` allows a foreign one deliberately. The maintainer's
  desktop session ended five seconds after a member's ad-hoc kill line during a Vita3K
  retry loop that day; the scripts were audited and only signal their own children, so
  the cause stays unproven, but no tool reuses a display it did not start any more.
- **A pref-path of its own**: `ux0/app`, `ux0/addcont` and `ux0/license` symlinked
  from the real one, `ux0/user` copied (4 MiB), config copied with `pref-path` and
  `audio-volume: 0` changed. The save in the copy is the user's progress, so the HD
  campaign's Vineta K race (`(477,162)` Game Mode, `(505,345)`, `(882,480)` twice)
  is reachable from it.
- **A guest write to a render copy is overwritten within 0.1 s, but only while the
  craft moves.** A craft resting on a wall shows no overwrite for a second or more,
  so "the write stuck" proves nothing there.
- **Restart the race to get a still grid**: pause (`Return`), tap `(750,480)`, then
  `(402,312)`. The countdown stands for about 4 s starting 4.5 s after the tap.

### What was found about the 2048 craft (Vineta K, EU v1.04)

| Fact | Evidence | Confidence |
| --- | --- | --- |
| Craft array `0x818a6bf8`: 8 pointers, vtable `0x81511d00` | the only 8-pointer array with one vtable and objects 0x6000+ apart that sits in the eboot data; positions read through it are all on Vineta K | 70 |
| `ship+0x7060` is `0` on exactly one ship (index 7 on this boot), `0xffffffff` on the other seven | diff of the eight objects' first 0x8000 bytes (HD has the same role word at `+0x7a60`) | 70 |
| `*(ship+0x5f84)` is a body whose `+0x08/+0x18/+0x28` are three unit basis rows (w 0), `+0x38` is the position (w 1), `+0x48/+0x58/+0x68` the transpose, `+0x90` a vector that reads as linear velocity | `camera.md` already documents `bodyPos = *(*(ship+0x5f84)+0x38)`; the layout read live on all 8 ships | 65 |
| The same position appears as 0.75-scaled rows then a position in 35 render-side copies (`0x874a8a30`, `0x82252b00`, `0x815f0d68` in the eboot data...) | `g_craft_scale` is 0.75; all 35 were rewritten to a unique value and snapped back | 80 |

**The unresolved part, and why `place` stopped here (superseded 2026-11-18 by "The teleport that works" below: the pull-back was the grid hold).** Writing the body at `+0x38`
(position, basis, transpose, zero `+0x90`) is accepted and the body hovers and
settles with no respawn, but **the body of ship index 7 is not the craft the camera
follows**: with the visible craft at `(-728, 5.3, -178)` the body read
`(-819, -148, 81)` and did not move, the seven others raced at 80-100 units/s, and
after a teleport to an AI's pose it was pulled back to the visible craft's old
place within 2 s (`-645,36.7,-240.7` to `-769.8,-4.7,-161.1`). Either index 7 is a
ghost or an inactive eighth entity and the player body is reached another way, or
the body is slaved to the visible craft. The visible craft did not respond to a
held accelerate in the last test either (copy delta 0 over 0.4 s), so the "player
moves under my input" discriminator was never obtained on this boot. Not tried:
a match of the visible craft's copies against a body field, steering-only input
(which changes the player and no AI), a stable chain from a pointer to the body
stored in an object the camera rig reads (`Ship_UpdateCameraRigs` at `0x811bd89a`).

**Coordinates.** Vineta K in 2048 is not at HD's coordinates: the grid sat near
`(118, 35, -97)` (slot centre, forward along `-x`) against HD's `(6, -52, -196)`.
No transform to `oag-game` was measured: our build could not resolve the DLC's
Vineta K entry name (`Data\art\published\environments\<stem>\track.vex` with
`vineta`, `vineta_k`, `vinetak`, `vinetta` all missing), so no pair was taken.

### The teleport that works (2026-11-18, `vita-teleport`)

**The player's body is the one whose ship has the role word `ship+0x7060 == 0`**, with `*(ship+0x5f84)` a unit-basis body
(`find_player_body`, `scripts/vita-2048-pair.py`; confidence 85: two boots, the written pose is where the chase camera and the drawn
hull went). The ship's index in the craft array differs per boot, so it is found by the role word, not by index 7.

**Why October saw a body that "was pulled back"**: for the first ~3.8 s after the HUD's first frame (the grid hold of the countdown) the guest
rewrites the body to the grid pose every tick. A write every 4 ms from a thread of its own sees 113-114 reads pulled off the pose in that window
and none after it (two boots: the last at 3.79 s and 3.77 s of 17.5 s and 17.7 s; the pulled-back position is the grid slot,
`(355.1, 2.1, 253.5)` against the pose, 1,260.2 units away). After it the body holds: velocity written zero every write, the guest
neither falls nor respawns it, `read back == written` exactly, and the largest move between two writes over the three grabs is 0.000.
So `place` writes basis rows, position, transpose and zero velocity every 4 ms from the first frame and grabs after `--place-settle 15`.
The earlier refusal ("1,271.7 units over 1,281 writes") was the first read before the first write plus this grid window, now measured
over the grabs only (`window_drift`, whole-run `max_drift` and the pulled-off times are kept in `pair.json`, `original.placed`).

**Attitude and coordinates**: the basis rows are ours' `--pose` rows for the same X,Y,Z,YAW (`rpcs3_place.our_attitude`), and **no transform
between 2048's coordinates and ours' is needed on Altima**: with the body written at ours' pond pose `-250,-8,1372` the original's chase
camera shows the same scenery as ours at that pose (the cave wall, the track edge, the pond with its boat, the green pad; two boots), to within the sprung camera's offset (the original's camera is not rigid, ours' is). Confidence 85 for Altima; other circuits
unchecked. The hull shake is patched out (`pair.json`, `original.hull_shake`); the camera tripod shake is still on and the two frames
show no visible shake at the grab.

**What a player sees**: the original's craft is centred below the camera on the pad-side of the pond, as the player's would be at that
place; the HUD reads 0:12.0 (a race running, the countdown long over), position 8/8. The pond is in view: a near-black flat basin with the
boat, a smooth shore gradient (no glints, no speckle). Ours at the same pose has the same basin and boat but a stippled grey-white speckle
along the shore (water.md, 2048, Open 4a).

**Clock and Park (2026-11-18, `vita-water-pairs`)**: the place path's scenery clock now picks the group that advances
(`ghidra/functions/vita-2048-eu-v104/world-clock.md`, "The place path took a constant"); the 2.0039 s of the first pair was a fixed node. A
second Altima pose (`-250,25,1385` yaw -15) held and matched on its first clean boot. **Park's `1000,200,-3500` is refused by the hold**
(the guest pulls the body 725 units at 200 up: out of bounds above the track), and the Race-cell route loaded Park first time. Boots hang on
"Sony Computer Entertainment presents" about every second launch (two in a row here: the watchdog's 150 s silence stops it; a third clean).

**Running a private instance that hangs** (2026-12-23, `altima-vineta-originals`): 13 attempts in a
row ended without a pair and the next 6 all produced one. No cause was isolated (load averages ran 10
to 55). What the working runs did before each boot: stop the display (`vita3k-drive.py --display N
stop`), kill any leftover `vita3k` of your own by PID with `-9` (it ignores `SIGTERM` once hung) and
delete `$XDG_CACHE_HOME/Vita3K`; the same steps were also used before some failed ones.
One walked race can hold further poses: the body hold is repeatable in the same process, a pose off
the road included.
**Not traced**: the chain from `Ship_UpdateCameraRigs` (`0x811bd89a`) to the body is not read (the picture and 14 and 38 hull matrices at the
pose in the three scans are the evidence, not the chain), so nothing here is a rename (next: trace the camera rig from `0x811bd89a` to the body, then name the craft array `0x818a6bf8` as data); `camera.md` already has `bodyPos = *(*(ship+0x5f84)+0x38)`.
A steering-only discriminator was not needed.

**2026-12-08 (`vita-place-fix`): the role word is not the player's mark on the campaign events; `ship+0x5578` is.** `--place` on Empire Climb
(Event 1, `--node 190 25`, pose `330,28,1640,0`) died at `find_player_body` with "8 craft with role word 0 and a unit basis" on every boot
(the ec-glass lane's three and this lane's two census boots), and so did Queens Mall (Event 2, the default node; one boot). A census of the craft array every
0.5 s from the HUD's first frame for 14 s (`--census-seconds`, `craft_census`) shows **`ship+0x7060` is 0 on all eight craft for the whole window** (not
read too early: no change at 0 to 14 s), every body a unit basis, no craft is off the array. A diff of the eight ships' first 0x8000 bytes (the same
method as the table above, three times of one boot) finds the player as the one ship that differs from the other seven in 140 words:
slot 7, the grid's last place (8/8 on the HUD; at `(295.9, 8.3, 1223.1)` against the field's `z` 1243 to 1364), with **`ship+0x5578` 0 against 1 on the
seven others at 0 s, 3 s and 8 s**, and the AI-state words from `+0x1ac` (pointers `0x873b99b8...` on the AI craft, 0 on the player) empty. Queens Mall reads
the same split (slot 7, `ai_flag` 0 against 1, position `(661.5, 262.2, 1400.3)` the back of the grid; role words all 0). The earlier "index 7 on this
boot, 0xffffffff on the other seven" read (Vineta K, then Altima) did not carry to these two events: the role word reads as a fixed 0/0xffffffff split
only on the boots that table was made from, so it is **a cross-check, not the discriminator** (confidence 40 that it is a local-slot word at all; what
sets the others to 0xffffffff on those boots is unread, a Retry in the walk being one candidate, not tested). `find_player_body` now selects the
craft with `ship+0x5578 == 0` and a unit basis (exactly one required), and refuses when the role word does single out one craft and it is another.
Confidence 80 that `+0x5578` is the player's mark on campaign races: two events, three Empire Climb boots and one Queens Mall boot read after the fix's field was known (ship diffs of one boot), and it is the craft the camera and hull follow (below);
the field's meaning ("is AI driven") is unnamed, unread in Ghidra, so nothing is renamed.

**The place then ran end to end, twice** (Empire Climb, pose `330,28,1640,0`, `--place-settle 4`; boots at 74 s each, `pair.json` `original.placed`): body written
and read back at the pose, `window_drift` 0.057 and 0.020 (limit 2.0) over the three grabs, 27 and 13 drawn-hull matrices at the pose, the picture
the pose's own (the glass ramp, the statue and the red marker, in the chase camera's spring offset; player 7/8 and the clock at 0:04.4 in the original's HUD,
ours' HUD shows none). The grid hold pulled the body back to the grid slot `(295.9, 8.3, 1223.1)` until 1.38 s and 1.40 s after the hold's start (the 3.8 s
of Altima is counted from the HUD's first frame; the census had spent about 2 s of it here). **One boot at `--place-settle 15` was refused**
(419.79 units, pulls at 8.04 s and 16.06 s of the hold, the second inside the grabs): something pulls this pose's body back every 8 s on this circuit; and a
second boot at settle 15 (same pose) read the same pulls at 8.00 s and 16.02 s of the hold, **both to `(285.9, 14.1, 1222.8)`**: 10 units and 5.8 up from
the grid slot `(295.9, 8.3, 1223.1)`, not a track respawn at the pose and not the grid hold's exact write; that boot's grabs fell between pulls (window_drift 0.0).
So the guest rewrites the body to a point beside its grid slot every 8.0 s (the writer is unread; confidence 65: two boots, same period and target, one pose).
`place_main` now refuses `--place-settle` of 6.5 s or more with that reason (`--allow-long-settle` overrides); the default 3 s and the 4 s used here stay under it.
A second latent fault surfaced on this route and is fixed: `pick_advancing_clock` indexed an empty node group (`IndexError`, a group whose addresses
were not kept); an empty group now reports no step.

### The guest sets the height of a held craft (2026-12-27)

A held pose can stay a fixed distance off, and no faster write removes it. Moa Therma lap-33 (a magstrip-banked place, `up.y` 0.08): the pose written,
one tick later the body is at `pose + 0.96 * up` exactly, velocity still zero, the basis rows unchanged (confidence 90: swept on a live guest with the
craft written `k * up` off the pose, `k` from -3 to 12, the step is `0.96 - k` at every `k`; 20 writes read the same `(0.776, 0.081, 0.559)`).
The drawn hull matrices sit at `+0.96 * up` too, under a hold at `k = 0` and at `k = 0.96` alike, and the two grabbed frames are the same picture.
So the guest places the craft at a height over its floor in one tick. That it is the magstrip's hover height is a guess from where the steps show
(the seven places that stepped 0.96 all have `up.y` under 0.6); the writer is not read.

This was the constant drift `window_drift` 0.96 of seven tour places, and a shift of the whole picture (the original's camera follows the raised
craft, ours did not): at `pose + 0.96 * up` ours' Moa lap-33 goes from mean grey 33.2 with the best shift at (-2, 18) px to 8.0 with no shift.

`place_main` therefore moves the pose to where the guest keeps it (`rest_pose`): it holds the pose, lets it settle for a second, takes
the moves the hold sees over the next second, and shifts the pose by their median along the craft's up axis until nothing past 0.02 is left.
Ours renders at that same pose. `pair.json` `original.placed` records `pose_requested`, `rest_steps` and the held `pose`; the hold check is
`window_drift` under 0.05 (it was 2.0). A place with no step keeps its pose. The offset is between our line-derived place and the original's
ride height there, not evidence about our physics.

Two traps, both seen: reading a probe a fixed 0.3 s after one write (nine ticks, no rewrite) takes in the craft's own forward creep, and one
pose walked 27 units down the track; and working out ours' attitude at the moved pose leaves the body unheld for some seconds, after which the
first moves are stray (-0.21 where the settled answer is 0), which made the pose alternate between two heights for ever.

The eleven places taken again with the rested pose (2026-12-27, Vita3K v0.2.1 4285; mean absolute grey difference against ours, best
whole-picture shift in px; ours built at `2bd5089`).
Subway was taken with the method above. The other ten were taken with its first form (the median of three single writes, each read at the
first move, shifting the whole 3-D step): their off-axis part, `pose - pose_requested` less its share along up, is at most 0.063 units
(Capital Reach lap-83; Queens Mall 0.020, Rockway lap-83 0.014, 0.000 at the rest):

| Place | Drift before | Moved along up | Grey before | Grey after | Shift before (x, y) |
| --- | --- | --- | --- | --- | --- |
| Queens Mall lap-67 | 731.8 (refused) | -0.624 | 17.7 | 5.6 | 0, -26 |
| Moa Therma lap-33 | 0.96 | 0.960 | 32.8 | 9.1 | -2, 17 |
| Sol lap-33 | 0.96 | 0.962 | 24.0 | 13.3 | 0, -3 |
| Subway lap-33 | 0.96 | 0.960 | 19.5 | 14.1 | 0, 1 |
| Empire Climb lap-67 | 0.96 | 0.960 | 16.7 | 7.0 | 0, 2 |
| Metropia lap-50 | 0.96 | 0.960 | 16.4 | 10.5 | 0, 2 |
| Empire Climb lap-83 | 0.96 | 0.960 | 13.7 | 4.6 | 0, -6 |
| Moa Therma lap-17 | 0.96 | 0.960 | 13.6 | 6.6 | 0, 0 |
| Rockway Stadium lap-67 | 0.65 | 1.103 | 20.0 | 13.6 | 0, 3 |
| Capital Reach lap-83 | 0.40 | 0.877 | 19.2 | 18.3 | 0, 0 |
| Rockway Stadium lap-83 | 0.33 | 0.785 | 20.7 | 18.5 | 0, 0 |

After: drift at most 0.0002 and shift (0, 0) at all eleven. So the camera needed no separate fix.
Not settled by this: Sol lap-33's red and white panels are still dim in the original and bright in ours, and no `--world-clock-offset` from
-30 to +30 s changes them in ours. Rockway Stadium lap-67 matches best 3 s past the clock read (whole-picture grey 13.9 to 12.0, repeating
every 25 s), so its clock read or our phase is off by that much. Four places outside the eleven had drift past 0.05 before and were not
taken again: Unity Square lap-83 (0.133), Downtown lap-83 (0.122), Talon's Junction lap-67 (0.098), Tech De Ra lap-33 (0.071). The pairs before had a different grab time and
world clock each, so a grey change mixes the pose with the animation phase where the shift was already 0.

**Booting Vita3K for this**: it hangs on the Sony card or stops at 56 % of a race load on many boots, far more under a load average past 25;
one circuit took four boots. Keeping `$XDG_CACHE_HOME/Vita3K` between boots is right for the load stall: with it deleted each time, Subway
stopped at the load three boots running.

**Omega**: not checkable (shadPS4 has no guest memory readout).

**Omega** (CLAUDE.md, 2048 and Omega): shadPS4 is **not checkable** (no guest memory readout, `compare-page.md`, clock census). The native
`wipeout_pc` port's memory is readable through `/proc/<pid>/mem` of the launching process, so the same write is **open**, not tried:
Omega's body layout (8-byte pointers) is unread.

**HD:** the same body shape as
`rpcs3_place.py` (basis rows, w-0 rows, position w 1, transpose after them), with
different offsets and little-endian; the role-word trick carries over.

## A private profile, and a walk that waits on the screen (2026-10-22, pairs-2048)

`scripts/vita-2048-pair.py` drives everything below; the recipe it replaces `vita3k-drive.py race` with is in `docs/tools/compare-page.md`, "2048 (Vita) pairs".

- **A private profile needs four things.** `pref-path` at a directory of its own whose `ux0/app`, `ux0/addcont`, `ux0/license` and the other `ux0` entries are
  symlinks to the real ones and whose `ux0/user` is a copy (4 MiB; the save in it is the maintainer's progress, which opens the campaign map), a **copy of
  `ux0/temp/apps.dat`** (without it one launch of `-r PCSF00007` answered `CLI parsing error: --installed-path: PCSF00007 not in {}` and exited at once, after three
  that had worked), a private `HOME` (the shader cache is `~/.cache/Vita3K/shaders`, 39 MiB, copied there so a first race does not compile everything) and
  `SDL_AUDIODRIVER=dummy` (`audio-volume: 0` still opens a PipeWire stream).
- **Four more traps on a fresh private `HOME`** (2026-10-26, `2048-queens-offset`):
  - `-r PCSF00007` is looked up against `$XDG_CONFIG_HOME/Vita3K/config.yml`, else `$HOME/.config/Vita3K/config.yml`, **not against `-c`**: with
    neither present the answer is `CLI parsing error: --installed-path: PCSF00007 not in {}`. Copy the private config to
    `$HOME/.config/Vita3K/config.yml`, and do not export `XDG_*` to Vita3K (`vita3k-drive.py` drops them for a private instance).
  - Without `~/.cache/Vita3K/shaders` in that `HOME` the first boot compiles shaders for minutes (the intro and the load look hung).
  - **`gdbstub: true` halts the guest at the connect, serves one connection per launch, and refuses the next (`Connection refused`).** `D`
    leaves it halted; `vCont;c` resumes it, and the game still sat on the intro or at 56 % of the first load in three of three launches. Use
    `/proc/<pid>/mem` of a Vita3K you launched as a child (`vita3k-mem.py`, or `vita-2048-pair.py`'s `patch_hull_shake` for a write).
  - One launch of 12 sat on "Sony Computer Entertainment presents" with the GPU thread busy until killed, with no stub involved. Relaunch.
- **The title screen**: about 8 s after the window appears `Return`, then three `x` at 4 s spacing reach the Game Mode grid with the PSN prompt gone.
- **Single Player Campaign opens on the first tap** of `(295, 162)` and shows the campaign map straight away on a save past Event 1; HD Campaign `(477, 162)` the same (re-measured 2026-10-26, `2048-mode-tile-single-tap`, which corrects an earlier "the first tap highlights the tile"; a second tap lands on the map). The pad does nothing on this grid.
- **Screens are told apart by mean luma** of a 96x54 grey copy: menus and the loading screen 0.7 to 0.9, the ship flyby and the race 0.2 to 0.4, the pause menu 0.53; the race
  HUD is the one dark frame with 150 or more pixels at or above 235 in the 150x70 box at `(10, 8)` ("LAP" and "TOTAL").
- **The countdown**: after Retry the HUD's first frame comes 2.4 s after the confirm tap, the camera sweeps in for about 0.5 s, and the clock reads `0.00.00` for the
  next ~4.5 s. `import -window` takes a frame in about 0.16 s.
- **Metro Park's Time Trial never finishes loading** (56 %, three boots, with and without a private `HOME` and a dummy audio driver; the log's last line is a missing
  `TrackProfiles/park_Profile.xml` and nothing is opened after it). Events 1 and 2 of the campaign load in 20 to 30 s. Not investigated further.

## A boot that stalls (2026-12-14, `2048-moa-live-read`)

Five `vita-2048-pair.py --walk` boots on Vita3K v0.2.1 4285-885f9168, load average 15 to 45: two reached the grid, three did not.

| Stall | Seen | What it is | Action |
| --- | ---: | --- | --- |
| white "Sony Computer Entertainment presents" card, never changes | 2 | emulator hang: the log stops after the title's `stringtable.xml` lookups. Not the walk's key presses and not the intro movie | relaunch |
| campaign event card stays, Play taps do nothing, three identical frames | 1 | not determined | relaunch |

No setting that avoids either is known. The walk now ends such a run at once: it says which screen it stopped on and kills the
Vita3K it launched (`boot_stalled`), since a hung instance left running is attached to by the next run, unpatched (no hull-shake
patch, no memory access). **Retry policy: up to three launches, one at a time, each watched**; a boot costs about 2 minutes either way.

## RenderDoc: the passes of one frame (2026-10-27, lattice-final)

What Vita3K draws, pass by pass, with every target's format, every blend state and every bound
texture. It answered "what makes the 2048 lattice about half ink" in one capture
([canvas3d-lattice.md](../ghidra/functions/vita-2048-eu-v104/canvas3d-lattice.md), "Wired").
`renderdoc` 1.46 (`renderdoccmd`, `qrenderdoc`; Arch `renderdoc`), Vita3K on Vulkan.

1. Bring the display up as above (`vita3k-drive.py ... display`, own `:9N`), then start Vita3K **through
   renderdoccmd** instead of directly, with the private profile of the pair scripts:

   ```sh
   env -u WAYLAND_DISPLAY -u XDG_CONFIG_HOME DISPLAY=:98 SDL_VIDEODRIVER=x11 SDL_VIDEO_DRIVER=x11 \
       VK_LOADER_LAYERS_DISABLE='*lsfg*' \
       renderdoccmd capture -c <dir>/title -d <cache dir> vita3k -c <config.yml> -w -r PCSF00007
   ```

   The game window gets a "Capturing Vulkan. F12, PrtScn to capture" overlay (it lands in
   `import -window` grabs, and the first lines of the picture; fine for passes, not for pixel
   comparison against the pairs). The `lsfg` implicit layer printed loader errors in other runs; the
   disable above keeps it out.
2. Walk to the state (the intro movie swallows the first `Return`; at the settled title it is about
   45 s after launch on a loaded machine), then trigger the capture **with a held key, not a tap**:
   `xdotool windowfocus --sync $W; xdotool keydown F12; sleep 0.3; xdotool keyup F12`. The overlay says
   `1 Captures saved` and the `.rdc` (about 48 MB) appears in the `-c` directory.
3. `renderdoccmd convert -f x.rdc -o x.xml -c xml` lists the API calls (about 440 chunks and 11 draws
   at the title, 770 KB) and is enough to count passes. For targets, blend, textures and shader
   constants run `scripts/vita3k-rdc-passes.py` inside `qrenderdoc` (above). **The first start of
   `qrenderdoc` in a fresh `HOME` opens an "Anonymous Analytics" dialog that blocks `--ui-python`**:
   click the "Do not gather" radio and OK once (`xdotool mousemove 368 517 click 1`, then
   `mousemove 800 556 click 1` at 1280 x 800); the script runs after that. `--python` runs before
   the UI and has no `pyrenderdoc`; `--ui-python` does.
4. A Vita3K frame is **several render passes**: a 960 x 544 `R16G16B16A16_FLOAT` scene target, a bloom
   chain (480 x 272, 240 x 136), a composite into a 960 x 544 `R8G8B8A8_UNORM` target, the page's UI
   over it with alpha blending, and the **scanout** pass into the `B8G8R8A8_UNORM` swapchain (one
   4-vertex draw with push constants, Vita3K's own screen filter, no colour change: the captures'
   grey is the composite's, not the scanout's). Guest textures reach the GPU as host `RGBA8`
   (PVRTC-II is decoded on the CPU, with the whole mip chain) and BC2 for DXT.
5. The game's own fragment programs keep their constants behind a physical-storage-buffer pointer
   (`buffer_addresses` in the `renderFragInfo` block): RenderDoc's constant view shows the pointer,
   not the values. A transfer law is therefore read by regression between the saved targets (scene,
   bloom, composite output), as `canvas3d-lattice.md` does; a constant itself needs the guest
   memory read (`vita3k-mem.py`).
6. **`export-textures: true` in Vita3K's config wedged the boot** on the "Sony Computer
   Entertainment presents" screen (GPU thread spinning, no `textures/export` directory appeared) twice
   of two; a RenderDoc capture is the working way to get Vita3K's decoded copy of a texture.
7. `Vita3K` ignores `SIGTERM` when wedged: `kill -9` by pid. A second launch while one is still
   starting opens a second emulator on the same profile; check `pgrep -a vita3k` before relaunching.

### Under a pair script, and reading one target (2026-12-08, `2048-atlas-renderdoc`)

A pair script (`vita-2048-pair.py --walk`) launches `vita3k` itself and writes the guest's memory through
`/proc/<pid>/mem`, so the capture has to wrap that launch and keep the game a descendant of the script's pid:

- Put a wrapper first in the launch: `renderdoccmd capture -w -c <dir>/title -d <cache dir> /usr/bin/vita3k "$@"`. **`-w` is
  required**: without it `renderdoccmd` forks the game and exits, the game is re-parented, and the harness's `/proc/<pid>/mem`
  write fails (`FileNotFoundError` on the wrapper's pid, then `PermissionError` on the game's under `ptrace_scope`). The
  harness's `PATH` is reordered (`/usr/bin` first), so a `PATH` wrapper is skipped silently: hook `subprocess.Popen` instead
  (a `sitecustomize.py` on `PYTHONPATH` that swaps `args[0] == "vita3k"` for the wrapper and then points `Popen.pid` at the
  game's own pid, found by its `-c <config>` command line).
- Walk to the race, `xdotool keydown F12; sleep 0.4; xdotool keyup F12` on the game window, read `<dir>/title_frame<N>.rdc`
  (about 400 MB). Under capture a boot stalls about half the time (the "Sony presents" card, a campaign map at 1 fps with the
  node tap lost, a load stuck at 75 %): kill that boot by pid and start again; three of six hooked boots stalled.
- `scripts/vita3k-rdc-atlas.py` (inside `qrenderdoc`, the same `--ui-python` route as `vita3k-rdc-passes.py`) finds the 128 x 128
  target's draws and saves its texels: `ship-shadows.md`, "Read from a RenderDoc capture". `qrenderdoc` needs a GL display:
  it segfaults on Xvfb, runs on the weston + Xwayland pair.

## A fresh profile on a new machine (2026-11-11, `gallery-2048`)

Set up and driven as far as the front end; **taps do not register until the firmware's `vs0/` is in place** (below; resolved 2026-11-12, "Firmware that works").

- **A persistent pref-path outside Vita3K's default**, `data/saves/2048/vita3k/` (the same shape as the other titles' saves): a copy of
  Vita3K's default `config.yml` with `pref-path` set there, `show-welcome: false`, `warn-missing-firmware: false`, plus the five
  overrides above (`log-level`, `discord-rich-presence`, `show-compile-shaders`, `validation-layer`, `check-for-updates-mode`), one
  copy at `<private HOME>/.config/Vita3K/config.yml` (what `-r` resolves against) and one at `OAG_VITA3K_CONFIG`. Run every
  Vita3K command with `env -u XDG_CONFIG_HOME -u XDG_DATA_HOME` and a private `HOME`: without it the install went to
  `~/.local/share/Vita3K` (1.6 GiB moved by hand afterwards). `XDG_CACHE_HOME` decides where the pipeline cache and
  `vita3k.log` go (`~/.cache/Vita3K` by default; set it under `data/saves/2048/` so the cache is reused).
- **Installed state**: DLCs sit in `ux0/addcont/PCSF00007/DLC<n>W2048PACKAGE/`, the patch is merged into
  `ux0/app/PCSF00007/` (`data1.psarc`, `data2.psarc`). Reuse that pref-path; the install itself is not described here.
- **It boots without the firmware** (the welcome dialog and the "Firmware is not fully installed" dialog are what
  `show-welcome` and `warn-missing-firmware` switch off; `Launch Anyway` otherwise): title, PSN prompt and the Game Mode grid draw,
  and keys reach the game.
- **A tap does not register without the firmware.** Every variant failed the same way on three boots (hold times 0.2 to 0.8 s,
  moves before and during the press, buttons 1, 2 and 3, `T`, `SDL_MOUSE_TOUCH_EVENTS=1`): XTEST clicks reach the Qt search
  box, keys reach the game, the Game Mode grid does not move. The log has
  `Missing file at sys/external/libsystemgesture.suprx` followed by `Unimplemented sceSystemGestureCreateTouchRecognizer`,
  `...UpdateTouchRecognizer`, `...GetTouchEventsCount`: 2048 reads taps through SceSystemGesture, which is a firmware module
  (also missing: `libhttp.suprx`, `libscemp4.suprx`). Confidence 70 that the firmware (`PSVUPDAT.PUP`, installed with
  `vita3k --firmware <file>`, plus the font package) is what is missing, not yet tested: this machine has no `.pup` of the Vita's
  on disk, and Sony's update server answered a plain request with 403.
- **Firmware that works (2026-11-12, `gallery-2048b`; this replaces the confidence-70 hypothesis above, now measured).** `vita3k --firmware
  PSP2UPDAT-firmware.PUP` (the 128 MB file, firmware 0x3740000, build 571880, 22 entries) **installs nothing**: it logs "progress 100 %" in 0.9 s, creates no
  `vs0/` or `os0/` file and no error line, at `log-level: 0` too. `--firmware PSP2UPDAT-fonts.PUP` (57 MB) does install (`sa0/data/font`, `libhwr`,
  `pd0/`). The tree that works was copied from another machine's working Vita3K: `vs0/` (159 MB, with `vs0/sys/external/libsystemgesture.suprx` and
  `libfiber.suprx`) and `os0/` (13 MB) into the pref-path. Then the log reads `Loading module "vs0:sys/external/libsystemgesture.suprx"` ... `module_start returned 0x0`,
  and taps register: the Game Mode grid, the HD map, Home and Options open.
- **A tap needs the pointer at the spot before the press.** `xdotool mousemove x y mousedown 1` in one command was ignored (three boots); `mousemove`, 0.3 s,
  `mousedown`, the hold, `mouseup` works (`vita3k-drive.py tap`). The Game Mode tile's first tap selects it (orange), the second opens it.
- **The guest hangs on about every second boot** (a frame frozen on "Sony Computer Entertainment presents" with the process at 60 % CPU, or on the Game Mode
  grid at 0 %; no log line; the last error is `sceKernelTryLockLwMutex ... FAILED_TO_OWN`), also on an idle machine. `kill -9` by pid and boot again; a boot
  that does not hang reaches the Game Mode grid in about 40 s. `scripts/vita-2048-pair.py --walk` stops with `STALLED` after `--boot-timeout`, and a
  wrapper that runs it again is the way to batch (eleven pairs: five needed a second attempt, one five).
- **`CameraP1` is on the options screen**: Home (top left `(38, 38)`), Options `(642, 260)`, the Camera page is the first; this profile reads **CLOSE**
  (three pages, by the dots). Not changed. See "The chase camera is the profile's" below.
- **Guest memory, with `scripts/vita3k-mem.py`**: `find --text S` (guest addresses of a string in writable memory), `unlock TRACKS [--write]` and
  `rename-track OLD NEW` over the 2048 grid cell records (`docs/tools/compare-page.md`, "Eleven pairs through a renamed grid cell"). One scan of the 330 MiB
  guest takes under a second; the daemon (`serve`) must be Vita3K's parent.
- **Two game windows**: `find_window` takes the first `PCS[AF]000` match, so a Vita3K left running (it ignores `SIGTERM`: `kill -9`
  by pid and check with `ps`) puts its window first, and `shot`/`key` then read and drive the old instance, which looks like a
  frozen game.
- **The chase camera is the profile's** (2026-12-23): frames captured from a copy of a save changed on
  2026-12-19 sit on the **far** rig (Feisar HD `ExternalCameraFar` times 0.75: eye 3 up and 11.25
  back, look-at level and 18.75 ahead), where the earlier captures sat on the close one (confidence
  90: a far-rig render of the same pose overlays, RMSE 0.161 to 0.080; `CameraP1` itself is not
  read). Its Pilot Assist was off too. So state both per capture: `vita-2048-pair.py --chase
  close|far --pilot-assist on|off`. A frame offset from ours' pose by a longer arm and a level
  look-at is this.
- **`DATA.BIN`** (`ux0/user/00/savedata/PCSF00007/-AUTO-/`) has no readable strings (`strings -a` prints noise), so
  `CameraP1` is not readable off the save; the options screen is (above).

## Which textures a frame binds (2026-11-27, `v2048-texlevel-measure`)

No RenderDoc needed: dump the guest's memory (a `vita3k-mem.py`-style daemon that is Vita3K's parent, reading
under `SIGSTOP`) and read Vita3K's own renderer queue, which lives in guest memory.

- A queued texture bind is a header word `0x0009xx09` (opcode `SetState`, state `Texture`; mask the flags
  byte `xx`), the unit index, then the 16-byte `SceGxmTexture`. About 6,000 sit in one race dump (Vita3K `885f9168d`, renderer sources read
  for behaviour).
- Descriptor words: word 0 holds mip filter (bit 9), min (10-11), mag (12-13), mip count minus one (17-20)
  and LOD bias (21-26, `(raw - 31) / 8` levels); word 2 is the texel address with `lod_min0` in its low bits.
- **Vita3K write-protects the pages of textures it caches.** Join adjacent mappings and read the read-only
  ones, or exactly the bound textures are missed.
- **Do not take every descriptor-shaped word in memory as bound state.** Reused command slots keep stale
  texture words with some bytes overwritten, and random words decode as descriptors.
- A flat texture (the Zone skins) has no 64-byte stretch distinct enough to fingerprint: match its whole
  level 0, or the Zone case reads as "no skin bound".
- One process can walk and dump: import `vita-2048-pair.py`, call `boot_and_walk` (which confirms the craft
  in the HD and Fury Campaigns) and read `/proc/<pid>/mem` of its own child. HD Campaign cells: Race node
  `(505, 345)` re-centred `(533, 333)`, Zone node `(600, 395)` re-centred `(527, 297)`. Of eleven
  launches on a loaded machine (2026-11-27), six reached the HUD, four hung on "Sony Computer
  Entertainment presents" and one wedged at 56 % with the craft confirmed, as the load rose past 50.
- A load wedged at 56 % has usually run the texture loader already, so resident descriptors can still be
  read, but nothing the game does after the load.

## The race load, with the screen's own fields (2026-11-16, `vita-race-load-re`)

`scripts/vita-2048-race-load.py --profile <private profile> --out <dir> --node X Y` walks to an event card, taps Play,
and from then on reads the loading screen's object out of the guest (`/proc/<pid>/mem`, every few milliseconds) while
grabbing a frame four times a second; `samples.json` holds both. What it settled is on
[race-load.md](../ghidra/functions/vita-2048-eu-v104/race-load.md). For the next capture:

- **The private profile was built from an installed Vita3K in a minute**: a `pref-path` directory with every top-level
  entry and every `ux0` entry symlinked to the installed tree, except `ux0/user` (copied, 3 MiB) and
  `ux0/temp/apps.dat` (copied); the installed `config.yml` copied twice with `pref-path` and the quiet keys changed; the
  shader cache copied into the private `HOME`.
- **Play starts the load at once.** The "mode description card" of the walk table above (step 7) and of
  `vita-2048-pair.py --walk` is the loading screen itself, after its card has turned to the mode page: the second
  `(882, 480)` tap lands on a load already running. One Play tap is enough.
- **A load's length is the machine's**: 14 s from the tap on a quiet machine, 53 s at a load average of 40, both
  sitting at 98 % for the difference. A readout stuck at 56 or 57 % is different: the load never reached its first
  milestone.
- **This save's map** (Events 1 to 3 passed): Queens Mall is the node at `(295, 60)`; an unlock banner covers
  x 88 to 408, y 80 to 132.
- Two of five boots hung on "Sony Computer Entertainment presents" (the hang above), both at a load average of 40. The
  script kills its Vita3K by pid on any exit, so a retry is the same command.
- The headless display is `weston` plus `Xwayland`, not `Xvfb`; stop the pair by the pids in
  `<profile>/vc/pipeline.json` afterwards (the script leaves the display up for the next run).

## A texture the CPU rewrites each frame can draw old contents (2026-12-22)

In a 2048 Zone race the road's visualiser strip is drawn from old palettes while guest memory holds live ones, with
`texture-cache` on or off ([zone-glow-bake.md](../ghidra/functions/vita-2048-eu-v104/zone-glow-bake.md), "The
emulator holds old palettes"). So a frame and the memory of the same stop can disagree. Before a law is fitted to
such a frame, check that the picture follows the value at all: correlate the two over a few hundred stops,
and against the buffer index too.

Two set-up traps from the same boot:

- `check-for-updates-mode` written twice in `config.yml` brings the update prompt back, a black window over
  the game that stalls a scripted walk. Edit the one key.
- Without `XDG_CACHE_HOME` a private profile still writes its log and pipeline cache to the user's
  `~/.cache/Vita3K`.

## Granting and firing a weapon (2026-12-23, `2048-weapon-pairs`)

Measured on a fresh private profile (default control preset), Queens Mall campaign Event 2 (offensive weapons only, C class, 3 laps), on two readings of one boot
for the ids and one press for the button (seen once). Confidence 85 on the ids, 75 on the button.

- **Fire is Cross (`x`)**: with `4` written into the held-weapon word, `key x` set it to `-1` within one screenshot (about 0.2 s), the HUD's TURBO icon
  left and the speed bar jumped with the boost plume. Square (`z`) does nothing.
- **Held weapon**: `slot = *(ship+0x557c)`, `slot+0x1f8` (`-1` empty), written from outside while the guest runs (`ship` from `find_player_body`). The HUD
  shows the icon within a second and the award needs no pending flag. Ids, read off the HUD icon for each value:

  | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11-13 |
  |---|---|---|---|---|---|---|---|---|---|----|-------|
  | Rockets | Missile | Quake | Cannon | Turbo | Shield | Autopilot | Plasma | Mines | Bomb | Leech Beam | no icon |

  This is **not** the `WeaponType` enum's order (`weapon-type-bits.md`). The Cannon icon carries its round count, `0` when written without ammo.
- **A fresh profile opens an event by writing `2` to its progress word** (`event+0x2d8`). The event objects are those whose vtable is one of the game-mode
  vtables at `0x81516xxx` with `object+0x1fc == 1` and the event id as ASCII digits at `+0x1fd` (`4801480200` is "2048 - Event 2", `4801480301` is
  "Event 3-1"); the display name follows them and is empty until the map has been built once. Write before the campaign map is first opened (from the
  Game Mode grid); written with the map already up the new tiles draw without icons and ignore taps.
- **To arm a weapon properly, ask the game for one**: write `1` to `slot+0x200` and it awards a random pickup with its ammunition (the
  Cannon arrives with 30 rounds). The offensive-only event draws ids 0, 1, 2, 3 and 7 only, so read `slot+0x1f8` back and ask again until the one wanted
  lands. A written LeachBeam (10) emptied the slot and drew no beam in two tries.
- **Holding the craft**: rewriting the body's pose every 4 ms keeps it still while effects run. The same numbers, given to `oag-game --pose-from
  --no-camera --pose-hold-ticks`, draw the same view on Queens Mall with no coordinate transform.
- **An event card that ignores Play** (the guest stops drawing): open Select Team from the card, confirm, then tap the event again.
- `scripts/vita-2048-weapons.py` boots, patches the hull shake and keeps the guest open for `run` commands (grant, fire, pause, shoot). Its pairs against ours are [`2048-weapon-pairs.md`](../rendering/2048-weapon-pairs.md).

## A grid frame from a campaign save, and two traps (2026-12-23, `start-line-capture`)

- **Walk by hand when the save's campaign map is not the fresh one**: `renderdoccmd capture` around a shell wrapper, then
  taps from a script; F12 about 5.6 s after confirming a race retry lands on the `0.00.00` countdown.
- **Query a capture without reloading it**: run `qrenderdoc --ui-python` on a script that loads once and then, inside
  `BlockInvoke`, executes query files dropped into a folder until a `quit` file appears. A 660 MB capture answers each
  query in seconds, and `PixelHistory` and `DebugPixel` both work on Vita3K's SPIR-V.
- **Trap: a PVRTC-II level under 8 texels wide or tall is decoded wrong.** `PVRTDecompressPVRTC` raises that side to 8
  and reads past the level. Every 2048 chain with such a level seen so far ends on it, so a distant surface shows whatever follows the
  texture in memory, often a normal map, which reads violet. It drew Queens Mall's purple panels and floor light and
  Altima's violet band ([2048-material-params.md](../formats/2048-material-params.md), "The short-level fault over the
  compare pairs", which lists the boxes of each compare pair that cannot be trusted). Check that table before chasing a
  colour only the emulator shows.

## Vita3K 4095 does not clamp a vertex colour (2026-12-25, `2048-ship-hits`)

Vita3K clamps `COLOR0` and `COLOR1` to `0..1`, as the hardware does, only since its change #4306
(`c5f7c750`, 2026-10-23). A frame from 4095 draws every particle whose vertex colour passes `1` too bright:
on 2048 the emitters of colour mode 3, which is the white smoke and fire of the Rocket and of a wreck.
Capture effects on 4285 or later. The proof is on
[particle-colour.md](../ghidra/functions/vita-2048-eu-v104/particle-colour.md), "The program on a running
draw".

**A frozen effect to poke.** Photo Mode, opened from the pause menu in the middle of an effect, stops the
particles and keeps drawing them, so a uniform or a particle's colour byte can be changed and compared on
the same frame, pixel for pixel.

## What a frame is, legally

A screenshot of the running game is game content, so no frame is committed.
They stay under `~/.cache/oag/2048-hud/frames/` and the docs cite them by
name and describe what each shows - see [legal.md](../overview/legal.md).

### Capturing the Empire Climb grid under RenderDoc through `vita-2048-pair.py` (2026-12-09, `2048-hull-panels`, negative)

Attempted three launches to list the draws that land on the intake panels; none produced a `.rdc`. What the attempt settled:

- The `Popen` hook of the atlas recipe works unchanged (`sitecustomize.py` swapping `args[0] == "vita3k"` for
  `renderdoccmd capture -w -c <dir>/title -d <dir> /usr/bin/vita3k ...`); pass `--no-patch-hull-shake` (the script's `/proc/<pid>/mem`
  patch cannot reach a game under the wrapper). The script needs `numpy` and `pillow`: `uv run --with numpy --with pillow python3 ...`.
- **A pair script that dies after the walk leaves the game in a race; a second run then waits on a title that never comes** and
  starts another Vita3K beside it. Stop the first by pid before relaunching.
- `emu-run.py`'s default silence limit (150 s) kills the pair script, which prints one line per walk step: use `--silence 900`.
- Under the wrapper the third boot stuck on "Sony Computer Entertainment presents" with the log silent for five minutes, the stall
  the atlas recipe records (three of six boots).
- The drawing half does not need a boot first: the hull's lit programs and which materials draw are already known (`seen_materials`
  against `shaderlog`), so the next attempt should capture once at a quiet machine (load under 10) and run
  `scripts/vita3k-rdc-atlas.py`'s skeleton with `GetPixelHistory` on pixel (420, 450) of the scene target.

### The intake draw under RenderDoc (2026-12-09, `2048-hull-intake-capture`, worked on boot 1 of 2)

The recipe of the section above, with these changes, produced `title_frame3902.rdc` (451 MB) at load 3.2:

- `vita-2048-pair.py --walk ... --no-patch-hull-shake --burst 130 --boot-timeout 400 --load-timeout 700` under
  `emu-run.py --bg --silence 900`, `systemd-run --scope -p MemoryMax=8G`, and the atlas recipe's `sitecustomize.py` `Popen` hook.
  `v-sync: false` in the private config. The walk took 92 s on a warm shader cache (a private `HOME` with the maintainer's
  `~/.cache/Vita3K/shaders` copied in) and the pair script ended with "REFUSED: scenery clock" (it reads guest memory a wrapped game
  does not give); that does not matter to the capture.
- A watcher sends F12 (held 0.4 s) once the burst directory holds 18 frames after the HUD (`f12.sh`): the capture is the settled
  grid, frame 3902. Stop the game by pid (`kill -9` on the `vita3k` child; the `renderdoccmd -w` parent exits with it).
- Replay in `qrenderdoc --ui-python` on the weston + Xwayland display of `vita3k-drive.py display` (Xvfb segfaults it): `PixelHistory`
  on the scene target gives every draw that touched a pixel with its shader output; `GetShaderReflection(...).rawBytes` is the SPIR-V
  Vita3K compiled, and its sha256 equals the cache file name `shaders/PCSF00007/eboot.bin/vk15-<sha256>.spv` (which is the guest
  program's own sha256) for the programs the cache holds; the sampler names (`fragTex_Diffuse_Texture`, ...) name the material.
- **Uniform values are readable**: the constant block `renderFragInfo` holds `buffer_addresses[0]`; `BufferDescription.gpuAddress`
  maps it into a host buffer, `GetBufferData(buffer, address - gpuAddress, 192)` returns the program's `sa` registers as f16
  pairs (`hull-colour.md`, "The intake draw"). No guest-memory read needed.

### The HD-lineage grid under RenderDoc (2026-12-17, negative: two boots stalled)

Both boots of the recipe above, aimed at the Vineta K DLC event, stopped on "Sony Computer Entertainment presents" at 30 fps, at load
averages of 65 and of 39 to 46. `Return` did not move it. It agrees with the earlier notes: try it below load 10. What the capture
would settle is in `docs/ghidra/functions/vita-2048-eu-v104/hull-colour.md`, "The reflection row".
