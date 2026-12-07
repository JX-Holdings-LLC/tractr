//! Wiring a plugin host to an engine session (port of the C# `PluginBridge`).

use crate::conditions::PluginConditionHost;
use crate::host::{PluginHost, PluginHostOptions, WasmPluginHost};
use crate::payload::{effect_events, hook_payload_json};
use crate::queue::{PluginMutationQueue, QueuedPluginMutation};
use crate::reads::GameView;
use crate::spec::{plugin_specs_from_project, PluginSpec};
use crate::{PluginError, PluginErrorKind};
use farm_sim::effects::Effect;
use farm_sim::hooks::hook_names;
use farm_sim::schema::GameProject;
use farm_sim::{Command, HookEvent};
use std::collections::VecDeque;

/// How many recent errors [`PluginRuntime::recent_errors`] keeps.
pub const MAX_RECENT_ERRORS: usize = 100;

/// Ticks per plugin budget window ([`crate::PluginHostOptions::fuel_per_window`]): one second
/// of game time. Windows follow the game clock, not frames, so budgets do not depend on the
/// frame rate.
pub const BUDGET_WINDOW_TICKS: u64 = farm_sim::engine::TICKS_PER_SECOND as u64;

/// Connects a plugin host to the hook events an engine step produced, the way the web app,
/// the exported game shell and the C# `PluginBridge` do.
///
/// A session:
///
/// 1. before each tick, calls [`PluginRuntime::begin_tick`] and [`PluginRuntime::drain`], and
///    applies each drained command through [`farm_sim::apply_command`] (and the command log);
/// 2. after each step (a tick, an input command, a drained command), passes the step's hook
///    events (`EngineContext::drain_hook_events`) and effects to
///    [`PluginRuntime::handle_step_at`], with the step's depth: 0 for ticks and input, the
///    drained mutation's depth + 1 for a drained command.
///
/// So a mutation answering tick `k` applies right before tick `k + 1`, whatever the frame
/// size, and the same input reaches the same state at 30 fps and at 144 fps. Plugins answer
/// only through the queue, so their mutations enter the command log at well-defined points
/// and replays of that log need no plugins. Only hooks some plugin is granted are dispatched.
///
/// Feedback loops are bounded: steps caused by plugin mutations do not dispatch `onCommand` or
/// `onEffect`, and mutations [`PluginRuntime::MAX_MUTATION_DEPTH`] levels deep are dropped.
///
/// `onWeatherRoll` is dispatched like any other hook, after the step: plugins never answer it
/// synchronously (the web and C# bridges return nothing from their listeners), so no
/// `WeatherRollListener` is installed. A `setWeather` answer changes the weather after the
/// night's watering and storm damage already used the rolled one.
#[derive(Debug)]
pub struct PluginRuntime<H: PluginHost = WasmPluginHost> {
    host: H,
    hook_names: Vec<String>,
    /// The plugins granted `onLoad`, in spec order.
    load_listeners: Vec<String>,
    queue: PluginMutationQueue,
    recent_errors: VecDeque<PluginError>,
    window: Option<u64>,
    /// A project script hears every hook (#241).
    any_trusted: bool,
    /// Failures of plugin conditions, drained into the recent errors (#239).
    condition_errors: Option<std::sync::Arc<std::sync::Mutex<Vec<PluginError>>>>,
    /// The specs the host was built from (to build a condition host).
    specs: Vec<PluginSpec>,
    /// The decision host made with the last condition host, until a session takes it.
    decision_host: Option<crate::PluginDecisionHost>,
}

impl PluginRuntime<WasmPluginHost> {
    /// A sandboxed runtime for a project's enabled plugins (C# `PluginBridge.CreateEngineContext`).
    /// `None` when no enabled pack ships plugins.
    pub fn from_project(project: &GameProject, options: PluginHostOptions) -> Option<Self> {
        let specs = plugin_specs_from_project(project);
        if specs.is_empty() {
            return None;
        }
        let options = PluginHostOptions {
            script_budgets: Some(crate::ScriptBudgets::from_settings(project.settings.scripts.as_ref(), &options)),
            ..options
        };
        let host = WasmPluginHost::new(specs.clone(), options);
        Some(Self::new(host, &specs))
    }

    /// A condition host for this runtime's plugins (#239), to install as the engine's
    /// `plugin_conditions`; its failures join this runtime's recent errors. `None` when no
    /// plugin defines conditions.
    pub fn condition_host(&mut self) -> Option<PluginConditionHost> {
        let host = PluginConditionHost::new(&self.specs, self.host.options())?;
        self.condition_errors = Some(host.errors());
        self.decision_host = Some(host.decisions());
        Some(host)
    }

    /// The decision host over the instances of the last [`Self::condition_host`] (#247), to
    /// install as the engine's `decisions`. Once per condition host.
    pub fn decision_host(&mut self) -> Option<crate::PluginDecisionHost> {
        self.decision_host.take()
    }
}

impl<H: PluginHost> PluginRuntime<H> {
    /// Mutations at this depth are dropped: a game step's answers are depth 0, answers to the
    /// steps those cause are depth 1, and so on, so a chain of plugin reactions ends after
    /// three links.
    pub const MAX_MUTATION_DEPTH: u32 = 3;

    /// Wrap `host`, which was built from `specs`. The host's init errors become the first
    /// recent errors.
    pub fn new(host: H, specs: &[PluginSpec]) -> Self {
        // TS: [...new Set(specs.flatMap(spec => spec.grantedHooks))], first-appearance order.
        let mut hook_names: Vec<String> = Vec::new();
        for hook in specs.iter().flat_map(|spec| &spec.granted_hooks) {
            if !hook_names.contains(hook) {
                hook_names.push(hook.clone());
            }
        }
        let load_listeners =
            specs.iter().filter(|spec| spec.is_granted(hook_names::ON_LOAD)).map(|spec| spec.id.clone()).collect();
        let mut runtime = Self {
            host,
            hook_names,
            load_listeners,
            queue: PluginMutationQueue::new(),
            recent_errors: VecDeque::new(),
            window: None,
            any_trusted: specs.iter().any(|spec| spec.trusted),
            condition_errors: None,
            specs: specs.to_vec(),
            decision_host: None,
        };
        let init_errors = runtime.host.init_errors().to_vec();
        runtime.record(&init_errors);
        runtime
    }

    /// The hooks some plugin is granted, in first-appearance order. Nothing else is dispatched.
    pub fn hook_names(&self) -> &[String] {
        &self.hook_names
    }

    /// Whether some plugin is granted `hook`.
    pub fn listens_to(&self, hook: &str) -> bool {
        self.any_trusted
            || hook == farm_sim::hooks::extension_hooks::TIMER
            || self.hook_names.iter().any(|name| name == hook)
    }

    /// Keep the failures of a condition host (built elsewhere) in the recent errors.
    pub fn attach_condition_errors(&mut self, errors: std::sync::Arc<std::sync::Mutex<Vec<PluginError>>>) {
        self.condition_errors = Some(errors);
    }

    /// Move the condition failures noted since the last call into the recent errors.
    pub fn collect_condition_errors(&mut self) -> Vec<PluginError> {
        let errors = match &self.condition_errors {
            Some(shared) => shared.lock().map(|mut errors| std::mem::take(&mut *errors)).unwrap_or_default(),
            None => Vec::new(),
        };
        self.record(&errors);
        errors
    }

    /// The underlying host.
    pub fn host(&self) -> &H {
        &self.host
    }

    /// The underlying host, mutably (to dispatch a hook without queueing, for instance).
    pub fn host_mut(&mut self) -> &mut H {
        &mut self.host
    }

    /// Mutations waiting for [`PluginRuntime::drain`].
    pub fn queue(&self) -> &PluginMutationQueue {
        &self.queue
    }

    /// The most recent errors (init failures, throws, overruns, dropped mutations), oldest
    /// first, at most [`MAX_RECENT_ERRORS`].
    pub fn recent_errors(&self) -> impl ExactSizeIterator<Item = &PluginError> {
        self.recent_errors.iter()
    }

    /// Tell the runtime the game is about to run tick `tick` (the clock's tick before it
    /// advances). Starts a new budget window every [`BUDGET_WINDOW_TICKS`] ticks.
    pub fn begin_tick(&mut self, tick: u64) {
        self.collect_condition_errors();
        let window = tick / BUDGET_WINDOW_TICKS;
        if self.window != Some(window) {
            self.window = Some(window);
            self.host.begin_window();
        }
    }

    /// Dispatch one hook with its payload JSON and queue the results as answers to a game step
    /// (depth 0). Returns the errors this dispatch reported (the C# `ErrorReported` event).
    /// Hooks no plugin is granted are skipped.
    pub fn dispatch(&mut self, hook: &str, payload_json: &str) -> Vec<PluginError> {
        self.dispatch_at(hook, payload_json, 0)
    }

    /// [`PluginRuntime::dispatch`] for a step at `depth`: a step caused by a plugin mutation
    /// (`depth > 0`) does not dispatch `onCommand` or `onEffect`, and its answers are queued
    /// at `depth`, or dropped at [`PluginRuntime::MAX_MUTATION_DEPTH`].
    pub fn dispatch_at(&mut self, hook: &str, payload_json: &str, depth: u32) -> Vec<PluginError> {
        self.dispatch_in(hook, payload_json, depth, None, None)
    }

    /// [`PluginRuntime::dispatch_at`] at a step of `game` (the handlers' reads answer from it),
    /// to the one plugin `only` when given (a timer's owner).
    pub fn dispatch_in(
        &mut self,
        hook: &str,
        payload_json: &str,
        depth: u32,
        game: Option<GameView<'_>>,
        only: Option<&str>,
    ) -> Vec<PluginError> {
        if !self.listens_to(hook) || (depth > 0 && (hook == hook_names::ON_COMMAND || hook == hook_names::ON_EFFECT)) {
            return Vec::new();
        }
        let mut results = match only {
            Some(plugin_id) => self.host.dispatch_to_in(plugin_id, hook, payload_json, game).into_iter().collect(),
            None => self.host.dispatch_in(hook, payload_json, game),
        };
        if depth >= Self::MAX_MUTATION_DEPTH {
            for result in &mut results {
                if !result.mutations.is_empty() {
                    result.mutations.clear();
                    result.errors.push(PluginError {
                        plugin_id: result.plugin_id.clone(),
                        kind: PluginErrorKind::InvalidMutation,
                        message: format!(
                            "mutations dropped: plugin mutations may set off at most {} more steps",
                            Self::MAX_MUTATION_DEPTH
                        ),
                        hook: Some(hook.to_owned()),
                    });
                }
            }
        }
        self.queue.enqueue_at(&results, depth);
        let errors: Vec<PluginError> = results.into_iter().flat_map(|result| result.errors).collect();
        self.record(&errors);
        errors
    }

    /// The game started or loaded: each plugin granted `onLoad` hears it alone, with what it
    /// saved (`saveData`) as `{"data": …}` (`null` when it saved nothing). Answers are queued
    /// like a game step's (M9).
    pub fn restore(&mut self, saved: &indexmap::IndexMap<String, serde_json::Value>) -> Vec<PluginError> {
        self.restore_in(saved, None)
    }

    /// [`PluginRuntime::restore`] with the game the plugins may read.
    pub fn restore_in(
        &mut self,
        saved: &indexmap::IndexMap<String, serde_json::Value>,
        game: Option<GameView<'_>>,
    ) -> Vec<PluginError> {
        // Rebuilds before the game starts or loads hear this `onLoad` anyway.
        self.host.take_rebuilt();
        let listeners = self.load_listeners.clone();
        self.load(&listeners, saved, game)
    }

    /// The plugins the host rebuilt after an overrun since the last call start over with fresh
    /// JavaScript state: each that is granted `onLoad` hears it again, alone, with what it has
    /// saved so far (`saved`: the state's plugin data now). A session calls this at the fixed
    /// point before each tick, after the queued mutations ran, so a plugin's own `saveData`
    /// answers are in `saved`; the `onLoad` answers apply at the next fixed point.
    pub fn restore_rebuilt(&mut self, saved: &indexmap::IndexMap<String, serde_json::Value>) -> Vec<PluginError> {
        self.restore_rebuilt_in(saved, None)
    }

    /// [`PluginRuntime::restore_rebuilt`] with the game the plugins may read.
    pub fn restore_rebuilt_in(
        &mut self,
        saved: &indexmap::IndexMap<String, serde_json::Value>,
        game: Option<GameView<'_>>,
    ) -> Vec<PluginError> {
        let rebuilt = self.host.take_rebuilt();
        if rebuilt.is_empty() {
            return Vec::new();
        }
        let listeners: Vec<String> = self.load_listeners.iter().filter(|id| rebuilt.contains(id)).cloned().collect();
        self.load(&listeners, saved, game)
    }

    fn load(
        &mut self,
        plugin_ids: &[String],
        saved: &indexmap::IndexMap<String, serde_json::Value>,
        game: Option<GameView<'_>>,
    ) -> Vec<PluginError> {
        let mut errors = Vec::new();
        for plugin_id in plugin_ids {
            let data = saved.get(plugin_id).cloned().unwrap_or(serde_json::Value::Null);
            let payload = crate::payload::to_engine_json(&serde_json::json!({ "data": data }));
            let Some(result) = self.host.dispatch_to_in(plugin_id, hook_names::ON_LOAD, &payload, game) else {
                continue;
            };
            self.queue.enqueue_at(std::slice::from_ref(&result), 0);
            errors.extend(result.errors);
        }
        self.record(&errors);
        errors
    }

    /// Dispatch hook events in order (the output of `EngineContext::drain_hook_events` or
    /// `HookBus::drain`). Payloads are the engine-order JSON the other hosts send.
    pub fn dispatch_events(&mut self, events: &[HookEvent]) -> Vec<PluginError> {
        self.dispatch_events_at(events, 0)
    }

    /// [`PluginRuntime::dispatch_events`] for a step at `depth`.
    pub fn dispatch_events_at(&mut self, events: &[HookEvent], depth: u32) -> Vec<PluginError> {
        self.dispatch_events_in(events, depth, None)
    }

    /// [`PluginRuntime::dispatch_events_at`] at a step of `game`: the handlers read the game as
    /// that step left it (#237). A plugin system's event for one plugin (a timer) goes to that
    /// plugin alone.
    pub fn dispatch_events_in(
        &mut self,
        events: &[HookEvent],
        depth: u32,
        game: Option<GameView<'_>>,
    ) -> Vec<PluginError> {
        let mut errors = Vec::new();
        for event in events {
            let hook = event.hook_name();
            if self.listens_to(hook) {
                let only = match event {
                    HookEvent::Extension(extension) => extension.plugin_id.as_deref(),
                    _ => None,
                };
                errors.extend(self.dispatch_in(hook, &hook_payload_json(event), depth, game, only));
            }
        }
        errors
    }

    /// Everything a game step tells plugins, in the order the other hosts use: the engine's
    /// hook events, then one `onEffect` per effect.
    pub fn handle_step(&mut self, events: &[HookEvent], effects: &[Effect]) -> Vec<PluginError> {
        self.handle_step_at(events, effects, 0)
    }

    /// [`PluginRuntime::handle_step`] for a step at `depth` (see [`PluginRuntime::dispatch_at`]).
    pub fn handle_step_at(&mut self, events: &[HookEvent], effects: &[Effect], depth: u32) -> Vec<PluginError> {
        self.handle_step_in(events, effects, depth, None)
    }

    /// [`PluginRuntime::handle_step_at`] at a step of `game` (see
    /// [`PluginRuntime::dispatch_events_in`]).
    pub fn handle_step_in(
        &mut self,
        events: &[HookEvent],
        effects: &[Effect],
        depth: u32,
        game: Option<GameView<'_>>,
    ) -> Vec<PluginError> {
        let mut errors = self.dispatch_events_in(events, depth, game);
        if depth == 0 && self.listens_to(hook_names::ON_EFFECT) {
            errors.extend(self.dispatch_events_in(&effect_events(effects), depth, game));
        }
        errors
    }

    /// Drain queued mutations, with their depth, in arrival order. Run each as a
    /// `pluginMutation` command ([`QueuedPluginMutation::into_command`]) and hand its step to
    /// [`PluginRuntime::handle_step_at`] at the mutation's depth + 1.
    pub fn drain(&mut self) -> Vec<QueuedPluginMutation> {
        self.queue.drain()
    }

    /// Drain queued mutations as `pluginMutation` commands, in arrival order, without their
    /// depth (every step they cause is then a game step for [`PluginRuntime::handle_step`]).
    pub fn drain_commands(&mut self) -> Vec<Command> {
        self.queue.drain().into_iter().map(|queued| queued.into_command()).collect()
    }

    /// Queue mutations a plugin granted `hook` answered outside a dispatch (a screen action,
    /// #240) as a game step's answers, after checking them like any answer.
    pub fn queue_answer(
        &mut self,
        hook: &str,
        raw: &serde_json::Value,
        _game: Option<GameView<'_>>,
    ) -> Vec<PluginError> {
        let Some(result) = self.host.check_answer_for(hook, raw) else { return Vec::new() };
        self.queue.enqueue_at(std::slice::from_ref(&result), 0);
        self.record(&result.errors);
        result.errors
    }

    /// Keep `error` in the recent errors (a pack minigame's failure, for instance), like the
    /// errors of a dispatch.
    pub fn report(&mut self, error: PluginError) {
        self.record(&[error]);
    }

    fn record(&mut self, errors: &[PluginError]) {
        for error in errors {
            if self.recent_errors.len() == MAX_RECENT_ERRORS {
                self.recent_errors.pop_front();
            }
            self.recent_errors.push_back(error.clone());
        }
    }
}
