//! The WebAssembly extension host: one simulation module, called once per race tick.
//!
//! What it is for and what it refuses: `docs/architecture/wasm-extensions/README.md`
//! (sections 2.1 and 4), the engine side in `hooks.md` and `determinism-and-state.md`
//! beside it. This crate knows no game and no title. It compiles a module, checks it,
//! and runs its `tick` export on a fresh pooled instance under a fuel budget, with the
//! observation and the reply crossing in one I/O buffer, laid out by `oag_ext_abi`.
//!
//! - **Lazy**: no wasmtime [`Engine`] exists until the first [`Module::compile`];
//!   [`engines_created`] counts them so a test can prove a vanilla race built none.
//! - **State is the caller's**: the module's blob is passed in and handed back; the
//!   guest's own memory never survives a tick (a fresh instance per call).
//! - **One answer for every failure**: a trap (fuel, `unreachable`, out of bounds) or a
//!   reply outside its bounds is a [`Fault`]; the caller turns the module off at that
//!   tick and the race continues without it. Nothing is clamped.
//!
//! Wall time is not measured here (`docs/architecture/determinism.md`): the caller
//! times the call if it wants to show it.

// The web build runs modules on the browser's own engine and iOS needs Pulley without a
// JIT, neither built yet (README, section 5). `oag-game` builds both with
// `--no-default-features`. On desktop the `pulley` feature swaps native Cranelift code
// for the interpreter, for measuring.
#[cfg(any(target_arch = "wasm32", target_os = "ios"))]
compile_error!(
    "oag-modhost runs modules on wasmtime's Cranelift, which the web and iOS builds cannot use; build oag-game with --no-default-features there"
);

use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use wasmtime::{
    Config, Engine, ExternType, InstancePre, Linker, Memory, Store, StoreLimits,
    StoreLimitsBuilder, Trap,
};

use oag_core::Rng;
use oag_ext_abi::track::TRACK_LEN;
use oag_ext_abi::{
    ABI, ABI_WORD, Command, Craft, Event, IO_LEN, MAX_MEMORY_PAGES, MAX_STATE_BYTES, REVISION,
    RaceInfo,
};

mod reply;

/// Fuel for one tick's call, instantiation included. Chosen: Wall Penalty uses a few
/// thousand units on a full grid; fuel is checked at function entries and loop
/// headers, so this bounds loops and calls, not straight-line length
/// (`determinism-and-state.md`, "Fuel, not time").
pub const FUEL_PER_TICK: u64 = 200_000;

/// The largest module compiled: a LAN host can send one, and what a compile takes grows with
/// it (`sandbox.md`, "Compiling"). Chosen: the largest module this project ships is 12 KB.
pub const MAX_MODULE_BYTES: usize = 1 << 20;

/// How many instances may be live at once across the process. One per running module
/// call; a race has at most a handful. Chosen.
const POOL_INSTANCES: u32 = 64;

const PAGE: usize = 64 * 1024;

static ENGINE: OnceLock<Engine> = OnceLock::new();
static ENGINES_CREATED: AtomicUsize = AtomicUsize::new(0);

/// How many wasmtime engines this process has built: 0 until a module is compiled,
/// 1 after. For the proof that a race with no module builds no engine (README 4.5).
#[must_use]
pub fn engines_created() -> usize {
    ENGINES_CREATED.load(Ordering::SeqCst)
}

/// The one engine, built on first use with every setting the README's table 4.1 pins.
fn engine() -> Result<&'static Engine, LoadError> {
    if let Some(engine) = ENGINE.get() {
        return Ok(engine);
    }
    let built = build_engine(cfg!(feature = "pulley"))?;
    let engine = ENGINE.get_or_init(|| {
        ENGINES_CREATED.fetch_add(1, Ordering::SeqCst);
        built
    });
    Ok(engine)
}

/// What runs the process's modules: `"Pulley"` (wasmtime's interpreter, the `pulley`
/// feature) or `"Cranelift"` (native code); `None` until the first module is compiled.
#[must_use]
pub fn engine_name() -> Option<&'static str> {
    ENGINE.get().map(|engine| {
        if engine.is_pulley() {
            "Pulley"
        } else {
            "Cranelift"
        }
    })
}

/// An engine with the pinned settings; `pulley` compiles to the interpreter's bytecode
/// (`pulley64`) instead of the host's native code.
fn build_engine(pulley: bool) -> Result<Engine, LoadError> {
    let mut pool = wasmtime::PoolingAllocationConfig::default();
    pool.total_memories(POOL_INSTANCES)
        .total_tables(POOL_INSTANCES)
        .total_core_instances(POOL_INSTANCES)
        .max_memories_per_module(1)
        .max_tables_per_module(1)
        .max_memory_size(MAX_MEMORY_PAGES as usize * PAGE);
    let mut config = Config::new();
    config
        .allocation_strategy(wasmtime::InstanceAllocationStrategy::Pooling(pool))
        .consume_fuel(true)
        .cranelift_nan_canonicalization(true)
        .wasm_simd(false)
        .wasm_relaxed_simd(false)
        .wasm_multi_memory(false)
        .wasm_memory64(false);
    #[cfg(feature = "pulley")]
    if pulley {
        config
            .target("pulley64")
            .map_err(|e| LoadError::Engine(e.to_string()))?;
    }
    #[cfg(not(feature = "pulley"))]
    let _ = pulley;
    // No `threads` cargo feature: a module declaring shared memory does not compile.
    Engine::new(&config).map_err(|e| LoadError::Engine(e.to_string()))
}

/// Why a module was left out of a race. Each says what to fix.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LoadError {
    /// wasmtime refused the configuration.
    Engine(String),
    /// More bytes than [`MAX_MODULE_BYTES`].
    TooLarge(usize),
    /// Not a valid module under the deterministic subset (SIMD, threads, ...).
    Compile(String),
    /// An import outside the `oag` namespace, or one the host does not provide.
    Import(String),
    /// A required export is missing or has the wrong type.
    Export(String),
    /// `oag_abi` returned another major or layout revision; `revision` is `None` for
    /// a module built before revisions existed.
    Abi {
        /// The major the module was built for.
        major: u32,
        /// The layout revision it was built for.
        revision: Option<u32>,
    },
    /// The module's `oag_state_len` export disagrees with the `state_bytes` its manifest declares.
    State {
        /// What the module exports.
        module: u32,
        /// What the manifest declares.
        manifest: u32,
    },
    /// The declared limits are out of range.
    Limits(String),
    /// Instantiating or the first call trapped.
    Start(String),
}

impl std::fmt::Display for LoadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Engine(e) => write!(f, "the wasm engine: {e}"),
            Self::TooLarge(bytes) => {
                write!(f, "is {bytes} bytes, over the limit of {MAX_MODULE_BYTES}")
            }
            Self::Compile(e) => write!(f, "does not compile: {e}"),
            Self::Import(e) => write!(f, "imports {e}; only the `oag` namespace exists"),
            Self::Export(e) => write!(f, "export {e}"),
            Self::Abi {
                major,
                revision: Some(revision),
            } => write!(
                f,
                "built for ABI {major} rev {revision}, this host is ABI {ABI} rev {REVISION}"
            ),
            Self::Abi {
                major,
                revision: None,
            } => write!(
                f,
                "built for ABI {major} without a layout revision, this host is ABI {ABI} rev {REVISION}"
            ),
            Self::State { module, manifest } => write!(
                f,
                "the module's state is {module} bytes, its manifest declares state_bytes = {manifest}"
            ),
            Self::Limits(e) => write!(f, "{e}"),
            Self::Start(e) => write!(f, "traps on start: {e}"),
        }
    }
}

impl std::error::Error for LoadError {}

/// What a module declares about itself (`[extension]` in `oag-mod.toml`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// The guest's maximum linear memory, 64 KiB pages, at most [`MAX_MEMORY_PAGES`].
    pub memory_pages: u32,
    /// The state blob's length, at most [`MAX_STATE_BYTES`]. 0 takes the length the module
    /// exports as `oag_state_len` (a module that exports none has no state); another number
    /// must equal it.
    pub state_bytes: u32,
    /// Fuel per tick.
    pub fuel: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            memory_pages: 16,
            state_bytes: 64,
            fuel: FUEL_PER_TICK,
        }
    }
}

struct HostData {
    limits: StoreLimits,
    /// The module's stream for this call, taken out of the caller's slot: `None` where a
    /// draw has no stream to take from (the race check).
    rng: Option<Rng>,
    /// The lines the guest wrote this call, and how many it wrote past the caps or with an
    /// unreadable range, level or text. Filled whatever the caller does with them.
    log: Log,
}

/// The host functions of the `oag` namespace, each an import a guest may declare, with its
/// `i32` parameter count and whether it returns an `i32`. Any import outside this table, or
/// with another signature, is refused at load by name.
const IMPORTS: &[(&str, usize, bool)] = &[(RNG_NEXT, 0, true), (LOG, 3, false)];

/// `oag.rng_next`: `() -> i32`, the next `u32` of the module's own stream.
pub const RNG_NEXT: &str = "rng_next";

/// `oag.log`: `(level, ptr, len)`, no result, so a guest cannot tell whether its line went
/// anywhere. Levels are the `log` crate's: 1 error, 2 warn, 3 info, 4 debug, 5 trace.
pub const LOG: &str = "log";

/// Lines one call may write; the rest are counted, not kept.
pub const MAX_LOG_LINES: usize = 8;

/// Bytes of one line kept; a longer one is cut at a character boundary.
pub const MAX_LOG_BYTES: usize = 256;

/// One line a guest wrote through `oag.log`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogLine {
    /// 1 error, 2 warn, 3 info, 4 debug, 5 trace.
    pub level: u8,
    /// The text, at most [`MAX_LOG_BYTES`] long.
    pub text: String,
}

/// What a call's `oag.log` calls produced: an output, never simulation state.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Log {
    /// The kept lines, in call order.
    pub lines: Vec<LogLine>,
    /// Calls that kept nothing: past [`MAX_LOG_LINES`], a bad level, a range outside memory
    /// or text that is not UTF-8.
    pub dropped: u32,
}

impl Log {
    /// Whether every line it keeps is taken.
    fn is_full(&self) -> bool {
        self.lines.len() >= MAX_LOG_LINES
    }

    fn drop_line(&mut self) {
        self.dropped = self.dropped.saturating_add(1);
    }

    /// Keeps `text`, at most [`MAX_LOG_BYTES`] of a line that was longer when `cut`.
    fn write(&mut self, level: i32, text: Option<&[u8]>, cut: bool) {
        let kept = u8::try_from(level)
            .ok()
            .filter(|level| (1..=5).contains(level))
            .zip(text.and_then(|bytes| readable(bytes, cut)));
        match kept {
            Some((level, text)) if !self.is_full() => self.lines.push(LogLine {
                level,
                text: text.to_string(),
            }),
            _ => self.drop_line(),
        }
    }
}

/// `bytes` as text, `None` when they are not UTF-8. Of a line that was `cut`, a character the
/// cut went through is left off.
fn readable(bytes: &[u8], cut: bool) -> Option<&str> {
    match std::str::from_utf8(bytes) {
        Ok(text) => Some(text),
        Err(e) if cut && e.error_len().is_none() => {
            std::str::from_utf8(&bytes[..e.valid_up_to()]).ok()
        }
        Err(_) => None,
    }
}

/// The namespace every import lives in.
const NAMESPACE: &str = "oag";

/// A compiled, checked module, ready to run a tick. Cheap to clone.
#[derive(Clone)]
pub struct Module {
    pre: InstancePre<HostData>,
    limits: Limits,
    /// The module exports `oag_wants_race`.
    checks_race: bool,
    /// The module imports `oag.rng_next`.
    draws: bool,
}

impl std::fmt::Debug for Module {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Module")
            .field("limits", &self.limits)
            .finish_non_exhaustive()
    }
}

/// Why a tick's call failed. The module is off from this tick on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fault {
    /// The fuel budget ran out.
    OutOfFuel,
    /// Any other trap: `unreachable`, out-of-bounds memory, stack overflow, a grow limit.
    Trap(String),
    /// The reply broke a rule: a bad command, a NaN, an out-of-range factor, too many.
    Reply(String),
}

impl std::fmt::Display for Fault {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::OutOfFuel => write!(f, "out of fuel"),
            Self::Trap(e) => write!(f, "trapped: {e}"),
            Self::Reply(e) => write!(f, "refused reply: {e}"),
        }
    }
}

/// One tick's call, as the caller hands it in.
#[derive(Debug, Clone, Copy)]
pub struct Observation<'a> {
    /// The world tick.
    pub tick: u64,
    /// One bit per grid slot that holds a craft.
    pub active: u32,
    /// What happened since the last call, in engine order.
    pub events: &'a [Event],
    /// Each grid slot, in slot order.
    pub crafts: &'a [Craft],
    /// The course's length and each slot's progress and place.
    pub course: oag_ext_abi::Course<'a>,
    /// The track region (`oag_ext_abi::track`), as many bytes of it as were used: the
    /// same every tick of a race. Written only to a guest exporting `oag_track`.
    pub track: &'a [u8],
    /// The track's speed pads: the bound of a race-wide `scale-pad`'s pad.
    pub speed_pads: usize,
    /// The track's routes: the bound of a `prefer-route`'s route.
    pub routes: usize,
}

/// What a call cost, for the dev overlay. An output, never simulation state.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Cost {
    /// Fuel used by this call, instantiation included.
    pub fuel_used: u64,
    /// The budget it ran under.
    pub fuel_budget: u64,
    /// The guest's linear memory in bytes when the call ended, growth included. 0 when the
    /// instance never came up. Reporting only: the cap is [`Limits::memory_pages`].
    pub memory_bytes: u64,
}

/// What a call leaves on the instance, read before the pooled instance is dropped.
#[derive(Default)]
struct Left {
    rng: Option<Rng>,
    fuel: Option<u64>,
    memory_bytes: u64,
    log: Log,
}

/// Refuses an export that is not `() -> i32`, the shape of every function the ABI names,
/// so a wrong signature is a load refusal by name and never a mid-race fault.
fn returns_a_word(name: &str, func: &wasmtime::FuncType) -> Result<(), LoadError> {
    let word = func.params().len() == 0
        && func.results().len() == 1
        && matches!(func.results().next(), Some(wasmtime::ValType::I32));
    if word {
        Ok(())
    } else {
        Err(LoadError::Export(format!(
            "`{name}` must be `() -> i32`, it has another signature"
        )))
    }
}

/// The functions a guest can call, all of them: those of [`IMPORTS`]. None tells the time,
/// starts a thread or reaches a file, so a guest has nothing to time itself or the host with.
fn host_functions(engine: &Engine) -> Result<Linker<HostData>, LoadError> {
    let mut linker: Linker<HostData> = Linker::new(engine);
    linker
        .func_wrap(
            NAMESPACE,
            RNG_NEXT,
            |mut caller: wasmtime::Caller<'_, HostData>| match caller.data_mut().rng.as_mut() {
                Some(rng) => Ok(rng.next_u32() as i32),
                None => Err(wasmtime::Error::msg(
                    "`oag.rng_next` has no stream in this call",
                )),
            },
        )
        .map_err(|e| LoadError::Start(format!("{e:#}")))?;
    linker
        .func_wrap(
            NAMESPACE,
            LOG,
            |mut caller: wasmtime::Caller<'_, HostData>, level: i32, ptr: i32, len: i32| {
                if caller.data().log.is_full() {
                    return caller.data_mut().log.drop_line();
                }
                let range = (ptr as u32 as usize).checked_add(len as u32 as usize);
                // No more than a line keeps is copied: a call costs the guest the same fuel
                // whatever length it names.
                let bytes = caller
                    .get_export("memory")
                    .and_then(wasmtime::Extern::into_memory)
                    .zip(range)
                    .and_then(|(memory, end)| {
                        let line = memory.data(&caller).get(ptr as u32 as usize..end)?;
                        Some(line[..line.len().min(MAX_LOG_BYTES)].to_vec())
                    });
                let cut = len as u32 as usize > MAX_LOG_BYTES;
                caller.data_mut().log.write(level, bytes.as_deref(), cut);
            },
        )
        .map_err(|e| LoadError::Start(format!("{e:#}")))?;
    Ok(linker)
}

impl Module {
    /// Compiles and checks `wasm`. Builds the process's engine on the first call.
    ///
    /// # Errors
    ///
    /// Anything in [`LoadError`].
    pub fn compile(wasm: &[u8], limits: Limits) -> Result<Self, LoadError> {
        // Before the engine sees a byte: what a compile costs grows with the module.
        if wasm.len() > MAX_MODULE_BYTES {
            return Err(LoadError::TooLarge(wasm.len()));
        }
        if limits.memory_pages == 0 || limits.memory_pages > MAX_MEMORY_PAGES {
            return Err(LoadError::Limits(format!(
                "memory_pages {} is not in 1..={MAX_MEMORY_PAGES}",
                limits.memory_pages
            )));
        }
        if limits.state_bytes as usize > MAX_STATE_BYTES {
            return Err(LoadError::Limits(format!(
                "state_bytes {} is over {MAX_STATE_BYTES}",
                limits.state_bytes
            )));
        }
        Self::compile_on(engine()?, wasm, limits)
    }

    fn compile_on(engine: &Engine, wasm: &[u8], limits: Limits) -> Result<Self, LoadError> {
        let module = wasmtime::Module::new(engine, wasm)
            .map_err(|e| LoadError::Compile(format!("{e:#}")))?;
        let mut draws = false;
        for import in module.imports() {
            let entry = IMPORTS
                .iter()
                .find(|(name, ..)| import.module() == NAMESPACE && *name == import.name());
            let signature = match (import.ty(), entry) {
                (ExternType::Func(func), Some(&(_, params, returns))) => {
                    func.params().len() == params
                        && func.params().all(|p| matches!(p, wasmtime::ValType::I32))
                        && func.results().len() == usize::from(returns)
                        && func.results().all(|r| matches!(r, wasmtime::ValType::I32))
                }
                _ => false,
            };
            if entry.is_none() {
                return Err(LoadError::Import(format!(
                    "`{}.{}`",
                    import.module(),
                    import.name()
                )));
            }
            if !signature {
                return Err(LoadError::Import(format!(
                    "`{}.{}` has another signature than the host's",
                    import.module(),
                    import.name()
                )));
            }
            draws |= import.name() == RNG_NEXT;
        }
        for (name, want_func) in [
            ("memory", false),
            ("oag_abi", true),
            ("oag_io", true),
            ("tick", true),
        ] {
            match (module.get_export(name), want_func) {
                (Some(ExternType::Memory(_)), false) => {}
                (Some(ExternType::Func(func)), true) => returns_a_word(name, &func)?,
                (Some(_), _) => {
                    return Err(LoadError::Export(format!("`{name}` has the wrong kind")));
                }
                (None, _) => return Err(LoadError::Export(format!("`{name}` is missing"))),
            }
        }
        let linker = host_functions(engine)?;
        let pre = linker
            .instantiate_pre(&module)
            .map_err(|e| LoadError::Start(format!("{e:#}")))?;
        // Optional: a module that picks its races exports the question's answer.
        let checks_race = match module.get_export("oag_wants_race") {
            None => false,
            Some(ExternType::Func(func)) => {
                returns_a_word("oag_wants_race", &func)?;
                true
            }
            Some(_) => {
                return Err(LoadError::Export(
                    "`oag_wants_race` has the wrong kind".to_string(),
                ));
            }
        };
        let mut loaded = Self {
            pre,
            limits,
            checks_race,
            draws,
        };
        // A first instance at load, so a module that cannot start (too much memory, a
        // trapping start function, the wrong ABI) is refused here and never mid-race.
        let (mut store, instance) = loaded
            .instantiate(None)
            .map_err(|e| LoadError::Start(format!("{e:#}")))?;
        let word = instance
            .get_typed_func::<(), u32>(&mut store, "oag_abi")
            .and_then(|f| f.call(&mut store, ()))
            .map_err(|e| LoadError::Export(format!("`oag_abi`: {e:#}")))?;
        if word != ABI_WORD {
            let (major, revision) = oag_ext_abi::split_abi_word(word);
            return Err(LoadError::Abi { major, revision });
        }
        // Optional: a module that reads the track region exports its buffer.
        match module.get_export("oag_track") {
            None => {}
            Some(ExternType::Func(func)) => returns_a_word("oag_track", &func)?,
            Some(_) => {
                return Err(LoadError::Export(
                    "`oag_track` has the wrong kind".to_string(),
                ));
            }
        }
        // Optional: a module that says how long its state is must agree with its manifest,
        // and a manifest that declares none (0) takes the module's.
        if let Some(export) = module.get_export("oag_state_len") {
            let ExternType::Func(func) = export else {
                return Err(LoadError::Export(
                    "`oag_state_len` has the wrong kind".to_string(),
                ));
            };
            returns_a_word("oag_state_len", &func)?;
            let len = instance
                .get_typed_func::<(), u32>(&mut store, "oag_state_len")
                .and_then(|f| f.call(&mut store, ()))
                .map_err(|e| LoadError::Export(format!("`oag_state_len`: {e:#}")))?;
            if limits.state_bytes == 0 {
                if len as usize > MAX_STATE_BYTES {
                    return Err(LoadError::Limits(format!(
                        "the module's state is {len} bytes, over {MAX_STATE_BYTES}"
                    )));
                }
                loaded.limits.state_bytes = len;
            } else if len != limits.state_bytes {
                return Err(LoadError::State {
                    module: len,
                    manifest: limits.state_bytes,
                });
            }
        }
        Ok(loaded)
    }

    /// The limits it was compiled with.
    #[must_use]
    pub fn limits(&self) -> Limits {
        self.limits
    }

    /// Whether the module imports `oag.rng_next`: only then is it handed a stream.
    #[must_use]
    pub fn draws(&self) -> bool {
        self.draws
    }

    fn instantiate(
        &self,
        rng: Option<Rng>,
    ) -> wasmtime::Result<(Store<HostData>, wasmtime::Instance)> {
        let limits = StoreLimitsBuilder::new()
            .memory_size(self.limits.memory_pages as usize * PAGE)
            .instances(1)
            .memories(1)
            .tables(1)
            .build();
        let mut store = Store::new(
            self.pre.module().engine(),
            HostData {
                limits,
                rng,
                log: Log::default(),
            },
        );
        store.limiter(|data| &mut data.limits);
        store.set_fuel(self.limits.fuel)?;
        let instance = self.pre.instantiate(&mut store)?;
        Ok((store, instance))
    }

    /// Asks the module whether it runs in `race`, once, before the race is built: a fresh
    /// instance, the description at the start of the buffer, `oag_wants_race` called under
    /// the module's own fuel budget (a load cost, never a tick's). A module that exports no
    /// `oag_wants_race` runs in every race.
    ///
    /// # Errors
    ///
    /// A [`Fault`] when the call traps, runs out of fuel or answers neither
    /// [`oag_ext_abi::RUN`] nor [`oag_ext_abi::SKIP`]; the caller leaves the module out of
    /// the race, since a broken check must not run a module its guest meant to withhold.
    pub fn wants_race(&self, race: &RaceInfo) -> Result<bool, Fault> {
        if !self.checks_race {
            return Ok(true);
        }
        let (mut store, instance) = self.instantiate(None).map_err(trap)?;
        let memory: Memory = instance
            .get_memory(&mut store, "memory")
            .ok_or_else(|| Fault::Trap("no memory".to_string()))?;
        let io = instance
            .get_typed_func::<(), u32>(&mut store, "oag_io")
            .and_then(|f| f.call(&mut store, ()))
            .map_err(trap)? as usize;
        let mut buffer = Box::new([0_u8; IO_LEN]);
        race.write(&mut buffer);
        memory.write(&mut store, io, &buffer[..]).map_err(|e| {
            Fault::Trap(format!("the I/O buffer at {io:#x} is outside memory: {e}"))
        })?;
        let answer = instance
            .get_typed_func::<(), u32>(&mut store, "oag_wants_race")
            .and_then(|f| f.call(&mut store, ()))
            .map_err(trap)?;
        match answer {
            oag_ext_abi::RUN => Ok(true),
            oag_ext_abi::SKIP => Ok(false),
            other => Err(Fault::Reply(format!(
                "oag_wants_race returned {other}, not {} (run) or {} (skip)",
                oag_ext_abi::RUN,
                oag_ext_abi::SKIP
            ))),
        }
    }

    /// Runs one tick on a fresh instance. `state` is the module's blob
    /// ([`Limits::state_bytes`] long): read before the call and, on success, replaced by
    /// the guest's. `rng` is the module's own stream, which the guest's `oag.rng_next`
    /// draws from and which advances only on success. `commands` receives the checked
    /// reply. On a fault none of the three changes.
    ///
    /// # Errors
    ///
    /// A [`Fault`], with what the call cost up to it.
    pub fn tick(
        &self,
        observation: &Observation<'_>,
        state: &mut [u8],
        rng: &mut Rng,
        commands: &mut Vec<Command>,
    ) -> Result<Cost, (Fault, Cost)> {
        self.tick_logged(observation, state, rng, commands, &mut Log::default())
    }

    /// [`Module::tick`], and `log` replaced by what the guest wrote through `oag.log`
    /// (whether the call succeeded or not: a faulting guest's last lines are the useful ones).
    ///
    /// # Errors
    ///
    /// A [`Fault`], with what the call cost up to it.
    pub fn tick_logged(
        &self,
        observation: &Observation<'_>,
        state: &mut [u8],
        rng: &mut Rng,
        commands: &mut Vec<Command>,
        log: &mut Log,
    ) -> Result<Cost, (Fault, Cost)> {
        let mut left = Left::default();
        let result = self.run(observation, state, rng.clone(), &mut left);
        *log = std::mem::take(&mut left.log);
        let cost = Cost {
            fuel_used: self.limits.fuel - left.fuel.unwrap_or(0),
            fuel_budget: self.limits.fuel,
            memory_bytes: left.memory_bytes,
        };
        match result {
            Ok((reply_state, reply)) => {
                state.copy_from_slice(&reply_state[..state.len()]);
                if let Some(drawn) = left.rng.take() {
                    *rng = drawn;
                }
                commands.clear();
                commands.extend(reply);
                Ok(cost)
            }
            Err(fault) => Err((fault, cost)),
        }
    }

    fn run(
        &self,
        observation: &Observation<'_>,
        state: &[u8],
        rng: Rng,
        left: &mut Left,
    ) -> Result<(Vec<u8>, Vec<Command>), Fault> {
        let (mut store, instance) = self.instantiate(Some(rng)).map_err(trap)?;
        let outcome = (|| {
            let memory: Memory = instance
                .get_memory(&mut store, "memory")
                .ok_or_else(|| Fault::Trap("no memory".to_string()))?;
            let io = instance
                .get_typed_func::<(), u32>(&mut store, "oag_io")
                .and_then(|f| f.call(&mut store, ()))
                .map_err(trap)? as usize;
            let mut buffer = Box::new([0_u8; IO_LEN]);
            oag_ext_abi::write_observation(
                &mut buffer,
                observation.tick,
                observation.active,
                observation.events,
                observation.crafts,
                &observation.course,
                state,
            );
            memory.write(&mut store, io, &buffer[..]).map_err(|e| {
                Fault::Trap(format!("the I/O buffer at {io:#x} is outside memory: {e}"))
            })?;
            if !observation.track.is_empty()
                && let Ok(export) = instance.get_typed_func::<(), u32>(&mut store, "oag_track")
            {
                let at = export.call(&mut store, ()).map_err(trap)? as usize;
                // The whole region must fit, not only the bytes written.
                let end = at.saturating_add(TRACK_LEN);
                if end > memory.data_size(&store) {
                    return Err(Fault::Trap(format!(
                        "the track region at {at:#x} is outside memory"
                    )));
                }
                memory
                    .write(&mut store, at, observation.track)
                    .map_err(|e| Fault::Trap(e.to_string()))?;
            }
            let status = instance
                .get_typed_func::<(), u32>(&mut store, "tick")
                .and_then(|f| f.call(&mut store, ()))
                .map_err(trap)?;
            if status != 0 {
                return Err(Fault::Reply(format!("tick returned {status}")));
            }
            memory
                .read(&store, io, &mut buffer[..])
                .map_err(|e| Fault::Trap(e.to_string()))?;
            let commands = reply::read(&buffer, observation)?;
            let at = oag_ext_abi::STATE_AT;
            Ok((buffer[at..at + state.len()].to_vec(), commands))
        })();
        left.fuel = store.get_fuel().ok();
        left.rng = store.data_mut().rng.take();
        left.log = std::mem::take(&mut store.data_mut().log);
        left.memory_bytes = instance
            .get_memory(&mut store, "memory")
            .map_or(0, |memory| memory.data_size(&store) as u64);
        outcome
    }
}

fn trap(error: wasmtime::Error) -> Fault {
    match error.downcast_ref::<Trap>() {
        Some(Trap::OutOfFuel) => Fault::OutOfFuel,
        Some(other) => Fault::Trap(other.to_string()),
        None => Fault::Trap(format!("{error:#}")),
    }
}

#[cfg(test)]
mod tests;
