# What the sandbox stops, and what it does not

A LAN host can send a joiner a mod with a simulation module, and the joiner runs it
([ADR-0121](../adr/0121-a-network-race-runs-its-mods-code-and-online-play-leaves-it-out.md)). This
page takes that module as written by somebody who means harm. Online races run none; whether they
ever do is decided on what stands here.

Read from the source of the versions in `Cargo.lock`: **wasmtime 51.0.1, Cranelift 0.138.1**
(2026-12-17). Read it again when either moves.

## What a guest can reach

Two functions, `oag.rng_next` and `oag.log`, and its own memory. No WASI, no file, no socket, no
thread, no clock. An import of any other name fails the load by that name.
`hostile::a_guest_can_call_two_functions_and_no_others` lists what the linker holds, so a third
function fails a test until somebody writes down why it is safe.

**Nothing a guest can call lets it time itself.** Shared memory, the usual home-made clock, does
not compile (wasmtime's `threads` feature is not built). What it does have is an effect on the race
that another machine can see, so timing by a partner outside is possible in principle and is not
closed here.

## How long it can hold the machine

| What | Limit | How |
| --- | --- | --- |
| Module size | 1 MiB (chosen; the largest this project ships is 12 KB) | `MAX_MODULE_BYTES`, tested before the engine is built |
| Work a tick | 200,000 fuel | `Store::set_fuel`. Loops, calls **and** the length of `memory.fill`, `memory.copy` and `table.fill` are charged (one a byte, `VariableOperatorCost::new` in `wasmtime-environ`'s `tunables.rs`), also where no loop is in sight (`pre_translate_bulk_op`) |
| `oag.log` | 1 line's worth of bytes copied a call | a call costs the same fuel whatever length it names, so the host caps what it copies |
| Memory | the manifest's `memory_pages`, at most 16 MiB | `StoreLimits` |
| Recursion | 512 KiB of native stack (`Config::max_wasm_stack`'s default) | a trap, not an abort, while the thread has that much left. The least a race runs on is the 2 MiB of a LAN host's thread; the window's thread has 8 MiB (Windows by `/STACK` in `crates/game/build.rs`) and the load's 16. `module_race_ground_truth` overflows it inside a race's tick on a 2 MiB thread, debug build |

`hostile::no_single_call_holds_the_machine` runs each of these over a full 16 MiB memory: every one
ends out of fuel.

A bulk operation checks the fuel itself, so it needs no loop around it to be stopped: 500 fills of
16 MiB in a row end at the first.

### Compiling

Wasmtime has no fuel for its compiler. The size limit is what bounds it. The largest modules of
four shapes, release build, on a machine at load 47 to 73, so these are upper readings:

| 1 MiB of | Time |
| --- | --- |
| the smallest possible functions | 14 to 20 s |
| one function of arithmetic | 4 to 13 s |
| one function of branches | 0.8 to 2.5 s |
| one function of loads and stores | 0.1 to 0.25 s |

It runs on the `race-load` thread (a LAN host's on its own), so the window keeps drawing. A
shipped module takes about 5 ms. A limit on the number of functions would cut the worst row and is
not built: the cost is a long loading screen for somebody who joined a stranger's game.

## Spectre

Wasmtime's bounds checks are of two kinds and both are covered in the configuration we run
(`build_engine`, `crates/modhost/src/lib.rs`): the pooling allocator, signals on.

| Attack | State | Source |
| --- | --- | --- |
| **Bounds check bypass on memory** (variant 1) | **Mitigated.** A slot in the pool reserves `memory_reservation` (4 GiB on 64-bit) and a 32 MiB guard, whatever `max_memory_size` says, so a 32-bit index has no check to mispredict: a wrong address lands in the slot's own reserved pages. Where an offset is too large for that, the check's result selects the address (`select_spectre_guard`: `cmov` on x86-64, `csel` on AArch64), so a mispredicted path reads address 0 | `SlabConstraints::new` in `memory_pool.rs`; `bounds_checks.rs`; `enable_heap_access_spectre_mitigation`, on by default |
| **Bounds check bypass on tables and `call_indirect`** | **Mitigated**, the same select | `func_environ.rs`; `enable_table_access_spectre_mitigation`, on by default |
| **Bounds check bypass on `br_table`** | **Mitigated**, the index is selected before the jump | Cranelift's lowering of both processors |
| **The select itself predicted** (some AArch64 cores) | **Not mitigated.** Cranelift can add a `csdb` barrier (`use_csdb`); it is off by default and wasmtime does not turn it on | `arm64.rs` in `cranelift-codegen-meta` |
| **Branch target injection** (variant 2), **return stack** (ret2spec) | **Not mitigated by wasmtime**: no retpolines in generated code. What the processor and the operating system do between processes does not separate a guest from the game, which share one | no setting exists |
| **Another process or the kernel as the victim** | The operating system's job | - |
| **Data left in a pool slot** by the guest before | **Not reachable.** A slot is reset before its next use (`MemoryImageSlot::clear_and_remain_ready`), and one whose pages the system did not give back is not handed out | `cow.rs`, `memory_pool.rs` |

**Keep signals on.** `Config::signals_based_traps(false)` reads like the careful choice and turns
both Spectre settings off (`config.rs`: "when signals-based traps are disabled then spectre"
mitigations must be too). Memory protection keys, also in wasmtime, let the pool pack slots closer;
they are no mitigation and we do not use them.

**What this leaves.** A guest that mistrains an indirect branch could, in theory, read the game's
own memory speculatively. To learn what it read it needs a timer, and it has none; to send it
anywhere it has the race's state. That is the argument for LAN, where the host is somebody in the
room. It is not proof, and it is why online play is off.

**Nothing was changed in the configuration.** There was no setting left that closes a gap at a
price: `use_csdb` is a Cranelift flag for AArch64 only, and was not measured because no AArch64
machine was at hand. Set `Config::cranelift_flag_enable("use_csdb")` there and run
`cost_of_a_tick_and_of_a_thirty_tick_rollback` for the number.

## What a received mod brings beside its module

Not in the module's sandbox, and older than it
([ADR-0118](../adr/0118-a-lan-host-sends-its-race-mods.md)): shaders, pictures, sounds and icons.
WGSL is validated by `naga` and cannot read outside its bindings, but a valid shader can loop long
enough for the driver to reset the GPU. A small PNG can ask for a large picture
(`oag_raceplay`'s `decode_png` sets no limit of its own). Both lose the joiner their race, not their machine.

## Checked by hand

`oag-modhost`'s tests pass on the Pulley interpreter too (`cargo nextest run -p oag-modhost
--features pulley`, 43 tests, 2026-12-17): the same bytes, fuel and commands as native x86-64 code.
No gate builds that feature. **AArch64 was not run**: NaN canonicalisation is on and the fuel is
counted before either backend sees the code, so agreement is expected and unproven.
