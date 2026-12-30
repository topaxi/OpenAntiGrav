# Race modes

Four modes are implemented. Three are single-ship - **time trial**, **speed lap**
and **Zone** - and came first because none of them needs opponents, weapons or a
grid: they are the part of the race layer that can be finished rather than
stubbed. The fourth, **single race**, is the first with weapons, and it exists
because pickups have nowhere else to happen; see below.

**The disc names three more.** `Tournament`, `Elimination` and `Head2Head` sit
alongside the four above in `Single Player`'s own `Mode` list; all three are
now implemented (below). Above all seven of them sits a
`RACE CAMPAIGN` main-menu entry - a persistent grid of events with medals
and unlocks, not a single race repeated - whose two screens now draw and
launch a cell in any of the six modes this engine runs; see
`docs/ui/campaign-screens.md` and `docs/architecture/persistence.md`.
[`race-setup.md`'s Race Campaign
section](../formats/race-setup.md#the-race-campaign-the-discs-own-campaign-grid-shape-yes-content-no)
has the 2026-09-08 scoping pass: the campaign's **screen flow and grid shape**
are fully authored (a two-level hex grid, `Grid Selection` then `Cell
Selection`, sharing its 32-cell widget with the player's own custom-grid
editor), its **medal-target widgets** are authored down to gold/silver/bronze
colour, and its **unlock gating** is the same named `Grid0`..`Grid10`
mechanism this page's circuit/craft-variant unlocks already use - but **which
track, mode and medal times actually populate a given cell was not found
authored anywhere this pass could read**, and is flagged there as a Ghidra
question for whoever picks it up next. English text for `Tournament`,
`Elimination` and `Head2Head` is recovered in full on that page, including
three previously unrecorded Eliminator mechanics (no pickup absorption,
scaled weapon damage, a kill-count ending rather than a lap count) and all
eight tournament placement strings.

**Neither is invented - both are measured on the running original and now
enforced in code, not just true by construction.** `Mode::has_opponents` and
`Mode::weapons_enabled` return `false` for the three single-ship modes: the Custom Race screen
greys `AI DIFFICULTY` to `N/A` and `WEAPONS` to `Off` for time trial, speed lap
and Zone alike, screenshotted for all seven of the original's race types on
2026-08-10 - see
[shield.md](../ghidra/functions/psp-pulse-usa/shield.md#g_weapons_enableds-per-mode-default-spelled-out-and-checked-against-every-race-type).
Two consequences in `crates/raceplay/src/lib.rs`:

- **The grid spawns opponents only for the modes that field them.**
  `Mode::opponent_count` answers `7` for single race, Eliminator and Tournament,
  `1` for Head2Head and `0` for the three single-ship modes (time trial, speed
  lap, Zone), which is the original's own answer for those. The grid
  *arithmetic* is measured: [grid.md](../ghidra/functions/psp-pulse-usa/grid.md)
  took it against a real *Single Race*, the "one reachable race type with a full
  field". `Options::opponents` is the escape hatch that measurement's own
  ground-truth test and `--opponents` on `just play` use to place all eight
  without a mode asking for them.
- **`Weapon Pad`s decode but are drawn and armed only in a single race.** The original does the
  equivalent at a different layer - `World_CollectNodeLists` clears the
  node's own visibility bits rather than skipping the decode - documented on
  [pads.md](../ghidra/functions/psp-pulse-usa/pads.md#a-weapons-off-race-neither-draws-weapon-pads-nor-can-trigger-them).
  `Scene::new` makes the same "decoded, never uploaded" choice for the same
  reason: the geometry decode is asset-pipeline correctness, mode-independent,
  and `the_weapon_pads_are_drawn_where_they_trigger` checks exactly that on
  every mode's own default settings.

  **On the original, this is now cross-title.** The user, playing HD directly,
  reports time trial, speed lap and Zone draw no weapon pads there either
  (2026-08-31, reported from play, not yet screenshotted against the disc the
  way the PPSSPP pass was) - so the rule is not a Pulse peculiarity.

  **In this build, `Scene::new`'s gate never reached HD's own pads, and that
  was a bug this report caught (fixed 2026-08-31).** `Mode::weapons_enabled`
  is title-agnostic, but the PS3 path never fed it anything to gate: HD's
  circuits load through `oag_mesh::mesh::rcs::build_scene`, which used to
  draw weapon-pad geometry as part of the track's own world-space chunk pass
  rather than through a separate `Weapon Pad` node the way the PSP-shaped path
  does, so `oag_raceplay::load` set `weapon_pad_model` to `None` on that
  path and the mode gate had nothing to act on - HD weapon pads drew in every
  mode. `build_scene` now splits `Weapon Pad` chunks into their own model
  (`crates/mesh/src/mesh/rcs/pads.rs`), and `geometry::track_model`
  (`crates/raceplay/src/load/geometry.rs`) hands that model to the same
  `weapon_pad_model` slot the PSP-shaped path already fills, so the existing
  gate covers HD for free. Pinned on the real disc by
  `crates/render/tests/hd_weapon_pad_split_ground_truth.rs`. `Speedup Pad`
  chunks are untouched - nothing gates them by mode, on this disc or the
  original's.

The rules live in `crates/race`; how a lap is decided at all is
[lap counting](lap-counting.md), where the loop's shape and the start of a lap are
recovered (confidence 88).

Selected on the RACE menu page, which opens on the time trial, or with
`--mode time_trial|speed_lap|zone|single_race|eliminator` on the command line. `--race` skips the menus,
so the flag is the only way in on that path.

## What each mode is

| | Time trial | Speed lap | Zone | Single race | Eliminator |
| --- | --- | --- | --- | --- | --- |
| Laps | 3/4/4/5, per class | unlimited | unlimited | 3/4/4/5, per class | unlimited |
| Throttle | the player's | the player's | the mode's | the player's | the player's |
| Ends by itself | after the class's own last lap | never | **not implemented** - see below | after the class's own last lap | on a kill count - see below |
| Weapons | off | off | off | **on** | **on, scaled up** |
| Free turbo a lap | **yes** | **yes** | no | no | no |
| HUD layout | `TimeTrial_HUD.xml` | `TimeTrial_HUD.xml` | `Zone_HUD.xml` | `Arcade_HUD.xml` | `Elimination_HUD.xml` |
| Environment | the circuit's | the circuit's | **its own**, see below | the circuit's | the circuit's |

Time trial and speed lap sharing a layout is the disc's arrangement, not a
shortcut: there is no `SpeedLap_HUD.xml`, which is why
[the HUD page](../ui/hud.md) counts five layouts for six modes.

## Time trial

**Per speed class, and confirmed live at all four rungs, 2026-09-09: 3 Venom, 4
Flash, 4 Rapier, 5 Phantom.** A Custom Race launched once per class under
PPSSPP - `pulse-psp-usa.chd`, Talon's Junction White, no campaign cell in play
at all - read `Lap 1 of 3`/`4`/`4`/`5` in that order, matching
[single race](#single-race)'s own 3/4/4/5 census exactly. That settles the
question this page used to leave open: the census was not campaign-only, and
the flat `3` this crate used to carry for every class was right for Venom and
wrong for the other three, the same shape [single race](#single-race)'s own fix
already had. `Mode::TIME_TRIAL_LAPS_BY_CLASS`, confidence **90**, level with
[single race](#single-race)'s own table: that one rests on a bigger census
(236 cells against this one's 47) plus a single live point, this one on a
smaller census plus a live point at every rung it has - the stronger half of
the same trade.

A run that drives past the last lap starts a fresh attempt with the best time
cleared rather than ending outright - see
[the PPSSPP debugger notes](../reverse-engineering/ppsspp-debugger.md) - which
this crate still approximates as an ending; see
[what happens when a race ends](#what-happens-when-a-race-ends).

The count is *configuration* in the original rather than a constant - the
race-setup format string carries `laps="%d"`.

Weapons and AI fall out of the mode rather than being set: selecting TIME TRIAL on
the original's Custom Race screen flips WEAPONS to OFF and AI DIFFICULTY to N/A on
its own. The RACE page's WEAPONS row does the same here (greyed, showing OFF); AI DIFFICULTY
is greyed but still shows its stored value rather than N/A.

**Not implemented:** the fresh-attempt-behind-you behaviour. The run stops at the
end of the class's own last lap.

## Speed lap

Chasing one fast lap; it never ends on its own here. `Mode::laps_target` returns `None`. 2048 and
HD/Fury end it from the pause menu's END SESSION; on Pulse and Pure the pause menu's way out leaves the
race.

**HD/Fury**
([speed-lap-end.md](../ghidra/functions/ps3-hdfury-eu/speed-lap-end.md), static, 2026-12-22): END
SESSION takes `Race::ask_end_session`, so the best lap is recorded, the cell graded, the loyalty paid and
the end pages open with the lap table, empty when no lap was completed (`speed_lap_hd_ground_truth`).
The original is also **read to end a run by itself**, on the race's lap total (75, every campaign cell
authors 7) and on a first gold lap (80). Neither is wired and neither is checked live.

**2048 ends it from the pause menu**
([speed-lap-end.md](../ghidra/functions/vita-2048-eu-v104/speed-lap-end.md), static, 80). END SESSION,
confirmed, ends the run on its next tick (`Race::ask_end_session`): the standing takes the finish, so no
later lap counts while the driver flies on; the announcer says race complete; the best lap is recorded; the
end pages open with it, or with `ER_NO_TIME` when none was completed. No medal is graded (none of the 40
events authors a pass or elite objective), no finishing place is paid, and no session length is filed as a
race time (`speed_lap_2048_ground_truth`). A network race cannot be ended this way and is left.

**The census's `7` is real outside the campaign too, and it still does not end
the race - both halves checked live, 2026-09-09, rather than assumed. Confidence
75.** A Custom Race speed lap - no campaign cell in play - reads `Lap 1 of 7`
on Venom under PPSSPP, the same `Lap X of Y` widget Time Trial uses, so the
`42`-cell campaign census (all reading `7`) was never a campaign peculiarity.
But Speed Lap's own in-race pause menu carries a seventh row, `END SESSION`,
that neither Time Trial's nor [single race](#single-race)'s pause menu has -
both are otherwise identical, six rows each, and both are modes that *do* end
on their own lap count. That is the falsifier this claim needs, checked rather
than assumed safe to skip: three modes screenshotted, and the one extra row
sits exactly on the mode whose own text says it never ends. A pause menu that
offers a dedicated way to deliberately conclude an open run is a mode that
does not conclude one on its own - agreeing with `MSC_EVENT_SL`'s text: *"never
ends, escape leaves."* 75 rather than higher because this is a correlated UI
signal standing in for a lap-8 crossing nobody watched directly: driving far
enough past lap 7 to watch the race actually end or not was tried and
abandoned - open-loop script replay could not complete even one lap of Talon's
Junction in nine minutes of real time under PPSSPP, the same drift this
project's own verification-protocol notes already name as fatal past one lap.
`Zone`'s `0` is left as before: read as the attribute's "not applicable"
spelling for a mode that counts zones instead, untested either way.

**This mode is not documented anywhere in the original's data that has been read.**
It appears in no mode enumeration in this repository's notes and has no HUD layout
of its own. It is here because it is a trivially correct subset of the time trial,
and if a recovered speed lap turns out to differ, this is the one to re-check.

## Zone

Recovered, and recovered late: the evidence is
[zone-mode.md](../ghidra/functions/psp-pulse-usa/zone-mode.md), which reads
`Zone_Update` (`0x0882f5cc`) end to end. The identification itself is now
confidence **84** rather than the 50 it sat at - the mode factory picks the Zone
constructor with the byte-identical selector `Ship_UpdateEngine` uses for its
four-corner branch.

What runs:

- **The zone number steps every 10.0 seconds of accumulated frame time**, and on
  nothing else - not distance, not laps, not score. Confidence **84**. At the
  fixed 60 Hz of [ADR-0007](../architecture/adr/0007-fixed-timestep-vs-original.md)
  that is every 600 ticks.
- **The accumulator resets to zero rather than subtracting the step**, so each
  zone discards the frame overshoot and the zone clock runs fractionally slow.
  Confidence **82**. This is behaviour, and there is a test asserting it so nobody
  tidies it away as a rounding artefact.
- **Thrust is `start + increment * zone`**, replacing the throttle entirely: a
  Zone craft accelerates with nothing held down. Uncapped - the ordinary engine
  branch clamps against `0.5 * speed + accelcap` and this one does not.
- **Score** rises by one every tick, plus 500 on every zone step and 500 more for a
  zone completed without touching anything (which also restores shield), 2000 for a
  perfect lap and 100 for a new speedup pad
  ([zone-mode.md](../ghidra/functions/psp-pulse-usa/zone-mode.md), "Laps cleared and perfect laps").

### Zone and the launch grade

**A Zone race has no start boost on any title, in the sense that matters to a player: a timed
accelerate press at GO plays no `TURBO`, arms no engine-flare plume, pays no `Boost start` and
moves no speed.** Both originals' Zone race managers call the shared racing update with its
grade flag cleared (Pulse `Zone_UpdateRacing` `a1 = 0`, `0x0882f3a4`; HD `SPZone_UpdateRacing`
`r5 = 0`, `0x000765bc` and `0x0007666c`), so `Race_UpdateLaunchGrade` never runs; confidence
**85** Pulse, **80** HD, both read statically
([zone-start.md](../ghidra/functions/psp-pulse-usa/zone-start.md),
[launch-grade-modes.md](../ghidra/functions/ps3-hdfury-eu/launch-grade-modes.md)); 2048 has the same
flag with three zero call sites, tied to Zone only by position (55). What stays is the grade-0
`normalMul` multiplier every craft's launch window opens at, which the original's Zone engine
carries too, so a Zone craft still leaves the line at 1.4x for a second whatever its thrust does;
it is not a boost a player triggers. Ours: `Mode::grades_launch` (`false` for Zone and
Detonator) sets `StartBoost::graded`, and the same press on an ordinary race still grades.
Zone Battle (below) does not grade the launch either (`Mode::grades_launch` is `false`). Test:
`launch_boost_ground_truth::a_zone_start_has_no_perfect_start_and_an_ordinary_race_does`.

### The colour grade escalates too, on the two HD-lineage titles

Wipeout HD/Fury and 2048 ship a `.effectSettings` table naming one full
palette per speed class, laid over whichever circuit the race runs on -
[effectsettings.md](../formats/effectsettings.md) has the format and
`oag_raceplay::zone_grade` the application. **What selects a stage during a
race is recovered on 2048 and not on HD.**

2048's Zone HUD widget (`Hud_UpdateZoneSpeedClassWidget`, `0x81197d6c`) walks
a seventeen-record table of descending **zone-number** thresholds
(`g_zone_speed_class_thresholds`, `0x8151faf8`) and writes the matched
record's index into the per-craft field `Zone_UpdateStage` (`0x81044cfc`)
clamps and shows. So the grade steps at zones `2, 9, 17, 33`, then every five
to `90` - **every few zones, not every zone** - and a race opens on stage `1`,
never on the table's own `Start` row. Confidence **78**; full evidence on
[zone-environment-fallback.md](../ghidra/functions/vita-2048-eu-v104/zone-environment-fallback.md).

HD/Fury's own Zone stage index comes from a per-craft field
(`craftArray[n]->+0x640`) whose writer has not been found, so an HD Zone race
loads its table and rests on stage `0`. Its *Detonator* mode, by contrast, is
fully recovered: `Detonator_UpdateRace` (`0x00067b40`) starts a counter at `1`,
steps it by one per event and ends the race at `15`, which is exactly the
stage count `detonatormode.effectsettings` names.

**A caveat that belongs with the timing above, not with the ladder**: the zone
number this engine feeds that ladder still steps on Pulse's own recovered
10-second rule, which has never been checked against 2048's or HD's
executables. The ladder is 2048's; the clock driving it is not.

### The ship model is fixed, the livery is not

`Ship_LoadModel` loads `<Team>\Zone.vex` instead of `<Team>\Ship.vex` under the
same selector, and every team's `Zone.vex` decodes to the same hull - see
[zone-mode.md](../ghidra/functions/psp-pulse-usa/zone-mode.md#the-ship-model-is-not-the-players-own-hull).
Confidence 84. `oag_title::race::ShipPaths::hull_entry_name` picks the model this way, and
the menu greys the TEAM row while MODE is Zone so a player is not offered a
choice that no longer changes the shape drawn - only the colour it is drawn in.

**That is Pulse's arrangement, and the other two titles do not share it.**
`oag_title::ZoneCraft` is the axis, and it splits the corpus exactly the way
`ZoneCircuit` does - which is the interesting part, because it means each title
made *one* decision that shows up twice:

| | Zone's circuit | Zone's hull |
| --- | --- | --- |
| Pulse | the race circuit's directory, `zone_`-prefixed | the player's team, `Zone.vex` |
| Pure | `Data\Zone\NN_Zone\track.vex` | `Data\Ships\Zone_01\Ship.vex` |
| HD / Fury | `/data/environments/zone_N/track.vex` | `/data/ships/zone/ship.vex`, in the picked team's `zoneship_<x>` livery |
| 2048 | the race circuit itself, unchanged | the player's own ship, unchanged |

Pulse hangs Zone off the entities a race already has; Pure and HD give Zone
entities of its own, and there the player's team stops reaching the hull at all.
Pulse's is the only one with a recovered *selector* behind it (`case 6`,
confidence 84); the other two are name resolution at 94, and neither title's
executable has been read. HD's was already half-recovered before anything wanted
it - `zone` is one of the four `oag_hd::names::MODE_SHIPS` read off the manifest.

**HD's team does reach the paint.** The hull is shared, but HD's ship loader
queues `zoneship_zone` -> the team's `zone` model `texturelocation` as a texture
path substitution, so the Zone craft carries the picked team's branding, as on
2048 and Omega. Confidence 80, from `Ship_ReloadModelForSkin`'s mode-6 case:
[ps3-hdfury-eu/zone-craft.md](../ghidra/functions/ps3-hdfury-eu/zone-craft.md).

**2048 is a fourth shape on both axes at once, not a variant of the other
three, and its source is play rather than the disc.** `oag_2048::race` used to
guess both by analogy: a Pure/HD-shaped Zone ship directory (`hdships\Zone`,
under 2048's HD-derived ship tree rather than its native one, so it never
resolved and failed every Zone race), and a Pure/HD-shaped Zone circuit - one
of the four `zone_1`..`zone_4` environments `dlc2.psarc` ships, which
`docs/formats/track.md` had already shown are Wipeout HD's own dedicated Zone
circuits reshipped verbatim. Playing the game settled both instead: 2048 has
no dedicated Zone craft and no dedicated Zone environment - the player flies
whichever of the twenty native ships they picked on whichever circuit they
picked, exactly as in any other mode. That agrees with a fact this title's own
data already carried unread: every circuit in the base package ships a
`ZoneMode2048.effectSettings` beside its `track.vex`, which only makes sense
if Zone runs on the circuit that file sits next to. The four ported `zone_N`
environments are real disc content, added by the same DLC that adds eight
ordinary HD-ported race circuits; they are simply not what either axis
answers here. Confidence 90 on both, the same bar the rest of `oag_2048::race`
holds itself to for an unread executable - see `oag_title::ZoneCraft::PlayerShip`
and `oag_title::ZoneCircuit::SameCircuit`.

**Correction, 2026-10-06 (craft only): the hull is shared, not the player's.**
The v1.04 executable's ship-model loader names `Data\art\published\hdships\Zone\Ship.vex`
for game mode 6 without reading the craft, and Omega's loader does the same
(`ZoneCraft::OwnShipAt`, confidence 75, one source tree read twice; evidence in
[vita-2048-eu-v104/zone-craft.md](../ghidra/functions/vita-2048-eu-v104/zone-craft.md)
and [ps4-omega-eu/zone-craft.md](../ghidra/functions/ps4-omega-eu/zone-craft.md)).
What the player picks is a livery on that hull. The circuit half above stands.

### Every title ships one Zone handling block; Pulse's executable never reads it

**The shipped answer on Pulse is the player's own team and class**, read 2026-10-02 from the executable
([zone-rest.md](../ghidra/functions/psp-pulse-usa/zone-rest.md), confidence **82**). All three titles carry a Zone-mode
craft directory - `Data\Ships\Zone_01` on both PSP titles, `/data/ships/zone` on HD - whose `handlingstats.xml` opens
`<Stats team="ZoneMode">` and authors **no `<Class>` block at all**. On Pulse nothing reaches it: neither `Zone_01` nor
`ZoneMode` is a string in `BOOT.BIN`, the definition lists no team of `type="Zone"` (only a `PI_TeamModel name="Zone"`
per team, the `Zone.vex` hull), and `Ship_LoadHandlingStats`, `Ship_LoadModel` and `Ship_InitCraft` all go through the
player's own team directory and `craft+0x70 = stats + class * 0x80 + 0x94`, with no Zone test. So this engine flying the
player's team numbers **is** the original's behaviour on Pulse, and the file is a leftover from Pure.
**The team is also the player's pick, and its loyalty credit** (2026-10-26): `Team Selection` runs in
Zone and `Race_ComputeLoyaltyAward` banks a Zone race to the picked team
([zone-mode.md](../ghidra/functions/psp-pulse-usa/zone-mode.md), "`Team Selection` runs in Zone").

**Which class: the race box and a campaign cell race Venom** in Zone and Detonator (`oag_race::Mode::fixed_class`),
where the original Pulse race box keeps its hidden pick and a Pulse campaign Zone cell resolves to Venom
([race-setup.md](../formats/race-setup.md#the-speed-class-in-zone)). 2048's native Zone events (Omega ships the
same ones), which author no `M_SPEEDCLASS`, race Venom too (**inherited** from HD's class index).

What Zone does replace, inside that handling: the engine (the auto-speed law), the brakes (disabled) and the hover
variant (`Ship_HoverFourCorner`, whose bank-to-yaw gain is `50.0` against the two-point law's `30.0`; ported).

**Pure: its cameras are read, its physics are not (2026-11-24, `pure-zone-pairs`); HD reads its file (2026-10-20).** Pure's
definition marks `Zone_01` as `type="Zone"`, so a Pure Zone race presumably flies that block; the executable's loader was not
read, the physics stay unread (see "Pure's Zone cameras" below). HD's Zone modes read `/data/ships/zone` as the team's
file, its blocks land in class 0 and a mode-6 race flies class 0, read live; this engine flies it on HD's Zone
(`oag_hd::race::ZONE_HANDLING`, [hover-four-point.md](../ghidra/functions/ps3-hdfury-eu/hover-four-point.md#zone-read-live-the-ray-the-class-the-grid-and-the-brakes-2026-10-20-hd-zone-handling)). Watch the near-miss on Pulse: `Data\Ships\Zone` is
`<Stats team="Zone">` **with** classes and is the unlockable Zone *livery*, a raceable team; `Zone_01` is the leftover.

### Pure's Zone cameras are `Zone_01`'s own, read off the disc (2026-11-24)

**Claim: a Pure Zone race frames its chase view from `Data\Ships\Zone_01\handlingstats.xml`, not from the player's team.
True, confidence 85 (two live reads on one PPSSPP boot, a disc-authored match to 0.01 units; not a second cold boot).**

- **Falsifier, written before the render.** Zone_01's `<ExternalCameraClose>` times the `0.75` craft scale must read
  `(2.25 up, 7.125 back)` within 0.1, and ours rebuilt on it must drop the whole-frame mean grey by more than half the gap
  to the original. The file authors `pos_height 3.0`, `pos_length -9.5`, `fov 70` (Assegai: `4.0`, `-15.0`, `60`). Times
  `0.75`: `(2.25, 7.125)`, 7.473 from the body. The original's tripod, read live in the two Zone states
  (`docs/tools/compare-page.md`, "Zone pairs: Wipeout Pure"), sat at `(+0.31, 2.23, -7.13)` and `(-0.26, 2.27, -7.12)` in the
  body frame, 7.48 from it at both 158 and 208 units/s. **That is the authored block, not a speed spring**: the "7.48 at both
  speeds" the Zone pairs recorded is one fixed rig. The Far block (`3.8`, `-15`, `70`) was not read live.
- **The field of view is the same law as every racing view**: authored `70` plus `0.075 * dot(fwd, vel)`
  (`docs/rendering/projection-vs-the-original.md`). The pairs' reads, `81.54` at 158.37 units/s and `85.59` at 207.99, are
  `70 + 11.88 = 81.88` (the forward component of the velocity is a little under the speed) and `70 + 15.60 = 85.60`. So Pure's
  Zone widen is the racing term on Zone_01's `70`; the "fov is not 60 in Zone" reading was this.
- **What is wired**: `oag_raceplay::load::zone_cameras` takes the five camera blocks from the Zone craft's own file when the
  title's Zone craft is a ship directory of its own (`ZoneCraft::OwnShip`, Pure) and the race is on the Zone mask. The six
  physics blocks of that file stay unread (no `<Class>`, `handling::parse` drops them, `pures_zone_mode_file_authors_its_blocks_outside_any_class`):
  a Zone race still flies the player's team's numbers, which is a hybrid the original is not. The console ports frame the
  same way, from the disc on PSP and the converted folder on 3DS (`load_sim` builds the camera rigs off the overlaid stats,
  `a_consoles_pure_zone_race_frames_from_zone_01_as_the_desktop_does` in `ports/n3ds/drive`). Reading them is an open lane
  (below), because Pure's Zone engine, turning and antigrav numbers have no live measurement here.
- **Hull**: the original's drawn hull node in both states has axes of length `0.75` (read at `Ship_UpdateCameraRigs`,
  `*(entity + 0x9ec) + 0x80`), the racing value, and the picture's hull is the shape ours draws from `Data\Ships\Zone_01\Ship.vex`
  (the pair's craft line said Assegai; the hull was Zone_01's all along, its handling was Assegai's).
- **HD**: reads its Zone file including the camera blocks (`oag_hd::race::ZONE_HANDLING`); **Pulse**: the file is unread by
  the executable (above), so nothing changes there. Checked, not applicable to 2048 and Omega (no `OwnShip` Zone craft).

### What Zone's escalating speed steps are: names over one scale (2026-10-12)

The brief asked whether Zone's steps are named handling classes with their own
tables or one scale with names over a class-less block. **One scale with names
over it, on every title that was read** - Zone's craft handling never changes
per step, and `Super Phantom` and everything above it are labels, not tables.

| Title | The scale | The names | Handling |
| --- | --- | --- | --- |
| Pulse | `g_autospeed_base + g_autospeed_step * zone` (`34.0 + 4.4 * zone`, `craft+0x28c` the zone counter, [zone-start.md](../ghidra/functions/psp-pulse-usa/zone-start.md), confidence 88) | `FUN_0881ad10` (`0x0881ad10`, unnamed: HUD widget) maps the zone counter `n` to ten string ids: `n<2` Sub-Venom, 2 Venom, 3-4 Sub-Flash, 5-6 Flash, 7-11 Sub-Rapier, 12-13 Rapier, 14-19 Sub-Phantom, 20-21 Phantom, 22-34 Super-Phantom, 35+ Zen. Static decompile, confidence **80** (thresholds read from the compare chain; that the compared word is the zone counter follows from the HUD printing it first with `%d`, 70). No Mach/Supersonic string exists in Pulse | the player's own team's `<Class>` block for the race class, unchanged by step (zone-rest.md, 82); the `Zone_01`/`ZoneMode` file authors no `<Class>` and nothing reads it |
| HD/Fury | fourteen thresholds, `14 - i` indexes `zonemode.effectsettings` ([zone-speed-class-table.md](../ghidra/functions/ps3-hdfury-eu/zone-speed-class-table.md), 86) | Sub Venom .. Supersonic, Super Phantom at zones 27-34 (HD's thresholds differ from Pulse's) | `/data/ships/zone`: `<Stats team="ZoneMode">`, no `<Class>`; HD reads it into class 0 and a Zone race flies class 0, so every class flies this file (live, 90, [hover-four-point.md](../ghidra/functions/ps3-hdfury-eu/hover-four-point.md#zone-read-live-the-ray-the-class-the-grid-and-the-brakes-2026-10-20-hd-zone-handling)); wired as `oag_hd::race::ZONE_HANDLING` |
| 2048 | seventeen thresholds (`Hud_UpdateZoneSpeedClassWidget`, 78) | `MX_CLASS` .. `D_CLASS` ids, stage `0`..`16`; grade palettes in `.effectSettings` | `Zone`, `Zone Battle`, `Detonator` author no `<Class>` (measured on both regions, `speed_ladder_ground_truth.rs`); the five native teams' `SUPERPHANTOM` block is for ordinary races |

So no title makes a Zone step select a different `<Class>`; the report that
Super Phantom and higher are used in Zone is the HUD/grade ladder reaching that
name, which Pulse also has (a ladder of its own thresholds, in the executable,
unwired here). What Zone handling would need is in the Zone handover thread: the
speed law per title, the ladder as `Title` data, and the one-block question.

### Zone flies its own environment, and the disc authors every bit of it

**The look is loaded, not computed.** A Zone circuit is a whole separate `.vex`
with its own meshes, its own light rig, its own `fogCube` and its own
`Skycube` - nothing here tints, desaturates or otherwise invents it, which is
[`CLAUDE.md`](../../CLAUDE.md)'s rule about not authoring a stand-in for what the
data already carries. The sky is the clearest single marker: of the 40 skies on
the PSP disc, the twelve with one material are exactly the Zone variants against
five or six for every race circuit ([skycube](../formats/skycube.md)).

**Where that environment lives is a title fact**, and it is one of the few axes
measured on all three titles rather than two:

| | Zone's environment |
| --- | --- |
| Pulse (PSP and PS2) | the race circuit's own directory, one extra `zone_`-prefixed file |
| Pure | `Data\Zone\NN_Zone\track.vex` - four circuits of its own, `type="Zone"` |
| HD / Fury | `/data/environments/zone_N/track.vex` - four circuits of its own |

Two shapes across three titles, which is what makes `oag_title::ZoneCircuit` a
type with two variants and no third "unknown" state. Pulse derives the Zone name
from the race one; Pure and HD cannot, because their discs author no mapping
between the two sets - asking what Vineta K's Zone variant is has no answer in
the data. Evidence and per-claim confidence: [track](../formats/track.md), and
the sweep is `crates/raceplay/tests/zone_ground_truth.rs`.

**Sixteen of Pulse's twenty-four circuits can be raced in Zone**, declared by
`availableInZone="true"` and confirmed by probing all 24 by name - the attribute
predicts the file 24 times out of 24. A circuit without it carries no Zone
environment, so this is load-correctness rather than menu data, and `race::load`
says so by name when a Zone race asks for one that has none.

**The Race Box's Zone list is the sixteen** (`Session::tracks_for(Mode::Zone)`),
as the original's `TrackSelection_PopulateList` does: its `Mode == 6` byte `+0x16e`
is `availableInZone` (read 2026-10-02, [zone-start](../ghidra/functions/psp-pulse-usa/zone-start.md)). `catalogue::tracks_of_kind` and `Track::available_in_zone` are the two
listings such a filter would read; nothing dispatches between them, because
which one applies is a title fact and `oag_title::ZoneCircuit` is where that
lives.

**And the Zone HUD draws its labels with no values behind them.** A screenshot of
a Zone race shows `Lap`, `Score` and `Zone` positioned exactly where
`Zone_HUD.xml` puts them and reading blank, which looks like this change broke
something and is instead the pre-existing gap [hud.md](../ui/hud.md) records: a
mode's code substitutes string keys into widgets the layout positioned, that
substitution rule is unread, and Zone is one of the layouts explicitly scoped out
there. [zone-mode.md](../ghidra/functions/psp-pulse-usa/zone-mode.md) has the
same hole from the RE side - what raises `IG_HUD_PERF_ZONE` and what drives the
`Zone_Bar_*` widgets is inside the widget system, not the mode. The environment
swap does not touch any of it.

**Zone's racing line is authored separately from the race one**, which was worth
checking while the start line was a constant fitted on `16_Track`'s *race*
file. Across the sixteen: fourteen have identical control-point counts and one
environment does not - `10_Track` at 844 race / 848 zone, and its reversed twin
`26_Track` at 847 / 852. The line is now derived from each file's own spline
(`Course::START_LINE_ADVANCE`, [lap-counting.md](lap-counting.md)), so the
difference no longer inherits anything. Nothing about Zone lap timing is verified
against the original either way.

### Zone's numbers are not in this repository

`start`, `increment` and `recharge` are read at runtime from
`<Handling><Global><Zone/></Global>` in `Data\XML\HandlingStats.xml` on the
player's own disc, exactly as the original reads them - see
[handling stats](../formats/handling-stats.md). Nothing is invented and nothing is
committed, which is what
[ADR-0006](../architecture/adr/0006-no-copyrighted-content.md) requires.

A source without that file races Zone with no auto-speed, and the load report
says so rather than substituting numbers.

### Two approximations, both deliberate

- **The gate on the speed law.** The original applies it only when
  `(flags & 1) && !(flags & 2)` on the undecoded `craft+0x1c0`, and writes `0.0`
  when the test fails. Bit 0 is known to be the ground-contact bit - it is the
  same bit that gates the brakes - so groundedness stands in for it. Bit 1 is the
  grid state (read live 2026-10-02, [zone-start](../ghidra/functions/psp-pulse-usa/zone-start.md)),
  so `on_grid` stands in for it: a Zone craft stands through the countdown.
- **The shield recharge is live as of 2026-08-10.** It is implemented, it clamps
  to the ship's maximum the way `Ship_SetShield` does, and the pool now depletes:
  wall contact spends `|p| * 0.05 * 0.7` of it through `oag_physics::damage`. So
  a clean zone pays back something a dirty run actually lost. See
  [shield](../ghidra/functions/psp-pulse-usa/shield.md).

### Zone ends when the ship is destroyed

**A Zone run ends when the ship is destroyed.** The disc says so: `ER_ZONE_DEST`
reads `"Ship destroyed on zone"`, and `MSC_EVENT_ZONE` describes the mode as
*"survive for as long as possible before crashing out"*. Confidence **80**.

That is a change of footing rather than of behaviour.
[`zone-mode.md`](../ghidra/functions/psp-pulse-usa/zone-mode.md) first recorded only
that a run ends on bit 12 of `entity+0x860`, with 25 confidence that the bit meant
shield depletion - a guess, and the reason the ending was left out. The string
table corroborates it.

**Implemented 2026-08-10, and the chain is the original's own.** The pool
empties, `Ship_Damage` (`0x088439ac`) puts the craft into state 4, the explosion
runs for half a second, and state 5 sets **bit 12 of `entity+0x860`** - the bit
`Zone_UpdateRacing` ends a run on, and the one
[`zone-mode.md`](../ghidra/functions/psp-pulse-usa/zone-mode.md) recorded as set
by nothing findable. `oag_physics::damage::CraftState` is the state machine and
`oag_race::RaceState::eliminate` is the ending.

Zone is the only one of *the three modes above* that can reach it, because it is
the only one of them that races with damage on - see below. **A single race
reaches it too**, and its own ending is settled the same way: see
[A destroyed craft is out of a single race](#a-destroyed-craft-is-out-of-a-single-race-not-respawned).

**What is deliberately absent is the presentation.** The original plays
`_BLOWUP`, hides the HUD and swings the camera into its mode 5 on the way
through state 4; this engine has none of those, so a wrecked run simply stops.
That is a rendering and UI gap rather than a rules one, and `race.rs` says so at
the point where it would go.

`MSC_EVENT_ZONE` also ends *"Clear the target number of zones to win the event"*,
so a Zone event has a target zone count. That is progression data - M7 - and is
not modelled. **The number itself is now known**: the 2026-09-08 campaign
scoping pass found a 24-entry per-track record family in `FEData.wad` (see
[race-setup.md](../formats/race-setup.md#fedatawad-authors-real-per-track-numbers---race-times-lap-times-ai-difficulty-and-two-mode-independent-constants))
where every one of the 24 carries an identical `<Targets Zone="25"
Elimination="10">` - so the zone target is **25**, flat across every circuit,
and Eliminator's kill target (the count `ER_YOU_ELIM`'s ending refers to) is
**10**, also flat. Confidence 90, a clean census over all 24 files. Not
wired into `oag_race` - this is the number, not the implementation.

**Refined the same day in Ghidra, and the two numbers are not equal in
standing.** `Eliminator_UpdateKillTarget` (`0x0882ce18`) reads the kill target
from **the campaign cell's own gold target** when one is in play, and only falls
back to a global (`DAT_08b30fb0`) otherwise; the campaign's 22 `Elimination`
cells all author `10`/`7`/`5` for gold/silver/bronze, so `10` is both the
`FEData` constant and the campaign's own gold threshold, and the race ends when
**any** ship reaches it (`entity + 0x8d8` is the kill count). Zone is the
opposite: the campaign's 16 `Zone` cells author gold targets of **18 to 24, per
track**, never 25 - so `FEData`'s `Zone="25"` is a default for some other path,
not the campaign's target. See
[race-campaign.md](../ghidra/functions/psp-pulse-usa/race-campaign.md).

### The string table also settles why shield does not matter in the other two

`MAN_P3_PG1_ENER`: *"The Time Trial and Speed Lap events will recover your ship
energy automatically."* `MSC_EVENT_TT` and `MSC_EVENT_SL` each repeat it. So a
depleting shield was never going to end those two modes, and the missing pool
cost them nothing.

**That sentence turned out to be a description of a mechanism, not a design
note.** `Race_ReadSetupOptions` (`0x08896b84`) clears `g_damage_enabled` for
game modes `{5, 7, 10}`, and clearing it is what makes the pool recover: the
original adds `dt * 4` a tick and floors the result at 20
(`oag_physics::damage::regenerate`). Modes 5 and 10 also have weapons cleared
and **share one constructor** in `Race_CreateModeObject` (`0x0882112c`), which
is the time-trial/speed-lap relationship this page already describes. So the
manual string and the switch statement are two independent records of the same
rule, and `oag_gameplay::damage_rules` is the port of it - a time trial's pool
recovers automatically because the original's does, not because this project
decided it should.

Both also grant *"a free turbo pickup once per lap"*, and **it is implemented as
of 2026-08-11** - on the lap edge, into an empty slot only, including lap 1's
own edge (fixed 2026-08-19; the field started every race one turbo short
until then), which since 2026-10-04 is the first line crossing, read from
`TimeTrial_UpdateRacing` (`0x0882ddd8`) - see [pickups.md](pickups.md). The manual string is
no longer the only record of it: `TimeTrial_HUD.xml` authors a
`PickupBackground` and exactly one weapon icon, `TurboIcon`, where `Zone_HUD.xml`
authors none and `Arcade_HUD.xml` authors all thirteen. Two shipped files
agreeing puts it at confidence 85. What a fired turbo does is the recovered `1.2`
engine multiplier and **not** `Engine::turbo`, which is a different term under
different flags and is still unapplied - see [pickups](pickups.md).

**Also out of scope:** the `Zone_Bar_*` widgets and the `IG_HUD_PERF_ZONE` /
`IG_HUD_NEW_ZONE_RECORD` banners. Their writers were not found, and the
zone-specific graphics were scoped out of this work.

### What a Zone run records (2026-12-11)

**No lap record.** Pulse's stored-lap getter, `Profile_GetStoredLapRecord`
(`0x088090a0`, confidence 75,
[hud-message-triggers.md](../ghidra/functions/psp-pulse-usa/hud-message-triggers.md)), has a slot
for modes `3`, `4`, `14`-`16`, `5`, `17` and `10` and returns `0` for every other, Zone (`6`)
among them, so `Profile_IsNewLapRecord` never fires in Zone. Pure, HD, 2048 and Omega inherit it
(their own getters are unread; HD from Pulse, 2048 and Omega from HD).

**The zone and the score, per circuit.** Pulse's `Zone Records` grid is keyed on the track alone
(no class list), with columns zones, perfect zones and score
([fe-menu-definitions.md](../formats/fe-menu-definitions.md), confidence 92); its track panel in
Zone mode shows the best zone (label `zone`, `0x08a849dc`; the table keys it `Zone`) and
`ER_ZONE_SCORE`, `--` before one is set
([race-box-screens.md](../ghidra/functions/psp-pulse-usa/race-box-screens.md), 85); the campaign
cell words its record `<n> ZONES` ([race-campaign.md](../ghidra/functions/psp-pulse-usa/race-campaign.md));
and Pure's Zone panel has `Best Zone` and `Best Score`.

Ours: a `[[records]]` row of mode `zone` holds `best_zone`, `best_perfect_zones` and `best_score`
and no lap or race time; a lap time a file holds on such a row is dropped on load. The three are
independent bests across every class row (chosen, not measured: the original ranks whole runs into
four places, with a name per row, which this store has no field for). Shown by the RECORDS page,
the campaign cell's record line, Pulse's track panel and Pure's Zone panel. Tests:
`oag_records::zone`, `lap_messages_ground_truth` (Pulse, 2048 and Omega),
`selection_screens_ground_truth`, `pure_menu_art_ground_truth`.

2048 and Omega: **ported** (one store and one rule for every title, each with its own disc test
in `lap_messages_ground_truth`). HD, 2048 and Omega track screens show no record rows here, so nothing changes there.

**Not wired:** `IG_HUD_NEW_ZONE_RECORD`/`IG_HUD_NEW_SCORE_RECORD`. A store census finds no writer
of those bits in Pulse (`0x80`/`0x100` into `*(hud+0x3c)+0xe0`), Pure (`0x40`/`0x80` into `+0xdc`)
or HD (`0x400`/`0x800` into `*(hud+0x40)+0xf4`), 75, so there is no trigger to port. 2048 and Omega
have the bits in their drains and their writers are not searched. To read them: in 2048
(`program=/2048/eboot-vita-2048-eu-v104.elf`) the drain is `Hud_UpdateMessages` (`0x81150730`,
reads `*(*(hud+0x3c)+0xf4)`); in Omega (`program=/omega/eboot-ps4-omega-eu.bin`) it is inlined in
the `Hud_Update` at `0x0125e9b0`. Run HD's census on each: every load of the flag word at `+0xf4`
followed by an OR of `0x400` or `0x800` and a store back (ARM `ldr`/`orr`/`str`, x86-64
`or dword ptr [reg+0xf4], imm` or the load/or/store triple).

### What Eliminator, Head to Head and Free Play record (2026-12-11)

**No lap or race time, no record line.** The getter's slots are Arcade (Single Race, `3`),
Tournament (`4`), Time Trial (`5`), Speed Lap (`10`) and the multiplayer modes `14`-`17`
([state-machine.md](../ghidra/functions/psp-pulse-usa/state-machine.md) has the numbering);
Eliminator (`8`), Head2Head (`9`) and Free Play (`7`) have none, so `Profile_IsNewLapRecord` never
fires and the profile keeps no time for them (confidence 75, as Zone above). Ours:
`oag_race::Mode::keeps_times` is the one rule (false for Zone, Eliminator and Head2Head);
`oag_records::keeps_times` adds Pure's Free Play, which runs as a Single Race and files
under its own `free_play` row mode (`Key::filed_for_cell`), so it neither writes Single Race's best
nor chases it (the lap watch forgets the stored best, the `RECORD` readout is off). A save that
holds times for such a row loses them on load, as for Zone. Detonator is HD's own mode with no
Pulse slot, and keeps its times. Pure, HD, 2048 and Omega inherit the rule by lineage (their own
getters are unread; HD from Pulse, 2048 and Omega from HD): **checked, applies, not read**.
Tests: `oag_records::times`, `oag_raceplay::lap_messages`.

## Single race

**The mode weapons happen in, and the reason it exists.** The original clears
`g_weapons_enabled` for all three modes above and then hides every `Weapon Pad`
and empties the trigger list, so no mode this engine had could hand out a pickup
at all - not "a crossing does nothing", but "there is nothing to cross". A
pickup system therefore needed the mode that has weapons, and this is it.
See [pickups](pickups.md).

What it is: a three-lap race with weapons on, damage on, and `Arcade_HUD.xml` -
the layout whose pickup widgets have been parsed since the HUD work and drawn by
nothing until now.

**Three departures from the original, all of them absences.**

- **No opponents.** `MSC_EVENT_SR` promises "a full grid of opponents" and the
  original's `AI DIFFICULTY` row is selectable. That is the AI item; until it
  lands the field is empty rather than parked, for the reason above.
- ~~**No `WEAPONS` row.**~~ **There is one now (2026-09-30).** The original calls weapons "optional" here
  and leaves the row editable; this build's RACE page offers the disc's own `On`/`Off` in a single
  race (`race.weapons`, default `On`), greyed and showing the mode's own answer elsewhere -
  [`race-setup.md`](../formats/race-setup.md). Off drops the weapon pads and clears the damage
  rules' weapons flag together (`Options::weapons_override`).
- ~~**The lap count is ours.**~~ **Not any more, and it is no longer flat.**
  The lap count is **per speed class, not per mode**:

  | Class | Laps |
  | --- | ---: |
  | Venom | 3 |
  | Flash | 4 |
  | Rapier | 4 |
  | Phantom | 5 |

  Confidence **90**, a flat census over the 236 authored `PI_Cell` records in
  `Data\Plugins\grids\grid_00.xml` .. `grid_15.xml`: every cell carries a
  `laps` attribute and across all 236 it is exactly these four values, with no
  exception. See
  [race-campaign.md](../ghidra/functions/psp-pulse-usa/race-campaign.md).

  **The plumbing now exists.** `Mode::laps_target` takes the speed class and
  indexes `Mode::SINGLE_RACE_LAPS_BY_CLASS`; `RaceState::new` takes it too, so
  no construction site can default it silently. The class reaches `oag_race` as
  `oag_tables::handling::SpeedClass` - a crate it already depends on - and the
  disc's own spelling of the class name is resolved onto that enum one layer
  out, in `oag_raceplay::Race::start`, which is the layer that already carries
  the name. Wipeout Pure's `VECTOR` rung has no measured lap count of its own
  (no Pure campaign census has been read), so it falls back to Venom's `3` with
  a warning in the load report; that fallback is **chosen, not measured**, and
  carries no confidence score.

  **This table is the fallback, not the authority, and the retirement clause
  fired 2026-09-14.** A campaign launch now takes the lap count from its own
  cell: `race::Options::laps_override`/`Setup::laps_override` carry
  `oag_tables::race_campaign::Cell::laps` straight through to
  `oag_race::RaceState::laps_target`, overriding whatever this table would
  have answered - `Session::launch_campaign_cell`
  (`crates/game/src/app/session/campaign.rs`) is the one caller. **Only for
  `Time Trial` and `Single Race`**, the two modes this table's own
  `laps_target` already answers `Some` for - `Speed Lap` and `Zone` both
  author a `laps` attribute too (`7` and `0`) that is display convention,
  not an ending, and applying it the same way would end a race the original
  measurably does not; see `race::Options::laps_override`'s own doc. This
  table stays necessary regardless: a Custom Race started outside the
  campaign still has no cell to read one from.

  **A Phantom race's fifth lap has no split row and is not recorded.**
  `MAX_RECORDED_LAPS` is `4` because HD/Fury's `HUD_lap_times.xml` composes
  exactly four rows and no shipped layout on any of the four titles authors a
  fifth - see [hd-hud.md](../formats/hd-hud.md). The array was deliberately not
  widened: five rows would invent a row no measured title has, and would change
  `World`'s size and so the committed state hash, to store a number nothing can
  display. The fifth lap is still counted and still ends the race; only its
  split time is dropped.

  The earlier reading, kept because it is what a future per-class pass on
  another title should start from: the speed-class help text (`MSC_LOAD_VENOM`
  etc., see
  [race-setup.md](../formats/race-setup.md#the-full-mode-list-the-disc-authors-seven-against-this-projects-four))
  hedges "most events" at confidence 78 and says the same thing in prose -
  Venom mostly 3, Rapier and Phantom usually 4 and 5. The census is the hard
  version of it.

### A destroyed craft is out of a single race, not respawned

**A craft destroyed mid-race takes "Ship destroyed" as its result instead of a
finishing place. It does not come back.** Confidence **75**, and the evidence is
the disc's own text plus the executable's field list - the same method
[`ER_ZONE_DEST`](#zone-ends-when-the-ship-is-destroyed) was
settled by, one notch lower because the field-list ordering is read rather than
traced to the widget that consumes it.

The results screen's field list sits at `0x08a82dfc` in `psp-pulse-usa`'s
`BOOT.BIN`, in layout order rather than alphabetically, and reads:

```
ER_RACING  tablehighlight  BigTopText  ER_RES  Line1 .. Line8
ER_SHIP_DES  ER_1STP ER_2NDP ER_3RDP ER_4THP ER_5THP ER_6THP ER_7THP ER_8THP
ER_TT_COM  ER_SL_COM  ER_ZONE_COM  "%s %s"  ER_ELIM_COM  ER_END_TOUR
```

`Line1`..`Line8` are the eight scoreboard rows, and the run that follows them is
that row's **status**, one of three: `ER_RACING` *"Racing"*, `ER_SHIP_DES`
*"Ship destroyed"*, or `ER_1STP`..`ER_8THP` *"1st place"*..*"8th place"*. A
status only means something if the alternatives exclude each other, so a craft
that was destroyed did not go on to take a place - if destruction were followed
by a respawn, the row would end the race either still `Racing` or holding a
place, and `ER_SHIP_DES` would never appear on it.

`ER_SHIP_DES` is `"Ship destroyed"` in English (`"Schiff zerstört"`,
`"Nave destruida"`, `"Nave distrutta"`), read out of the language tables in
`Data.wad` beside `ER_ZONE_DEST`'s `"Ship destroyed on zone"`. The two strings
being distinct is itself part of the argument: Zone gets its own wording because
Zone is a different mode reaching the same state, not because destruction means
something different there.

**Respawn belongs to Eliminator, and the strings say that too.** `ER_DEATHS`
reads *"Deaths:"* and `ER_YOU_ELIM` *"You have been eliminated!"*, both beside
`ER_ELIM_COM` *"Eliminator complete - "*. A mode that counts deaths is a mode
you come back in; a single race has no such row.

**So `oag_race::RaceState::eliminate` ending a single race is right**, and as
of 2026-09-16 the reader of the bit is found: `ArcadeRace_UpdateRacing`
(`0x0882c5c4`) ends the race the moment the *player's* destroyed bit is set,
confidence 82 ([shield.md](../ghidra/functions/psp-pulse-usa/shield.md#who-ends-a-single-race-on-the-destroyed-bit-and-who-comes-back)).
**An opponent is a different matter, and it is out for good too** (corrected
2026-10-02, measured live, confidence 85): nothing watches its bit, so it runs
the original's own state 5 (`1.5` s) and state 6 (`0.8` s for an AI craft) and
then stays in state 6 with its wreck at rest - `Ship_UpdateRespawn` is state
8's update, the Eliminator's, and a write watchpoint on the craft's state saw
no writer after 5 to 6 in 13 s ([shield.md](../ghidra/functions/psp-pulse-usa/shield.md#state-6-measured-on-ppsspp-a-wrecked-ai-craft-stays-down-2026-10-02-pulse-state6)).
State 6's timer plays *"contender eliminated"* at its zero crossing; that
announcer line is not wired. This page, and the port, used to return the
opponent to the track with a full pool after those two dwells
(2026-09-16 to 2026-10-02).

### An AI craft under the kill floor is destroyed

**On HD/Fury, 2048 and Omega, a hit that leaves an AI craft under a race-wide floor destroys it
outright, and each such kill lowers the floor.** The floor starts each race at the class's
`<AIShipKillBalancing AIShipKillEnergy>` (40 % of the pool on every rung of all three discs) and
falls by `AIShipKillEnergyStep` (10) per kill; any damage counts (a wall contact as much as a
weapon), the player is never held to it, and multiplayer modes skip it. So on a 140 pool the
first opponent dies under 56 and the next under 42, so no such opponent shows the CRITICAL damage
effect (40 or less) until two have gone; one this project's driver flies can, as the player's can. Pulse and Pure have no floor: their craft die at zero. Confidence 85 to 88 per claim,
HD read to the instruction with a live threshold, 2048 and Omega read
([ai-kill-floor.md](../ghidra/functions/ps3-hdfury-eu/ai-kill-floor.md)).

In this engine it holds the craft the **original driver** flies (the default for a race with
opponents), not this project's own driver (`--ai ours`), which keeps the player's rules
([ai.md](ai.md#which-ai-flies-2026-10-13)). The title fact is
`oag_title::destroyed::DestroyedCraft::ai_kill_floor`; the numbers are the disc's.

### A destroyed craft records nothing

**A player destroyed before the line in a Single Race, Head2Head or Time Trial gets no
medal, no campaign record, no best time and no loyalty, and the results headline reads
"Ship destroyed".** Confidence **92** on Pulse (static, with the results screen reading the
same byte), **85** on HD, **75** on Omega; the evidence and addresses are in
[race-campaign.md](../ghidra/functions/psp-pulse-usa/race-campaign.md#the-record-gate-a-destroyed-player-records-nothing),
[cell-medal-award.md](../ghidra/functions/ps3-hdfury-eu/cell-medal-award.md#a-destroyed-players-single-race-passes-force--0).
Per mode: Tournament, Eliminator and Detonator force the record through, and Zone and Speed
Lap are exempt from the gate, so all five record a destroyed run (a Time Trial and a Speed
Lap cannot be destroyed in this build, damage being off).

Implemented as `SimRace::result_forfeited`, read where a result is recorded and where the
results are drawn. Pure takes Pulse PSP's rule by lineage (not read). **2048 differs**: it has
no such gate. A destroyed craft is placed behind every survivor, its event is graded on that
place (a "finish" bar fails), its XP is banked with the place award, and only best times are
withheld ([destroyed-event.md](../ghidra/functions/vita-2048-eu-v104/destroyed-event.md); its
loyalty, which the original has none of, stays withheld as HD's). The `EndRace Rewards` panel is still shown,
with no medal and `0` loyalty (**chosen**: what the original shows after the headline there
was not read). Held by `drive_ground_truth::destroyed_race`.

## Eliminator

Race for kills, not position: a full grid, weapons on and scaled up, no lap
target, and a destroyed craft respawns rather than sitting out. Implemented
2026-09-08, from `MSC_EVENT_ELIM`'s own text and the campaign RE pass the same
day settled the ending on:

> *"Eliminator: race for kills, not position, against a full grid of trigger
> happy contenders in a weapons-heavy environment. Weapons do more damage,
> and you cannot absorb pickups, but you regain health after each lap. The
> lap count is not fixed, and the race will end when the kill count is
> reached."*

Four mechanics come straight out of that sentence, each with its own recovery
status:

- **A full grid.** `Mode::has_opponents` answers `true`, the same reading
  `Mode::SingleRace` already has and for the same reason - the text promises
  one outright.
- **Weapons on, and scaled up by a whole second table.** `Mode::weapons_enabled`
  answers `true`, and `race::load` opens `Data\XML\WeaponStats_Elimination.xml`
  instead of the ordinary `WeaponStats_Race.xml` for this mode alone -
  `oag_title::weapons::Weapons::elimination`, a field that existed and named
  this exact file before anything read it. Confidence 90: `DAT_08b32428`
  selects the file (not the speed class) and was measured `0` in a single race
  and `1` in Eliminator, both at Venom - see
  [`missile.md`](../ghidra/functions/psp-pulse-usa/missile.md). This is what
  "weapons do more damage" *is* in the recovered engine: a second, real table,
  not an invented multiplier. A title with no second table (Pure) falls back
  to the ordinary one and says so in the load report.
- **Pads refresh an order of magnitude faster - on Pulse only.** `<WeaponPad
  elimination_refresh_time>` is `0.05` seconds against the ordinary
  `refresh_time`'s `0.55` on both shipped PSP discs, and Pulse stamps it
  (measured live, `docs/gameplay/pickups.md`, "Eliminator and the pads, per
  title"). **HD, 2048 and Omega author `0.15` against `0.75` and never stamp a
  pad in Eliminator at all**: HD measured on RPCS3, 2048 and Omega read in
  `WeaponPads_TestCraft`, where the Eliminator family skips the stamp. `race::load`
  still selects the elimination figure for every title that authors it, which is
  right on Pulse and wrong on those three; the wiring is a handover thread.
- **No energy from an absorb; the absorb is a one-second Shield instead
  (2026-10-03, read statically, confidence 80).** `Mode::pickups_absorb` answers
  `false` for Eliminator alone. Until 2026-10-03 both absorb paths then kept
  the pickup, which is not what the original does: `Ship_AbsorbHeldPickup`
  (`0x08844ec4`), in `g_game_mode` 8 or `0x12` with a weapon held, calls
  `0x088612e8` (writes `5` into both held-id copies, `craft+0x1bc` and
  `+0x1c0`), then `Weapon_RequestFire` (`0x08862d9c`), whose jump-table entry 5
  is `ori 0x20`: fire bit `0x20`, `Shield_Fire`
  ([shield-pickup.md](../ghidra/functions/psp-pulse-usa/shield-pickup.md)). Every
  per-weapon arm of the absorb table then skips `Ship_AddShield` on the same
  flag, `0x08862bc0` writes `-1` into the slot, and the tail skips
  `Ship_PlayAbsorbFeedback`. `WeaponStats_Elimination.xml` authors the Shield's
  `time` as **1 s** (5 s in `WeaponStats_Race.xml`) and its pad odds as zero in
  every column, so this is the only shield the mode has. Ported for the player
  (`Race::eliminator_absorb`); an opponent keeps its weapon, see "Held weapons are
  not a lever" below. Not confirmed live.
- **Health regenerates on a completed lap, in place of absorption - a fifth
  of the maximum, measured.** `Race::eliminator_lap_health_refill` runs on
  the same `outcome.lap_completed` edge the free Time Trial/Speed Lap turbo
  already reads, and as of 2026-09-16 the amount is the original's:
  `Ship_RefillLapShield` (`0x0883de30`) adds 20 % of the skill-indexed
  maximum through `Ship_AddShield`'s clamp and plays the absorb feedback,
  called by `Eliminator_UpdateKillTarget` on the player's craft when its
  crossing count goes up while racing. This used to be a full refill, chosen
  off the sentence alone. See
  [shield.md](../ghidra/functions/psp-pulse-usa/shield.md#ship_addshields-four-callers-and-ship_refilllapshield-0x0883de30).
  One stated departure: it refills every craft's lap here, where the original
  reads the player's slot alone.

### A destroyed craft respawns and is counted, not eliminated from the race

Where a single race or Zone reads `CraftState::Eliminated` as the end
(`RaceState::eliminate`), Eliminator reads it as a **death**:
`Race::tick_eliminator` runs once a tick, over the whole field, and for a
craft that has finished its `Eliminated` sequence it increments
`Standing::deaths`, credits a kill if one is owed (below), refills the shield
pool and puts the craft back on the track through the same recovery
`Race::respawn` already does for an off-track/`Reset` rescue - confidence 40,
inherited from that method's own doc comment, since where an Eliminator
respawn actually happens was not found in the executable either.
`ER_DEATHS` ("Deaths:") is this count's own results-screen row, and a mode
that authors one is a mode you come back into - the reasoning the disc's own
strings settled before any of this landed.

**A 1.5-second dwell before the respawn is measured, separately from the
explosion.** `oag_physics::CraftState::Eliminated`'s own doc comment records
the original moving on "after 1.5 s, into a respawn or the Eliminator's kill
bookkeeping" - `eliminator::DESTROYED_DWELL` is that figure, counted
from the tick the craft reaches `Eliminated` (i.e. *after*
`DESTROYED_DURATION`'s own half-second explosion has already run);
the Eliminator then waits state 8's `1.0` s (the player) or `0.8` s (anyone else, measured live) before the
respawn (`eliminator::eliminator_respawn_delay`, 2026-10-02, `shield.md`).

### Kill attribution is chosen, not recovered

**Nothing in the read executable was traced for how the original decides
*whose* weapon a kill belongs to** - only that the count exists, at
`entity+0x8d8`. `Race::last_damager` is this engine's own rule: the most
recent craft to land a *direct* weapon hit on the one that died is credited,
cleared the instant a wall or another cause deals damage instead, so a stale
hit from long before is never credited for an unrelated death. A splash-only
hit (inside a blast's radius but not the craft it directly struck) is not
credited, and neither is a wall-only death - both count the victim's own
death and nobody's kill. This is a design choice, stated as one, and it is
the piece of Eliminator most likely to need revisiting if the original's own
mechanism is ever read.

### The ending is measured, and the number it uses today is not the flat one first reported

`Eliminator_UpdateKillTarget` (`0x0882ce18`, confidence 80) is a real,
*measured* ending: the mode's own update reads a kill target and ends the
race the instant **any** craft's kill count reaches it - `RaceMode_SetState`
to state 3 - not only the player's. See
[`race-campaign.md`](../ghidra/functions/psp-pulse-usa/race-campaign.md).
`RaceState::eliminator_finished(target, kills)` takes both numbers from its
caller rather than deciding either itself, and `kills` is the field's own
highest `Standing::kills`, exactly matching "any craft".

**The target itself is per-campaign-cell, not a flat number - a correction to
this page's own earlier reading.** A first pass read `FEData.wad`'s
identical `<Targets Elimination="10">` across all 24 per-track records as a
flat census; the campaign RE pass the same day found the real source is
`Data\Plugins\grids\grid_00..15.xml`'s `PI_Cell` records, each with its own
gold-medal figure, and the values actually used are **10, 7 or 5** - never
one flat figure. `FEData.wad`'s `10` was one sample of three read as the
whole population. **A campaign Eliminator launch now fills this in from the
cell's own gold target, 2026-09-14** -
`Session::launch_campaign_cell` (`crates/game/src/app/session/campaign.rs`)
sets `Options::eliminator_kill_target` to `cell.gold`, so the campaign's own
`10`/`7`/`5` reach `Race::start` per race rather than one flat figure. A
Custom Race outside the campaign still has no cell to read, so
`Options::eliminator_kill_target: None` still falls back to
`oag_race::Mode::ELIMINATOR_KILL_TARGET_DEFAULT`, **5** as of 2026-09-30 (the race box's
first `KILLS` entry, see below) - the only figure a `--mode eliminator` run with no campaign
cell in play can have.

### The flip (2026-11-07)

HD and Fury's Eliminator gives the player a half turn on L1: `0.2 s`, velocity kept, free, so the
engine stops the craft and sends it back up the circuit at the field. Opponents do it too, in the
original only. Law, evidence and the other titles:
[eliminator-flip.md](../ghidra/functions/ps3-hdfury-eu/eliminator-flip.md).

### Pulse's FURY rule set (2026-12-02)

On Pulse, PSP and PS2 alike, the Racebox's `RULES` row (under `MODE`, there only while `MODE` is
Eliminator, `oag_game::rules_row`) picks between **PULSE** (this page's kills, the default) and
**FURY**, HD/Fury's Eliminator played on Pulse's craft, circuits and weapons. Added on request;
nothing in Pulse's own executable has it, so the whole set is HD's law applied, **inherited from
HD** (`oag_title::Title::eliminator_fury`, `oag_title::eliminator::FuryRules`):

| Part | FURY | Evidence |
| --- | --- | --- |
| Scoring | `0.1` per point of damage, `20` a kill, `5` a lap, `-5` a death (`ScoreRule::fury`, the same constants HD's `Title` uses) | [eliminator-score.md](../ghidra/functions/ps3-hdfury-eu/eliminator-score.md) |
| Ending | the first craft to a score target; a `TARGET` row appears under `RULES` while FURY is picked, with **HD's Racebox slider** (`minSlide` 200, `maxSlide` 600, `incSlide` 20: `ScoreTarget::Range`, read off HD's `racebox_definition.xml` and held equal to it by `selection_screens_ground_truth::the_target_row_offers_the_steps_of_hds_eliminations_slider`); an untouched row races its minimum, 200; a campaign event's gold target replaces the pick. `KILLS` leaves the page while FURY is picked | same |
| Opponents' scale | `1.0` where `WeaponAIStats.xml` has no `<EliminatorAIStats>` row (Pulse's table has none) | `score_law::resolve` |
| Flip | L1, `0.2 s`, velocity kept, free (`FlipRule::FURY`); a craft's own `eliminator_flip_time` wins | [eliminator-flip.md](../ghidra/functions/ps3-hdfury-eu/eliminator-flip.md) |
| Wrong-way kill | **off**: Pulse's own Eliminator kills the engine of a craft facing back down the track (`wrong_way_kill.rs`); HD has none, and with it on the flip would wreck the craft it turns | HD `CRAFT_LAWS.eliminator_wrong_way_kill` |
| Pace | `ScorePaceTerms::WITH_REPULSER_AND_SHURIKEN`: Pulse's roster holds the Repulser and Shuriken that term was tuned on | "The pace of a score Eliminator" below; binds both drivers, as no original plays FURY; not re-tuned on Pulse (open) |
| HUD | Pulse's `Elimination_HUD.xml` with `KillsText` reading `TARGET ( 200 )` and the rows printing points, plus the **field strip**: HD's race line stood on its end down the left, the lap's end at the top, the player's marker larger and red | `docs/ui/hud.md`, "The Eliminator field strip" |
| Popup | HD's floating `+N` over a craft the person damages or destroys (`PopupStyle::HD`, inherited from HD), through the field-strip fragment's `ScoreFeedBack0`-`15` | [detonator-pulse.md](detonator-pulse.md), "The floating score" |

FURY is on a title only through `Title::eliminator_fury` (`Some` on Pulse, `None` elsewhere), so the
row is absent on every other title and a request for it there races the title's own rules, said in
the loader report. One `Options::eliminator_rules` carries the pick; `oag_raceplay::score_law`
resolves it once at load, so no race reads a title. It is not in any hashed struct (the golden
hashes did not move) and is in the replay header (`[setup] eliminator_rules`). It travels over the
network (2026-12-03, see "FURY over the network" below). A custom campaign's elimination event names it with
`rules` (`docs/formats/custom-campaign.md`), or by the editor's `ELIMINATOR FURY` mode. Medal targets of a FURY event are points
(`SimRace::eliminator_count`).

**Checked against the other titles:** 2048 and Omega already play HD's law through their own
`Title::eliminator` (**ported**); Pure has a kill Eliminator and no flip and was not given the set
(**checked, applies, not wired**: its executable has no `FE_FLIP` and the HUD would need its own strip
fragment, `FuryRules::field_strip`). **Pace, measured on ours only:** with the player parked, three seeds (1, 5, 9, Pulse PSP, Venom, default Elite opponents) ran eight game-minutes and twelve laps without a craft reaching 200 (best scores 136, 125 and 147 of 200, no lap earlier than 40 s): a parked player's race is longer than HD's median ten laps at Novice, which the original has no Pulse counterpart for. **Open:** the pace has no Pulse measurement; the strip's art
is ours and has no original to compare with.

#### FURY over the network (2026-12-03)

Online rooms and LAN hosts play it. The pick is the RACE page's own `RULES`, `TARGET` and `KILLS` rows
(CREATE GAME, ROOM SETTINGS and LAN HOST GAME are that page), so there is one control, not two; the room
and list lines read `/ ELIMINATOR / FURY / TARGET 400`, or `/ ELIMINATOR / KILLS 15` under PULSE. HD's and
Omega's own score Eliminator carries its `TARGET` the same way and reads `/ ELIMINATOR / TARGET 300`. An
untouched row sends where it opens (the slider's authored `default`, 200 on Omega, else the first step:
`rules_row::score_pick`), so the line names the number. 2048
has no `TARGET` row: its room names none and races its own 200.

- **Message layout** (nothing is released, so no protocol version moved): `RaceParams` (the welcome and
  the lobby's `RaceJob`) and `RoomSettings` each gained, after `zone_target`, a string (the
  `RuleSet::name`, empty for the title's own), a `u16` score target (`0`: where the rules' own row opens) and a `u8`
  kill target (`0`: the mode's default).
- **Server authority.** The lobby empties the rules outside a FURY Eliminator, the score target outside an
  Eliminator and the kill target outside a PULSE one, refuses an unknown rules name, and holds a kill target to 25
  (`rooms::MAX_KILL_TARGET`, **chosen, not measured**: the longest entry of Pulse's `KILLS` list). A race
  loaded from the wire takes a score target only if it is one of the rules' own steps (FURY's range, or the
  disc's own `Eliminations` slider on HD and Omega: `score_law::picked_target`), else races where that row opens (the slider's authored `default`, else its minimum), on the server and on
  every client alike. A title
  with no FURY rules races its own and says so in the loader report, and the launch path does not put a
  FURY pick left in the profile on such a title (`rules_row::rules_in_play`). A stored `KILLS` value counts
  only where the booted title's `KILLS` row offers it (`rules_row::kill_pick`), and a stored `WEAPONS` value only
  where the page has the row, which is Pulse's alone (`rules_row::weapons_pick`).
- **Hash.** The rule set is not hashed, so a client that ignored it would agree at tick 0 and diverge at
  the first point scored (`Standing::score` is hashed once non-zero).
- **Evidence** (`crates/net/tests/eliminator_rules_ground_truth.rs`, Pulse PSP EU, server and two
  clients, 5400 ticks, the clients loading from the decoded welcome): every confirmed tick's hash agrees,
  per-slot scores and kills and the target (400) equal on both ends, the first seat's flip press turns
  its craft on the server. A PULSE Eliminator over the same wire has no points, no flip and target 5.
  The PULSE race did not move: `oag_net::race::load` of 01_Track, VENOM, elite, veteran, seed `0x5EED`,
  2 people plus AI, weapons on, ticked 3600 times with no input, hashes `0xf79e162f070dd968` at tick 0
  and `0x8d70694fd36fee88` at tick 3600, before and after (2026-12-03, not a committed test).
- **HD and Omega, evidence:** `an_hd_and_an_omega_network_race_take_a_target_off_their_own_slider`: from the
  decoded welcome a pick of 300 is the race's target on both discs, as is each slider's minimum (200 and 50);
  310 and 0 race where the slider opens (200 on both: HD's minimum, Omega's `default`). Walked on Omega from
  the menus: `an_untouched_omega_target_row_opens_on_its_authored_default` and
  `an_omega_room_made_with_target_untouched_says_its_authored_default`.

### The kill target of a non-campaign Eliminator is the race box's `KILLS` row, and it starts on 5 (2026-09-30)

`Hud_BindWidgets` (`0x0881fbec`) formats `KillsText` as `"%s (%d)"` of `IG_HUD_KILLS` and
the kill target: the campaign cell's gold (`cell+0xa0`) when one is in play, and
`DAT_08b30fb0` otherwise. **`DAT_08b30fb0` has one writer**, `RaceBox_ApplySetupGlobals`
(`0x088e5ff4`, the race box's commit), which `atoi`s the selected entry of the `Eliminations`
list - `5`, `10`, `15`, `20`, `25` - into it. A fresh profile's Racebox, with `RACE TYPE
ELIMINATOR` chosen and the row untouched, shows **`KILLS 5`**, and a Racebox Eliminator ends at
exactly 5 kills. Confidence 90; the widget identification (`+0x120` is `Eliminations`) is 78.
Evidence page: [eliminator-kill-target.md](../ghidra/functions/psp-pulse-usa/eliminator-kill-target.md).

The XML authors `Default="10"` on that list and the running screen does not honour it (why is
not determined). `oag_race::Mode::ELIMINATOR_KILL_TARGET_DEFAULT` is therefore **5**, the
list's first entry; a campaign cell's gold (10, 7 or 5) still wins. This build's RACE page
now has the `KILLS` row (2026-09-30): its values are read off the disc's own `Eliminations`
list, it is greyed outside an Eliminator, and the pick is the Eliminator's kill target
(`oag_game::settings::Race::eliminator_kill_target`). RACE REMIX has no such row and keeps the
default.

### Who is credited with a kill, and how this build's Eliminator reaches five (2026-10-02)

`Ship_Damage` (`0x088439ac`): on the blow that empties the shield, in mode 8, **when the damage
source is a weapon**, the victim's recorded last attacker gets `+0x8d8` (kills) raised, unless
it is the victim. A wall finishing a craft off credits nobody; a wall scrape earlier does not
erase the attacker. This build used to clear the attacker on any wall contact and credit
only a direct hit, never splash: a third of deaths credited nobody. Now credited on the fatal
weapon blow, splash included (`oag_raceplay::eliminator`).

**A parked-player Eliminator on `16_Track` now finishes at the original's target of 5 on 22 of 24
seeds in six game-minutes** (three fixed sets of eight, the last two never swept on; the finish
test pins 5, 9, 13 and 16, all of which finish), in **about 100 to 345 s, median about 230 s,
against the original's 85 s**. Before 2026-10-02 it was 1 of 8 and about 11 kills in five
minutes. Two changes, both in Eliminator only (Single Race and Time Trial are byte-identical, the
lone-craft gate is unchanged):

1. **A destroyed opponent is put back near its wreck, not at the driver's stale index.**
   `Driver::drive` does not run while a craft is down, so the index stops at the death and the
   wreck coasts on, measured at about 250 units (100 samples). A wreck that crossed the start line
   in that time was respawned *behind* it, which `Standing::update` reads as a backward wrap: one
   lap lost, the gate reset to `NeedsNearHalf`, and so the next forward crossing earned nothing.
   The craft was a lap down for the rest of the race (seed 5, slot 2, from tick 3025: distance
   -258 beside a pack at 5,000), invisible to every other craft's `Field` and outside every pack
   rule. This was most of the "string out": 1 of 8 seeds finished, 5 of 8 after this alone, same
   settings, and 11 of 24 over all three sets. The search is windowed around the stale index
   (`RESPAWN_SEARCH_WINDOW`), so a circuit that passes over itself cannot put a wreck on the
   other level; it gave the same result as a whole-ring search on `16_Track`. Guarded by
   `eliminator_finish_ground_truth::a_respawned_craft_keeps_its_place_in_the_race`.
2. **The leader tether is tighter** (`eliminator_pack_scale`, **chosen, not measured**; no
   confidence score): `PACK_REACH` 0, `PACK_EASE_SPAN` 30, `PACK_MIN_THRUST` 0.1
   (`PACK_LOST` stays 1,500; 300 gives the same 22 of 24). A craft with nobody ahead lifts as its nearest follower falls back. Only ever a
   throttle *reduction*, so the AI keeps the player's physics; **whether catch-up by slowing the
   front is acceptable is an open call**. Fix alone, 11 of 24; fix plus this tether, 22
   of 24; with the easing off (`PACK_MIN_THRUST` 1.0) 0 of 8. What the leader does under it: below half
   its top speed for 9 to 18 % of ticks and for at most 2.5 to 5.1 s at a stretch over six
   seeds (cornering and crash recovery included; not separated from the tether).
   **Tried and dropped: wider forward-weapon gates** (cone 0.8, curvature 0.01 in place of 0.94
   and 1/400). With the old tether they raised kills but cut finishes (3 of 8 against 5 of 8); with
   the strong tether they added 2 finishes in 24. Not worth a new public `Tuning` field.
   **A held-Turbo chase was not tried**: Turbo (and speed pads) are lawful speed advantages, and
   Turbo is currently fired the moment it is picked up.

**Why the earlier easing looked insensitive to its parameters.** The scale was logged per tick
per slot: at `PACK_REACH` 60 a leader with any follower inside 60 units ran at full throttle,
which a tight pack nearly always has, so the easing acted on 73 of 1,680 samples; and every craft
the respawn fault had put a lap down read thousands of units behind, past `PACK_LOST`, so it was
not in the pack at all. Reach 60 against 0 is 1 against 3 fields in eight finishing; the
knob was sensitive, the sample just did not show it.

**Beam and Quake kills are credited too (2026-10-02, `pulse-elim-credit`).**
`LeachBeam_Drain` and the Quake wave block write the shooter into the victim's `+0x13c` as the
Cannon does (evidence in `eliminator-kill-target.md`), so `Ship_Damage` credits them; this build
had set neither `last_damager` nor `last_weapon_hit` for either, so a kill by beam or wave
credited nobody. Fixed, and the credit now needs the blow that *emptied the shield* (the shield
is read right after the hit), so a wall that finishes a craft after a hit that left it standing
credits nobody, as in the original. Eliminator only; no other mode's state moves. Parked
player, `16_Track`, seeds 1 to 24 (a fresh sweep, not the earlier three sets), six game-minutes:

| | before | after |
| --- | --- | --- |
| finishes | 22 of 24 | **24 of 24** |
| median time to five | about 210 s | **about 118 s** (65 to 325 s) |
| kills against deaths (seed 1) | 9 against 21 | 18 against 16 |

Deaths with no credit are now close to none in the sweep (kills run level with deaths on every
seed). The original's 85 s is still ahead of the median by about a third.

**A hit no longer hurts bystanders, and the mode is a quarter slower for it (2026-12-24).** A
Missile, a Bomb or a Shuriken damaged every craft in its radius, the Missile's firer included; now
the struck craft pays alone, as the original's code does
([weapon-lineage.md](weapon-lineage.md#who-a-hit-damages-and-who-it-pushes)). Parked player,
`16_Track`, seeds 1 to 48, same machine (`ai_head_to_head_board::eliminator_ours` and
`eliminator_original`):

| Driver | | finishes | median time to five | range | kills a minute |
| --- | --- | --- | --- | --- | --- |
| ours | before | 48 of 48 | 100 s | 49 to 155 s | 9.7 |
| ours | after | 48 of 48 | **126 s** | 64 to 189 s | 8.4 |
| the original's | before | 48 of 48 | 116 s | 69 to 212 s | 8.5 |
| the original's | after | 48 of 48 | **140 s** | 86 to 215 s | 7.5 |

~~The original's one reading is 85 s, so the extra damage had been hiding part of what the field
still lacks.~~ **The 85 s was not the original's usual time**: measured over whole races it
takes about three minutes at this difficulty
([below](#the-chain-from-pad-to-kill-against-the-original-2026-12-24)). Every "85 s" above and
below is that one early reading.

Still open:

- ~~**Time to five is about 1.4 times the original's.**~~ **Now 0.9 times it (2026-10-03)**:
  with opponents firing on the original's own law ([below](#firing-on-the-originals-law-2026-10-03)),
  seeds 1 to 240, **median 75 s**, 17 to 154 s, 13.6 kills a minute. Since 2026-10-04 opponents also fire the Repulser, and the 240-seed figures predate it; re-measured on the four gated seeds only: 13/16/5/9 went from 71.4/105.8/64.3/53.2 s to 15.7/65.6/70.5/73.1 s (seed 13: one Repulser finished five craft already at 8-15 of 95 shield). History: re-measured 2026-10-03 on main at
  `fbc6cb95` (later than the 147 s median of 2026-10-02): parked player, `16_Track`, six
  game-minutes, seeds 1 to 24: 24 of 24 finish, **median 135 s**, 33 to 196 s; seeds 1 to 240:
  240 of 240, **median 117 s**, mean 122 s, 13 to 225 s, the field scoring **8.1 kills a minute**.
  The original: 85 s. With empty-slot opponents steering for weapon pads (below), **median 108 s**,
  mean 108 s, 17 to 232 s, **9.1 kills a minute**.
- **Wall deaths are not a lever (2026-10-03).** Every opponent death in that 24-seed sweep was
  logged with the shield lost to walls and to weapons over the 2 s before it (the wall's share
  read off `wall_shield_charged_of`, the rest of the pool's drop taken as weapon): of **393
  opponent deaths, 392 were finished by a weapon blow and 1 by a wall** (seed 14, tick 1085,
  after a 94-point weapon hit that left 1 point). Per seed, kills credited run level with
  deaths; the only shortfalls are that wall death and a death in a race's last half second
  (13 to 29 ticks before the finish on seeds 3, 13, 14 and 19), whose credit would land after
  the race has ended on the fifth kill. The 2 s before a death average
  37.7 points of weapon loss against 0.08 of wall. The older figure ("11 of 30 deaths with no
  weapon hit", seed 5) predates the beam and quake credit and no longer holds.
- **Held weapons are not a lever either (2026-10-03).** Over seeds 1 to 48 opponents hold a
  weapon for about 45 % of their craft-ticks (wrecked ticks included in the denominator): Missile 19 % of that, Leech Beam 14 %, Shuriken 14 %,
  Cannon 13 %, Plasma 13 %, Rocket 12 %, Mine 7 %, Bomb 5 %, Quake 3 %. Two outlets were built
  and swept over seeds 1 to 240 against the same binary with them off:

  | Outlet | Median | Mean | Kills a minute | Median shift, 95 % bootstrap |
  | --- | --- | --- | --- | --- |
  | none | 117 s | 122 s | 8.11 | - |
  | the original's own rule (below) | 112 s | 119 s | 8.09 | -4.8 s [-15.7, +4.6] |
  | that, plus a held Cannon, Leech Beam, Mine or Bomb absorbed after 10 s (chosen) | 115 s | 122 s | 8.02 | -2.3 s [-14.5, +8.4] |

  The first halved the craft-ticks spent on a Mine or Bomb, the second halved those on a Cannon
  or Leech Beam, and the field's kill rate did not move with either, so neither shipped. **The
  original's rule** is `WeaponAi_DecideFireOrAbsorb` read for mode 8 (see
  [weapon-ai.md](../ghidra/functions/psp-pulse-usa/weapon-ai.md#mode-8-what-the-original-does-with-a-held-weapon-read-2026-10-03)):
  a Mine or Bomb is laid with no target at all, and anything is absorbed (into the one-second
  Shield above) at `0.001` a quarter-second decision, so the original discards next to nothing
  either.
- **A held-Turbo chase cannot happen in this mode.** `WeaponStats_Elimination.xml` gives the
  Turbo zero pad odds in every column (`human`, `front`, `back`, `ai`), and no craft held or ran a
  Turbo in any sweep. Speed pads remain the only lawful speed advantage.
- ~~**What is left is the fire decision.**~~ **Ported 2026-10-03** - see
  [below](#firing-on-the-originals-law-2026-10-03). It was the lever: the kill rate went from 9.1
  to 13.6 a minute.
- ~~**A backward wrap costs a lap in every mode.**~~ **Fixed 2026-10-02.** The original's lap target
  is never lowered by a reverse crossing (`Craft_UpdateLapProgress`, static, confidence 92), so
  `Standing` and `RaceState` keep a `reversed` deficit instead; see `lap-counting.md`. The
  no-lap half of `an_immediate_re_crossing_after_a_backward_wrap_earns_no_lap` stands, its lap
  value changed. No committed golden moved and the 24-seed Eliminator sweep is identical (no
  craft ends a sweep with a deficit). Not observed live with a reversed craft.
- **The player's Eliminator respawn** reads `last_on_track`, latched each tick the craft is near
  the spline, so a player wreck that coasts over the line may lose a lap the same way. Not
  checked, nobody drives in the finish test.

The original's decision is `WeaponAi_DecideFireOrAbsorb` ([weapon-ai.md](../ghidra/functions/psp-pulse-usa/weapon-ai.md));
its fire half is ported (below), its absorb half is not. Guarded by
`crates/raceplay/tests/eliminator_finish_ground_truth.rs`.

### Steering for weapon pads (2026-10-03)

**Ours, chosen, not measured.** In an Eliminator an opponent whose weapon slot is empty steers for
the next weapon pad on its line instead of driving the authored line over it. Nothing read of the
original says its AI does this: the weapon-pad list (`world+0x10c`, count `+0x1d4`) has three
documented readers, `World_CollectNodeLists`, `WeaponPads_TestCraft` and the weapons-off reset
([pads.md](../ghidra/functions/psp-pulse-usa/pads.md)), and none is AI code. That is a reading of
the documented callers, not an exhaustive cross-reference. It obeys the player's physics: the
driver is handed a place in the road, never thrust, speed or shield.

How it works. `RaceSim::pad_for` (`crates/raceplay/src/field/pad_seek.rs`) projects each pad's
centre onto the AI line once at the start, and each tick hands an empty-slot craft the next armed
pad within 150 units, as `oag_ai::Field::pad` (distance ahead, offset across the line). Of a pair
straddling the line it picks the one nearer across to where the craft already is. `Driver::drift`
blends its finished lateral offset toward the pad's offset on a smoothstep, total inside 40 units
(`crates/ai/src/driver/pads.rs`), and drops the pull while it is dodging a laid charge. The
corridor clamp still bounds it. `PadSeeking::for_mode` turns it on for an Eliminator and off for
every other mode, and a driver handed no pad computes the same bits as before, so no golden hash
moved. A held weapon blocks a pickup, so a full-slot craft keeps the line. The player's own slot
is never handed a pad, so an autopilot driving the player does not detour. A score Eliminator (HD's) seeks
no pad ([The pace of a score Eliminator](#the-pace-of-a-score-eliminator-2026-11-09)).

**A pad off the lap's road is skipped.** `05_Track`, `14_Track` and `07_Track` author pads on
the branch of a split their lap ring does not drive, and `07_Track` one on a deck stacked over
the line. Projected onto the line, those come out 34 to 153 units across a corridor of 0 to 17,
or up to 64 units off its lateral axis, and steering at one would pin a craft to the corridor's
edge every lap. `line_positions` drops a pad whose centre overhangs the corridor by more than
5 units (about the pad's half-width) or sits more than 8 units off the line's lateral axis.
Checked on all twelve circuits: every pad a lap can reach overhangs by at most 2.0 units
(`16_Track`'s far pad) and sits within 3.3, and every skipped one overhangs by 10.2 or more or
sits 28 or more off the axis.

The pickup gap it closes. With the player parked on `16_Track`, opponents spend 54 % of their
racing ticks with an empty slot and wait a median 9.7 s from emptying to the next pickup. The
circuit's nine pads sit up to 19.8 units off the line (two pairs straddle it).

Sweep: parked player, VENOM, kill target 5, six game-minutes, one binary with the steering
switched per arm (`RaceSim::set_pad_seeking`). Shield lost to walls is the sum over the run of
`wall_shield_charged_of`, per craft-minute of racing. It is not a per-lap figure and not an
end-of-run shield.

| `16_Track`, seeds 1 to 240 | off | empty slot (ships) | every craft |
| --- | --- | --- | --- |
| finishes | 240 | 240 | 240 |
| median time to five | 117 s | **108 s** | 107 s |
| mean | 122 s | **108 s** | 105 s |
| min to max | 13 to 225 s | 17 to 232 s | 17 to 200 s |
| quartiles | 94 / 117 / 149 s | 85 / 108 / 135 s | 88 / 107 / 123 s |
| kills a minute (field) | 8.11 | **9.08** | 9.41 |
| pickups per craft-minute | 3.07 | 3.60 | 3.75 |
| share of racing ticks with an empty slot | 0.54 | 0.45 | 0.44 |
| median wait for a refill | 9.7 s | 7.6 s | 7.2 s |
| wall-contact ticks per craft-minute | 10.24 | 10.70 | 11.83 |
| shield lost to walls per craft-minute | 1.75 | 1.86 | 2.05 |
| paired median shift against off, 95 % bootstrap | - | -6.3 s [-22.1, -2.7] | -12.3 s [-20.5, -5.0] |
| seeds faster than off | - | 141 of 240 | 148 of 240 |

Every craft against empty slot only: -3.4 s [-11.4, +3.9], within noise, and it costs more wall
contact. Empty slot only ships.

Shield, opponents only, seeds 1 to 240: **per-lap**, the shield a craft carries as it crosses
the line, averaged over every crossing, is 56.4 off and 56.3 with the steering; **end-of-run**,
the field's mean shield on the finish tick, is 45.1 off and 45.2 with it. A respawn resets the
shield, so neither is a survivor's figure.

Two other circuits, seeds 1 to 48, off against empty slot:

| | median | mean | kills a minute | wall-contact ticks per craft-minute | shield to walls per craft-minute | paired shift |
| --- | --- | --- | --- | --- | --- | --- |
| `01_Track` | 128 to 112 s | 133 to 115 s | 7.54 to 8.47 | 9.59 to 11.25 | 1.97 to 2.27 | -13.7 s [-37.8, -2.6] |
| `09_Track` | 133 to 116 s | 135 to 124 s | 7.25 to 8.64 | 5.83 to 9.51 | 1.00 to 1.84 | -13.4 s [-43.1, +12.1] |
| `14_Track` | 151 to 133 s | 146 to 134 s | 6.32 to 6.97 | 6.49 to 7.37 | 1.29 to 1.36 | -5.3 s [-42.7, +13.3] |

The two split circuits whose pads the lap mostly does not drive are where it matters most,
because there the field is starved of pickups (a median 26 to 31 s between them, off). An
unfinished run counts as 360 s here:

| seeds 1 to 48 | finishes | median | kills a minute | median refill | wall-contact ticks per craft-minute | shield to walls per craft-minute |
| --- | --- | --- | --- | --- | --- | --- |
| `05_Track` off | 37 | 289 s | 3.44 | 26.0 s | 7.64 | 1.62 |
| `05_Track` with | **46** | **216 s** | 4.28 | 13.9 s | 7.69 | 1.40 |
| `07_Track` off | 24 | over 360 s | 2.83 | 31.3 s | 16.90 | 2.29 |
| `07_Track` with | **48** | **207 s** | 4.60 | 18.6 s | 18.95 | 2.76 |

Per-lap shield at the line and end-of-run shield at the finish tick, off to with: `05_Track`
58.3 to 59.3 and 49.9 to 46.7; `07_Track` 58.6 to 55.1 and 49.3 to 45.6; `14_Track` 57.2 to
53.4 and 46.5 to 46.3.

Tuning tried and not shipped, seeds 1 to 240 on `16_Track`, paired against the shipped 150/40:
a 220-unit pull total inside 100 (+2.9 s [-5.6, +10.5]), and an aim extrapolated through the pad
once it is nearer than the steering lookahead (capped at three times; with 150/40, -0.9 s
[-8.1, +3.8]; with 220/100, -1.6 s [-9.6, +1.5]). All within noise. The far pad of `16_Track`
(19.8 units left, outside the 17.8-unit corridor) is still mostly missed: the craft swings about
10 units toward it and arrives short, because the steering aims a lookahead past the pad.

The gap to the original's 85 s that remained here was the fire decision, ported in the next
section. Guarded by
`crates/raceplay/tests/eliminator_pads_ground_truth.rs` (pickups per empty craft-minute over seeds 1
to 6, one game-minute each: 7.20 with the steering, 5.48 without).

### The pace of a score Eliminator (2026-11-09)

**Ours, chosen, not measured.** Since 2026-12-29 these terms bind this project's driver only
([below](#the-original-driver-takes-no-pace-term-2026-12-29)). HD's Eliminator is won on points
([eliminator-score.md](../ghidra/functions/ps3-hdfury-eu/eliminator-score.md)). The original's
Novice race on Vineta K (Venom, target 200) ended when its leading opponent was on lap 10, nine
laps done. That is one race, so n = 1, and nothing of the original's Skilled or Elite is
measured. `oag_raceplay::score_pace` holds ours near it. Its terms apply only where the race's
Eliminator is won on points (HD, 2048, Omega), so a kill Eliminator (Pulse, Pure) and every other
mode run as before. **The pace was tuned on HD alone**; 2048 and Omega take it unmeasured. The
terms are per title (`oag_title::eliminator::ScorePaceTerms`, `Title::score_pace`, chosen): HD's
were retuned on its own roster (see "HD's real pickup roster" below), and 2048 and Omega take that
roster and those terms by lineage
([2048 and Omega](#2048-and-omega-take-hds-roster-and-terms-by-lineage-2026-11-30)).

| Term | What it does | Why |
| --- | --- | --- |
| Trigger | Every tier drops Mines and Bombs on `trigger_share` of its pilot's own trigger span (`0.2`; HD `1.0`), and holds the Cannon at all | Novice's appetite is `0` (`Difficulty::aggression`). A Novice opponent that took a Mine, Bomb or Cannon held it for good, so its slot never took another pad |
| Stale | HD only: a Mine, Bomb or Cannon held 10 s (`stale_seconds`), and not mid-drop, goes on the Eliminator's Shield (`Race::eliminator_absorb`) | The three are held 24 to 42 s a grant on HD's roster, and a held weapon blocks the next pad. See below |
| Absorb | The measured decision's absorb half spends the weapon on the Eliminator's 1 s Shield (`Race::eliminator_absorb`, the player's path) instead of keeping it | The decision and HD's `absorbScale` (`3.6 / 2.6 / 0.6`) are measured ([weapon-ai-fire.md](../ghidra/functions/ps3-hdfury-eu/weapon-ai-fire.md)); keeping the weapon fired it later instead |
| Hold | The Hard rung (Elite, Ace) keeps a fresh pickup 20 s before spending it in any way (fire, drop, absorb, Turbo, Autopilot), on top of the measured 0.8 s gate | Measured on ours: an Elite opponent spent a Missile 1.5 to 1.8 s after taking it, and scaling the fire odds by 0.2 did not lengthen that. Why is unverified; the window's flat second chance (`rates[4]`, which ignores the odds) is a candidate. A held weapon blocks the next pad, so the hold paces supply. Novice and Skilled absorb enough of theirs |
| No pad seeking | `PadSeeking::Off` ([Steering for weapon pads](#steering-for-weapon-pads-2026-10-03)) | Tuned for Pulse's five-kill race. Here it doubled the supply |
| No pack | `RaceSim::eliminator_pack_scale` is `1.0` | Tuned for Pulse's five-kill race. A pack this dense let one Repulser take several kills at once |

**Before and after.** Measured on Vineta K, Venom, the person under autopilot, seeds 1 to 12.
Race length is the leading opponent's completed laps when the race ends; a race still running at
60,000 ticks (1,000 s) counts at the laps it had.

| Tier | Before: laps, median (range) | Before: time, median | After: laps, median (range) | After: time, median |
| --- | --- | --- | --- | --- |
| Novice | 19 (5-20); 7 of 12 never reached 200 | 957 s | 10 (2-19) | 524 s |
| Skilled | 1 (0-2) | 90 s | 7.5 (2-23); seed 5 never reached 200 | 350 s |
| Elite | 1 (0-1) | 71 s | 6 (4-13) | 289 s |

Those rows were measured with every craft on the medium shield slot. Novice now starts on its
`easyshield` slot ([handling-stats.md](../formats/handling-stats.md), "Which difficulty picks the
shield slot"), which moves the pace; Skilled and Elite read the plain shield as before. The same
twelve seeds, one binary (`Options::skill_level` `1` for the medium slot, unset for the
difficulty's own), the leading opponent's completed laps when the race ends:

| Tier | Medium slot: laps, median (range) | Medium slot: time, median | Difficulty's slot: laps, median (range) | Difficulty's slot: time, median |
| --- | --- | --- | --- | --- |
| Novice | 10 (2-19); seed 9 still running at 1,000 s | 517 s | 8 (2-17), every seed reaches 200 | 433 s |
| Elite | 6 (4-13) | 289 s | 6 (4-13), the same slot | 289 s |

The original's nine laps (n = 1) sit between the two medians. Novice's sorted laps on the
difficulty's slot: 2, 3, 6, 7, 7, 7, 9, 10, 12, 12, 15, 17. Seed 1 alone read 11 laps on the medium
slot and 7 on the difficulty's: a single seed moved by the shield, which is why the pin takes the
median over all twelve.

Opponents' points by award kind, pooled. Per completed lap, then per craft-minute:

| Run | Damage | Kill | Death | Lap | All |
| --- | ---: | ---: | ---: | ---: | ---: |
| Original, Novice (runs 2 and 3, 35 craft-laps) | 4.70 / 3.11 | 5.26 / 3.48 | -1.14 / -0.76 | 5.75 / 3.81 | 14.57 / 9.65 |
| Ours before, Novice | 0.89 / 1.04 | 0.93 / 1.10 | -0.17 / -0.19 | 5.75 / 6.75 | 7.40 / 8.69 |
| Ours before, Skilled | 39.98 / 29.26 | 64.44 / 47.16 | -10.68 / -7.82 | 6.25 / 4.57 | 100.00 / 73.17 |
| Ours before, Elite | 52.65 / 37.92 | 83.60 / 60.21 | -12.72 / -9.16 | 7.00 / 5.04 | 130.53 / 94.01 |
| Ours after, Novice | 2.82 / 3.24 | 4.24 / 4.87 | -0.92 / -1.06 | 5.75 / 6.60 | 11.89 / 13.65 |
| Ours after, Skilled | 3.54 / 4.39 | 5.17 / 6.42 | -0.92 / -1.15 | 6.25 / 7.76 | 14.03 / 17.43 |
| Ours after, Elite | 4.05 / 5.27 | 5.12 / 6.66 | -0.90 / -1.18 | 7.00 / 9.10 | 15.27 / 19.85 |

Opponents' shield, Novice. Per lap (the shield at each lap crossing) and at the end of the run are
separate figures. Original: per lap 106.8, 58.6 and 90.7 in runs 2, 3 and 4; end of run 85.0, 40.2
and 82.1. Ours after, seeds 1 to 3: per lap 53.1, 56.4 and 51.2; end of run 35.1, 59.4 and 63.0.

**What was high.** The awards match the original row for row, so the rate was how often a hit
landed. Our opponents spent most pickups within about 2 s of taking them. Before, Skilled and Elite opponents took 4
to 9 pickups a lap. The Repulser and the Quake dealt the most damage. HD's Repulser runs Pulse's
law (`I:Pulse` in [weapon-lineage.md](weapon-lineage.md)), and in a bunched field one wave took
up to five kills. At Novice it was the reverse: the clogged slot gave 0.1 pickups a lap. Scaling
the fire odds by 0.2 moved neither the hold time nor the race length; why is unverified.

**Still different, not tuned here:**

- Our opponents lap Vineta K in about 48 s at Novice. The original's took 80 to 100 s in these
  runs.
- The spread is wide: seeds of one tier range from 2 to 19 laps, because one craft's run of kills
  decides a race.

Reproduce: the `OAG_SWEEP` test `hd_eliminator_hud_ground_truth::sweep_score_changes` writes one
race's CSV (`OAG_SWEEP_OUT`, `OAG_SWEEP_SEED`, `OAG_SWEEP_DIFFICULTY`). `scripts/hd-eliminator-award-rates.py`
pools the award table off ours or the original's CSVs. `sweep_race_length` (`OAG_SWEEP`,
`OAG_SWEEP_DIFFICULTY`, `OAG_SWEEP_RUNG`, `OAG_SWEEP_SEEDS`, `OAG_SWEEP_OUT`) writes one line per
seed for the length table.

The pins take the median over the twelve seeds, not one seed's race. Novice
(`hd_eliminator_hud_ground_truth::a_novice_score_eliminator_reaches_its_target_at_about_the_originals_pace`):
the median is 6 to 12 laps, a third either way of the original's 9 (measured 10 since projectiles
launch along the located track's up, 9 before). A race still running at 1,000 s counts at the laps
it had, and the median must not depend on it: fewer than half unended, each at or past the median
(seed 1, at 19). Elite
(`an_elite_score_eliminator_takes_more_than_a_few_laps`): every seed reaches 200 and the median is
at least 4 (measured 9, 6 before the launch normal moved; 1 before the hold). Every race either
pin ends is also checked for a board ranked on points
([projectile-launch-normal.md](../ghidra/functions/ps3-hdfury-eu/projectile-launch-normal.md),
"Landed"). Between seeds the same tier spans 2 to 17 laps, so a
single seed's bound fell out when the shield moved one seed from 11 laps to 7.

**HD's LeachBeam drain on its measured trip law (2026-11-15, `hd-leach-2`).** Two changes to the
per-trip drain, both read off `EBOOT.elf` and checked on RPCS3
([weapons.md](../ghidra/functions/ps3-hdfury-eu/weapons.md#the-ball-rides-the-strip-2026-11-15-hd-leach-2)):
the trip's length is the two craft's gap along the course (`Craft_GetTrackGap`, `0x000d0398`,
stored at `strip + 0x140` by `BeamPath_Rebuild`), not their distance in space; and the ball's clock
runs only in `LeachBeam_Update`'s state 4 (`0x00153960`), 0.7 s after the fire. Both make drains
rarer, so opponents score damage points more slowly. Novice, the leading opponent's completed laps,
one binary per row:

| Drain | Seeds | Median | Sorted laps |
| --- | --- | ---: | --- |
| straight distance, from the fire (before) | 1-12 | 10 | (recorded above) |
| track gap, from the fire | 1-12 | 13 | 2, 5, 6, 9, 10, 12, 14, 14, 16, 17, 19, 20 |
| track gap, from state 4 | 1-12 | 10 | 4, 4, 5, 5, 7, 10, 11, 16, 17, 17, 18, 20 |
| track gap, from state 4 | 13-24 | 6 | 3, 5, 5, 6, 6, 6, 6, 7, 7, 10, 17, 18 |
| track gap, from state 4 | 1-24 | 7 | the two rows above together |

On seeds 1 to 12 the track gap alone made 243 arrivals where the straight distance made 306, and
the not-located fallback (the course length) never fired. With the clock in place the median moved
four laps between two sets of twelve seeds, more than one set can pin, so the Novice pin now takes
the median over seeds 1 to 24 (`NOVICE_PACE_SEEDS`). The window stays 6 to 12, anchored on the
original's 9 laps (n = 1, a third either way); 7 sits inside it. Elite keeps seeds 1 to 12 and
passed unchanged.

**HD's real pickup roster slows ours to a median of 14 laps (2026-11-26, `hd-weapon-roster`).**
HD never hands out the Repulser or the Shuriken
([pickup-draw.md](../ghidra/functions/ps3-hdfury-eu/pickup-draw.md)); every figure above this
paragraph was measured, and the pacing terms tuned, with both in our pool. Vineta K, Venom, the
leading opponent's completed laps, one tree with the roster and one without it:

| Run | Median | Sorted laps |
| --- | ---: | --- |
| Novice, seeds 1-24, Repulser and Shuriken in the pool | 8 | 3, 4, 4, 4, 5, 5, 5, 5, 6, 7, 8, 8, 9, 11, 11, 14, 14, 15, 16, 16, 17, 17, 17, 19 |
| Novice, seeds 1-24, HD's roster | **14** (two seeds still running at 1,000 s) | 5, 7, 9, 9, 11, 12, 12, 13, 13, 13, 13, 14, 14, 14, 14, 14, 14, 14, 16, 16, 17, 19, 20, 20 |
| Elite, seeds 1-12, Repulser and Shuriken in the pool | 6 | 1, 3, 3, 3, 4, 6, 6, 7, 8, 8, 9, 11 |
| Elite, seeds 1-12, HD's roster | 9 | 6, 7, 7, 8, 8, 8, 10, 11, 11, 15, 16, 21 |

The Novice median is 14 with the person's pass-on removed too, so the roster itself moves it, not
the draw law. The Novice pin's window (6 to 12) is anchored on the original's nine laps and is not
met on these terms.

**Why the roster slows it, and HD's own terms (2026-11-27, `hd-score-pace`).** A scratch sweep
counted, per weapon over Novice seeds 1 to 24, the grants and how long each was held, with the
pool switched per run (`SimSetup::allowed_weapons` and `pickup_order` emptied gives the old
pool, which reproduces the median of 8 seed for seed):

| Weapon | Grants, old pool | Mean held, old pool | Grants, HD's roster | Mean held, HD's roster |
| --- | ---: | ---: | ---: | ---: |
| Mine | 268 | 24.7 s | 357 | 26.4 s |
| Bomb | 200 | 26.6 s | 290 | 24.1 s |
| Cannon | 221 | 42.8 s | 298 | 40.2 s |
| Rocket, Missile, Plasma, Quake, LeachBeam | 1151 | 1.2 to 1.6 s | 1545 | 1.3 to 1.9 s |
| Repulser, Shuriken | 452 | 1.4 s | - | - |

Mine, Bomb and Cannon fill about nine tenths of the time a slot is held. The Repulser and the
Shuriken were both spent at once, so without them the three slow weapons rise from 30 % to 38 %
of grants and the slot is blocked longer: mean field kills a race fell from 11.2 to 9.6, and the
fast races are the ones whose slots stood empty more. Rocket grants went up, so it is supply, not
a lost kill weapon. The AI's drop and Cannon decisions are ours (`C` and `?` in
[weapon-lineage.md](weapon-lineage.md)), so the fix is a retune, chosen.

`trigger_share` alone does not pin it: the Mine is dropped only with somebody close behind, and
the Cannon's hold does not read the share (`Driver::holds_fire`). Novice medians, seeds 1 to 24:
`0.2` 14, `0.4` 10, `0.8` 12, `1.6` 10. A stale time spends what the share cannot. Novice medians
over three sets of 24 seeds:

| Terms | 1-24 | 25-48 | 49-72 |
| --- | ---: | ---: | ---: |
| `0.2`, no stale time | 14 | 14 | 12 |
| `0.2`, stale 5 s | 11 | 10 | 10 |
| `0.2`, stale 10 s | 10 | 11 | 9 |
| `1.0`, stale 7 s | 10 | 11 | 8 |
| **`1.0`, stale 10 s (HD)** | **9** | **9** | **9** |
| `1.0`, stale 13 s | 10 | 12 | 9 |

HD's terms, Novice seeds 1 to 24 sorted: 4, 7, 7, 7, 8, 8, 8, 8, 8, 8, 9, 9, 10, 10, 10, 11, 11,
12, 12, 13, 15, 15, 17, 17; every race reaches 200. Elite seeds 1 to 12: median 8 (4, 6, 7, 8, 8,
8, 9, 11, 12, 13, 14, 19), every race reaches 200; Elite's 20 s hold comes before the stale time,
so its stale spend lands at 20 s. Pulse, Pure, 2048 and Omega Eliminators and an HD single race
hash identically after 7,200 ticks with and without the change (Novice and Elite, seeds 1 and 2).

**HD's AI repeat and its one-live exclusions, wired (2026-11-27, `hd-pickup-exclusions`).** HD's
AI draw no longer refuses a repeat, and both draws leave out the LeachBeam and the Quake while one
is held or running and the Cannon while two craft hold one
([pickup-draw.md](../ghidra/functions/ps3-hdfury-eu/pickup-draw.md)). `ScorePaceTerms` were not
retuned: the Novice median stays inside 6 to 12.

| Tree | Novice median, seeds 1-24 | Novice median, seeds 25-48 |
| --- | --- | --- |
| Before (roster and pace terms only) | 9 | 9 |
| AI repeat alone | 11 | 8 |
| AI repeat and the three exclusions | **10** | **10** |

Both items, seeds 1 to 24 sorted: 5, 6, 7, 7, 8, 8, 8, 9, 9, 9, 10, 10, 11, 11, 12, 12, 12, 13,
14, 14, 15, 18, 18, 19; seeds 25 to 48: 5, 5, 5, 5, 6, 8, 8, 9, 10, 10, 10, 10, 11, 11, 12, 12,
13, 14, 15, 16, 17, 17, 17, 18. Every race reaches 200. The Elite pin (more than three laps, every
race ends) holds. Pulse PSP and PS2, Pure, 2048 and Omega single races hash identically at tick
3,600 before and after (seed 7, opponents on).

#### 2048 and Omega take HD's roster and terms by lineage (2026-11-30)

2048 and Omega now draw HD's roster with HD's terms
([pickup-draw.md](../ghidra/functions/ps3-hdfury-eu/pickup-draw.md#cross-title)). **Both score
Eliminators got longer for it, and HD's terms do not win that back.** Venom, the person under
autopilot, a target of 200 unless named (the 50 rows are the Omega slider's minimum, not what a Racebox
race starts on, which is its authored 200), a race still running at 1,000 s counting as 1,000 s at the
laps it had; Novice over seeds 1 to 72, Elite over 1 to 36. "Before" is the old pool with the terms
tuned on it.

| Title, circuit | Tier | Arm | Median time | Median laps | Unended |
| --- | --- | --- | ---: | ---: | ---: |
| 2048, Altima | Novice | before | 501 s | 5.5 | 11 of 72 |
| | | HD's roster, old terms | 1,000 s | 11 | 41 of 72 |
| | | HD's roster and terms | 673 s | 7 | 16 of 72 |
| 2048, Altima | Elite | before | 525 s | 6 | 1 of 36 |
| | | HD's roster, old terms | 912 s | 12 | 15 of 36 |
| | | HD's roster and terms | 967 s | 12 | 17 of 36 |
| Omega, Tech De Ra | Novice | before | 536 s | 10 | 5 of 72 |
| | | HD's roster, old terms | 826 s | 16.5 | 20 of 72 |
| | | HD's roster and terms | 744 s | 15 | 9 of 72 |
| Omega, Tech De Ra | Elite | before | 826 s | 19.5 | 10 of 36 |
| | | HD's roster, old terms | 1,000 s | 23 | 20 of 36 |
| | | HD's roster and terms | 1,000 s | 23 | 23 of 36 |
| Omega, Vineta K | Novice | before | 516 s | 13 | 4 of 72 |
| | | HD's roster and terms | 688 s | 17 | 4 of 72 |
| Omega, Vineta K | Elite | before | 695 s | 19.5 | 0 of 36 |
| | | HD's roster and terms | 892 s | 25.5 | 4 of 36 |
| HD, Vineta K, for scale | Novice | as it stands | 549 s | 11 | 2 of 72 |
| | Elite | as it stands | 482 s | 11 | 0 of 36 |
| Omega, Tech De Ra, its own target of 50 | Novice | before | 59 s | 1 | 0 of 72 |
| | | HD's roster and terms | 90 s | 1 | 0 of 72 |
| Omega, Tech De Ra, its own target of 50 | Elite | before | 142 s | 3 | 0 of 36 |
| | | HD's roster and terms | 173 s | 4 | 0 of 36 |

Opponents' mean shield, per lap (every opponent's shield on every tick it completed a lap) and at
the end of the run, each separately, before to after: 2048 Novice 82.6 to 82.7 per lap and 78.3 to
78.9 at the end; 2048 Elite 60.1 to 61.6 and 52.7 to 59.1; Omega Novice 73.5 to 73.4 and 70.0 to
71.0; Omega Elite 55.5 to 58.9 and 53.3 to 58.4.

**Not retuned.** Neither title has a measured race length to tune toward, so both ship HD's
inherited terms and the slowdown stays open.

**Omega's long races follow from its own unit scales (injection test, not wired).** Omega's Race Box
Eliminator reads a `WeaponAIstats.xml` with no `<EliminatorAIStats>` row, so its opponents run
use, absorb and score scales of `1.0`, read in its executable
([weapon-ai-fire.md](../ghidra/functions/ps4-omega-eu/weapon-ai-fire.md),
[eliminator.md](../ghidra/functions/ps4-omega-eu/eliminator.md)). HD's table stood in for Omega's
in a sweep: its odds rows equal Omega's, and the row is the only difference. HD's roster and terms,
target 200:

| Omega with | Circuit | Tier | Median time | Median laps | Unended | Shield per lap | Shield at end |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: |
| its own `1.0` (as shipped) | Vineta K | Novice | 688 s | 17 | 4 of 72 | 77.6 | 77.9 |
| | | Elite | 892 s | 25.5 | 4 of 36 | 57.1 | 54.1 |
| HD's score scale only | Vineta K | Novice | 529 s | 13 | 0 of 72 | 77.1 | 76.2 |
| | | Elite | 565 s | 16 | 0 of 36 | 56.6 | 53.1 |
| | Tech De Ra | Novice | 548 s | 11 | 3 of 72 | 72.8 | 70.7 |
| | | Elite | 692 s | 16.5 | 0 of 36 | 59.6 | 58.2 |
| HD's whole row (use, absorb, score) | Vineta K | Novice | 402 s | 10 | 0 of 72 | 75.6 | 70.2 |
| | | Elite | 388 s | 10 | 0 of 36 | 57.6 | 52.0 |
| | Tech De Ra | Novice | 454 s | 8 | 0 of 72 | 74.9 | 73.0 |
| | | Elite | 464 s | 11 | 0 of 36 | 60.5 | 55.7 |

**Not wired**: Omega's `1.0` is measured on Omega, so HD's row does not replace it
([ADR-0090](../architecture/adr/0090-a-title-package-may-depend-on-the-title-it-inherits-from.md),
rule 3). **2048 does not share this cause**: its own file carries HD's row (score `1.15` at Novice,
`1.4` at Elite; the same use and absorb scales), and it slowed all the same. Why 2048 slows is not
established.

Reproduce: `sweep_race_length` with `OAG_SWEEP_SOURCE` (`data/extracted/vita/PCSF00007` or
`data/extracted/ps4`), `OAG_SWEEP_TARGET`, `OAG_SWEEP_TRACK`, `OAG_SWEEP_OLD_TERMS` for the middle
arm, `OAG_SWEEP_AI_FROM` (`data/images/hdfury-ps3-eu-dec.iso`) for HD's whole row, and
`OAG_SWEEP_SEEDS`; "before" is the same sweep on the tree without the change. The score-scale-only
arm is the same with the sweep's table substitution removed, leaving its `opponent_scale` one.

**The Novice pin samples 48 seeds (2026-12-01, `hd-quake-camera`).** Wiring HD's own Quake lift
law ([quake.md](../ghidra/functions/ps3-hdfury-eu/quake.md#the-lifts-law-2026-12-01)) turned the
pin red: median 13 on seeds 1 to 24. Same tree, old law against new, Novice medians:

| Seeds | Pulse's law (before) | HD's law |
| --- | ---: | ---: |
| 1-24 | 12 | 13 |
| 25-48 | 9 | 9 |
| 49-72 | 10 | 9 |
| 73-96 | 10 | 10 |
| 1-48 | 11 | 11 |
| 49-96 | 10 | 10 |

The law does not move the pace (hits per launch 1.98 before, 2.09 after, over seeds 1 to 96).
Seeds 1 to 24 already sat on the window's edge before it (12, where the terms below measured 9
when they were tuned), so the pin takes the median over seeds 1 to 48. The window is unchanged.

#### The original driver takes no pace term (2026-12-29)

What the originals do goes in, even where balance numbers move. In a score Eliminator on HD/Fury,
2048 and Omega, opponents on the ORIGINAL driver now decide fire, absorb, Mine, Bomb and Cannon by
the original's law alone ([weapon-ai-fire.md](../ghidra/functions/ps3-hdfury-eu/weapon-ai-fire.md),
[opponent-cannon.md](../ghidra/functions/ps4-omega-eu/opponent-cannon.md)). The terms above bind the
OPENANTIGRAV driver, and an ORIGINAL driver that fell back to `FireLaw::Ours` because no weapon-AI
table read. They also bind Pulse's FURY rule set under either driver: no original plays it
(`ScorePaceTerms::binds_original_law`). The switch is `RaceSim::spending_pace`, read at the tick
because the driver is chosen after the race is built.

| Term | Whose | Original driver |
| --- | --- | --- |
| Trigger share | ours | off (nothing on the original's law reads the pilot's trigger) |
| Stale | ours | off |
| Hold | ours | off |
| Absorb spends the weapon on the Shield | the original's decision carried out ([above](#the-pace-of-a-score-eliminator-2026-11-09)) | stays |
| No pad seeking, no pack | off under both drivers: the alternative is Pulse's five-kill tuning, which is not HD's either | off |

**No Turbo is in play here.** The score Eliminator's roster holds no Turbo, Autopilot or Shield
(`oag_hd::pickups::ROSTER`, [pickup-draw.md](../ghidra/functions/ps3-hdfury-eu/pickup-draw.md);
2048 and Omega take it by lineage), so our straight-road Turbo gate is never asked in these races.

Original driver, seeds 1 to 12, Venom, the person under autopilot, target 200, before to after.
HD Vineta K, 2048 Altima, Omega Tech De Ra. Time is game seconds; kills are the opponents' total,
Cannon rounds and craft hits every craft's, deaths the person's (means over the seeds). The two
shields are the opponents' means, per lap (at each lap crossing) and at the end of the run.

| Title, tier | Laps, median (range) | Time, median | Unended | Kills | Cannon rounds / hits | Player deaths | Shield per lap | Shield at end |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| HD Novice | 9.5 (5-12) to 11 (6-17) | 399 to 435 | 0 to 0 | 12.4 to 9.6 | 495 / 245 to 414 / 164 | 0.08 to 0.17 | 79.8 to 74.1 | 64.7 to 67.2 |
| HD Skilled | 7 (5-11) to 8.5 (5-16) | 314 to 356 | 0 to 0 | 14.8 to 11.1 | 394 / 193 to 345 / 145 | 0.58 to 0.50 | 60.3 to 56.6 | 51.6 to 50.2 |
| HD Elite | 10 (7-16) to 6 (4-10) | 411 to 268 | 0 to 0 | 7.8 to 12.5 | 300 / 176 to 332 / 133 | 0.00 to 0.67 | 65.5 to 57.3 | 48.2 to 47.4 |
| 2048 Novice | 6 (4-8) to 5 (3-8) | 502 to 432 | 0 to 0 | 10.4 to 10.9 | 771 / 208 to 743 / 201 | 1.58 to 1.67 | 102.3 to 102.1 | 93.4 to 91.7 |
| 2048 Skilled | 4.5 (2-7) to 4 (2-6) | 373 to 374 | 0 to 0 | 10.8 to 12.1 | 474 / 110 to 638 / 167 | 1.42 to 2.08 | 80.2 to 79.1 | 68.5 to 76.3 |
| 2048 Elite | 8 (5-11) to 2.5 (1-4) | 635 to 231 | 0 to 0 | 6.9 to 9.1 | 496 / 155 to 501 / 150 | 0.83 to 1.50 | 85.1 to 80.2 | 73.9 to 65.9 |
| Omega Novice | 10.5 (8-15) to 13 (8-17) | 428 to 527 | 0 to 0 | 14.8 to 14.2 | 549 / 238 to 485 / 160 | 0.33 to 0.42 | 80.6 to 77.4 | 68.7 to 78.7 |
| Omega Skilled | 10 (9-13) to 12.5 (5-18) | 420 to 510 | 0 to 0 | 20.4 to 17.9 | 555 / 228 to 424 / 119 | 0.50 to 0.25 | 58.4 to 57.5 | 45.5 to 45.9 |
| Omega Elite | 22 (13-26) to 12.5 (5-18) | 868 to 510 | 1 to 0 | 8.2 to 17.9 | 580 / 279 to 424 / 119 | 0.00 to 0.25 | 60.9 to 57.5 | 51.2 to 45.9 |

Every race now reaches the target and no Novice race ends inside two laps. The original's one
measured race (Novice, Vineta K, Venom, nine laps done, n = 1) sits near HD's 11; nothing of its
Skilled or Elite is measured. Omega's Skilled and Elite now race to the same outcomes, seed for
seed: both fly AI level 1 and Omega's table has no `<EliminatorAIStats>` row, so only our hold told
them apart.

HD's and 2048's Elite races got shorter where Omega's level gap went away, which fits the
`<EliminatorAIStats>` row ([below](#hds-eliminatoraistats-row-2026-10-03)): HD and 2048 ship it, its
use and score scales rise with the level, and our 20 s hold on the Hard rung kept most of that from
showing. Inferred from the pattern over the three titles (60), not isolated by a run; no original
2048 Elite race has been timed.

The OPENANTIGRAV driver is unchanged: its sweep lines and state hashes are identical on all three
titles, and Pulse (kills and FURY), Pure and every single race checked hash identically under either
driver. Reproduce with `sweep_race_length` and `OAG_SWEEP_DRIVER=original`. The disc tests are
`eliminator_original_law_ground_truth`.

### Firing on the original's law (2026-10-03)

**Read, then ported.** An opponent now decides when to fire its Rocket, Missile, Plasma,
Shuriken, LeachBeam or Quake on `WeaponAi_DecideFireOrAbsorb`'s fire half (`oag_ai::weapon_ai`),
in every mode, on the odds out of the title's `WeaponAIstats.xml`. The read, its confidence and
what was chosen around it are on
[weapon-ai.md](../ghidra/functions/psp-pulse-usa/weapon-ai.md#the-fire-half-at-instruction-level-read-2026-10-03).
In short: a roll every tick at the rate table's entry for how close the nearest craft ahead and
behind are, times the weapon's authored odds, times five in an Eliminator; nothing before 0.8 s
held; and an aimed weapon also needs a craft inside an 8.5-degree cone along the shot's predicted
path, any range out to 20 s of flight. **The difference from the rule it replaces is the range
and the road**: `Driver::wants_to_fire` wanted a noticed craft inside 200 units and straight road
between, so a held weapon waited 10 to 12 s for that to happen. The AI still obeys the player's
physics; only when it presses the button changed. Cannon, Mine and Bomb were added to the port later
([weapon-ai.md](../ghidra/functions/psp-pulse-usa/weapon-ai.md)); Turbo keeps this project's own rule. A race whose title names no
`WeaponAIstats.xml` keeps the old rule and says so in the loader report; none does now. Since
2026-12-08 the law follows the driver: only an opponent the original driver flies fires on it,
and one this project's driver flies fires on this project's
([ADR-0110](../architecture/adr/0110-the-fire-law-follows-the-driver.md)).

**Which titles ship the table (searched 2026-10-03, census redone below).** All five. Pulse and
Pure carry `Data\XML\WeaponAIstats.xml`. HD/Fury's `DATA00.PSARC` carries
`/data/xml/weaponaistats.xml` (1,369 bytes): the thirteen element names with HD's own values, plus
an `AllWeapons` row and an `EliminatorAIStats` row. 2048's `data.psarc` carries `WeaponAIStats.xml`
and `WeaponAIStats2048.xml`, both 1,369 bytes and byte-identical to each other and to HD's
`DATA00` copy (md5 `21e1062b`); `oag_2048::TITLE` names the suffixed one. Omega's `data00.psarc`
carries both spellings too; `oag_omega::TITLE` names the unsuffixed one, which has **no**
Eliminator row (see the next section). So the rule (an unmeasured title runs Pulse's
law) needed no restated table: **every title runs `oag_ai::weapon_ai` on its own odds, inherited
from Pulse and unmeasured on HD, Omega and 2048**, with no confidence score for those three. Omega's
decision code is read since 2026-11-03 and differs on a missing Eliminator row
([weapon-ai-fire.md](../ghidra/functions/ps4-omega-eu/weapon-ai-fire.md)); HD's is read and differs from Pulse
([weapon-ai-fire.md](../ghidra/functions/ps3-hdfury-eu/weapon-ai-fire.md)).
`crates/raceplay/tests/fire_law_inherit_ground_truth.rs` pins that a race on each of the three loads
the table and runs `FireLaw::Original`. A title with no table would still have to run Pulse's
odds; that case does not exist, so no cross-title read or restated constant was built for it.

#### HD's `EliminatorAIStats` row (2026-10-03)

**Census** (`scripts/psarc.py list` over every `.psarc` under `data/extracted/ps3`, `ps4` and
`vita`: 7 HD archives, 9 Omega, 9 for 2048's two pressings with patches and DLC, 25 in all;
Omega's sizes were filled in on 2026-10-13 from `data00`'s digest-matched entries, and the
`AllWeapons`/`EliminatorAIStats` cells re-read there: both held, so the Omega rows are confirmed):

| Where | Copy | Bytes | `AllWeapons` | `EliminatorAIStats` |
| --- | --- | --- | --- | --- |
| HD `DATA00.PSARC` | `weaponaistats.xml` | 1,369 | yes | **yes** |
| HD `DATA02.PSARC` (the base game's) | `weaponaistats.xml` | 1,046 | yes | no |
| 2048 EU `PCSF00007` `data.psarc` | `WeaponAIStats.xml`, `WeaponAIStats2048.xml` | 1,369 each | yes | yes, both |
| 2048 US `PCSA00015` `data.psarc` | the same two | 1,369 each | yes | yes, both |
| Omega `data00.psarc` | `weaponaistats.xml` (named by `oag_omega::TITLE`) | 1,046 | yes | **no** |
| Omega `data00.psarc` | `WeaponAIStats2048.xml` | 1,369 | yes | yes |

Every other archive (HD `DATA01`, `03` to `06`, Omega `data01` to `04` and the patch's `data05`,
`07`, `08`, `09`, the 2048 patches and DLC) holds none. `HD DATA00` and `DATA02` both being listed
corrects the earlier "DATA00 only"; which one HD's runtime reads is not established
(`Archives::read_name` takes `DATA00`'s). The row is Fury-era: the base game's copy has none.
`oag_tables::weapons::ai` now parses both rows (`WeaponAiStats::all_weapons`,
`WeaponAiStats::eliminator`), refuses a short row by name and ignores attributes it does not
know. `crates/source/tests/eliminator_ai_stats_ground_truth.rs` decodes every copy above and pins
relations rather than literals (ADR-0006): the three copies that carry the row are equal, the
`easy`/`medium`/`hard` flip, use and score scales rise, the absorb scale falls, and Pulse's and
Pure's files carry neither row.

**The row, as authored** (values are the file's; this page quotes them as analysis, not as data
the repository ships): `normalFlip` and `infrontFlip`, then flip, absorb, use and score scales
for each of easy, medium and hard.

**What HD's loader does with it** (`docs/ghidra/functions/ps3-hdfury-eu/weapon-ai-stats.md`,
confidence 85 for the offsets, read off the instructions): the parse stores the fourteen floats
at `+176 .. +228` of a 232-byte object embedded in the RaceManager at `+6240`, in the order
`normalFlip`, `infrontFlip`, flip e/m/h, use e/m/h, absorb e/m/h, score e/m/h. The constructor
defaults the two flips to `1.0` and every scale to `0.0`, so a file without the row (`DATA02`'s,
Omega's unsuffixed one) leaves every scale at zero. `AllWeapons` is the 14th three-float row,
stored after the thirteen weapons. **The consumer was found 2026-11-03**: the reads go through the weapon
AI's own stats pointer (`ps3-hdfury-eu/weapon-ai-fire.md`, 80), which replaces the "no mapping
reaches 70" verdicts below: use scale replaces `x5`, absorb scale replaces the forced index.

**Against Pulse's hard-coded Eliminator terms** (`weapon-ai.md`, "Mode 8"):

| Pulse (mode 8) | HD's row | Verdict | Confidence |
| --- | --- | --- | --- |
| `use *= 5.0`, flat | `*UseScale` 10.5 / 12.5 / 15.5 by tier | A tiered scale in the same slot is plausible; the numbers are not 5, and a different base rate could still make the product agree. Unproven | 25 |
| absorb rate `0.001` | `*AbsorbScale` 3.6 / 2.6 / 0.6, falling with difficulty | Opposite shape: Pulse's is one tiny constant for every skill. Conflicts on its face | 20 |
| `+0x34` forced `0` (a skill index) | none | Not a flip; no counterpart | n/a |
| none | `normalFlip`, `infrontFlip`, `*FlipScale` | New. Plausibly the chance a craft that is ahead, or in front of the player, flips a pickup into a different weapon; **unread, a hypothesis** | below 50 |
| none | `*ScoreScale` | Multiplies an opponent's every Eliminator award ([eliminator-score.md](../ghidra/functions/ps3-hdfury-eu/eliminator-score.md), 1.15 read live at Novice) | 90 |

No mapping reaches 70, so **nothing is wired**: HD, Omega and 2048 stay on Pulse's hard-coded
mode-8 terms (the inherit rule), Pulse and Pure are untouched, and no golden moved.
`WeaponAiStats::eliminator` has no caller.

The file-selection trap, for whoever wires it: Omega's named file has no row while its
`WeaponAIStats2048.xml` has one, so "use the row where the file carries it" would split Omega from
2048 on a spelling. Do not switch Omega's named file without evidence of which copy Omega loads.

Parked player, `16_Track`, Venom, seeds 1 to 240, paired against the old rule on one binary:

| | old rule | original's law | original's law, decided 4 times a second |
| --- | --- | --- | --- |
| finishes | 240 of 240 | 240 of 240 | 240 of 240 |
| time to five, median | 108 s | **75 s** | 93 s |
| time to five, range | 17 to 232 s | 17 to 154 s | 25 to 167 s |
| paired median shift, 95 % bootstrap | - | -29.5 s [-34.9, -22.7] | -15.5 s [-20.1, -8.0] |
| field kills a minute | 9.08 | 13.63 | 10.70 |
| held share (craft-ticks racing with a weapon held) | 0.555 | 0.299 | 0.492 |
| forward weapon held before it goes | 10.4 to 12.0 s | 1.5 to 2.7 s | 7.0 to 9.4 s |
| shield per lap, at the line | 56.3 | 60.1 | 58.1 |
| shield at the finish tick, end of run | 45.2 | 43.7 | 44.8 |

The four-a-second column is a sensitivity check on a prototype of the same law, not shipped: the read says every call (confidence
65, see weapon-ai.md), and the cadence alone moves the median by 18 s. **75 s is now faster than
the original's 85 s.** That figure's provenance is a single number; the result was not tuned
toward it. The held share above divides by racing craft-ticks; the "about 45 %" further up
divided by all craft-ticks, wrecked included, and is the same data.

Single Race (seeds 1 to 48, parked player, six minutes, `16_Track`): the rate table's skill-0
entry is zero, so an opponent with nobody inside 100 ahead never fires there. Forward-weapon
spends per craft-minute moved from 0.097 to 0.122 (Rocket), 0.076 to 0.093 (Missile), 0.032 to
0.040 (LeachBeam) and 0.026 to 0.036 (Plasma), and a forward weapon is held 27 to 57 s rather than
73 to 115 s. Shield per lap at the line 67.4 to 70.4, at the end of the run 49.7 to 52.4.

Guarded by `crates/raceplay/tests/opponent_fire_ground_truth.rs` (the law is the one a Pulse race
runs, and on seeds 1 and 2 a forward weapon is held less than half as long on it as on the old
rule) and the `oag_ai::weapon_ai` unit tests.

### The chain from pad to kill, against the original (2026-12-24)

Lane `eliminator-kills`. The original's parked-player Eliminator was logged whole on PPSSPP
(`scripts/psp-eliminator-log.py`: Talon's Junction, VENOM, target 5, the game's own random
seed) and ours the same way (`OAG_ELIM_LOG` on
`ai_head_to_head_board::eliminator_original`, 48 seeds), and both read by
`scripts/eliminator-chain.py`. **The two must be compared at one difficulty**: it picks the
shield slot (Venom: 135 to 150 on Easy, 95 to 110 on Medium), and a fresh profile races Easy
where this build's default is Medium.

Opponents only, all seven together, median (quartiles) over races. "Before" is the original's
driver in this build at the start of the lane:

| Medium | Original, 6 races | Ours before, 48 seeds | Ours now, 48 seeds |
| --- | --- | --- | --- |
| Pickups a minute | 27.6 (27.1 to 27.8) | 25.1 | 28.0 (26.5 to 29.7) |
| Weapons spent a minute | 26.5 (26.2 to 26.8) | 24.5 | 27.5 (26.1 to 28.7) |
| Share of time holding a weapon | 0.16 (0.13 to 0.18) | 0.22 | 0.16 (0.14 to 0.20) |
| Shield taken per weapon spent | 27.3 (26.8 to 28.2) | 37.0 | 28.8 (27.1 to 32.2) |
| Shield lost to weapons a minute | 702 (678 to 759) | 870 | 758 (698 to 868) |
| Shield lost to contact a minute | 29 (28 to 39) | 114 | 41 (35 to 54) |
| Shield lost to walls a minute | 3.5 (2.5 to 5.0) | 3.7 | 1.9 (1.2 to 2.6) |
| Mean shield while racing | 61.2 (57.5 to 63.4) | 69.0 | 67.3 (63.8 to 70.7) |
| Median distance to the craft ahead, units | 89 (84 to 92) | 44 | 86 (82 to 90) |
| Kills a minute | 5.9 (5.8 to 6.6) | 7.7 | 6.3 (5.8 to 7.3) |
| **Seconds to five kills** | **187 (range 120 to 278)** | 143 | **153 to 157 (range 59 to 250)** |

The original's six times: 120, 144, 182, 192, 193 and 278 s. (Ours is 157 s by the race clock's
sweep summary and 153 s from the release to the fifth logged kill.)

| Easy | Original, 3 races | Ours before | Ours now |
| --- | --- | --- | --- |
| Pickups a minute | 26.2, 15.9, 25.1 | 3.0 | 25.6 |
| Shield lost to weapons a minute | 787, 447, 611 | 96 | 789 |
| Kills a minute | 4.8, 4.3, 3.6 | 0.3 | 4.5 |
| **Seconds to five kills** | **112, 253, 299** | 0 of 48 finish in six minutes | **236, 2 of 48 unfinished** |

A fourth Easy race of the original stood at four kills after 218 s when its logging stopped. The mean shield
is not a per-lap figure and not an end-of-run shield: it is averaged over every sample of a
craft that is racing.

Two causes, both found by the first stage that differed:

1. **A Mine, a Bomb and a Cannon were spent on this project's own rule** even under the
   original's driver, scaled by a pilot's trigger span that is zero at Novice. On Easy every
   craft ended up holding one for good and **no race finished**. All three now follow the
   original's law, and an absorb spends the weapon on the Shield
   ([weapon-ai.md](../ghidra/functions/psp-pulse-usa/weapon-ai.md#mine-bomb-cannon-and-the-eliminator-absorb-wired-and-checked-over-whole-races-2026-12-24)).
2. **The leader tether acted on the original's driver.** `eliminator_pack_scale` is this
   project's own aid for its own driver. On the original's, which has its own rubber band, it
   halved the spacing (44 units to the craft ahead against the original's 89) and
   made contact cost about four times the shield (114 a minute against 29). It now applies to this
   project's driver alone, which still needs it: without it 26 of 48 Medium races do not finish.

Nothing was fitted to a time. With both, pickups, spends, shield per weapon, spacing and kills
a minute agree with the original's, and its six times lie inside the range of ours. Two small
differences remain: our opponents carry about 6 more shield on average, and they lose a little
less to walls and a little more to contact. The cause of the first is not found; six races
are too few to say whether our median time is really shorter.

**The drift from 75 s in October to 140 s was towards the original**, so it was not bisected.

Open:

- ~~**This project's own driver does not finish an Eliminator at Novice**~~, 0 of 48 seeds in six
  minutes. **Decided and wired 2026-12-24**:
  [below](#a-novice-of-ours-fires-in-an-eliminator-2026-12-24).
- **Pad steering and the tether were fitted for our driver while a hit still damaged
  bystanders.** Neither touches the original's driver now. Not re-fitted.
- The Bomb and Mine `+0x4c` term and the Quake's coin flip stay unported.

### A Novice of ours fires in an Eliminator (2026-12-24)

**Decision (2026-12-24): a Novice opponent on this project's driver may fire in an Eliminator won
on kills.** Everywhere else Novice keeps its zero trigger (`oag_ai::Difficulty::aggression`).
`oag_raceplay`'s `eliminator_trigger` gives it `NOVICE_TRIGGER_SHARE`, **0.3** of each pilot's own
trigger span: **chosen, not measured**, no confidence score. Skilled fires at 0.45 of it, Elite at 0.8.

**It covers every weapon the driver fires, not only the Mine, the Bomb and the Cannon.** The zero
trigger stops all of them: a Novice field spent no weapon of any kind. Parked player, `16_Track`,
VENOM, 48 seeds, six game-minutes:

| Rule | Finishes |
| --- | --- |
| none | 0 of 48 |
| a floor for the Mine, Bomb and Cannon, at 0.05, 0.1, 0.2, 0.3, 0.45 and 1.0 | 0 of 48 at each |
| the same at 0.2, 0.45 and 1.0, and any other weapon put on the Shield after 2, 5 or 10 s | 5 of 48 at best |
| a floor for every weapon, at 0.05 / 0.1 / 0.2 / **0.3** / 0.45 / 1.0 | 9 / 37 / 42 / **45** / 46 / 48 |

With the first two, craft fill their slots with Rockets, Missiles and the rest, and take no pad.

**Why 0.3.** Finishes in six minutes over 24 seeds a circuit, parked player, by share. Every one of
these races ends within 20 minutes at every share, so a low share is slow, not stuck:

| Circuit | 0.1 | 0.2 | **0.3** | 0.45 |
| --- | --- | --- | --- | --- |
| `01_Track` | 14 | 20 | **23** | 24 |
| `05_Track` | 6 | 12 | **16** | 21 |
| `13_Track` | 6 | 11 | **18** | 19 |
| `16_Track` | 19 | 21 | **23** | 23 |
| Pure Sebenco Climb | 9 | 6 | **14** | 19 |
| Pure Blue Ridge | 1 | 8 | **7** | 15 |

0.3 is the lowest share swept (0.1, 0.2, 0.3) at which most seeds finish on the four Pulse circuits swept; the other eight were not.
On Blue Ridge most Novice races still take longer than six minutes (median 418 s).

What a player meets, from the player's craft flown by the autopilot, which fires nothing
(`OAG_PLAYER_FLIES=1`, `16_Track`, 48 seeds, summed over all race time):

| | Novice before | 0.1 | 0.2 | **0.3** | Skilled | Elite (default) |
| --- | --- | --- | --- | --- | --- | --- |
| Weapon hits on the player a minute | 0 | 2.6 | 3.0 | **4.2** | 6.1 | 8.4 |
| Shield the player loses to weapons a minute | 0 | 24 | 30 | **38** | 53 | 81 |
| Player eliminated a minute | 0 | 0.05 | 0.08 | **0.12** | 0.33 | 0.65 |
| Races of 48 with the player eliminated | 0 | 10 | 10 | **15** | 25 | 34 |

The field itself, parked player, medians over 48 seeds:

| | Novice before | **Novice now** | Skilled | Elite |
| --- | --- | --- | --- | --- |
| Seconds to five kills | none finishes | **241** | 155 | 123 |
| Kills a minute | 0 | **4.3** | 6.9 | 8.6 |
| Pickups a minute | 1.2 | **16.9** | 22.2 | 27.3 |
| Weapons spent a minute | 0 | **15.6** | 20.4 | 25.4 |
| Share of time holding a weapon | 0.97 | **0.70** | 0.60 | 0.47 |
| **Per-lap** shield (mean as an opponent crosses the line) | 101.6 | **89.3** | 62.2 | 62.9 |
| **End-of-run** shield (opponents' mean when the run stops) | 70.9 | **74.1** | 49.1 | 44.6 |

**What did not move**, by a hash of every tick's state: the Eliminator at Skilled, Elite and Ace on
this project's driver and at all four levels on the original's (48 seeds each), and Single Race,
Tournament, Head to Head and Zone Battle on both drivers at all four levels (`16_Track`, Sebenco
Climb, 2048's Cathedral, HD's default circuit; two seeds each). The solo modes have no opponents;
only their start state was hashed.

**The other titles.** Pure's Eliminator is won on kills and takes the rule with Pulse's. HD, 2048 and
Omega play the score Eliminator, whose own trigger share already covers Novice (`crate::score_pace`);
HD's and 2048's Novice races hash the same as before. HD's end (six seeds, 431 to 827 s). **2048's
on Cathedral did not reach 200 in 20 minutes on any of six seeds** (Elite: four of six): after six
minutes most craft hold a Rocket, Missile, Plasma or Leech Beam, at Elite as well, so it is not the
zero trigger. The likely cause is a field too spread out for the aim gates; not measured.
In every mode that is not an Eliminator a Novice also never fires, but a stale weapon is absorbed
before the next pad (`Driver::absorbs_stale`), so its slot empties: 21 to 58 weapons a Single Race over the field.

Guarded by `eliminator_finish_ground_truth::a_novice_eliminator_on_this_projects_driver_finishes`.
To repeat: `ai_head_to_head_board::eliminator_ours` with `OAG_ELIM_DIFFICULTY=novice`,
`OAG_ELIM_CELL`, `OAG_ELIM_MINUTES` and `OAG_PLAYER_FLIES`, read by `scripts/eliminator-chain.py`;
`ai_head_to_head_board::mode_hashes` for what stands still.

### What is deliberately out of scope

- **Per-cell AI-skill resolution.** `AI_ResolveSkillScale`'s own
  `skill`/`skillEasy`/`skillHard` interpolation is not implemented - a
  campaign launch still uses the ordinary `[ai] difficulty` setting rather
  than the cell's own figure. `Cell_EvaluateMedal`'s own gold/silver/bronze
  (direction flipped for Zone and Elimination) and the lap-count/kill-target
  resolution above it are wired, 2026-09-14 - see
  `docs/architecture/persistence.md`'s "where a career system attaches".
- **Presentation.** The same "the sound is built, the HUD hide and the camera
  swing are not" gap [Zone's own ending](#zone-ends-when-the-ship-is-destroyed)
  already carries applies here too.
- **`ER_YOU_ELIM`'s exact wording** ("You have been eliminated!") is not
  drawn anywhere; nothing in this pass settled whether it belongs to the
  craft that reached the target or to the one that did not, and this engine's
  own ending does not need to answer that to work.
- **Opponent aggression in Eliminator is a design axis, not a fidelity
  one** - the owner's own standing rule, *"AI doesn't have to be faithful,
  but challenging"*. Since 2026-10-03 an opponent fires its forward weapons on
  the original's own law (below) rather than on `oag_ai::Driver::wants_to_fire`;
  how hard an opponent hunts another craft beyond that is future tuning, not a
  recovery question.

HUD layout: `Elimination_HUD.xml`, wired the same way every other mode's
layout is (`oag_title::HudLayouts::elimination`) - see [the HUD
page](../ui/hud.md#eliminator).

## Tournament

**Built.** `oag_raceplay::campaign::race_mode_for_cell` maps a campaign cell's
`Tournament` onto [`oag_race::Mode::Tournament`], and a campaign cell in
that mode now launches its first leg, carries points across a leg boundary
and ends on a medal-eligible final standing. The law is recovered at high
confidence in
[`tournament.md`](../ghidra/functions/psp-pulse-usa/tournament.md); this
section is what implements it.

A tournament is a series of single races (up to twelve legs, four authored
on the PSP disc's own campaign cells - `Data\Plugins\grids\grid_01.xml`
onward) scored as one event:

- **A leg races exactly like an ordinary single race.** No separate
  `Tournament_HUD.xml` exists - `docs/formats/race-setup.md`'s own reading
  of `docs/ui/hud.md`'s layout census finds `Arcade_HUD.xml` cited as "the
  single-race and tournament layout" - so [`oag_race::Mode::Tournament`]
  mirrors [`oag_race::Mode::SingleRace`] for every per-leg rule
  (opponents, weapons, pickup absorption, the per-class lap table) and
  draws the same HUD layout. See that variant's own doc comment.
- **A leg earns points by finishing position, off a fixed table - not the
  campaign's own gold/silver/bronze medal points.** 1st through 8th score
  **8, 6, 5, 4, 3, 2, 1, 0**; a craft that did not finish the leg scores
  **0** regardless of where it stopped. No fastest-lap or elimination
  bonus. Confidence 88, a direct table read (`g_tournament_points_by_position`,
  `0x08ab0ba4`) - implemented in [`oag_race::tournament`], with the running
  per-slot totals and the standings rank in the same module.
  Every craft scores the place it holds **when the leg ends**: a leg ends on
  the person's finish and the original's `Race_BuildEndRaceResult` scores
  every craft off `craft+0xbd8`, the live rank `Race_UpdatePositions` writes
  each tick (`race-progress.md`, confidence 90), so an opponent still racing
  scores its running place. (Until 2026-10-30 an unfinished opponent scored
  `0`, so a person winning every leg saw 8 and everyone else 0.) The
  original's two zero conditions are the destroyed flag and `Ship_State` 7;
  `Row::in_the_race` (`crates/raceplay/src/scoreboard.rs`) maps them onto
  the one case this engine ends a leg without a finish, a wrecked person.
  **Chosen, not measured:** an opponent wrecked at that exact tick is not
  zeroed (this engine respawns it and the board row carries no state).
  **Other titles (checked 2026-10-30):** `Session::frame` folds every title's
  Tournament leg into the same `Progress`, so HD/Fury, Omega and 2048 shared
  the zero-for-unfinished fault: it fed their campaign medal's standings rank
  (`RaceStage::tournament_final_rank`), and is fixed there by the same change.
  HD authors no Tournament standings table (`hd-endrace-screens.md`), so there is
  no page to read; their per-place points are unmeasured and inherit Pulse's
  table (**checked, applies**, not separately measured). The carry across legs
  was already right (two-leg live run, 14/11/8 totals after leg 2).
- **Every leg races the first leg's teams.** Measured on Pulse PSP
  ([grid.md](../ghidra/functions/psp-pulse-usa/grid.md#a-tournament-keeps-its-field-measured-2026-11-30),
  90): the next leg's roster is drawn from the finished leg's roster seed, so a
  team keeps its slot and its points. As the original does, the next leg grids
  the opponents by total points with the player last; equal totals keeping the
  order of the leg before is inferred from one tie. Other titles inherit both.
  A mod's `[tournament] grid` replaces the grid order and may place the person
  ([mods.md](../tools/mods.md#tournament-grid-tournament)).
- **A leg advances when the player picks `Race Again`'s mid-tournament
  sibling, `ER_NEXT_RACE`**, offered on `EndRace Menu` for every leg but
  the last (`endrace-screens.md`) - `Session::advance_tournament_leg`
  (`crates/game/src/app/session/tournament.rs`) is
  `Tournament_AdvanceLeg`'s effect, reached through this engine's existing
  relaunch machinery rather than a parallel path.
- **The campaign medal a finished tournament earns is a threshold on the
  *final standings rank* by total accumulated points across every leg -
  not the last leg's own finishing position, and not the raw point
  total.** The same `Cell_EvaluateMedal` threshold compare
  ([`race-campaign.md`](../ghidra/functions/psp-pulse-usa/race-campaign.md))
  that turns a `Race` cell's position into gold/silver/bronze runs against
  that rank - `RaceStage::tournament_final_rank` is set only on the last
  leg, once it has finished, and `RaceStage::campaign_medal`'s Tournament
  arm reads it instead of a leg's own placing.
- **A tie in total points is broken by grid-slot order, not a secondary
  criterion** (read statically; **contradicted once live** on the original's
  standings screen, 2026-11-30,
  [tournament.md](../ghidra/functions/psp-pulse-usa/tournament.md), "One live
  tie") - the standings sort never swaps two crafts with an equal
  total, so whichever started ahead stays ahead.
  [`oag_race::tournament::Standings::ranks`] reproduces this with a stable
  sort, which keeps an exact tie in its original (slot) order the same
  way.
- **A Custom Race `TOURNAMENT` (Racebox's `Tournament C`) exercises the
  identical law**, not an adjacent one - but this engine has no such
  screen yet (a twelve-slot leg picker), so the only reachable launch path
  today is a campaign cell's own `tournament_tracks`. See
  [`Mode::Tournament`][`oag_race::Mode::Tournament`]'s own doc for why the
  variant is deliberately absent from `oag_race::Mode::ALL`, the RACE
  page's own mode list.

**What is deliberately out of scope, chosen rather than read:**

- **Save/resume between legs** (`Tournament_SaveProgress`/
  `Tournament_LoadProgress`, the mechanism behind `MSC_EVENT_TOURN`'s own
  "you can also save your tournament progress between races" and the
  `MSC_MSG_AUTOSAVE3` dialog) is not implemented. The standings live on
  the tournament's run (`RunContext::tournament`, ADR-0099) and end with it:
  the moment its `EndRace Menu` is left by any option, whether the
  tournament finished or was abandoned mid-way - there is nothing to resume.
- **The authored `EndRace Results` standings table**
  (`EndRaceResults_PopulateTournamentTable`'s own `PRO_POS`/`ER_TEAM`/
  `ER_POINTS` columns, `Line1` = `ER_RACE_STAN`, `BigTopText` =
  `ER_END_TOUR` on the last leg) is not drawn. A leg's `EndRace Results`
  and `EndRace Rewards` reuse the same screens every other campaign race
  already draws - the leg's own placing and, on the last leg, the medal
  earned. The copy from `Race_BuildEndRaceResult`'s own sorted scratch
  rows into that table's fields was never located in the decompile either
  (`tournament.md`'s own "what is not determined"), so there is no traced
  mechanism this could reproduce yet.
- **`DAT_08b30fa0`'s write site, `DAT_08b31158+0xdc`'s exact meaning, the
  leg-name-hash to `PI_Track` resolution and `DAT_08b34320`'s reset
  condition** all stay open - `tournament.md`'s own list, unchanged by this
  pass; none of them was forced by this implementation. `Head2Head`, the
  other item this list used to carry, is now its own section below.

[`oag_race::Mode::Tournament`]: ../../crates/race/src/mode.rs
[`oag_race::tournament`]: ../../crates/race/src/tournament.rs
[`oag_race::tournament::Standings::ranks`]: ../../crates/race/src/tournament.rs

Over the network (LAN and online rooms, HD/Fury only) the same points law runs on the server
across several launches: [tournament.md](../networking/tournament.md).

## Head2Head

**Built.** `oag_raceplay::campaign::race_mode_for_cell` maps a campaign cell's
`Head2Head` onto [`oag_race::Mode::Head2Head`], and a campaign cell in that
mode now launches: a two-craft field, weapons locked off, the cell's own
laps, and the campaign's ordinary win-or-nothing medal. The law is recovered
in full in
[`head2head.md`](../ghidra/functions/psp-pulse-usa/head2head.md); this
section is what implements it.

- **The field is the player plus exactly one AI opponent, not seven** -
  measured off `AICount="1"` on all 23 authored cells and the per-mode
  grid-size table's own row for mode `9`, not designed.
  [`Mode::opponent_count`][`oag_race::Mode::opponent_count`] carries this;
  every other opponent-fielding mode still fields seven.
- **Weapons are locked off, not merely defaulted off** - `shield.md`'s own
  `g_weapons_enabled` switch puts mode `9` in both its default-off set and
  its no-override set, and all 23 cells carry `Weapons="off"` with no
  exception. [`oag_race::Mode::weapons_enabled`] answers `false`.
- **Laps follow the same per-class census `Single Race` uses** - every
  authored cell's own `laps` is `4` (Flash, Rapier) or `5` (Phantom); no
  Venom-class `Head2Head` cell exists, so that rung falls back to the same
  table's `3`, on this crate's usual chosen-not-measured footing for an
  unauthored combination.
- **The medal is win or nothing, flat across all 23 cells**: gold target
  `1`, silver and bronze both `0` - the same `evaluate_medal` compare every
  other position-scored mode uses, unmodified.
- **Which team the AI opponent flies is not measured**, the same open
  question `crates/livery/src/lib.rs`'s `teams_for_slots` already carries
  for `Single Race`'s own seven opponents - no cell authors an opponent
  identity (`ship="None"` on all 23, like every other mode), and the code
  path that does carry a real per-entrant team id has no confirmed write
  site. This build answers it the same way: `teams_for_slots`'s own cyclic
  assignment, chosen rather than measured.
- **The field starts on the two FRONT grid places** (2026-10-14, `h2h-port-titles`),
  measured: the AI on place 1 and the player on place 2 (PPSSPP, one person), person 2 on
  place 1 and person 1 on place 2 (PS2, two people, the slot is the racer index). This
  replaced an extrapolation that composed `grid.md`'s "a short grid packs to the back" and put
  them on 7 and 8; the measurement says a field of two does not pack. `oag_raceplay`'s
  `grid_row` holds it: a front-anchored field (`Mode::field_is_fixed`, Head to Head alone)
  keeps the racer index as the grid row, every other short field (Multiplayer Time Trial) still
  packs to the back, **chosen, not measured**. A full grid is the same either way, so no
  other mode's hash moved.
- **On the RACE page of every title** (`Mode::ALL`'s last entry): Pulse authors it (PSP Racebox,
  the PS2 split screens' list); Pure, HD, Omega and 2048 author none or a switched-off
  `<aEntry>`, so there it is this project's own row, **chosen, not measured**. WEAPONS greys to
  `OFF`, AI DIFFICULTY and KILLS grey (`assets/ui/menu.toml`), as the original's Racebox does.
  A stored Head to Head with three or more people seated does not launch as one: it races a
  Single Race (`session::menus::mode_for_people`, logged), and the setting is left alone so the
  pick returns with fewer people; the MODE row meanwhile marks it unusable
  (`oag_ui::menu::cap_modes`). Laps: the RACE page path runs the class default (3 on Venom,
  `Mode::laps_target` falls back to `SINGLE_RACE_LAPS_BY_CLASS`), which is what the original's
  Racebox Head to Head ran on Venom (PS2 and PSP); the 4 and 5 laps belong to campaign cells.
  Records: nothing new is written for a two-person race (the original's `Race_RecordResult`
  stores each person's place in one profile's best-place record; this build has no such record
  and its modern-saves rule has no per-person profile to put it in) - left open.
- **The HUD's own gap readout - `MSC_EVENT_HTH`'s "track the distance
  between you and your opponent" - is drawn**: `crates/hud/src/head_to_head.rs`
  swaps the Position readout for the "1ST"/"2ND" rows, the bar and the
  "+/-NNNm" gap whenever the live mode is `Head2Head`, and a campaign cell was
  walked live on 2026-10-08 (`head2head.md`). Several widget-struct field
  meanings stay at the confidences that page gives.
- **Two people fly exactly two craft, and no AI** (2026-10-14, `split-head2head`),
  **chosen, not measured**: nothing in the RE docs says what the original's own
  two-player Head to Head does. The original has mode `0xf`, "Multiplayer Head2Head"
  ([head2head.md](../ghidra/functions/psp-pulse-usa/head2head.md): it shares the HUD swap in
  `Hud_BindWidgets`), but the grid-size table (`state-machine.md`, `FUN_0880502c`) gives
  only mode `9` a field of two and lists no row for `0xf`, so its field is unread. This build:
  [`Mode::field_is_fixed`][`oag_race::Mode::field_is_fixed`] keeps the `--opponents` escape
  hatch and a split race's habit of fielding a full grid from widening the field, so with two
  seated people the second takes the one opponent's slot and the race fields those two craft.
  With one person nothing moved (a one-person run hashes the same with and without the hatch, in
  `head_to_head_people_ground_truth`). With three or more, [`Mode::max_people`][`oag_race::Mode::max_people`]
  is `Some(2)` and `oag-game` refuses `--mode head_to_head --players 3` (or `--window-seats 1,2`)
  by name. Each person's HUD reads the gap to the other person, in a split of either cut and
  in each window of a multi-window race; see [split-screen.md](../rendering/split-screen.md#hud).
  **Side effect:** `--opponents` with one person in Head to Head used to field seven AI and
  now fields the mode's one.
- **Quitting the race returns to `Cell Selection`**, like every campaign mode
  ([campaign-quit.md](../ghidra/functions/psp-pulse-usa/campaign-quit.md)).
- **In [`Mode::ALL`]** since 2026-10-14 (`h2h-port-titles`); `Tournament` still is not,
  being reachable only through a campaign cell (a leg-list problem).

[`oag_race::Mode::Head2Head`]: ../../crates/race/src/mode.rs
[`oag_race::Mode::opponent_count`]: ../../crates/race/src/mode.rs
[`oag_race::Mode::field_is_fixed`]: ../../crates/race/src/mode.rs
[`oag_race::Mode::max_people`]: ../../crates/race/src/mode.rs
[`oag_race::Mode::weapons_enabled`]: ../../crates/race/src/mode.rs
[`Mode::ALL`]: ../../crates/race/src/mode.rs

## Detonator

HD/Fury's Fury-pack mode, also on 2048 (its Fury DLC) and Omega: one craft, alone,
through fourteen stages. **Wired 2026-11-13 as `oag_race::Mode::Detonator`**, offered only
where a title names its data (`oag_title::RaceDefaults::detonator`: HD, 2048, Omega, and Pulse,
which ships no Detonator and races this project's own on its Zone circuits, chosen, not
measured: [detonator-pulse.md](detonator-pulse.md); the RACE page's mode row drops it on Pure,
and `--mode detonator` there refuses).

- **A stage is a lap.** `Detonator_UpdateRace` steps its stage counter on the player's own
  forward line crossing (never the race's first), opens it at `1` and ends the race at `15`,
  so fourteen laps on every class. 2048 and Omega run the same law. Confidence 78 (HD),
  70 (2048, Omega). Evidence: [detonator-mode.md](../ghidra/functions/ps3-hdfury-eu/detonator-mode.md).
  `detonator_ground_truth.rs` races it on HD and sees stages `1`..`15`, one a lap.
- **A completed lap pays.** It gives back `GamePlayValues.xml`'s `EnergyRechargePerStage` (`10`,
  clamped to the craft's capacity), and a lap with no unabsorbed damage (wall, mine or bomb) also
  adds `1000` to the score, the fourteenth included. HD, 2048 and Omega run it; Pulse's Detonator
  does not. Evidence: [detonator-mode.md](../ghidra/functions/ps3-hdfury-eu/detonator-mode.md),
  "What a completed lap pays".
- **The grade** is Detonator's own table (`detonatormode.effectsettings`, the DLC3 revision on
  the four Zone circuits) and texture sets, through the same `ZoneGrade` and HD transition
  sphere Zone uses, stepping on the lap. 2048 reads the circuit's own table and falls back to
  HD/Fury's (shipped in the v1.04 patch) on the ported circuits, with the fallback's own
  `detonatorMode<n>`/`detonatorModeTrack<n>.gxt` sets; Omega takes HD/Fury's Detonator pair and
  `detonatorModeTrack<n>.gnf` on its HD-lineage circuits (the loader's fork is the circuit path's,
  not the mode's), and leaves its `Environments2048` circuits their own colours. Neither title's
  selection screens offer Detonator on a circuit of 2048's own
  ([detonator-look.md](../ghidra/functions/ps3-hdfury-eu/detonator-look.md), "Cross-title").
- **HD's Zone-modes mask covers it** (`0x206040`, modes 6, 13, 14, 21): a Detonator craft on
  HD flies the Zone hover rig with no brakes and the Zone grid hover (`Mode::on_zone_mask`). The
  same mask skips split recording; this build still shows lap times.
- **Its own hull, handling and object models (wired on HD and Omega; 2048 hull and handling).** Every craft flies
  `Data\Ships\Detonator\Ship.vex`, swapping `zoneship_zone` for the team's `detonator` livery
  (`zoneship_<team>`). Its locators, flare and absorb shell come from the same folder, and it
  loads no LODs and no shield; the wreck and death shell are not loaded (HD's hull build loads no
  wreck in any mode). It flies `Data\Ships\Detonator\handlingstats.xml`, not Zone's:
  same engine, harder turning, less airbrake, narrower. The mine is `mine_rita_football` +
  `mine_rita_spikes` + `Electric_Visualiser`, the bomb `detonator_bomb_final` + `_equalisers` +
  `_glowedges`, and every speed and weapon pad carries a `Detonator_Pad`. Confidence 70-82; 2048
  and Omega check out the same, Omega with its own livery key `zoneship_team`. Evidence:
  [detonator-hull.md](../ghidra/functions/ps3-hdfury-eu/detonator-hull.md). **Wired:**
  `oag_title::Detonator::{craft, handling, objects}` carry the entries (`oag_hd::race::DETONATOR_*`,
  `oag_2048::race`, `oag_omega::race`); `oag_livery::entry::own_craft` picks Zone's or
  Detonator's craft for the hull, flare, absorb shell, muzzle and shadow, and the engine light
  stays Zone's. The mine draws the football and its spikes (`electric_visualiser` is
  music-driven and not drawn), the bomb its three parts, and a `Detonator_Pad` sits on every
  speed pad and weapon pad at the pad's own transform. `MineColour`, `MineBrightness` and the
  bomb's colour binds are read
  ([detonator-mine-material.md](../ghidra/functions/ps3-hdfury-eu/detonator-mine-material.md)) and
  unwired, so the mine draws unbound (bright white); 2048 and Omega take
  HD's names (2048's directory is chosen: it ships both `Data\Weapons` and `Data\Weapons2048`). Tests:
  `detonator_hull_ground_truth.rs`, `the_detonator_hull_handling_and_livery_entries_resolve`
  (2048), `the_detonator_hull_handling_and_object_entries_resolve` (Omega).
- **The chase camera** scales the craft by `0.7` instead of `0.75` (HD and 2048 read; Omega
  inherited from HD). **The start board** is `321go_hd_detonator.vex` on all three.
- **Mines and bombs are laid, and bite.** The opening stage and each stage step lay objects
  by the recovered law ([detonator-placement.md](../ghidra/functions/ps3-hdfury-eu/detonator-placement.md);
  `oag_weapons::detonator`, state in `World::detonator`, hashed only once something is laid):
  groups of clusters from the disc's `PatternFile.xml` up to the stage's `MineCountStage`
  (`GamePlayValues.xml`, [detonator-layouts.md](../formats/detonator-layouts.md)), single mines
  topping the total up, and one bomb attempt per stage. They are drawn with the ordinary Mine
  and Bomb models (**chosen, not measured**; the original's own models are now located on
  [detonator-hull.md](../ghidra/functions/ps3-hdfury-eu/detonator-hull.md) and not yet wired). A craft within
  a mine's `trigger_radius` (3) loses its `damage` (10), has its velocity multiplied by
  `velocity_reduction` (0.5) and the mine goes; a bomb (radius 6) costs the toucher 20 and
  pushes every craft within 40; energy at zero destroys the craft and the race ends (laws:
  [detonator-mine.md](../ghidra/functions/ps3-hdfury-eu/detonator-mine.md),
  [detonator-bomb.md](../ghidra/functions/ps3-hdfury-eu/detonator-bomb.md); `oag_weapons::detonator::step_contacts`,
  weapons-on damage rules **chosen**; the 0.5 s owner grace and the next-tick removal are not
  modelled). Each stage step sets off the old bomb harmlessly. The explosion effects and sounds
  are not wired. **Chosen, not measured:** the lap survey's probes
  (the original's collision return codes are unread: any wall clamps a width, no ground or a
  `Reset` surface blocks a lane), the seeded `Rng` for `Libc_Rand`, a two-slot bomb pool
  refusing a third, and clusters stopping at the lap's end instead of reading past it. Checked
  on HD (a lone autopilot race lays up to 80 mines on stage 1 and tops up on the first
  crossing; `detonator_ground_truth.rs`); 2048 and Omega name the same files and the entries
  resolve on their archives (applies, not raced).
- **The pulse cannon is wired in the simulation** (HD, 2048 and Omega name the same scoring file):
  Square held fires two-round volleys from a clip of 15, Circle reloads, a round destroys a mine
  (any, harmless) or a bomb (four hits, then the chain reaction), and the race carries the score,
  the destroyed-mine count and the percentage
  ([detonator-cannon.md](../ghidra/functions/ps3-hdfury-eu/detonator-cannon.md);
  `oag_raceplay::RaceSim::{detonator_score, detonator_destroyed_mines, detonator_percentage}`).
  Nothing draws a round or a muzzle flash and there is no HUD or end-screen row for it yet.
- **Auto-speed (wired, HD, 2048, Omega).** The manual's "automatic and ever-increasing"
  acceleration is Zone's engine branch with the Detonator stage as the count:
  `T = ramp * (34 + 4.4 n)` from the global `handlingstats.xml` `<Zone>`, `n = 0` on lap 1, then
  the HUD stage `2..14`; the throttle never reaches it and there are no brakes. The ramp climbs
  `dt / 1.3` from rest, `max(r - 0.1, 0) / 0.9`, and is full by GO; a rescue zeroes it, so the
  engine returns over 1.3 s (HD static 80, live 85-90, Omega and 2048 the same branch:
  [detonator-speed.md](../ghidra/functions/ps3-hdfury-eu/detonator-speed.md)). Wired as every
  `on_zone_mask` mode loading `<Zone>` and `RaceSim::detonator_speed_target`; the ramp lives in
  `World::detonator` (HD Zone also has the ramp on its own branch; this build's Zone does not,
  it is left as it was). `detonator_ground_truth.rs`: an unthrottled HD craft tops 110 units/s
  within 4 s (live `107.6`), and the target steps with the stage.
- **The EMP (wired on HD and Omega).** A speed pad gives no boost: each entry charges the EMP
  once and plays `WEAPONPICKUP`; a weapon pad hands out nothing and charges once per pad, again
  only after another pad or a start-line crossing (not while the autopilot flies, chosen). The
  gauge is `0` below `minNumPadsToCollectEMP` (4), then `min((n - (hi - lo)) / (hi - lo), 1)`,
  with `EMPREADY` and `EMPFULL` on their edges (HD's `speech_det.bnk`). L1 at a charge of four or
  more fires a wave of extent `0.25 + 1.75 * gauge` and resets the charge; every mine and bomb in
  the survey sections the wave sweeps goes, scored `<Emp>` (`+50` a mine laid this stage, `+25`
  a dark one, `+1000` a bomb) and the mines counted toward the percentage. **Chosen, not
  measured**: the wave's reach (`emp::SECTIONS_PER_EXTENT` sections per unit of extent, forward
  from the craft) and its run over `wave_time`, L1 as a press edge, no effect or sound on the
  kill. HUD: `Emp_0..7` light while the charge is over their index, `EmpReady` at the threshold (not on
  Omega, whose executable does not bind it, 60);
  `EmpBarEffect` is an `<ImageModel>` the layout reader does not model. 2048's pads keep their race
  behaviour (its pad arms are unread), so its EMP never charges. Evidence:
  [detonator-emp.md](../ghidra/functions/ps3-hdfury-eu/detonator-emp.md).
- **The circuit's own pads are not drawn** under the Detonator pad (four live frames show none,
  60): the separate pad models and, on the four original circuits, the pad-material chunks of the
  track's world-space pass are left out where the title's Detonator pad loads.
- **Not here, each named on the evidence page**: the EMP wave's own effect and sound.

## Zone Battle

HD/Fury's mode 13 (the originals' `NitroBattle`), on HD, Omega and 2048's Fury pack:
`oag_race::Mode::ZoneBattle`, offered on the RACE page's mode row wherever its files resolve and
launched by the 13 `NitroBattle` campaign cells on each of the three. The rules, each read to an
address with a confidence, are
[zone-battle-rules.md](../ghidra/functions/ps3-hdfury-eu/zone-battle-rules.md); the tuning is the
disc's `DuelStats.xml`, parsed (`oag_tables::duel_stats`).

- Eight craft fly the Zone Battle hull's handling at Venom on auto throttle. Each racer's zone
  grows by a tenth every 2 s of thrust; its engine target is the Zone ladder at its whole zones.
- **Every craft flies its team's nitro hull (`<team>_n1`)** (2026-12-21). The original's Team
  Selection keeps only the `nitro` model in modes 13 and 21 and clears its padlock:
  `TeamSelection_CollectModelsForMode` (HD `0x002524e8`,
  [detonator-hull.md](../ghidra/functions/ps3-hdfury-eu/detonator-hull.md), "Which craft entry, and
  so which livery", confidence 80 for the filter, static), and an original Zone Battle on an empty
  savedata flew `Feisar_n1`, a model locked there (the third Zone Battle capture,
  [rpcs3-capture.md](../reverse-engineering/rpcs3-capture.md)). The same function keeps `zone`
  alone in mode 6 and `detonator` alone in mode 14. Ours narrows Ship Select and the
  RACE page's VARIANT row the same way, and applies the variant at load for a launch that skips
  them (`--team`, a campaign cell). The disc's `Ships\Zone Battle` directory holds only
  `handlingstats.xml`. **Omega: ported** (`an_omega_zone_battle_loads_its_own_files`: its grid
  flies `_n1` but `Tigron`, which ships none); its own picker filter was not read. **2048: checked,
  differs for its own craft** (`a_2048_zone_battle_loads_the_fury_packs_files`: a 2048-era grid
  has no nitro variant and keeps its own); an HD-derived pick takes `_n1` by the same rule, its
  picker filter not read.
- A bar fills from perfect zones (550), perfect laps (700), barrel rolls (450) and speed pads
  (325), to 3,500. BOOST (`frac^2 * 8` zones, a Light Barrier dropped behind) is on the **fire
  binding** and ABSORB (`frac` of the energy back and a 5 s shield) on the absorb binding
  (2026-12-21). On HD the original's fire button is TRIANGLE
  ([rpcs3-capture.md](../reverse-engineering/rpcs3-capture.md), "Buttons" under the weapon
  states, "triangle fires", confidence 85), so its "Triangle boosts" row (same page, "Zone
  Battle: the walk, the buttons", confidence 80) reads as the fire binding. Ours fires on SQUARE
  (Pulse's layout), so SQUARE, `C`, or a pad's left face button boosts, and CIRCLE absorbs.
  Keyboard, pad, rebinding and touch follow the two bindings.
- A barrier hit costs 40 energy, 1,020 bar points and a second of slowdown; a wall contact costs
  0.15 energy and a craft contact 0.1. A destroyed craft loses five zones and respawns full.
- From `target * 8` s the target falls by one every 5 s. The first racer in grid order at the
  live target ends the race; the board ranks by zone, then perfect zones. A campaign cell's
  medal is the place.

- **The AI spends its bar by the original's law** (2026-12-21), the same on HD, 2048 and Omega
  (`oag_race::zone_battle::ai`): it draws the fill its next boost waits for, uniform on 0.3 to 1.0
  with the rest capped at a full bar; at 20 energy or less, or with a barrier close ahead, it tries to
  absorb instead, four times in ten; it tries at most every 2 s. The skill sets how fast its bar fills
  (0.5, 1.0 and 1.5 for Novice, Skilled and Elite), which is all the shipped file has between them,
  so a Novice field takes about twice as long to a target of 30 as an Elite one
  ([zone-battle-rules.md](../ghidra/functions/ps3-hdfury-eu/zone-battle-rules.md), "The AI's bar
  law"; the before and after table is under "What this engine runs"). An opponent the original's
  driver flies also leaves its rail for 15 s now and then, and from zone 30 looks further ahead and
  turns less.
- The race wears Zone's stage render (2026-12-21): `Environment_LoadRaceScene` raises the Zone
  effects flag for modes 6, 13, 14 and 21 and only Detonator loads a file of its own
  ([zone-palette-select.md](../ghidra/functions/ps3-hdfury-eu/zone-palette-select.md), section 2,
  88), so Zone Battle takes `ZoneMode.effectSettings`, its grade and its stage art.
  `Environment_UpdateStageBlend` reads mode 13's stage off the player's boost counter
  (`rm+0x2dfc`, [zone-effectsettings-loader.md](../ghidra/functions/ps3-hdfury-eu/zone-effectsettings-loader.md),
  "a tenth pass", 85), which starts at 1 and steps on each boost: `ZoneGrade::follow_boosts`
  shows that stage and blends in from the boost's tick, as a Zone stage blends in from its
  zone's start.
- The RACE page's `ZONE TARGET` row (2026-12-21) steps the disc's own `NitroTarget` slider (15
  to 55 by 5 on HD and Omega) and opens on 30; it is live in Zone Battle alone, as the
  original's Racebox has it (frame 00 of the reference walk). A title with no Racebox for the
  mode (2048, whose Zone Battle is a campaign cell) has the row dropped.

**In network play** the RACE page's zone target reaches a LAN or online room, and a 2048 with both
packs races HD/Fury by HD's rules ([cross-play.md](cross-play.md), "A Zone Battle").

The HUD is the disc's `Duel_HUD.xml` (zone counter, target board, BOOST/ABSORB bar,
`oag_hud::zone_battle`). What is chosen rather than read (the
bar's fill shape among it) is listed on the evidence page, "What this engine runs". Tests:
[zone_battle_ground_truth.rs](../../crates/raceplay/tests/zone_battle_ground_truth.rs).

## What happens when a race ends

**The flag is the player's own last crossing.** `RaceState::finished` is set by
the lap counter when the player wraps past `laps_target`, which is the same rule
that counts every other lap - so a time trial and a single race both end after
their speed class's own count (3/4/4/5, see [time trial](#time-trial) and
[single race](#single-race)), and a speed lap and a Zone run have no target and
never end this way. An
opponent crossing ahead takes a `Standing::finish_tick` and stops being ordered
by distance; it does not end the event.

Three things happen on that tick, and they are in three layers on purpose:

1. **`oag-race` decides it.** Nothing was changed here - the condition and the
   ordering (`places`: finishers by when they finished, then racers by distance,
   then by slot) both predate this.
2. **`SimRace::capture_results` takes a snapshot**, once, at the end of that tick.
   The field is still moving when the player crosses, so a table recomputed a
   second later would show a different result; the board is fixed at the flag
   and never revised. `Race::tick` itself is unchanged and goes on stepping if
   something keeps calling it, which is what keeps the trace harness and the
   headless capture honest.
3. **The composition root stops stepping it - unless the player crossed the line.**
   `Session::frame` stops calling `tick` once `RaceSim::finished` answers yes, the HUD
   is replaced by the results table, and X or escape hands the window back to the
   menus. That is the same place the camera cycle is handled, and for the same
   reason: a race that stopped itself inside `tick` would change what every
   fixed-tick-count caller produces. **Since 2026-10-01 a finish by the line keeps
   being stepped** (`RaceSim::runs_on_after_the_line`): the original keeps the race
   running behind the panels with the player's craft flown by the AI, see
   [after-the-finish.md](after-the-finish.md). A wreck, an Eliminator target and a
   Zone run still stand still, and a Single Race wreck runs on too (2026-10-02, "hold, then results").

**The table is ours and is labelled as one.** The original ends a race in a
sequence of screens whose names are recovered - `"Race End Photo"`,
`"Race End Save"`, `"Race End Records"`, `"Race End Proceed"`,
`"Race End Alone"`, and `"EndRace_Results"` from `Zone_UpdateResults`. **`Race End Photo`
has been read and is reproduced for a finish by the line and a Single Race wreck** (2026-10-02,
[after-the-finish.md](after-the-finish.md)); the others have not, so none of them is. What is drawn instead is a plain list of positions in the built-in
grid, the same kind of stand-in [our own menus](../ui/menus-original.md) are.
See `crates/game/src/scoreboard.rs`, which carries the argument and what would
retire it. A row names its grid slot rather than a team, because the team a slot
flies is an id held by the renderer's liveries and is not reachable from the race.

**Reaching the end without driving:** `--autopilot` flies the player's craft with
an opponent's driver. A verification aid, not a mode - the flag falls on the
player's crossing, so nothing that holds the throttle in a straight line ever
gets there, and without it no test could assert on a finished race and no
screenshot could show one:

```sh
cargo run -p oag-game -- --race --mode single_race --autopilot \
    --ticks 9000 --screenshot /tmp/scoreboard.png <image>
```

The capture stops on the tick the race ends and says so, so a `--ticks` past the
flag lands on the board rather than overshooting it. Measured on
`pulse-psp-usa.chd`, default circuit, Venom, elite AI: the race ends around tick
7,500, a little over two minutes.

## The countdown is measured

`ReadyText`, `GoText`, `CountdownTime` and the `<Mode3D>` models all parse; what
was missing was runtime evidence of what they are actually timed against. Three
live PPSSPP captures settle it - `pulse-psp-usa.chd`, Time Trial, Talon's
Junction White, `cross` held continuously from before the track description
screen through the whole countdown and into the launch, two runs entered via
`psp-drive.py restart` and one via a genuine front-end menu walk
(`psp-drive.py menu`). All three agree to the tick:

- The front end reports `InGameTrackDescriptionScreen` for ticks 0-60, then
  `InGame` from tick 61 - a real, pollable state name, not the "nothing to
  poll" this page and `ppsspp-debugger.md` used to say. **Corrected
  2026-10-01: those 60 ticks are the lock on the pre-race flyby**, not load time
  and not a dialog: the screen is the circuit's camera animation
  ([race-intro.md](race-intro.md)), nothing can end it before its 60-tick
  counter reaches zero, and thrust held through it (Cross, button 5) ends it
  the tick the counter does - which is why it dismissed at the same tick on
  every run. Left alone, it plays to its `AnimEnd` (25 s on `16_Track`) and
  the 272 ticks below follow.
- From tick 61, the craft sits stationary - `throttleState` (`craft+0x2b8`)
  reads a flat `0.0` regardless of the input held, and position holds within
  jitter (< 0.1 units total drift, `grounded` staying `1.0`) rather than
  creeping under any partial thrust.
- At tick 333, `throttleState` steps straight from `0.0` to the full held
  value (`100.0`) - no ramp, no separate launch state.
- So the countdown itself, dialog-dismiss to green, is **272 ticks**, dt-summed
  to **4.5377 s** - identical (to five figures) on all three runs.

**Holding thrust through the countdown is not a false start.** This page and
four places in `scripts/` used to say Pulse stalls the engine for it; that was
unmeasured belief, not a finding, and it does not hold up: `craft+0x290` (the
collision stun timer) and `craft+0x2e0` (`Ship_UpdateEngine`'s other early-return
gate, see
[engine.md](../ghidra/functions/psp-pulse-usa/engine.md#the-engine-has-an-early-return-that-produces-no-thrust-at-all))
both stay flat at `0.0` across the entire 1200-tick capture, on every run. That
also **refutes** `engine.md`'s own standing hypothesis that `craft+0x2e0` gates a
race start - it does not arm during one. Whatever pins `throttleState` to zero
for those 272 ticks is a separate write this capture does not locate; the
early-return path documented in `engine.md` is confirmed *not* to be it.

**What this does not cover, yet:** Single Race / a full grid, Zone mode's own
timing (partially mapped statically - see
[zone-mode.md](../ghidra/functions/psp-pulse-usa/zone-mode.md)), Pure, HD/Fury
and 2048. Treat the 272-tick figure as Pulse Time Trial's own number until one of
those is checked against it, not as a cross-title constant.

`crates/race` implements the shape this measured - an input gate rather than a
physics hold or a stall state - at a fixed tick count; see `crates/race/src/`
for the current implementation and whether it has grown per-mode or per-title
values since this was written.

## The race clock starts at the release

**Measured 2026-09-29, Pulse (PSP), Time Trial, Talon's Junction - four
captures, the same ticks each time.** The report from play was that
the timer ran during the countdown and that "GO" showed well before the craft
answered. Both are real, and this is what the original does instead. Method: a
breakpoint in `Ship_UpdateCraft` counts ticks, and each tick reads `throttleState`
(`craft+0x2b8`), the racer's lap clock (`racer+0x920`), the race manager's race
time (`manager+0x2b8`) and the front-end state name; the frames come from
one screenshot per tick with the CPU held at the breakpoint (the presented frame
is within a tick or two of the row, per
[`ppsspp-debugger.md`](../reverse-engineering/ppsspp-debugger.md#screenshots-at-the-breakpoint-and-the-clipboards-one-shot-lag)).
Counting from the first `InGame` tick after the track description screen, so the
thrust release is tick 272:

| what | tick | evidence |
| --- | --- | --- |
| `throttleState` steps `0.0` -> `100.0` | **272** | the earlier three captures, and these four |
| lap clock `racer+0x920` and race time `manager+0x2b8` leave `0.0` | **272**, first value one `dt` (0.0166 s) | flat `0.000000` for ticks 0-271 on all four runs |
| HUD `CurrentTime` | reads `0.00.0` for the whole countdown, `0.00.1` by tick ~284 | screenshots, ticks 68-288 |
| gantry `3` first reads white | 132 | 1-tick screenshot series, white-pixel count in the digit's third of the board |
| gantry `2` / `1` first read white | 178 / 222 | same - 46 and 44 ticks apart, the asset's own 45 |
| the board turns green and shows `GO` | **273** | the same series: a step from 611 to 38,234 green pixels between two consecutive ticks |
| Time Trial's top-right slot (a record to beat, `1.57.0`) starts counting down | 274-275 | screenshots |

So **the original's clocks are zero through the whole countdown and start on the
release tick**, and `GO` is drawn on that same tick, **not** the second before it
that this page's gantry section had assumed. Confidence 90 for the clock start
(read from memory on four runs, no inference), 85 for `GO` on the release (a
screenshot series, one tick of presentation lag in it).

`craft+0x920` is also what a Time Trial's `TotalTime` reads (plus the completed
laps' splits, `race-progress.md`), so **every time the player is shown or scored
excludes the countdown**. Zone is the one mode read only statically: its state
machine leaves the countdown into a state that resets the dwell timer, the dirty
flag and the score (`zone-mode.md`, state 1), so nothing accrues on the grid -
confidence 65, not measured live.

What `oag_race` does with it:

- [`oag_race::race_clock_ticks`](../../crates/race/src/state.rs) is
  `tick - COUNTDOWN_TICKS`, saturating. The HUD's `TotalTime`, the campaign medal
  pace, the results board's times, a finish time handed to the records and a
  campaign medal all read it; the raw `World::tick` is still what the thrust gate
  and the animations ride.
- `RaceState::lap_ticks` floors the lap's start at the release. The stored
  `lap_start_tick` is untouched, so no state hash moves for it.
- Zone's score and dwell timer are held through the countdown.
- **Lap 1's clock still restarts at the first line crossing**, the documented
  divergence in [lap counting](lap-counting.md), because our spawn is further
  behind the line than the original's. `CurrentTime` therefore runs from the
  release to the first crossing, resets there, and runs on - the reset is that
  divergence, not the countdown.

**The start gantry rides its own clock, 92 ticks in.** The board's timeline is not
zero at the race start: the authored `u` step at frame 181 that hands the board
to `GO` lands on the green step above, tick 273, which puts frame 0 at **tick 92**
(`272 - 180`); the softer digit windows bracket that at 85-96. The countdown's
`GO` is therefore the timeline's own handover frame landing on the release, and
the "about a second of `GO` before the craft can move" the gantry docs recorded
was our clock starting at tick 0, not the original's behaviour.
`crates/raceplay/src/gantry.rs::CLOCK_START_TICK`, **Pulse only**: every other
title runs Pulse's rule on its own `GO` edge (inherited from Pulse, unmeasured -
`docs/rendering/start-gantry.md`), except HD, whose code puts frame 0 on tick 93
(`docs/ghidra/functions/ps3-hdfury-eu/gantry-clock.md`). The
HUD overlay
(`Cockpit_321GO.vex`) is measured too: it runs from tick 91, is shown in Zone and in
the cockpit view of any other mode, and is not tied to a gantry's absence
([start-gantry.md](../rendering/start-gantry.md#the-start-countdown-on-the-original-2026-12-11-start-countdown-capture)).
Ours still draws it only where no gantry is, off `world.tick / 60`.

**The countdown voice is two cues and lands one tick before the release.**
Measured 2026-09-29 by breaking on `Scream_StartSound` and logging the cycle
counter (Time Trial twice, a single race, Eliminator): the original plays
`ready` at tick 90 and `go` at tick 270 on this table's axis - **180.0 ticks
apart, and `go` between the `Ship_UpdateCraft` entries numbered 270 and 271, two
entries before `throttleState` first reads 100**. The craft update in between is
the first one the countdown state no longer gates, so `go` is the state change
itself: `RaceMode_UpdateCountdown` plays it in the call that runs
`Race_StartRacing`. Nothing else is started between the two - the gantry's
`3`, `2`, `1` (132, 178, 222) have no cues of their own; what `ready`'s words say
is not identified. Confidence 95 for the ticks and the absence of other
cues (four captures, agreeing to 0.05 tick in the three anchored ones), 80 for the
trigger; **Zone was not captured** and is 75, from sharing the same two
functions and the constant that sets the 180 (`RaceManager_Construct`, all modes). `ready` sits one to two ticks before the gantry timeline's derived
start (92), most likely the same event through a screenshot's lag. The bank is the
mode's speech bank; see
[countdown-voice.md](../ghidra/functions/psp-pulse-usa/countdown-voice.md).
`oag_raceplay::countdown` raises them at `World::tick` 91 and 271
(`COUNTDOWN_TICKS - 1`, the last gated tick).

**Launch speed is not the problem.** Ours reads 28 km/h thirteen ticks after the
release (tick 285), the original 26 km/h at tick 284 - so the "delay after GO" was
the board, not the physics.

**Saved records from before this change include the countdown.** A personal-best
total time stored by an older build carries the extra ~4.5 s, so the first run
after the change beats an old record by about that much. No migration is written.

**Still open:** steering, braking and the airbrakes through the countdown
(unmeasured, left live in ours); any other mode or title's countdown length;
whether the `go` voice line fires at the release like the board (not measured -
it needs audio; ours has no countdown voice yet, and its trigger belongs on
[`oag_race::COUNTDOWN_TICKS`](../../crates/race/src/state.rs) when it is wired).

## See also

- [lap counting](lap-counting.md)
- [zone-mode.md](../ghidra/functions/psp-pulse-usa/zone-mode.md) - the Ghidra evidence
- [the HUD](../ui/hud.md) - which widgets have a source
- `crates/race/`
