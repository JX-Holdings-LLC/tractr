//! The WebAssembly side of the host: the guest ABI protocol, and the engine that runs guests.
//!
//! The protocol (writing inputs, calling `fp_prepare` / `fp_init` / `fp_dispatch`, reading the
//! output, and starting instances from a prepared memory image) is written once against
//! [`GuestEngine`] and [`GuestInstance`], a handful of primitives any wasm engine provides.
//! [`WasmiEngine`] implements them with wasmi. A wasmtime backend (JIT or Pulley) could be added
//! behind a feature by implementing the same two traits; nothing else would change.
//!
//! Fuel is the guest's own: `tools/plugin-guest/meter` compiled a counter into the guest (the
//! exported `fp_fuel` global, one unit per executed wasm instruction), so budgets mean the
//! same on every engine. wasmi's built-in fuel is off; it charges a loop's whole body up
//! front, which overcharges QuickJS's interpreter loop by a factor of a few hundred.

use std::fmt;
use wasmi::{
    Caller, CompilationMode, Config, Engine, Extern, Global, Instance, Linker, Memory, Module, Store, StoreLimits,
    StoreLimitsBuilder, TrapCode, TypedFunc, TypedResumableCall, Val,
};

/// The checked-in guest: QuickJS compiled to `wasm32-wasip1` (see `guest/README.md`).
pub const GUEST_WASM: &[u8] = include_bytes!("../guest/farm_plugin_guest.wasm");

/// Fuel for `fp_prepare`, which runs our own code once per host (about 8 million).
const PREPARE_FUEL: u64 = 1 << 32;

/// Bytes per wasm page.
const PAGE: usize = 65_536;

/// Most bytes of a handler's result (its mutations as JSON) the host reads. A longer result is
/// not copied out of the guest at all; it counts as a throw.
pub const MAX_RESULT_BYTES: usize = 1 << 20;

/// Most bytes of an error text (a thrown message, an init failure) the host reads; the rest is
/// cut off with `…`. However large a plugin makes its message, the host keeps at most this.
pub const MAX_ERROR_MESSAGE_BYTES: usize = 1024;

/// Longest request a plugin may hand the host through `api.host` (the guest refuses longer ones
/// itself; the host checks again).
pub const MAX_HOST_REQUEST_BYTES: usize = 64 * 1024;

/// Answers a plugin's host calls (`api.host`, guest ABI 2) during one guest call.
///
/// Host calls are synchronous: the guest's `farm.host_call` import suspends the wasm call
/// (wasmi's resumable calls), the protocol loop asks this for the answer, and the call resumes
/// with it. So the answer can borrow whatever the caller holds (the game state of the step a
/// hook fired at) without the guest's store owning it.
pub(crate) trait HostCalls {
    /// The answer to `request` as JSON text (`{"ok":…}` or `{"error":"…"}`), and the fuel it
    /// costs the plugin.
    fn answer(&mut self, request: &str) -> (String, u64);
}

/// The host-call handler of calls that may not make any (`fp_buffer`, `fp_prepare`, …).
pub(crate) struct NoHostCalls;

impl HostCalls for NoHostCalls {
    fn answer(&mut self, _request: &str) -> (String, u64) {
        (r#"{"error":"host calls are not available here"}"#.to_owned(), 0)
    }
}

/// Guest status codes (`STATUS_*` in `crates/farm-plugin-guest/src/lib.rs`).
pub(crate) mod status {
    pub const OK: i32 = 0;
    pub const NO_HANDLER: i32 = 1;
    pub const THREW: i32 = 2;
    pub const NOT_SERIALIZABLE: i32 = 3;
    pub const OUT_OF_MEMORY: i32 = 4;
    pub const INIT_FAILED: i32 = 5;
    pub const NOT_A_FUNCTION_BODY: i32 = 6;
    pub const BAD_STATE: i32 = 7;
}

/// The guest functions the protocol calls.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum GuestExport {
    /// `fp_buffer(len) -> address`
    Buffer,
    /// `fp_prepare(heap_limit, max_string_len) -> status`
    Prepare,
    /// `fp_init(granted_len, source_len) -> status`
    Init,
    /// `fp_dispatch(hook_len, payload_len) -> status`
    Dispatch,
    /// `fp_output_ptr() -> address`
    OutputPtr,
    /// `fp_output_len() -> len`
    OutputLen,
}

/// Why a guest call did not return. Any fault leaves the instance unusable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum GuestFault {
    /// The call used up its fuel budget.
    OutOfFuel,
    /// The wasm call stack or the guest's shadow stack overflowed (deep recursion).
    StackOverflow,
    /// The guest aborted (`unreachable`, `proc_exit`), e.g. its own allocator failed.
    Aborted,
    /// Anything else (a different trap, a missing export, an input too large for the ABI).
    Other(String),
}

impl fmt::Display for GuestFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutOfFuel => f.write_str("out of fuel"),
            Self::StackOverflow => f.write_str("stack overflow"),
            Self::Aborted => f.write_str("the sandbox aborted"),
            Self::Other(message) => f.write_str(message),
        }
    }
}

/// Limits applied to every instance of an engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct EngineLimits {
    /// Cap on the guest's linear memory, in bytes.
    pub memory_bytes: usize,
    /// Cap on nested wasm calls.
    pub max_call_depth: usize,
}

/// A compiled guest module that can make fresh, isolated instances.
pub(crate) trait GuestEngine: Send {
    /// A new instance in the module's initial state.
    fn instantiate(&self) -> Result<Box<dyn GuestInstance>, GuestFault>;
}

/// One guest instance: the primitives the ABI protocol needs.
pub(crate) trait GuestInstance: Send {
    /// Set the fuel available to the following calls.
    fn set_fuel(&mut self, fuel: u64);
    /// Fuel left from the last [`GuestInstance::set_fuel`]. Negative after an overrun: the
    /// counter is checked at loop heads and function entries, so it can dip below zero.
    fn fuel(&self) -> i64;
    /// Call an export that takes and returns `i32`s; the plugin's host calls during it go to
    /// `host`.
    fn call_with(&mut self, export: GuestExport, args: &[i32], host: &mut dyn HostCalls) -> Result<i32, GuestFault>;
    /// [`GuestInstance::call_with`] for calls that make no host calls.
    fn call(&mut self, export: GuestExport, args: &[i32]) -> Result<i32, GuestFault> {
        self.call_with(export, args, &mut NoHostCalls)
    }
    /// Copy `bytes` into linear memory at `address`.
    fn write(&mut self, address: u32, bytes: &[u8]) -> Result<(), GuestFault>;
    /// Copy `len` bytes out of linear memory at `address`.
    fn read(&self, address: u32, len: u32) -> Result<Vec<u8>, GuestFault>;
    /// Current size of linear memory in bytes.
    fn memory_len(&self) -> usize;
    /// Grow linear memory to at least `len` bytes.
    fn grow_memory_to(&mut self, len: usize) -> Result<(), GuestFault>;

    /// Fuel used since `set_fuel(budget)`.
    fn fuel_used(&self, budget: u64) -> u64 {
        let budget = i64::try_from(budget).unwrap_or(i64::MAX);
        u64::try_from(budget.saturating_sub(self.fuel())).unwrap_or(0)
    }
}

/// A guest call's answer: a status and the output text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GuestReply {
    pub status: i32,
    /// The output, or for a result longer than [`MAX_RESULT_BYTES`] nothing (see
    /// [`GuestReply::oversized`]); error texts are cut to [`MAX_ERROR_MESSAGE_BYTES`].
    pub output: String,
    /// The output was a result longer than [`MAX_RESULT_BYTES`] and was not read.
    pub oversized: bool,
}

impl GuestReply {
    #[cfg(test)]
    fn new(status: i32, output: &str) -> Self {
        Self { status, output: output.to_owned(), oversized: false }
    }
}

fn to_i32(len: usize) -> Result<i32, GuestFault> {
    i32::try_from(len).map_err(|_| GuestFault::Other("input too large for the plugin sandbox".to_owned()))
}

/// Read the output of the last call: a result up to [`MAX_RESULT_BYTES`], or the start of an
/// error text, so a plugin never makes the host copy or keep more than that.
fn reply(instance: &mut dyn GuestInstance, status: i32) -> Result<GuestReply, GuestFault> {
    let output_ptr = instance.call(GuestExport::OutputPtr, &[])? as u32;
    let output_len = instance.call(GuestExport::OutputLen, &[])? as u32 as usize;
    if status == status::OK && output_len > MAX_RESULT_BYTES {
        return Ok(GuestReply { status, output: String::new(), oversized: true });
    }
    let limit = if status == status::OK { MAX_RESULT_BYTES } else { MAX_ERROR_MESSAGE_BYTES };
    // Read a few bytes more than the limit so a cut never splits the last character.
    let read_len = output_len.min(limit + 4);
    let bytes = instance.read(output_ptr, read_len as u32)?;
    let text = String::from_utf8_lossy(&bytes);
    let output = if output_len > limit { crate::clip(&text, limit) } else { text.into_owned() };
    Ok(GuestReply { status, output, oversized: false })
}

/// Write `parts` back to back into the guest's I/O buffer, call `export` with their lengths,
/// and read the output.
fn call_with_input(
    instance: &mut dyn GuestInstance,
    parts: [&[u8]; 2],
    export: GuestExport,
    host: &mut dyn HostCalls,
) -> Result<GuestReply, GuestFault> {
    let first = to_i32(parts[0].len())?;
    let second = to_i32(parts[1].len())?;
    let total = to_i32(parts[0].len() + parts[1].len())?;
    let address = instance.call(GuestExport::Buffer, &[total])? as u32;
    instance.write(address, parts[0])?;
    instance.write(address.wrapping_add(first as u32), parts[1])?;
    let status = instance.call_with(export, &[first, second], host)?;
    reply(instance, status)
}

/// `fp_prepare`: build the runtime every plugin shares.
pub(crate) fn prepare(
    instance: &mut dyn GuestInstance,
    heap_limit: usize,
    max_string_length: usize,
) -> Result<GuestReply, GuestFault> {
    let heap = i32::try_from(heap_limit).unwrap_or(i32::MAX);
    let max_string = i32::try_from(max_string_length).unwrap_or(i32::MAX);
    let status = instance.call(GuestExport::Prepare, &[heap, max_string])?;
    reply(instance, status)
}

/// `fp_init`: compile the plugin and run its top level.
pub(crate) fn init(
    instance: &mut dyn GuestInstance,
    granted_json: &str,
    source: &str,
) -> Result<GuestReply, GuestFault> {
    // A plugin's top level runs before any step: it has no game to read.
    call_with_input(instance, [granted_json.as_bytes(), source.as_bytes()], GuestExport::Init, &mut NoHostCalls)
}

/// `fp_dispatch`: run the plugin's handler for `hook` (without host calls).
pub(crate) fn dispatch(
    instance: &mut dyn GuestInstance,
    hook: &str,
    payload_json: &str,
) -> Result<GuestReply, GuestFault> {
    dispatch_with(instance, hook, payload_json, &mut NoHostCalls)
}

/// `fp_dispatch` with the handler's host calls going to `host`.
pub(crate) fn dispatch_with(
    instance: &mut dyn GuestInstance,
    hook: &str,
    payload_json: &str,
    host: &mut dyn HostCalls,
) -> Result<GuestReply, GuestFault> {
    call_with_input(instance, [hook.as_bytes(), payload_json.as_bytes()], GuestExport::Dispatch, host)
}

/// An engine plus the memory image of a prepared guest: `fp_prepare` runs once, and every
/// plugin's instance starts from a copy of the result. Instances made this way are exactly
/// what calling `fp_prepare` in each would give (the image is the guest's whole state), in a
/// fraction of the time.
pub(crate) struct Sandbox {
    engine: Box<dyn GuestEngine>,
    image: Vec<u8>,
}

impl fmt::Debug for Sandbox {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Sandbox").field("image_bytes", &self.image.len()).finish_non_exhaustive()
    }
}

impl Sandbox {
    /// Prepare the guest with these limits and keep the image.
    pub(crate) fn new(
        engine: Box<dyn GuestEngine>,
        heap_limit: usize,
        max_string_length: usize,
    ) -> Result<Self, GuestFault> {
        let mut template = engine.instantiate()?;
        template.set_fuel(PREPARE_FUEL);
        let reply = prepare(template.as_mut(), heap_limit, max_string_length)?;
        if reply.status != status::OK {
            return Err(GuestFault::Other(format!("the sandbox did not start ({})", reply.output)));
        }
        let image = template.read(0, u32::try_from(template.memory_len()).unwrap_or(u32::MAX))?;
        Ok(Self { engine, image })
    }

    /// A prepared instance, ready for `fp_init`.
    pub(crate) fn instance(&self) -> Result<Box<dyn GuestInstance>, GuestFault> {
        let mut instance = self.engine.instantiate()?;
        instance.grow_memory_to(self.image.len())?;
        instance.write(0, &self.image)?;
        Ok(instance)
    }
}

// ---------------------------------------------------------------------------------------------
// wasmi

/// Store data: the resource limits wasmi enforces on memory growth, and the host call in
/// flight.
struct StoreData {
    limits: StoreLimits,
    /// The request of the suspended `farm.host_call`.
    request: Option<String>,
    /// The answer `farm.host_answer` copies into the guest.
    answer: Vec<u8>,
}

impl StoreData {
    fn new(limits: StoreLimits) -> Self {
        Self { limits, request: None, answer: Vec::new() }
    }
}

/// The host error `farm.host_call` suspends the guest with: the protocol loop answers the
/// request and resumes the call.
#[derive(Debug)]
struct HostCallPending;

impl fmt::Display for HostCallPending {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a plugin host call is pending")
    }
}

impl wasmi::errors::HostError for HostCallPending {}

/// The guest module compiled once for wasmi, shared by all of a host's instances.
pub(crate) struct WasmiEngine {
    engine: Engine,
    module: Module,
    linker: Linker<StoreData>,
    limits: EngineLimits,
}

impl fmt::Debug for WasmiEngine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("WasmiEngine").field("limits", &self.limits).finish_non_exhaustive()
    }
}

impl WasmiEngine {
    /// Compile the checked-in guest.
    pub(crate) fn new(limits: EngineLimits) -> Result<Self, GuestFault> {
        let mut config = Config::default();
        config
            // The guest meters itself (see the module docs).
            .consume_fuel(false)
            // Validate everything up front, translate each function on first use.
            .compilation_mode(CompilationMode::LazyTranslation)
            .set_max_recursion_depth(limits.max_call_depth)
            .wasm_multi_memory(false)
            .allow_start_fn(false);
        let engine = Engine::new(&config);
        let module = Module::new(&engine, GUEST_WASM).map_err(|error| GuestFault::Other(error.to_string()))?;
        let mut linker = Linker::new(&engine);
        wasi::define_stubs(&mut linker).map_err(|error| GuestFault::Other(error.to_string()))?;
        host_imports::define(&mut linker).map_err(|error| GuestFault::Other(error.to_string()))?;
        Ok(Self { engine, module, linker, limits })
    }
}

impl GuestEngine for WasmiEngine {
    fn instantiate(&self) -> Result<Box<dyn GuestInstance>, GuestFault> {
        let limits =
            StoreLimitsBuilder::new().memory_size(self.limits.memory_bytes).memories(1).tables(4).instances(1).build();
        let mut store = Store::new(&self.engine, StoreData::new(limits));
        store.limiter(|data| &mut data.limits);
        let instance =
            self.linker.instantiate_and_start(&mut store, &self.module).map_err(|error| classify(&error, false))?;
        let memory = instance
            .get_memory(&store, "memory")
            .ok_or_else(|| GuestFault::Other("the guest exports no memory".to_owned()))?;
        let fuel = instance
            .get_global(&store, "fp_fuel")
            .ok_or_else(|| GuestFault::Other("the guest exports no fuel counter".to_owned()))?;
        let exports = Exports::new(&store, &instance)?;
        Ok(Box::new(WasmiInstance { store, memory, fuel, exports }))
    }
}

struct Exports {
    buffer: TypedFunc<i32, i32>,
    prepare: TypedFunc<(i32, i32), i32>,
    init: TypedFunc<(i32, i32), i32>,
    dispatch: TypedFunc<(i32, i32), i32>,
    output_ptr: TypedFunc<(), i32>,
    output_len: TypedFunc<(), i32>,
}

impl Exports {
    fn new(store: &Store<StoreData>, instance: &Instance) -> Result<Self, GuestFault> {
        fn missing(name: &str) -> impl FnOnce(wasmi::Error) -> GuestFault + '_ {
            move |error| GuestFault::Other(format!("guest export {name}: {error}"))
        }
        Ok(Self {
            buffer: instance.get_typed_func(store, "fp_buffer").map_err(missing("fp_buffer"))?,
            prepare: instance.get_typed_func(store, "fp_prepare").map_err(missing("fp_prepare"))?,
            init: instance.get_typed_func(store, "fp_init").map_err(missing("fp_init"))?,
            dispatch: instance.get_typed_func(store, "fp_dispatch").map_err(missing("fp_dispatch"))?,
            output_ptr: instance.get_typed_func(store, "fp_output_ptr").map_err(missing("fp_output_ptr"))?,
            output_len: instance.get_typed_func(store, "fp_output_len").map_err(missing("fp_output_len"))?,
        })
    }
}

struct WasmiInstance {
    store: Store<StoreData>,
    memory: Memory,
    fuel: Global,
    exports: Exports,
}

/// Call `func` and answer every host call it makes: `farm.host_call` suspends the call with
/// [`HostCallPending`], `host` answers the request, the fuel counter pays its cost, and the
/// call resumes with the answer's length (`farm.host_answer` then copies it in). A cost that
/// takes the counter below zero stops the call at the guest's next fuel check, like any other
/// overrun.
fn run_resumable<Params: wasmi::WasmParams>(
    store: &mut Store<StoreData>,
    fuel: Global,
    func: &TypedFunc<Params, i32>,
    params: Params,
    host: &mut dyn HostCalls,
) -> Result<i32, wasmi::Error> {
    let mut call = func.call_resumable(&mut *store, params)?;
    loop {
        match call {
            TypedResumableCall::Finished(result) => return Ok(result),
            TypedResumableCall::HostTrap(trap) => {
                if trap.host_error().downcast_ref::<HostCallPending>().is_none() {
                    let error = trap.host_error();
                    return Err(match error.i32_exit_status() {
                        Some(code) => wasmi::Error::i32_exit(code),
                        None => wasmi::Error::new(error.to_string()),
                    });
                }
                let request = store.data_mut().request.take().unwrap_or_default();
                let (answer, cost) = host.answer(&request);
                if let Val::I64(left) = fuel.get(&*store) {
                    let cost = i64::try_from(cost).unwrap_or(i64::MAX);
                    let _ = fuel.set(&mut *store, Val::I64(left.saturating_sub(cost)));
                }
                let len = i32::try_from(answer.len()).unwrap_or(-1);
                store.data_mut().answer = if len < 0 { Vec::new() } else { answer.into_bytes() };
                call = trap.resume(&mut *store, &[Val::I32(len)])?;
            }
            TypedResumableCall::OutOfFuel(_) => {
                return Err(wasmi::Error::new("wasmi fuel is off for the plugin guest"));
            }
        }
    }
}

/// Map a wasmi error to a fault. `out_of_fuel` says whether the guest's counter went negative
/// (its metering traps with `unreachable` then).
fn classify(error: &wasmi::Error, out_of_fuel: bool) -> GuestFault {
    if error.i32_exit_status().is_some() {
        return GuestFault::Aborted;
    }
    match error.as_trap_code() {
        Some(TrapCode::UnreachableCodeReached) if out_of_fuel => GuestFault::OutOfFuel,
        Some(TrapCode::UnreachableCodeReached) => GuestFault::Aborted,
        // The shadow stack sits below the heap (`--stack-first`): overflowing it walks off the
        // bottom of linear memory.
        Some(TrapCode::StackOverflow | TrapCode::MemoryOutOfBounds) => GuestFault::StackOverflow,
        Some(code) => GuestFault::Other(format!("wasm trap: {code}")),
        None => GuestFault::Other(error.to_string()),
    }
}

impl GuestInstance for WasmiInstance {
    fn set_fuel(&mut self, fuel: u64) {
        let fuel = i64::try_from(fuel).unwrap_or(i64::MAX);
        // The global is a mutable i64 (the meter adds it), so this cannot fail.
        let _ = self.fuel.set(&mut self.store, Val::I64(fuel));
    }

    fn fuel(&self) -> i64 {
        match self.fuel.get(&self.store) {
            Val::I64(fuel) => fuel,
            _ => 0,
        }
    }

    fn call_with(&mut self, export: GuestExport, args: &[i32], host: &mut dyn HostCalls) -> Result<i32, GuestFault> {
        let arg = |index: usize| args.get(index).copied().unwrap_or(0);
        let result = match export {
            GuestExport::Buffer => self.exports.buffer.call(&mut self.store, arg(0)),
            GuestExport::Prepare => self.exports.prepare.call(&mut self.store, (arg(0), arg(1))),
            GuestExport::Init => run_resumable(&mut self.store, self.fuel, &self.exports.init, (arg(0), arg(1)), host),
            GuestExport::Dispatch => {
                run_resumable(&mut self.store, self.fuel, &self.exports.dispatch, (arg(0), arg(1)), host)
            }
            GuestExport::OutputPtr => self.exports.output_ptr.call(&mut self.store, ()),
            GuestExport::OutputLen => self.exports.output_len.call(&mut self.store, ()),
        };
        result.map_err(|error| classify(&error, self.fuel() < 0))
    }

    fn write(&mut self, address: u32, bytes: &[u8]) -> Result<(), GuestFault> {
        self.memory
            .write(&mut self.store, address as usize, bytes)
            .map_err(|_| GuestFault::Other("guest buffer out of bounds".to_owned()))
    }

    fn read(&self, address: u32, len: u32) -> Result<Vec<u8>, GuestFault> {
        let data = self.memory.data(&self.store);
        let start = address as usize;
        data.get(start..start.saturating_add(len as usize))
            .map(<[u8]>::to_vec)
            .ok_or_else(|| GuestFault::Other("guest output out of bounds".to_owned()))
    }

    fn memory_len(&self) -> usize {
        self.memory.data_size(&self.store)
    }

    fn grow_memory_to(&mut self, len: usize) -> Result<(), GuestFault> {
        let current = self.memory.data_size(&self.store);
        if len <= current {
            return Ok(());
        }
        let pages = (len - current).div_ceil(PAGE) as u64;
        self.memory
            .grow(&mut self.store, pages)
            .map(|_| ())
            .map_err(|error| GuestFault::Other(format!("guest memory could not grow: {error}")))
    }
}

/// The guest's host calls (ABI 2, `api.host`): `farm.host_call` reads the request and
/// suspends the call ([`HostCallPending`]) so [`run_resumable`] can answer it with the caller's
/// [`HostCalls`]; `farm.host_answer` copies the answer in.
mod host_imports {
    use super::{wasi, Caller, HostCallPending, Linker, StoreData, MAX_HOST_REQUEST_BYTES};

    const MODULE: &str = "farm";

    pub(super) fn define(linker: &mut Linker<StoreData>) -> Result<(), wasmi::Error> {
        linker.func_wrap(
            MODULE,
            "host_call",
            |mut caller: Caller<'_, StoreData>, ptr: i32, len: i32| -> Result<i32, wasmi::Error> {
                let (start, len) = (ptr as u32 as usize, len as u32 as usize);
                if len > MAX_HOST_REQUEST_BYTES {
                    return Ok(-1);
                }
                let Some(memory) = wasi::memory_of(&caller) else { return Ok(-1) };
                let Some(bytes) = start.checked_add(len).and_then(|end| memory.data(&caller).get(start..end)) else {
                    return Ok(-1);
                };
                let request = String::from_utf8_lossy(bytes).into_owned();
                caller.data_mut().request = Some(request);
                Err(wasmi::Error::host(HostCallPending))
            },
        )?;
        linker.func_wrap(MODULE, "host_answer", |mut caller: Caller<'_, StoreData>, ptr: i32| {
            let answer = std::mem::take(&mut caller.data_mut().answer);
            // Out of bounds leaves the guest's buffer as it was; the guest only ever passes a
            // buffer of the answer's length.
            let _ = wasi::write_bytes(&mut caller, ptr, &answer);
        })?;
        Ok(())
    }
}

/// The WASI preview 1 functions the guest imports, as inert stubs: no files, no environment,
/// a clock stuck at the Unix epoch, deterministic "random" bytes, stdout/stderr discarded, and
/// `proc_exit` ends the call.
mod wasi {
    use super::{Caller, Extern, Linker, StoreData};

    const MODULE: &str = "wasi_snapshot_preview1";
    const SUCCESS: i32 = 0;
    /// `EBADF`: no file descriptors exist.
    const BADF: i32 = 8;
    /// `EFAULT`: a pointer outside linear memory.
    const FAULT: i32 = 21;

    pub(super) fn memory_of(caller: &Caller<'_, StoreData>) -> Option<wasmi::Memory> {
        caller.get_export("memory").and_then(Extern::into_memory)
    }

    pub(super) fn write_bytes(caller: &mut Caller<'_, StoreData>, address: i32, bytes: &[u8]) -> i32 {
        match memory_of(caller) {
            Some(memory) if memory.write(&mut *caller, address as u32 as usize, bytes).is_ok() => SUCCESS,
            _ => FAULT,
        }
    }

    fn read_u32(caller: &Caller<'_, StoreData>, address: u32) -> Option<u32> {
        let memory = memory_of(caller)?;
        let data = memory.data(caller);
        let start = address as usize;
        let bytes = data.get(start..start.checked_add(4)?)?;
        Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    pub(super) fn define_stubs(linker: &mut Linker<StoreData>) -> Result<(), wasmi::Error> {
        linker.func_wrap(MODULE, "environ_sizes_get", |mut caller: Caller<'_, StoreData>, count: i32, size: i32| {
            let first = write_bytes(&mut caller, count, &0u32.to_le_bytes());
            if first != SUCCESS {
                return first;
            }
            write_bytes(&mut caller, size, &0u32.to_le_bytes())
        })?;
        linker.func_wrap(MODULE, "environ_get", |_: Caller<'_, StoreData>, _environ: i32, _buf: i32| SUCCESS)?;
        linker.func_wrap(MODULE, "args_sizes_get", |mut caller: Caller<'_, StoreData>, count: i32, size: i32| {
            let first = write_bytes(&mut caller, count, &0u32.to_le_bytes());
            if first != SUCCESS {
                return first;
            }
            write_bytes(&mut caller, size, &0u32.to_le_bytes())
        })?;
        linker.func_wrap(MODULE, "args_get", |_: Caller<'_, StoreData>, _argv: i32, _buf: i32| SUCCESS)?;
        // Every clock reads 0 (1970-01-01T00:00:00Z): `Date.now()` and QuickJS's `Math.random`
        // seed are the same on every run and machine.
        linker.func_wrap(
            MODULE,
            "clock_time_get",
            |mut caller: Caller<'_, StoreData>, _id: i32, _precision: i64, time: i32| {
                write_bytes(&mut caller, time, &0u64.to_le_bytes())
            },
        )?;
        linker.func_wrap(MODULE, "clock_res_get", |mut caller: Caller<'_, StoreData>, _id: i32, resolution: i32| {
            write_bytes(&mut caller, resolution, &1u64.to_le_bytes())
        })?;
        // Deterministic bytes (a fixed xorshift sequence restarted on every call). The range is
        // checked against linear memory before anything is allocated, so a huge `len` cannot
        // make the host allocate (the current guest does not import this; a future one might).
        linker.func_wrap(MODULE, "random_get", |mut caller: Caller<'_, StoreData>, buf: i32, len: i32| {
            let Some(memory) = memory_of(&caller) else { return FAULT };
            let (start, len) = (buf as u32 as usize, len as u32 as usize);
            if start.checked_add(len).is_none_or(|end| end > memory.data_size(&caller)) {
                return FAULT;
            }
            let mut state: u32 = 0x9E37_79B9;
            let bytes: Vec<u8> = (0..len)
                .map(|_| {
                    state ^= state << 13;
                    state ^= state >> 17;
                    state ^= state << 5;
                    state.to_le_bytes()[0]
                })
                .collect();
            write_bytes(&mut caller, buf, &bytes)
        })?;
        // stdout/stderr are discarded; report everything as written so writers don't retry.
        linker.func_wrap(
            MODULE,
            "fd_write",
            |mut caller: Caller<'_, StoreData>, _fd: i32, iovs: i32, iovs_len: i32, written: i32| {
                let mut total: u32 = 0;
                for index in 0..iovs_len.max(0) as u32 {
                    let entry = (iovs as u32).wrapping_add(index.wrapping_mul(8));
                    match read_u32(&caller, entry.wrapping_add(4)) {
                        Some(len) => total = total.wrapping_add(len),
                        None => return FAULT,
                    }
                }
                write_bytes(&mut caller, written, &total.to_le_bytes())
            },
        )?;
        linker.func_wrap(MODULE, "fd_close", |_: Caller<'_, StoreData>, _fd: i32| BADF)?;
        linker.func_wrap(MODULE, "fd_fdstat_get", |_: Caller<'_, StoreData>, _fd: i32, _stat: i32| BADF)?;
        linker.func_wrap(
            MODULE,
            "fd_seek",
            |_: Caller<'_, StoreData>, _fd: i32, _offset: i64, _whence: i32, _new_offset: i32| BADF,
        )?;
        linker.func_wrap(MODULE, "fd_prestat_get", |_: Caller<'_, StoreData>, _fd: i32, _prestat: i32| BADF)?;
        linker.func_wrap(
            MODULE,
            "fd_prestat_dir_name",
            |_: Caller<'_, StoreData>, _fd: i32, _path: i32, _len: i32| BADF,
        )?;
        linker.func_wrap(MODULE, "proc_exit", |_: Caller<'_, StoreData>, code: i32| -> Result<(), wasmi::Error> {
            Err(wasmi::Error::i32_exit(code))
        })?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMITS: EngineLimits = EngineLimits { memory_bytes: 40 << 20, max_call_depth: 4096 };

    fn engine() -> WasmiEngine {
        WasmiEngine::new(LIMITS).expect("the guest loads")
    }

    /// A prepared instance with plenty of fuel.
    fn fresh() -> Box<dyn GuestInstance> {
        let sandbox = Sandbox::new(Box::new(engine()), 16_000_000, 1_000_000).expect("the guest prepares");
        let mut instance = sandbox.instance().expect("the guest instantiates");
        instance.set_fuel(1 << 40);
        instance
    }

    #[test]
    fn every_guest_import_is_a_stub() {
        let engine = engine();
        let imports: Vec<String> =
            engine.module.imports().map(|import| format!("{}.{}", import.module(), import.name())).collect();
        assert!(!imports.is_empty());
        let host_calls = ["farm.host_call", "farm.host_answer"];
        assert!(
            imports
                .iter()
                .all(|name| name.starts_with("wasi_snapshot_preview1.") || host_calls.contains(&name.as_str())),
            "{imports:?}"
        );
        assert!(host_calls.iter().all(|name| imports.iter().any(|import| import == name)), "ABI 2 has host calls");
        // Instantiation resolves every import against the stubs.
        engine.instantiate().expect("all imports are defined");
    }

    #[test]
    fn the_protocol_rejects_calls_out_of_order() {
        let mut instance = engine().instantiate().unwrap();
        instance.set_fuel(1 << 40);
        let bad = |output: &str| GuestReply::new(status::BAD_STATE, output);
        assert_eq!(dispatch(instance.as_mut(), "onDayStart", "{}"), Ok(bad("the plugin is not initialized")));
        assert_eq!(init(instance.as_mut(), "[]", ""), Ok(bad("the sandbox is not prepared")));
        assert_eq!(prepare(instance.as_mut(), 16_000_000, 1_000_000).map(|r| r.status), Ok(status::OK));
        assert_eq!(prepare(instance.as_mut(), 16_000_000, 1_000_000), Ok(bad("already prepared")));
        assert_eq!(init(instance.as_mut(), "[]", "").map(|r| r.status), Ok(status::OK));
        assert_eq!(init(instance.as_mut(), "[]", ""), Ok(bad("already initialized")));
    }

    #[test]
    fn a_prepared_image_behaves_like_preparing_in_place() {
        let source = "var n = 0; api.on('onDayStart', p => [{ type: 'message', text: (++n) + ':' + Math.random() + ':' + p.day }]);";
        let run = |mut instance: Box<dyn GuestInstance>| {
            instance.set_fuel(1 << 40);
            let init_reply = init(instance.as_mut(), r#"["onDayStart"]"#, source).unwrap();
            let used = instance.fuel_used(1 << 40);
            let replies: Vec<GuestReply> =
                (0..3).map(|_| dispatch(instance.as_mut(), "onDayStart", r#"{"day":2}"#).unwrap()).collect();
            (init_reply, used, replies)
        };
        let in_place = {
            let mut instance = engine().instantiate().unwrap();
            instance.set_fuel(1 << 40);
            assert_eq!(prepare(instance.as_mut(), 16_000_000, 1_000_000).unwrap().status, status::OK);
            run(instance)
        };
        let sandbox = Sandbox::new(Box::new(engine()), 16_000_000, 1_000_000).unwrap();
        assert_eq!(run(sandbox.instance().unwrap()), in_place);
        assert_eq!(run(sandbox.instance().unwrap()), in_place);
        let third = &in_place.2[2].output;
        assert!(third.starts_with(r#"[{"type":"message","text":"3:0."#) && third.ends_with(r#":2"}]"#), "{third}");
    }

    #[test]
    fn a_heap_limit_too_small_for_quickjs_fails_to_prepare() {
        let error = Sandbox::new(Box::new(engine()), 10_000, 1_000_000).expect_err("QuickJS needs more than 10 kB");
        assert_eq!(error, GuestFault::Other("the sandbox did not start (out of memory)".to_owned()));
    }

    #[test]
    fn statuses_and_outputs() {
        let mut instance = fresh();
        let source = "api.on('onDayStart', p => [{ type: 'message', text: 'day ' + p.day }]);\
                      api.on('onAction', () => { throw new TypeError('bad action'); });";
        let reply = init(instance.as_mut(), r#"["onDayStart","onAction"]"#, source).unwrap();
        assert_eq!(reply, GuestReply::new(status::OK, ""));
        let reply = dispatch(instance.as_mut(), "onDayStart", r#"{"day":2}"#).unwrap();
        assert_eq!(reply, GuestReply::new(status::OK, r#"[{"type":"message","text":"day 2"}]"#));
        let reply = dispatch(instance.as_mut(), "onAction", "{}").unwrap();
        // The message comes first, then where in the source it was thrown.
        assert_eq!(reply.status, status::THREW);
        assert!(reply.output.starts_with("bad action\n    at <anonymous> (source.js:1:"), "{}", reply.output);
        let reply = dispatch(instance.as_mut(), "onCropHarvest", "{}").unwrap();
        assert_eq!(reply.status, status::NO_HANDLER);
    }

    #[test]
    fn huge_outputs_are_never_copied_out_of_the_guest() {
        let mut instance = fresh();
        // `repeat` is capped at 1 MB; doubling builds a 4 MB message.
        let source = "api.on('onDayStart', () => { var s = 'x'; for (var i = 0; i < 22; i++) s += s; throw new Error(s); });\
                      api.on('onAction', () => { var y = 'y'.repeat(600000); return [{ type: 'message', text: y }, { type: 'message', text: y }]; });\
                      api.on('onCropHarvest', () => { throw new Error('é'.repeat(5000)); });";
        init(instance.as_mut(), r#"["onDayStart","onAction","onCropHarvest"]"#, source).unwrap();
        let thrown = dispatch(instance.as_mut(), "onDayStart", "{}").unwrap();
        assert_eq!(thrown.status, status::THREW);
        assert!(
            instance.call(GuestExport::OutputLen, &[]).unwrap() <= MAX_ERROR_MESSAGE_BYTES as i32,
            "the guest itself bounds the ABI output"
        );
        assert_eq!(thrown.output, format!("{}…", "x".repeat(MAX_ERROR_MESSAGE_BYTES - 3)));
        let result = dispatch(instance.as_mut(), "onAction", "{}").unwrap();
        assert_eq!((result.status, result.oversized, result.output.as_str()), (status::OK, true, ""));
        // Cuts land on character boundaries.
        let accented = dispatch(instance.as_mut(), "onCropHarvest", "{}").unwrap();
        assert_eq!(accented.output, format!("{}…", "é".repeat((MAX_ERROR_MESSAGE_BYTES - 3) / 2)));
    }

    #[test]
    fn random_get_refuses_ranges_outside_memory_before_allocating() {
        // Call the stub the way a guest would: a tiny module with one page of memory whose
        // exported `random` calls the imported stub (host calls need a calling instance).
        let mut wasm: Vec<u8> = vec![0x00, 0x61, 0x73, 0x6d, 0x01, 0x00, 0x00, 0x00];
        // Type section: (i32, i32) -> i32.
        wasm.extend([0x01, 0x07, 0x01, 0x60, 0x02, 0x7f, 0x7f, 0x01, 0x7f]);
        // Import section: wasi_snapshot_preview1.random_get, type 0.
        let mut import = vec![0x01, 22];
        import.extend(b"wasi_snapshot_preview1");
        import.push(10);
        import.extend(b"random_get");
        import.extend([0x00, 0x00]);
        wasm.extend([0x02, import.len() as u8]);
        wasm.extend(import);
        // Function section: function 1 has type 0.
        wasm.extend([0x03, 0x02, 0x01, 0x00]);
        // Memory section: one page.
        wasm.extend([0x05, 0x03, 0x01, 0x00, 0x01]);
        // Export section: "memory" (memory 0) and "random" (function 1).
        let mut exports = vec![0x02, 6];
        exports.extend(b"memory");
        exports.extend([0x02, 0x00, 6]);
        exports.extend(b"random");
        exports.extend([0x00, 0x01]);
        wasm.extend([0x07, exports.len() as u8]);
        wasm.extend(exports);
        // Code section: function 1 is `local.get 0; local.get 1; call 0`.
        wasm.extend([0x0a, 0x0a, 0x01, 0x08, 0x00, 0x20, 0x00, 0x20, 0x01, 0x10, 0x00, 0x0b]);

        let engine = Engine::default();
        let module = Module::new(&engine, &wasm[..]).expect("the test module is valid");
        let mut linker = Linker::new(&engine);
        wasi::define_stubs(&mut linker).unwrap();
        let mut store = Store::new(&engine, StoreData::new(StoreLimitsBuilder::new().build()));
        let instance = linker.instantiate_and_start(&mut store, &module).unwrap();
        let random = instance.get_typed_func::<(i32, i32), i32>(&store, "random").unwrap();
        let page = PAGE as i32;
        assert_eq!(random.call(&mut store, (0, 16)).unwrap(), 0);
        assert_eq!(random.call(&mut store, (page - 16, 16)).unwrap(), 0);
        // 2 GiB, one byte past the end, or a pointer past the end: refused before allocating.
        assert_eq!(random.call(&mut store, (0, i32::MAX)).unwrap(), 21);
        assert_eq!(random.call(&mut store, (page - 16, 17)).unwrap(), 21);
        assert_eq!(random.call(&mut store, (-1, 2)).unwrap(), 21);
    }

    /// Answers every request with its own text and a fixed cost, recording the requests.
    struct Echo {
        requests: Vec<String>,
        cost: u64,
    }

    impl HostCalls for Echo {
        fn answer(&mut self, request: &str) -> (String, u64) {
            self.requests.push(request.to_owned());
            if request.contains("fail") {
                return (r#"{"error":"no such thing"}"#.to_owned(), self.cost);
            }
            (format!(r#"{{"ok":{request}}}"#), self.cost)
        }
    }

    #[test]
    fn host_calls_answer_synchronously_and_cost_fuel() {
        let source =
            "api.on('onDayStart', p => { var a = api.host({ q: 'echo', n: p.day }); var b = api.host([1, 'two']); \
                      var e; try { api.host({ fail: true }); } catch (err) { e = err.message; } \
                      return [{ type: 'message', text: a.q + a.n + ':' + b[1] + ':' + e }]; });";
        let run = |cost: u64| {
            let mut instance = fresh();
            init(instance.as_mut(), r#"["onDayStart"]"#, source).unwrap();
            let mut host = Echo { requests: Vec::new(), cost };
            instance.set_fuel(1 << 40);
            let reply = dispatch_with(instance.as_mut(), "onDayStart", r#"{"day":3}"#, &mut host).unwrap();
            (reply, instance.fuel_used(1 << 40), host.requests)
        };
        let (reply, cheap, requests) = run(0);
        assert_eq!(reply, GuestReply::new(status::OK, r#"[{"type":"message","text":"echo3:two:no such thing"}]"#));
        assert_eq!(requests, [r#"{"q":"echo","n":3}"#, r#"[1,"two"]"#, r#"{"fail":true}"#]);
        let (_, dear, _) = run(1_000_000);
        assert_eq!(dear, cheap + 3_000_000, "each host call pays its cost from the call's fuel");
        // A cost beyond the budget stops the call like any overrun.
        let mut instance = fresh();
        init(instance.as_mut(), r#"["onDayStart"]"#, source).unwrap();
        instance.set_fuel(5_000_000);
        let mut host = Echo { requests: Vec::new(), cost: 10_000_000 };
        assert_eq!(
            dispatch_with(instance.as_mut(), "onDayStart", r#"{"day":3}"#, &mut host),
            Err(GuestFault::OutOfFuel)
        );
    }

    #[test]
    fn host_calls_outside_a_host_throw_in_the_plugin() {
        let mut instance = fresh();
        let source = "api.on('onDayStart', () => { try { api.host({ q: 'player' }); return []; } catch (e) { return [{ type: 'message', text: e.message }]; } });";
        init(instance.as_mut(), r#"["onDayStart"]"#, source).unwrap();
        let reply = dispatch(instance.as_mut(), "onDayStart", "{}").unwrap();
        assert_eq!(reply.output, r#"[{"type":"message","text":"host calls are not available here"}]"#);
        // Requests over the limit never reach the host.
        let mut instance = fresh();
        let source = "api.on('onDayStart', () => { try { api.host('x'.repeat(70000)); return []; } catch (e) { return [{ type: 'message', text: e.message }]; } });";
        init(instance.as_mut(), r#"["onDayStart"]"#, source).unwrap();
        let mut host = Echo { requests: Vec::new(), cost: 0 };
        let reply = dispatch_with(instance.as_mut(), "onDayStart", "{}", &mut host).unwrap();
        assert!(reply.output.contains("refused"), "{}", reply.output);
        assert!(host.requests.is_empty());
    }

    #[test]
    fn running_out_of_fuel_is_its_own_fault() {
        let mut instance = fresh();
        init(instance.as_mut(), r#"["onDayStart"]"#, "api.on('onDayStart', () => { for (;;) {} })").unwrap();
        instance.set_fuel(100_000);
        assert_eq!(dispatch(instance.as_mut(), "onDayStart", "{}"), Err(GuestFault::OutOfFuel));
        assert!(instance.fuel() < 0);
        assert!(instance.fuel_used(100_000) > 100_000);
    }

    #[test]
    fn fuel_is_counted_the_same_way_every_time() {
        let used = || {
            let mut instance = fresh();
            let source = "api.on('onDayStart', p => { var s = 0; for (var i = 0; i < 100; i++) s += i; return [{ type: 'message', text: String(s) }]; })";
            init(instance.as_mut(), r#"["onDayStart"]"#, source).unwrap();
            let init_used = instance.fuel_used(1 << 40);
            instance.set_fuel(1 << 40);
            dispatch(instance.as_mut(), "onDayStart", "{}").unwrap();
            (init_used, instance.fuel_used(1 << 40))
        };
        let first = used();
        assert!(first.0 > 0 && first.1 > 0);
        assert_eq!(first, used());
    }
}
