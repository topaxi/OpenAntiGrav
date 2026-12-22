---
status: measure
titles: [2048]
updated: 2026-12-21
summary: "Gearbox, flaps, landing, Zone cues and group volumes play; player-dead and results rows, ZONE_Land, Omega engine and a listen open"
difficulty: medium (35)
---

# 2048's engine: what is left beside the crossfade and gearbox

The crossfade ([2048-xfx.md](../../docs/formats/2048-xfx.md)) and, since 2026-12-04, the gearbox ([gearbox.md](../../docs/ghidra/functions/vita-2048-eu-v104/gearbox.md), `oag_sound::sfx`'s `gearbox.rs`) both play. 240 band cues (48 per team) and all 6 one-shots load, `Ship_Gear` included. The engine follows the steer lean and the race's class, both read.

## Open

- **After a resume the circuit's ambience and the crossfade's loops start from sample zero** (the ambience by design, the loops by the rebuild); with the ambience on the post-resume level reads 0.943 to 1.018 of the unpaused one in 40 to 100 tick windows, with it off 1.000. Only the gearbox's pair and draws are kept. `SfxVoices::rng`, which draws the cues' alternates, is reseeded on every resume on every title (the gearbox's own is kept now); carrying it moves Pulse and HD's alternates after a pause, so it was left.
- **2048's Zone countdown and milestones play** (2026-12-21) but nothing was heard against the original: the Zone `ready` and `go` lists key every layer at once.
- **Two of 2048's mix rows are not applied**: PlayerDead (`FUN_811743e4` phase 3, `0x81174534` on, when the player's `craft+0x681c` is clear) and DisplayResults (phase 4). Recipe: both conditions are on [group-volumes.md](../../docs/ghidra/functions/vita-2048-eu-v104/group-volumes.md); wire them off the port's destroyed flag and end-race screen, after checking what calls phase 4.
- **Omega's and HD's use of the group byte**: checked, applies, not wired. Omega ships 2048's `GlobalAudioConfig.xml` and reads the rows; HD's hand-assigned groups match the byte.
- **Omega's class step and milestone lines** play nothing: checked, applies, not wired. The strings (`zone_5`..`zone_100`, `Z_C_Class`) are there, the post site is unread.
- **Two authored ordinary layers never sound**: `~ShipWind` (channel 1, written 0) and `~stress_1` (needs channel 4 at 288). Measure whether the original's channel 4 gets there.
- **A seek starts every box in gear 1** (chosen, not measured). The real gear comes from the time since the craft last stood still; a better seed would replay the box over the authored pair lengths from the race's start, which needs the craft's speed history, not a state frame.

- **`ZONE_Land` is read and not wired**, and which bumps post `Land_antigrav` follows our two-point hover, not the original's: 2048's loop is HD's four-point rig, read on its own executable and not wired ([hover-four-point.md](../../docs/ghidra/functions/vita-2048-eu-v104/hover-four-point.md); simulation work).
- **The landing cue may play on bumps (measure).** On Mall, ticks 1 to 4500, ours lands six times (`landing_2048_ground_truth`): 351 is the rise at GO, 2387 and 3961 are jumps, and 901, 1643 and 3741 are bumps taken while hovering. The posting law is the original's (85); whether the original's craft dips to 3.5 on those three bumps is not compared. Level road posts nothing on seven of nine circuits, 23 times on Arena and 4 on Cathedral. A craft held between 3.0 and 3.5 posts on every update, so one landing is a burst of restarts; nobody has compared how that sounds.
- **The flag at `+0x76b9`** (writer unread) and the cut's `+0x76a8` are not ported.
- **The world vector at `*(body+0x268)+0x6e90`** is taken as straight down; its writer is unfound.
- **Chosen terms left:** the level of the band voices and one-shots is the crossfade engine's, and the gains step at half of the original's 0.05 a 60 Hz tick (2048 at 30 updates a second). The doppler term on the band voices is not ported.
- **Omega's engine is silent in ours** and its function is now read: the same gearbox, lean and class factor, with five Wwise game parameters for the crossfade ([wwise-cues.md](../../docs/ghidra/functions/ps4-omega-eu/wwise-cues.md), "The engine's update"). `Ship_Gear` is not posted there.
- **2048's `ship` and `speech` cues still read HD's banks** (`shipHD.bnk`, `speech.bnk`, chosen): `Ship_NGP.bnk` holds no `.COLLISIONS`, so the contact cues play from `shipHD.bnk` by hash; `Speech_NGP` does not parse.
- **Banks that do not parse**: `speech_zone_NGP.bnk`, `speech_fe_NGP.bnk`, `Speech_NGP.bnk` (the waveform section is not whole PS-ADPCM blocks) and the eight `env_*` banks (section framing).
- **Which circuit takes which ship bank.** `FUN_8121bce2`'s selection field `+400` picks `Ship_NGP.bnk` or `Ship_NGP_Zone.bnk`; this port picks by Zone or not.
- Nothing is heard against a Vita3K capture.

## Next Steps

1. Count the original's landing cues over one Mall lap in Vita3K (held throttle, not Autopilot): read `*(*(ship + 0x5640) + 0x260)` each update and apply the law, or listen. Compare the three bumps with ours. If they differ, item 2 is the fix, not a new threshold.
2. Fly 2048 on HD's four-point hover rig (physics lane; check Omega's loop in the same pass), then re-measure the landings and wire `ZONE_Land` once the Zone hover is read.
3. Wire Omega's engine from the read inputs (`CONTROLLERID_VELOCITY`, `_THRUST`, `_TILT`, the band events).
4. `speech` waits on a reader for the `Speech_NGP` stream pools.
