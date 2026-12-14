# A mod's own projectile: `fire-mod-effect-at`, `blast-push`, `stun`

**Built 2026-12-14, ABI 1 revision 8 (edited in place).** What a guest needs to make a projectile weapon of its
own (a rocket that climbs, homes on a rival anywhere on the circuit and strikes it) from
commands alone. The proof is a test guest, `assets/mods/tests/hailstorm`, the site's Hailstorm
pickup rebuilt as a module. Before this revision a guest could steer nothing at a world point
(`fire-mod-effect` plays at the nozzle, `fire-mod-effect-ahead` at a course point, `draw-beam`
between two crafts), and it had no command for a blast's push or a stun.

## The choice: the guest flies it, the engine draws and lands it

Two shapes were open:

- **(a) A projectile the host simulates.** A `launch` command spawns it at a point with a
  velocity, a target slot and a lifetime; the engine moves it each tick, raises an on-hit event,
  and keeps it in `RaceSim` state, hashed and snapshotted.
- **(b) The guest flies it in its own state blob**, and the engine only draws it at a world
  point each tick and lands what the guest asks when it arrives.

**(b) is built.** The guest's state blob is already race state: hashed in `Race::state_hash`,
cloned by `Race::snapshot_sim` and restored by `restore_sim`, carried by a replay that
re-simulates the module ([determinism-and-state.md](determinism-and-state.md#mod-state-is-a-fixed-size-blob-in-the-race-state)).
A guest's `f32` arithmetic is exact IEEE with canonical NaNs
([determinism-and-state.md](determinism-and-state.md#floating-point)), so its flight is the same
bits on every machine. (b) therefore adds no new simulation state at all: the draw is an output,
and the two commands that act write fields of `ShipState` the world hash already covers
(`pending_impulse`, `stun_timer`). (a) would add a projectile array to the race state, its hash
and snapshot fields, an on-hit event, and a flight law the engine owns on the mod's behalf (the
Hailstorm's climb, fan, turn ramp and speed ramp are its own, and the next mod's would be
different). The cost of (b) is the blob: 1024 bytes hold about 30 rockets of 30 bytes, two full
volleys; a guest that wants more packs tighter.

The one-tick latency of the ABI applies: a guest reads where a rival was at the end of the tick
before (`Craft::position`, [hooks.md](hooks.md#craft-pose-position-heading-and-velocity-built-2026-12-12-abi-1-revision-8)),
which a homing rocket with a 5-unit hit radius does not notice.

## The commands

| Command | Code | Record | What it does |
| --- | --- | --- | --- |
| `fire-mod-effect-at{slot, effect, at}` | 39 | `arg` the effect name's pool offset; `value` and `word` the point, three 21-bit two's complement coordinates in eighths of a unit, x lowest (bit 63 clear) | Plays the sending mod's effect once at the world point, as `fire-mod-effect` plays it at the nozzle (`Fired::OwnPoint`, `Stage::play`): sent every tick a projectile flies, its short-lived particles are the trail. `slot` is whose it is (the firer). Range `MAX_POINT_COORD`, 131071.875 units either way. At most `MAX_POINT_EFFECTS_PER_TICK` (48) a module a tick, a cap of its own beside the 16 nozzle effects, so three full volleys can be drawn. An output: cleared every tick, never hashed |
| `blast-push{slot, from, radius, power}` | 40 | `arg` the radius in sixteenths of a unit (1 to 65535); `value` the power, `(0, 4096]`; `word` the blast's offset from the craft's position, three `i8` in 127ths of the radius (top byte clear) | Posts a weapon blast's push on the craft through `oag_physics::wall::post_blast_impulse`, the Rocket's own posting: `(1 - d / radius) * power` away from the blast, `d` from the nose point. Not posted when the nose is at or past the radius (the falloff would pull). The craft's step drains it the same tick (`apply_pending_impulse`): the push along the title's drain axis and the 0.5 s collision stun, nothing under a running Shield. Several for one craft add |
| `stun{slot, seconds}` | 41 | `value` the seconds, `(0, MAX_STUN_SECONDS]` (2) | Adds to `ShipState::stun_timer` (no thrust, less grip until it runs out). Applied at the call, so this tick's step spends a 60th of it. A running Shield refuses it, as the drain refuses the blast's. One a craft a module a tick |

A craft not racing or in a `transit` takes no push and no stun. Applied at the call (phase C,
[hooks.md](hooks.md#the-tick-with-the-call-the-events-and-the-commands-in-it)), before the
craft's step, which is where the drain runs. The offset of `blast-push` is a share of the
radius so it always lands inside the blast's reach and fits one byte an axis; the SDK refuses a
`from` further than the radius from the craft along an axis (`Refused::Range`).

**Why the point is fixed-point.** A record is twelve bytes (kind, slot, `u16`, `f32`, `u32`): a
pool name and three `f32`s do not fit. Twenty-one bits an axis at an eighth of a unit leaves the
argument for the name and reaches 131071 units either way, past any circuit's extent; an eighth of
a unit is finer than a particle.

**Net play.** All three are simulation-call commands: the server runs the module and applies them,
a client's rollback replays the same call ([determinism-and-state.md](determinism-and-state.md#network-play)).
`fire-mod-effect-at` is in `view_pass::is_output`, so a `view` pick may change what is drawn and
never the push or the stun.

## The Hailstorm test guest

`assets/mods/tests/hailstorm` (not a mod a player is offered: mod discovery reads
`assets/mods/examples` and `assets/mods/official` only; `just rebuild-guests` and
`just check-guests` build and check it with the others). Rules, from its module doc: every third
Rocket a pad deals becomes a Hailstorm (`pickup-roll`); `pickup-fire` spends it (`clear-pickup`)
and launches one rocket per racing rival, fanned across the firer and climbing its up axis for 27
ticks at the firer's velocity; each then homes on its rival, turning harder and speeding up over
the rival's speed, and cannot miss (after 240 ticks it is on its rival regardless). A press with no
rival racing yet (the start tick) launches nothing and keeps the pickup. The hit
lerps a Rocket-like and a Missile-like end by how far ahead the rival was at the fire (full at
300 units): damage through `shield-delta`, the push through `blast-push`, up to 0.7 s more stun
through `stun`. A running Shield takes none; a rival that stops racing drops its rocket. The
numbers are the guest's own, of the order of a title's Rocket (Pulse's pushes about 20 over a
30-unit radius on a craft of mass 1). `sqrt` is a Newton iteration and the fan's sine and cosine
a short Taylor series: `core` has neither, and plain arithmetic is bit-identical in wasm.

## Proof

- `oag_ext_abi`'s `point::tests`: each record reads back as written and keeps its pinned bytes;
  a point keeps eighths and its sign and is refused past its range; each command out of its
  ranges is malformed. The layout fold is recorded again (ABI 1 changes in place before release, so the revision stays 8).
- `oag_modhost`'s `tests::strike`: 48 point effects pass and the 49th faults; two `stun`s for
  one slot fault, two `blast-push`es add; neither for a slot with no craft.
- `oag_ext`'s `tests::strike`: the SDK sends each command with the point and offset given, and
  refuses each case the host would fault on.
- `oag_raceplay`'s `tests::extension_strike` (fixture grid): a `blast-push` moves its craft and
  arms the 0.5 s stun the tick it is sent, a `stun` adds its seconds less the tick's share, a
  running Shield refuses both, a `fire-mod-effect-at` queues the effect at its point and leaves
  the state hash alone, and the view plays it there (particles centred on the point). Removing
  the apply arm turns three of the first four red; removing the view's play turns the last red.
- `crates/raceplay/tests/hailstorm_mod_ground_truth.rs` (Pulse PSP EU, `16_Track`, full field,
  seed 1): the player's volley at tick 900 puts one rocket per rival in the air (seven, read off
  the blob), every rival is struck 56 to 105 ticks later (damaged about 10 shield, kicked 7 to
  13 units a second, stunned 0.5 s plus `0.7 * strength`, the one rival 55 units ahead 0.11 s
  more), every rocket lands, and the race's state hash matches tick for tick on a second run
  from the start and after a rollback to 40 ticks into the flight. A guest that sends no
  `blast-push` fails it (no rival struck).
- Seen in a headless capture of the same race (`oag-game --race --give extension`, fire on tick
  500): the rockets climb about 100 units over the track and dive onto the rivals ahead, each a
  bright head with an orange trail; at 100 units and more they are small dots.

Checked against 2048 and Omega: not applicable, these are mod-API commands with no title data.
