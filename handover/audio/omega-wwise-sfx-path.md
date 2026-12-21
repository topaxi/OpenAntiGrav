---
status: re-first
titles: [omega]
size: M (55)
difficulty: medium (50)
updated: 2026-12-21
summary: "Omega: 32 of 43 race cues play; 3 unnamed switch groups, the lock-on HUD state and the engine bands are left"
---

# Omega race sound effects through Wwise

2026-11-02, lane `omega-wwise-sfx-re` (measure only). Evidence:
[wwise-sound.md](../../docs/ghidra/functions/ps4-omega-eu/wwise-sound.md) (executable) and
[wwise.md](../../docs/formats/wwise.md) ("Event names and the stub banks"). Ground truth:
`crates/formats/tests/wwise_ground_truth.rs`, `posted_events_resolve`.

**Landed (2026-11-02, same lane, at the maintainer's request):** the start. `oag_sound::sfx` reads a `BKHD`
bank's event into a timeline (`crates/sound/src/sfx/wwise_start.rs`; steps 1-4 below for one bank), and Omega's
`COUNTDOWN_VOICE` names `_321_NGP__Weapons_NGP` and `Go_NGP__Weapons_NGP` on every mode. Every other Omega race
cue still goes through the `SBlk` loader and is silent. The start is audible: `countdown_voice_ground_truth::omega_time_trial_counts_in_from_wwise_events` renders it speech-only and asserts energy on each authored onset (400, 1,300, 2,150 ms after Ready, and Go), silence before Ready. The disc tests before it checked the events' names and timings, not sound.

## What a wiring needs, in order

1. **Banks per race.** Load from `Data/audio/sound/` (base) or `data/audio/sound/` (patch), trying
   `English(US)/<name>.bnk` first and then `<name>.bnk` (what the executable's IO does, watched live):
   `frontend`, `Speech_NGP`, `generaltrack`, `speech_fe`, `Ship_NGP`, `Weapons_NGP`, `crowd`, `Speech_NGP_Grid`,
   plus the track's `TrackStartup.xml` `<LoadSoundBank Filename=...>`, replaced by `env0_det` in Detonator and by
   `env0_zone` in Zone and Nitro Battle (single and multiplayer). Build one `oag_formats::wwise::Library` over
   them; events in one bank play media embedded in another (140 such sounds) or a loose `<id>.wem`.
2. **Cue to event.** `name_hash(cue + ["_PC" if the emitter is the player's] + "__" + bank)`, with a leading `~`
   turned into `_`. The bank is the slot's name: `Weapons_NGP` for weapons and the countdown, `Ship_NGP` for the
   ship, `Speech_NGP` for speech. Legacy 8-character bank names in data (`track.final.audio`, a node's
   `bank~cue`) go through the alias table on the evidence page first.
3. **Follow relays.** Action kind `0x2103` plays its target event; every `_PC` event and the weapon events
   (`NGP_MissileFire__Weapons_NGP` -> `WPN_MISSILE_Fire`) are relays, and `Library::resolve_event` follows only
   `Play`. Extend the library (the ground-truth check's `reached_media` is the shape).
4. **Delays.** A `Play` action's property 15 is a delay in ms (the countdown's six sounds at 400, 1,300, 2,150);
   property 16 a fade on the `0x0102` action (3,100 ms, fade 50). Fitted, confidence 70; read before trusting.
5. **Decode.** Embedded and loose media are ATRAC9 `.wem`, mono and stereo decode in process
   (`oag_music::wem::decode`).

## Open (read before wiring a cue beyond the countdown)

- ~~**Container rules.**~~ Done: `oag_formats::wwise::container` reads random/sequence and switch
  containers (wwise.md, "Sound containers"); `wwise_start::load` draws one child of each random container
  from a passed-in `Rng`. Still open: **switch containers are refused** at play (their group value is the
  game's), one path-positioned `Ship_NGP` ranseq is refused by name, and the pick is made at load, not per
  post (`Banks::load_wwise_event` picks once; per-post alternatives would be one `Timeline` per draw, which
  `Banks::voices` already draws among with its never-repeat rule).
- **Action kinds** `0x1e03` (two in the countdown, on sounds, delays 2,000 and 500), `0x0102` (on an
  actor-mixer), `0x1204` (`SetState`, in `Go_NGP`): bodies unread.
- **Positioning.** The countdown plays on the speech manager's group, unpositioned in the code read. Each cue
  request carries 23999.0, 0.0005 and 0.4 at `+0x0c`, `+0x10`, `+0x1c` (23999.0 matches `AudioConfig.xml`'s
  `DistanceFilter near_cutoff`, a hypothesis); each sound's 3D and bus parameters are in the unread part of the
  node's base parameters. Pan the countdown as 2D until read.
- **Pass-bys and one NPC engine layer pick by the built-in Azimuth and Distance** (a switch or an RTPC; the engine computes them from the
  listener): [audio-3d.md](../../docs/ghidra/functions/ps4-omega-eu/audio-3d.md), "Front and back are authored". Their playback needs these.
- **The patch's countdown group** (race manager `+0x1aff0`) has an unread player byte; harmless, the `_PC` twin
  relays to the same event.
- **1,450 dangling `Play` targets** ([wwise.md](../../docs/formats/wwise.md#where-the-references-go)) are not
  in the stub banks; where they went is unread. None is on the countdown's or the missile's path.

## Open after the table

- **Switch containers still block 4 posted cues**, by group (wwise-cues.md, "The groups still refused"):
  `VoiceReg__HUDTargetingState` (the held LockOn; its values are `NoTarget`, `Tracking`, `Locked`,
  `LostLock`, posted by `Set_Switch__VoiceReg__HUDTargetingState__<value>`, `SetSwitch` index 5: its
  callers are unread, so which HUD state posts `LostLock` is open; playing it also needs a held voice that
  follows the value, since `Banks::program(Cue::LockOn)` is `None` here), and three the bank
  listings name but whose setter is unread: SpeedupPad `WPN__BoostPad_Interval`, Turbo
  `WPN__Turbo_Velocity_Start`, ShurikenLaunch `SHURIKEN_Register_01` (the names suggest a time since the
  last pad, a speed at the start and a register: not read).
- **Chosen in the team switch**: every emitter plays the player's team's case (one timeline per cue);
  a split-screen second person hears the first's team voice.
- **The player's cannon is silent**: `NGP_Cannonfire_PC__Weapons_NGP` starts no sound this loader reads.
  The `Game_MODE` containers also sit in `Ship_NGP` and `generaltrack` events no race cue posts yet.
- **Head to head takes `SingleRace`'s state** (chosen): the executable's mode switch has no case of its own.
- **The Zone gear-up** (`Ship_Gear_up_PirProto`, `Cue::ZoneGearUp` on 2048) is not wired: Omega posts it after `Go_NGP` on every non-demo Zone-family race, where 2048 does only in its own events ([countdown-voice.md](../../docs/ghidra/functions/vita-2048-eu-v104/countdown-voice.md), "Omega").
- **The engine** is `~Ship<n>_<band>` (`FUN_0130b8c0`: team to `Ship1`..`Ship5`, bands `LowAcc_%d`,
  `HighDec_G_%d`, ..., `CONTROLLERID_*` game parameters), not `xpress`/`xrelease`. Unread: how the band
  and `%d` are chosen, and the RTPC curves. A lane of its own.
- **Held-loop simplifications, chosen**: travel loops play the non-player event (the owner is not passed),
  the magstrip plays the non-player event from every craft, a continuous random container repeats its
  first draw, `smpl` loop points are not read (the whole media loops), the `0x0103` stop-on-repost and the
  `0x1303`/`0x1402`/`0x0803` game-parameter and pitch actions in the held events are reported, not played.
- **`NGP_LEACH__Weapons_NGP` and `NGP_LEACHENERGY_PC__Weapons_NGP` start no sound this loader reads**
  (a relay into another bank, a dangling target or state actions alone: unread). The player's LeachEnergy
  is silent rather than the non-player event.
- **Unread choices**: `.COLLISIONS` (`_COLLISIONS_1`/`_COLLSHIELD`/`_GRIND*`, `FUN_0130b100`), the missile's
  ship hit (no `MISSILEEXPSHIP` post), the speed pad's per-team `Pad_<team>` layer on `Ship_NGP`, `ZONE_Pads`, and the weapon pad's
  `ActivateWPad` + `WPickup_1`/`_2` (2048 plays all of these since 2026-12-18; Omega's executable carries
  the same strings, [pad-sounds.md](../../docs/ghidra/functions/vita-2048-eu-v104/pad-sounds.md#omega)).
- **The pickup announcer** (`NGP_PICKUP_*`, in Omega's executable too): 2048 plays it since 2026-12-18
  ([pickup-voice.md](../../docs/ghidra/functions/vita-2048-eu-v104/pickup-voice.md)); Omega's post and Wwise events are unread.
- **2048** shares the cue strings (7 of 8 probed in its executable) but plays `SBlk`; not wired. It has no
  `GAME_VR` or `Set_State` string: checked, differs.
- **Zone's stage wave and pulse cues.** Omega's stage update posts `ZONE_Wave` and `ZONE_Pulse`
  ([zone-speed-class-ladder.md](../../docs/ghidra/functions/ps4-omega-eu/zone-speed-class-ladder.md)) and ours plays
  2048's ([2048-zone-growing.md](../../docs/rendering/2048-zone-growing.md), "The cues"). Omega's race has no
  `zone_transition` law; whether its Wwise bank holds the two events is unread.
- **Zone's launch turbo posts** `ZONE_Pads` and `ZONE_Land` (0.7) for the player in place of `NGP_Turbo`
  (`0x012afea0`), as 2048 does ([pad-sounds.md](../../docs/ghidra/functions/vita-2048-eu-v104/pad-sounds.md),
  "Zone's Turbo posts"); the port plays `NGP_Turbo` in every mode. The roll's and fired Turbo's own
  Omega posting is unread.

## Next Steps

2. `VoiceReg__HUDTargetingState` (the setter's callers, then a held lock-on that follows the value), the
   setters of the three named switch groups, then the engine's band cues
   (`FUN_0130b8c0`; 2048's gearbox, [gearbox.md](../../docs/ghidra/functions/vita-2048-eu-v104/gearbox.md),
   uses the same `~Ship<n>_<band>` grammar). Per-post draws (above) before a cue is audible as random.
3. Live check of the countdown post (an hour): run the wipeout_pc port past GO and look for no
   `Failed Posting Audio Event` line (patch `0x017caf30` prints one on an unknown event).
