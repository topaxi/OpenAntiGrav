# WebAssembly extensions: determinism and state

**Status: proposal (2026-10-29), nothing is built.** The hooks are in
[hooks.md](hooks.md), the overview and capability surface in [README.md](README.md).
This page says how a mod's code can run inside the simulation without breaking what
[determinism.md](../determinism.md) guarantees, where its state lives, what replays
and network play need, and what was measured.

Code citations are pinned to commit `30bc62c18` (main, 2026-10-29) and name the
function, so they survive drift.

## The requirement

A simulation mod is part of the simulation. Everything
[determinism.md](../determinism.md) asks of `oag-physics` it asks of a guest:
bit-identical results on Linux, Windows, macOS, Android, iOS and the browser, on
x86-64 and AArch64, debug and release, and across the three engines
chosen (2026-10-12): **wasmtime with Cranelift** on desktop and Android, **wasmtime's
Pulley interpreter** on iOS (no JIT allowed there), and **the browser's own
`WebAssembly`** on the web build.

WebAssembly is a good fit because its core instruction set is already almost
deterministic: integer arithmetic, memory and control flow are exact, and every
`f32`/`f64` operation is IEEE-754 with round-to-nearest. **The exceptions are few,
and each has an answer below:** NaN bit patterns, relaxed SIMD, threads, resource
exhaustion (fuel, stack, memory), and anything imported.

## Floating point

- **`f32` arithmetic is exact IEEE-754** in core WebAssembly, including `sqrt`,
  `min`, `max`, conversions and rounding: the same set `oag-physics` restricts
  itself to. There is no fused multiply-add instruction in core WebAssembly, so the
  `mul_add` rule holds by construction.
- **Transcendentals are safe inside a guest.** A guest that calls `sin` compiles a
  software `libm` into its own module; those are integer and IEEE operations, so
  the result is bit-identical on every engine. That is the opposite of native code,
  where `check-transcendentals` must forbid platform `sin`. The rule for guests is
  therefore about *imports*: the host imports no math function.
- **NaN bits are the one non-determinism**, and the specification allows it: a NaN
  made by arithmetic may have any sign and payload the CPU produces. x86 makes a
  negative default NaN, AArch64 a positive one, and x86 propagates payloads. A NaN
  that reaches state (the blob) or the hash would split machines.
  - **wasmtime: `Config::cranelift_nan_canonicalization(true)`** rewrites every
    arithmetic NaN to the canonical `0x7fc00000` (`0x7ff8000000000000` for `f64`).
    It applies to Pulley too, since Pulley's bytecode comes from Cranelift.
    Measured (see [Measurements](#measurements)): on, every arithmetic NaN read `7fc00000` on both
    engines; off, this x86 host made `ffc00000` and kept a payload (`7fe00001`).
    Bit operations (`neg`, `abs`, `copysign`, reinterpret) keep their payload with
    it on or off, as the specification says; they are exact everywhere already.
  - **The browser has no such switch.** So the web host must get canonical NaNs
    another way: a **load-time rewrite of the module** that inserts the same
    canonicalisation after every float operation (the transformation Cranelift's
    pass does, applied to the bytes before any engine sees them). Applied on every
    platform, it makes the three engines run the same module; wasmtime's own switch
    stays on as a second line. Not built; it needs the conformance test below.
  - **Outputs are checked regardless.** A NaN in any command field is a fault
    ([hooks.md](hooks.md#the-shape-one-call-per-tick-events-in-commands-out)), never forwarded.
- **SIMD.** `relaxed_simd` is refused at load (its results are
  implementation-defined by design; it includes a fused multiply-add). Plain
  `simd128` is deterministic except NaN bits, which the canonicalisation also covers
  for `v128`. **Start with SIMD refused** (the measurements ran with it off) and allow
  `simd128` only after the conformance test passes with it.

## Fuel, not time

A guest is bounded by **fuel**, never by wall time: a timeout would fire at a
different instruction on a faster machine. wasmtime's `Config::consume_fuel(true)`
counts WebAssembly operations; the host sets a budget before each call
(`Store::set_fuel`) and an exhausted budget traps `OutOfFuel`, which faults the mod
deterministically ([hooks.md](hooks.md#the-shape-one-call-per-tick-events-in-commands-out)).

The one call outside the tick is a guest's `oag_wants_race`
([hooks.md](hooks.md#choosing-its-races-oag_wants_race-abi-1-revision-6)), made once at race load
on a fresh instance under the same budget: a load cost, outside the per-tick figures, and
deterministic for the same reason (fuel, no clock). Its answer is a function of the race
description alone, so the same options decide the same modules on every machine; a trap or an
exhausted budget there leaves the module out of the race, never a mid-race fault.

Measured:

- **The trap point is identical on Cranelift and Pulley.** A runaway loop stopped
  at iteration 47 under 1,000 units and 475 under 10,000, on both engines.
- **The fuel total is identical too**: 6,059,436 units over a 36,000-tick race on
  both, about 168 a tick.
- **Fuel is checked at function entry and loop headers, not per instruction.**
  wasmtime's translator emits the check in `fuel_function_entry` and
  `translate_loop_header` (crate `wasmtime-internal-cranelift` 51.0.0,
  `src/func_environ.rs`); between checks it only accumulates the cost. Measured
  consequence: the loop-free tick hook ran a whole race on budgets of 20
  and of 100 units without trapping (identically on both engines); a budget of 1
  trapped at entry. So the budget bounds loops and calls, and straight-line code may
  overrun it by its own length. Deterministic, but **the budget is not a precise
  instruction count**.
- **wasmtime's fuel count is not state.** Its per-operator costs are wasmtime's own
  (configurable through `Config::operator_cost`) and the browser has no equivalent,
  so a fuel total must never reach the state hash or a replay: only **the fault
  edge** does (the mod's fault flag and the tick it faulted on). The measurement hashed
  its fuel total, which is fine for comparing two wasmtime engines and nothing
  more.
- **The browser has no fuel.** For the web host to fault at the same tick, the same
  metering has to run there, which means **instrumenting the module at load** (a
  counter decremented at function entries and loop headers, trapping at zero) rather
  than relying on wasmtime's built-in fuel. Using that instrumentation on every
  engine, with wasmtime's fuel as a backstop set higher, gives one metering scheme
  everywhere. Not built; it rides with the NaN rewrite.

Two more exhaustion cases:

- **Memory.** A guest declares its maximum memory in its manifest; the host sets the
  same `StoreLimits` on every engine, so `memory.grow` fails at the same size
  everywhere.
- **Stack depth is the open risk.** A stack overflow traps where the *native*
  stack runs out, which differs between Cranelift's code and Pulley's interpreter.
  Fuel does not bound recursion depth tightly enough to rule it out. The answer is
  the same instrumentation pass: a call-depth counter that traps at a fixed depth
  well below any engine's native limit. Until it exists, a guest that recurses
  deeply is non-deterministic in principle, and since 2026-12-17 a LAN race between an
  x86-64 and an AArch64 machine can meet it: the limit is 512 KiB of stack on both, and one
  guest function's frame is not the same size on both. Two machines with the same processor
  family and build agree, and a recursion without end faults in the same tick everywhere.
  The same failure, with the instance pool and mmap failures, is written up as a
  machine-local fault in [the README](README.md#42-faults) (section 4.2).

## No threads, no clock, no WASI

- **Threads.** The host's wasmtime is built without its `threads` feature, so a
  module declaring shared memory fails to compile; the measured host was built this
  way. Atomics and `wasi-threads` are refused by name.
- **No clock, no files, no network, no environment.** The host gives the guest **no
  WASI at all**: the linker holds one import namespace, `oag`, and a module importing
  anything else fails to instantiate and is refused at load, naming the import. The
  measured guest imports exactly `oag.rng_next`; the host also offers `oag.log`.
- **Randomness comes from the host.** The guest has no generator of its own and no
  entropy. `oag.rng_next` returns the next value of a host `oag_core::Rng`
  (`crates/core/src/rng.rs:28`, xoshiro128**, 16 bytes of state). **One stream per
  module** (README: a child stream seeded from the race seed and the module's mod
  id, so a stream survives another mod being added), stored beside the module's blob, so a mod drawing numbers never shifts the game's own stream
  (`World::rng`, `crates/gameplay/src/world.rs:309`), which AI and weapon rolls read.
  **Built** (`oag_modhost::Module::tick` takes the module's `Rng`;
  `crates/raceplay/src/extensions/rng.rs` seeds it): the stream is `Rng::new(race_seed ^ DOMAIN
  ^ channel_key(mod_id) * golden)`, in the module's slot beside the blob, so a snapshot, a
  rollback and a replay carry it. It advances only when the call succeeds (a fault leaves it
  where it was, like the blob). The `view` call of a tick (a device whose `view` picks differ)
  draws from a copy and drops it. A draw inside `oag_wants_race` traps: that call has no
  stream. The stream is hashed only for a module that imports `rng_next`, after its blob, so
  a mod that never draws keeps the hash it had. The SDK's `random()`, `random_below(n)`
  (rejection sampling), `random_unit()` (24 bits, never 1.0) and `chance(p)` (one draw
  always) are on `oag-ext`; **call order is behaviour**, so changing when or how often a mod
  draws is a new version of the mod. `ABI` revision unchanged: an import is not part of the
  buffer layout, and a host without it refuses the module by import name.
  Test: `crates/raceplay/src/tests/extension_rng.rs` (two runs, a rollback re-run, a second
  mod whose id sorts first, the view call, the hash); example: `oag.gusts`.
- **Log lines.** `oag.log(level, ptr, len)` has **no result**, so a guest cannot tell whether
  its line went anywhere. The host function does the same thing whatever the build or flag:
  it reads the range, keeps at most 8 lines a call and 256 bytes a line, and counts what it
  could not keep (a bad level, a range outside memory, text that is not UTF-8) without
  trapping. `Module::tick_logged` hands the lines back, a faulting call's too. The race
  (`crates/raceplay/src/extensions/mod_log.rs`) emits them only in a debug build or with
  `OAG_MOD_LOG=1`, at most 256 a module a race, as `mod <id>: <text>` on target
  `oag_raceplay::mod_log`, and says once, at `warn`, that it dropped lines. Levels are the
  engine's (1 error ... 5 trace); `info` is written at `debug`, so a mod never adds an `info`
  line (`docs/architecture/logging.md`, "Mod lines"). Lines are an output: not in the state
  hash, not in the slot's blob, not fed back; a rollback re-run emits its ticks again (the
  per-race count is restored with the slot). Tests: `crates/raceplay/src/tests/
  extension_log.rs` (tagging, both caps, flag off, a logging module's hash and rollback equal
  its silent twin's) and `crates/modhost/src/tests/log.rs`. `ABI` revision unchanged.

## Mod state is a fixed-size blob in the race state

[ADR-0003](../adr/0003-no-ecs.md): gameplay state is plain data in fixed-size
arrays, so a snapshot is one copy. A mod's state follows that rule:

- **Each loaded simulation mod gets one fixed-size blob** (a size the manifest
  declares, capped by the host: a few hundred bytes per craft slot plus a global
  part is enough for every example in [hooks.md](hooks.md)), its own `Rng` stream
  and its fault flag, in a fixed array in the simulation state:
  `[ModSlot; MAX_SIM_MODS]`. No `Vec`, no pointer, no host-side map.
- **Where:** in `World` (`crates/gameplay/src/world.rs:304`) when it is gameplay
  state every crate may read, or in `RaceSim` (`crates/raceplay/src/sim.rs:66`)
  beside the pad caches. Either way `Race::snapshot_sim` / `Race::restore_sim`
  (`crates/raceplay/src/reconcile.rs:33`, `:50`) clone and restore it with
  everything else, which is what network rollback already uses.
- **The guest's own memory is not state.** A rollback restores what the host owns,
  never a guest's linear memory. Measured failure: a guest keeping a
  counter in its own memory (`on_tick_leaky`) **diverged after a rollback with a
  persistent instance** (`d843aa8f6084fbca` straight against `102b878134e1409c`
  replayed), and matched with a fresh instance. So the host enforces it by
  construction rather than by asking guest authors to behave:

  | Instance lifetime | Rollback-safe | Cost (Cranelift / Pulley) |
  | --- | --- | --- |
  | One for the race | **No**, unless the guest is stateless | 0.36 / 1.2 us a call |
  | Fresh per call | Yes | 9.5 / 9.8 us a call; 4.2 / 5.2 us pooled |
  | **Fresh per tick, pooled, every call that tick on it** | **Yes**: at a tick boundary the guest's memory is always the module's initial image | **4.2 / 5.2 us a tick for the one `tick` call**; 11.4 / 27.3 us for 20 calls |

  **Recommended: one pooled instance per module per tick** (wasmtime's pooling
  allocator resets memory copy-on-write). With the README's ABI, one `tick` call per
  module per tick ([hooks.md](hooks.md#the-shape-one-call-per-tick-events-in-commands-out)),
  that is a fresh pooled instance per call. What crosses a tick boundary is the
  declared state blob alone, passed in with the observation and returned with the
  commands; the between-races save blob (README) is a separate thing. The alternative, snapshotting
  each guest's whole linear memory with `RaceSim`, also works but makes a snapshot
  cost scale with guest memory (a Rust guest's default is 1 MiB of stack alone), and
  must also capture non-exported mutable globals, which wasmtime does not expose.

### A saved blob that enters a race

A mod screen can save a blob of at most 4 KiB per mod and title
([README section 2.3](README.md#23-the-frontend-world)). It is **not** race state
and is not in the hash while it is a file on disk. It becomes simulation input at
exactly one point: `race-start` hands the same mod's sim module a copy (`setup.tune`),
and the module copies what it needs into its **state blob**, which is hashed below.
So the hash covers the tune through the state blob, with no second path; a mod with
no sim module, or a blob its module ignores, adds nothing to any hash, replay header
or fingerprint. The bytes are read once at race load and never again, so the race is
a function of those bytes and the inputs.

### The state hash

`oag_gameplay::hash::write_world` (`crates/gameplay/src/hash.rs:62`) destructures
`World` exhaustively, so a new field cannot be forgotten by the hash; the race adds
its own fields in `Race::state_hash` (`crates/raceplay/src/hash.rs:46`). The mod
slots are hashed there: blob bytes, `Rng` state, and the fault flag with its
tick. Not the fuel used (see [Fuel, not time](#fuel-not-time)).

**A race with no simulation mod writes nothing for them** (and builds no wasmtime
`Engine`: [README section 4.5](README.md#45-with-no-mods-loaded-nothing-runs)), so every vanilla hash,
including `crates/core/tests/determinism.rs`'s committed references, stays
bit-identical. Those references are never edited (CLAUDE.md); a design that moved
them would be wrong.

## Replays

[ADR-0055](../adr/0055-replays-are-inputs-and-a-ghost-is-poses.md): a replay is the
inputs plus a state hash at an interval, our own format, verified by re-simulating.
A mod's code is part of what re-simulates, so a replay must name it:

- **The header has a dedicated `mods` list** (`oag_replay::header::ModUse`, built
  2026-11-16): each simulation module's mod id, version, module path, the SHA-256 of its
  bytes, the ABI major and layout revision it ran under, its state bytes and the player's
  `sim` picks (hashed, so a rebuild is handed the recorded ones); not the opaque `options`
  map, which `oag-replay` never interprets. There is no separate "blob layout version": the
  SHA-256 subsumes it. A rebuild runs exactly the listed modules
  (`Options::recorded_mods`), and playback refuses a replay whose modules are not present
  with those exact hashes, by name (`apply_recorded`); the stored state hashes still decide
  validity. A vanilla race's header has no `mods` table, so its file is unchanged. Nothing is
  released, so this edited format v1 in place rather than adding a v2.
- **A tune travels in the header.** A replay re-simulates, so a hash of the tune is
  not enough: the `mods` entry also carries the tune bytes (at most 4 KiB per mod),
  and playback feeds them to `race-start` in place of the local save. Without
  them a machine with another tune, or none, could not reproduce the run.
- **[ADR-0091](../adr/0091-a-modded-race-records-its-inputs-and-its-header-names-the-modules.md) supersedes phase 2's "no replay"**: a modded
  race records its input stream (a screenshot of it must be made again), and sets no ghost
  and offers none to save. The conformance test below is still owed: a replay across
  engines is unproven, and a host-local fault (README 4.2) desyncs a replay that
  another machine does not fault, reported by hash.

## Picture-only modules

A track module whose manifest says `simulation = false` (ADR-0137). It runs as any module does,
and the host takes from its reply only commands that change what is seen
(`extensions/view_pass.rs::is_picture`, an exhaustive match): `fire-effect`, `fire-mod-effect`
(`-at` too), `stop-mod-effect`, `screen-fill`, `fov-offset`, `draw-beam`, `set-shader-param`,
`portal-view`, the `hud-*` commands, `raise-warning`, `pickup-look`, `set-weather`, `set-sun` and
`grade-sky`. Any other command, the two sounds and `emit` included, faults the module at the one
gate every reply passes (`on.rs::refusal`) and nothing of that reply is applied. So the guarantee
does not rest on the manifest's word: the word only takes commands away.

What else could have reached the race, and why it does not:

| Path | Closed by |
| --- | --- |
| Its state blob, random stream and faults | left out of the hash (`on/hash.rs`); kept and cloned with a snapshot as any module's |
| `[pickup]`, `[[pickup.odds]]`, `drives_ai_pickup` (tables, no command) | the manifest refuses them, and `prepare` passes none for it whatever a `Source` says |
| A simulation module's place, pickup kind or room under the module cap | picture-only modules come after every simulation module and are counted apart |
| A replay's module list | it is in no header; `restrict_to` keeps it in a rebuild that lists none |
| Ghosts, records, the MODDED flag | `RaceSim::is_modded` counts simulation modules only |
| Network races | a network race flies no custom track (`net_play.rs`'s race options set `foreign_track: None`), so no track module runs in one |

Its mod may still change a race by other means (its track file, a campaign, `[weapon-stats]`,
`[ai-aim]`, a `fallback/` entry), and is a race mod for those as before. What a picture-only module
reads is what any module reads, so it may show a player more than the title's HUD does (a gap, a
craft behind, a view round a corner): that is picture, and it is not marked. Tests:
`tests::extension_picture`, `hillside_rain_ground_truth`.

## Network play

[ADR-0070](../adr/0070-the-network-transport-is-webtransport.md) and
[docs/networking](../../networking/README.md): online play is server-authoritative,
the client predicts and reconciles by replay, and "mods may change anything,
simulation and race modes included" (the 2026-10-13 decisions; "Mod code arriving
through a lobby is never auto-run").

- **A LAN race runs them, an online one does not** (2026-12-17,
  [ADR-0121](../adr/0121-a-network-race-runs-its-mods-code-and-online-play-leaves-it-out.md)). One
  path, `race_mods::mounting::race_mount`, for the host's thread and every player's load; one
  constant in `oag_net::venue` leaves online races out, and `oag-server` is therefore built without
  wasmtime. [What the sandbox stops](sandbox.md) is a page of its own.
- **It stays bit-identical through a rollback.** Blob, random stream and fault are in the snapshot
  and the hash; guest memory is new every tick. Tests:
  `module_race_ground_truth::thirty_tick_rollbacks_with_modules_running_reach_the_race_never_rolled_back`
  (20 rollbacks of 30 ticks on wrong guesses, with Gusts, a guest that counts in its own memory and
  in a global, and one that traps on its 100th call: hash equal every tick, the fault on the same
  tick), `race_module_join_ground_truth` (a host and two joiners, one of them sent the mod), and
  `net_play_rejoin` (the link cut, and the game killed). A LAN race has no redial of its own yet: a
  seat is given back only where a lobby gave it out, and that path is what the last two run.
- **When two machines disagree all the same**, every confirmed tick's hash says so: the client
  counts it, logs it with the modules the race runs and the tick one was turned off, and races on.
- **The lobby compares mods by content.** `Edition::mods` lists the race mods a machine
  has on, each with a content hash that covers its simulation modules, so two builds of one mod
  version are two mods
  ([ADR-0103](../adr/0103-an-installed-mod-is-enough-to-join-and-the-race-mounts-the-hosts-set.md);
  `oag_net::race_mods`, `oag_raceplay::race_mods::mounting::content_hash`). A server's own rooms
  take data mods only
  ([ADR-0117](../adr/0117-a-server-room-races-the-servers-data-mods.md)).
- **A tune and the fingerprint.** A tune the whole session shares folds into the
  fingerprint with the module hash. A **per-seat** tune cannot (it would refuse every
  join where two players differ); it travels as race-start input with the seat, which
  is a wire change and README open question 13.
- **Rollback multiplies the guest's cost.** A client replays from the server's
  confirmed tick, at most `MAX_WINDOW = 30` ticks (`crates/net/src/client.rs:71`),
  and measured corrections replay 7 to 11 ticks
  ([networking](../../networking/README.md), "Replay cost on this machine"). A race
  tick costs about 60 us sim-only on the desktop that measured it. With the
  recommended per-tick instance, one `tick` call per module, and three simulation
  modules (a craft, a track and a rules mod; 3 x 4.2 us on Cranelift, 3 x 5.2 us on
  Pulley, a light guest), this was the estimate (measured below):

  | | Vanilla | + 3 modules, Cranelift | + 3 modules, Pulley |
  | --- | --- | --- | --- |
  | One tick | 60 us | 73 us (+21 %) | 76 us (+26 %) |
  | A typical correction, 11 ticks | 0.66 ms | 0.80 ms | 0.83 ms |
  | The worst case, 30 ticks | 1.8 ms | 2.2 ms | 2.3 ms |

  The guest's own work is on top: the toy guest is a few hundred operations a
  call, and a heavy module (a controller reading every craft) runs 3.4 times slower
  on Pulley than on Cranelift (the persistent-instance row).

  Desktop numbers from two different runs on one shared machine, so an estimate,
  not a measurement of the combination. A phone is slower on both sides; the S24
  half of the networking measurements is still open, and a Pulley phone (iOS) is the
  case to measure first.
- **What a module costs a network race, measured** (2026-12-17; Pulse, circuit 01, 8 craft, 2
  people, weapons on; release build, x86-64 desktop under the gate lock but at load 25, so the p99
  carries other work; best of three runs;
  `module_race_ground_truth::cost_of_a_tick_and_of_a_thirty_tick_rollback`). A rollback is the state
  put back and 30 ticks run.

  | The race runs | Tick p50 | Tick p99 | Rollback of 30, p50 | p99 |
  | --- | --- | --- | --- | --- |
  | no module (a LAN race before, an online race today) | 0.034 ms | 0.060 ms | 0.99 ms | 1.64 ms |
  | Slipstream (3,064 fuel) | 0.043 ms | 0.084 ms | 1.30 ms | 2.49 ms |
  | Gusts (1,124 fuel) | 0.047 ms | 0.094 ms | 1.38 ms | 2.62 ms |
  | four modules (23,638 fuel) | 0.075 ms | 0.136 ms | 2.23 ms | 3.46 ms |
  | one that loops through 143,006 fuel | 0.046 ms | 0.098 ms | 1.38 ms | 2.38 ms |

  About 0.01 ms a module a tick, most of it the new instance and not the guest's own work. The worst
  rollback with four modules is a seventh of a 16.7 ms frame at the median and a fifth at the p99.

## Dependency rules

- **The host is its own crate**, proposed `oag-modhost`: the wasmtime engine and
  its configuration, the I/O buffer ABI, fuel, the fault path, the module checks at
  load. It knows no game and no title, and depends on wasmtime and `oag-core` (for
  `Rng`). It does no float arithmetic of its own beyond range checks, and it joins
  `check-transcendentals`' scanned crates (`scripts/check-transcendentals.py`,
  `SCANNED_CRATES`), which today do not include `oag-raceplay`.
- **The simulation call (and its event buffer and command sinks) is in
  `oag-raceplay`'s simulation half**, where `Race::tick` lives. No `GAMEPLAY_CRATES` member
  (`scripts/check-dependency-rules.py`) depends on the host: `oag-physics`,
  `oag-race`, `oag-weapons` and `oag-ai` see only plain data (`Environment` fields,
  rules), which keeps their determinism scan and their wasm32
  test run (`just test-wasm`) meaningful.
- **The HUD host is render side**: the `hud` world runs in `oag-game`'s HUD overlay,
  through the same crate (phase 1).
- **`oag-server` links neither the host nor a renderer** (rule 6): no online race runs a
  module (ADR-0121). `oag-net`'s `extensions` feature builds it in for the tests and for the day
  that changes; the host depends on nothing that draws.
- **Behind a cargo feature** (the README's `extensions`). wasmtime with Cranelift
  adds about 11.3 MB to a binary ([Measurements](#measurements)).

## Web and iOS

- **Web: the browser's own `WebAssembly`** (2026-10-29). The game itself
  is a wasm32 module in the browser (`docs/tools/web.md`); it hands each guest to the
  browser's engine through `js-sys`, compiled asynchronously at race load, never per
  tick. The browser has neither NaN canonicalisation nor fuel, so both, and the call
  depth limit, move into the load-time rewrite of the module (above); the same
  rewritten bytes then run on every host. The component model does not run natively
  in a browser, which is one reason the ABI is core WebAssembly with an I/O buffer.
  Proving the browser matches is the README's open question 1.
  - **Rejected: wasmtime built for `wasm32`** with Pulley as its only backend, the
    guest interpreted inside our own module. It would give one host and wasmtime's
    NaN canonicalisation and fuel for free, but it interprets wasm inside wasm (far
    slower than the browser's compiler) and adds wasmtime to the web binary; whether
    wasmtime even builds for that target was never checked. Reopened only if a
    serious reason shows up, such as the load-time rewrite proving unable to match.
- **iOS.** No executable memory, so no Cranelift-to-native. Two options:
  - **Cranelift compiling to Pulley bytecode on the device** (no native code is
    generated, which is what the Pulley runs did on x86): one code path,
    +11.4 MB.
  - **Runtime and Pulley only, +0.8 MB**, with modules precompiled to `.cwasm`
    elsewhere. A `.cwasm` is tied to the exact wasmtime version and configuration,
    so mods would ship per build; brittle.

  Recommended: the first. Pulley costs 3.4 times Cranelift per call (measured).

  **Not checked on iOS.** `cargo check --target aarch64-apple-ios` of wasmtime 50
  (Pulley only, and with Cranelift) stops in a build script that needs Apple's
  `xcrun` (`cc-rs`: `failed to find tool "xcrun"`), the same macOS-only toolchain
  `just ios-app` needs. So whether the crates build for iOS, and whether
  `Config::signals_based_traps` must be off there (it registers signal handlers by
  default; wasmtime's own doc names it for environments that cannot), is owed to a
  macOS machine.

## The conformance test

The claim that three engines agree is only as good as a test that runs one module on
all three and compares. Proposed, as in the 2026-10-12 plan: a `#[test]` running the
same guest and input trace on Cranelift and Pulley, plus a headless-browser run
(`wasm-bindgen-test`), comparing the state hash at every tick, with **a NaN battery
and a fuel-exhaustion case in it** (the two measured here), and the native Rust law as an
oracle where one exists (Pilot Assist on Pulse and Pure). It must also run on an
AArch64 machine, where the default NaN differs.

## Measurements

**What it is.** A toy one-dimensional race (`f32` only, 36,000 ticks = ten minutes
at 60 Hz, throttle from `oag_core::Rng` seed 42) hashed with `oag_core::StateHasher`,
driving a 1,654-byte Rust guest ("+5 % top speed per speed pad crossed, capped at
+50 %", core WebAssembly only, a 64-byte host-owned blob). Engine: wasmtime
**50.0.0** (cranelift-codegen 0.137.0, pulley-interpreter 50.0.0), licence
**Apache-2.0 WITH LLVM-exception** (read from the crate's own `Cargo.toml`), with
fuel on, NaN canonicalisation on, SIMD and relaxed SIMD off, no `threads`, no WASI.

**Results** (2026-10-29, x86-64 Linux, rustc 1.99.0, load average about 2):

| Check | Result |
| --- | --- |
| Cranelift twice and Pulley twice, four separate processes | **All output identical**: race hash `9c9a152ab63dfbcf`, 354 pads, fuel 6,059,436 |
| Native oracle: the same law in host Rust | **Same hash** as the guest (`8749c44ffaca9fe8`, fuel left out of both) |
| Rollback at tick 2,500 of 6,000, stateless guest | Equal, whatever the instance lifetime |
| Rollback, guest with state in its own memory | **Diverges** with a persistent instance; equal per call and per tick |
| Out of fuel | Same trap iteration on both engines (47 / 475) |
| Starved race (1 unit a call) | Faults at the first call, race runs on; same hash on both |
| NaN battery, canonicalisation on | Every arithmetic NaN `7fc00000` (`f64`: `7ff80000`) on both |
| NaN battery, canonicalisation off | `ffc00000` and payload `7fe00001` on this x86 host, on both engines |

**Per call and per tick** (release; wall clock, not anything simulated):

| | Cranelift | Pulley |
| --- | --- | --- |
| Persistent instance, one call | 0.36 us | 1.2 us |
| Fresh instance, one call | 9.5 us | 9.8 us |
| Fresh pooled instance, one call | 4.2 us | 5.2 us |
| **Pooled instance per tick, 20 calls** | **11.4 us** | **27.3 us** |
| Compile the 1.6 KB guest | 1.6 to 2.1 ms | 1.5 to 1.9 ms |

**Binary size** (a trivial program, release, stripped): 336,704 bytes without
wasmtime; +0.8 MB with the runtime and Pulley only; **+11.3 MB with Cranelift**;
+11.4 MB with both.

**What it does not show.**

- **Cross-architecture agreement.** One x86 CPU ran all four. With
  canonicalisation off, Pulley still matched Cranelift here because its interpreter
  uses the host CPU's float instructions: that agreement says nothing about an
  AArch64 machine. Owed: the same run on AArch64 (the Android target), and a
  browser run.
- **The browser.** Not run; it needs the load-time rewrite above for NaNs and fuel.
- **The stack-depth case** (no recursive guest was run).
- **Real hook sites.** A toy tick, not `Race::tick`; the costs are of the guest call
  mechanism, not of copying a full observation.
