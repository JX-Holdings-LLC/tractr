//! Plugin conditions (#239): `api.condition(name, (args, state, context) => boolean)`, asked
//! synchronously whenever the engine evaluates a `plugin` condition (events, dialogue options,
//! NPC lines, quests, mail, schedules, actions…).
//!
//! [`PluginConditionHost`] implements [`farm_sim::PluginConditions`] with instances of their
//! own: every plugin that declares conditions gets one more sandbox instance, granted only its
//! `condition:` hooks, so its hook handlers' JavaScript state never mixes in. Conditions are
//! meant to be pure:
//!
//! - their answer is `[boolean]`; mutations are impossible (there is nowhere for them to go);
//! - each call has [`CONDITION_FUEL`];
//! - they read the game through the read API like any handler, at the state being evaluated;
//! - a condition that throws, runs out of fuel or answers something else is **false**, and the
//!   failure is noted once per message in the plugin errors (the debug drawer);
//! - a condition no running plugin defines (its pack is off or missing) is false.
//!
//! A condition that keeps JavaScript state between calls breaks determinism (the instance
//! starts over when the game loads); docs/PLUGINS.md says so.

use crate::host::{PluginHostOptions, WasmPluginHost};
use crate::payload::to_engine_json;
use crate::reads::GameView;
use crate::spec::PluginSpec;
use crate::{PluginError, PluginErrorKind};
use farm_sim::events::ConditionScope;
use farm_sim::hooks::extension_hooks;
use farm_sim::schema::GameState;
use farm_sim::EngineContext;
use serde_json::{json, Value};
use std::collections::BTreeSet;
use std::fmt;
use std::sync::{Arc, Mutex};

/// Fuel per condition call: a fifth of a hook handler's (about 8–20 ms in a release build).
pub const CONDITION_FUEL: u64 = 10_000_000;

/// Fuel per decision call (#247): a condition's.
pub const DECISION_FUEL: u64 = CONDITION_FUEL;

/// Distinct condition and decision errors remembered for reporting each once.
const MAX_SEEN_ERRORS: usize = 256;

/// The hook a decision is asked through: `decide:<name>`.
pub const DECISION_HOOK_PREFIX: &str = "decide:";

/// The sandbox instances that answer conditions and decisions, shared by the two hosts.
struct PureHost {
    host: Mutex<WasmPluginHost>,
    errors: Arc<Mutex<Vec<PluginError>>>,
    seen: Mutex<BTreeSet<String>>,
    /// `(plugin, hook)` pairs found to have no handler: not asked again.
    silent: Mutex<BTreeSet<(String, String)>>,
    /// The plugins in the order decisions ask them: packs in load order, then project scripts.
    order: Vec<PluginSpec>,
}

impl fmt::Debug for PureHost {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PureHost").field("host", &self.host).finish_non_exhaustive()
    }
}

impl PureHost {
    fn new(specs: &[PluginSpec], options: &PluginHostOptions) -> Option<Arc<Self>> {
        let specs: Vec<PluginSpec> = specs
            .iter()
            .filter_map(|spec| {
                let hooks: Vec<String> = spec
                    .granted_hooks
                    .iter()
                    .filter(|hook| {
                        hook.starts_with(extension_hooks::CONDITION) || hook.starts_with(DECISION_HOOK_PREFIX)
                    })
                    .cloned()
                    .collect();
                (spec.trusted || !hooks.is_empty()).then(|| PluginSpec {
                    granted_hooks: hooks,
                    granted_minigames: Vec::new(),
                    ..spec.clone()
                })
            })
            .collect();
        if specs.is_empty() {
            return None;
        }
        let mut order: Vec<PluginSpec> = specs.iter().filter(|spec| !spec.trusted).cloned().collect();
        order.extend(specs.iter().filter(|spec| spec.trusted).cloned());
        // No budget windows here: this host never starts one (`begin_window`), and whether a
        // condition holds must not depend on how often the UI asked (each call keeps its own
        // CONDITION_FUEL and the strikes).
        let options = PluginHostOptions {
            fuel_per_call: CONDITION_FUEL,
            fuel_per_window: u64::MAX,
            script_budgets: options
                .script_budgets
                .map(|budgets| crate::ScriptBudgets { fuel_per_window: u64::MAX, ..budgets }),
            ..options.clone()
        };
        Some(Arc::new(Self {
            host: Mutex::new(WasmPluginHost::new(specs, options)),
            errors: Arc::new(Mutex::new(Vec::new())),
            seen: Mutex::new(BTreeSet::new()),
            silent: Mutex::new(BTreeSet::new()),
            order,
        }))
    }

    /// Note `error` once per message. The messages are the plugin's own text, so the set of
    /// those seen starts over once it holds [`MAX_SEEN_ERRORS`]: a plugin throwing a new
    /// message every tick would otherwise grow it for the whole session.
    fn note(&self, error: PluginError) {
        let fresh = self.seen.lock().is_ok_and(|mut seen| {
            if seen.len() >= MAX_SEEN_ERRORS {
                seen.clear();
            }
            seen.insert(format!("{}|{}", error.plugin_id, error.message))
        });
        if fresh {
            if let Ok(mut errors) = self.errors.lock() {
                errors.push(error);
            }
        }
    }
}

/// The engine's answer to plugin conditions; install it as `EngineContext::plugin_conditions`.
#[derive(Debug)]
pub struct PluginConditionHost {
    pure: Arc<PureHost>,
}

/// The engine's answer to decision hooks (#247); install it as `EngineContext::decisions`.
/// It shares its sandbox instances with the [`PluginConditionHost`] it was made from.
#[derive(Debug)]
pub struct PluginDecisionHost {
    pure: Arc<PureHost>,
}

impl PluginConditionHost {
    /// A condition host for the plugins of `specs` that define conditions or decisions (and
    /// project scripts, which may); `None` when none does.
    pub fn new(specs: &[PluginSpec], options: &PluginHostOptions) -> Option<Self> {
        PureHost::new(specs, options).map(|pure| Self { pure })
    }

    /// The decision host over the same instances.
    pub fn decisions(&self) -> PluginDecisionHost {
        PluginDecisionHost { pure: Arc::clone(&self.pure) }
    }

    /// Where failures go: the runtime drains them into its recent errors
    /// ([`crate::PluginRuntime::attach_condition_errors`]).
    pub fn errors(&self) -> Arc<Mutex<Vec<PluginError>>> {
        Arc::clone(&self.pure.errors)
    }

    fn note(&self, error: PluginError) {
        self.pure.note(error);
    }

    /// Ask condition `name` (`packId:name`, or a project script's plain name) with `args`.
    pub fn ask(&self, ctx: &EngineContext, state: &GameState, name: &str, args: &Value, context: Value) -> bool {
        let hook = format!("{}{name}", extension_hooks::CONDITION);
        let payload = to_engine_json(&json!({ "args": args, "context": context }));
        let game = GameView { ctx, state };
        // A condition asked from inside a condition or a decision (a read that evaluates one)
        // finds the sandbox busy: it is false.
        let Ok(mut host) = self.pure.host.try_lock() else { return false };
        let answer = host.call_value(&hook, &payload, Some(game), Some(CONDITION_FUEL));
        let init_errors = host.init_errors().to_vec();
        let owner = host.specs().find(|spec| spec.is_granted(&hook)).map(|spec| spec.id.clone());
        drop(host);
        let failed = |plugin_id: String, message: String| PluginError {
            plugin_id,
            kind: PluginErrorKind::Threw,
            message,
            hook: Some(hook.clone()),
        };
        for error in init_errors {
            self.note(error);
        }
        match answer {
            None => {
                self.note(failed(
                    name.split_once(':').map_or("(project)", |(pack, _)| pack).to_owned(),
                    format!("condition {name} is false: no running plugin defines it (is its pack turned off?)"),
                ));
                false
            }
            Some(Ok(Value::Array(items))) if items.len() == 1 && items[0].is_boolean() => items[0] == Value::Bool(true),
            Some(Ok(other)) => {
                self.note(failed(
                    owner.unwrap_or_default(),
                    format!("condition {name} is false: it answered {}", crate::clip(&other.to_string(), 120)),
                ));
                false
            }
            Some(Err(error)) => {
                self.note(PluginError { message: format!("condition {name} is false: {}", error.message), ..error });
                false
            }
        }
    }
}

use crate::host::PluginHost as _;

impl farm_sim::PluginConditions for PluginConditionHost {
    fn holds(
        &self,
        ctx: &EngineContext,
        state: &GameState,
        condition: &str,
        args: &Value,
        scope: &ConditionScope<'_>,
    ) -> bool {
        let context = json!({
            "npcId": scope.speaker,
            "x": scope.pos.map(|pos| pos.x),
            "y": scope.pos.map(|pos| pos.y),
        });
        self.ask(ctx, state, condition, args, context)
    }
}

impl farm_sim::decisions::PluginDecisions for PluginDecisionHost {
    fn deciders(&self, decision: &str) -> Vec<String> {
        let hook = format!("{DECISION_HOOK_PREFIX}{decision}");
        let Ok(silent) = self.pure.silent.lock() else { return Vec::new() };
        self.pure
            .order
            .iter()
            .filter(|spec| spec.is_granted(&hook) && !silent.contains(&(spec.id.clone(), hook.clone())))
            .map(|spec| spec.id.clone())
            .collect()
    }

    fn ask(
        &self,
        ctx: &EngineContext,
        state: &GameState,
        decision: &str,
        plugin_id: &str,
        proposal: &Value,
    ) -> farm_sim::decisions::DecisionReply {
        use farm_sim::decisions::DecisionReply;
        let hook = format!("{DECISION_HOOK_PREFIX}{decision}");
        let payload = to_engine_json(&json!({ "proposal": proposal }));
        let game = GameView { ctx, state };
        // A decision asked while the sandbox answers another (a read that quotes a price): the
        // engine's own answer stands.
        let Ok(mut host) = self.pure.host.try_lock() else { return DecisionReply::NoHandler };
        let answer = host.call_value_of(Some(plugin_id), &hook, &payload, Some(game), Some(DECISION_FUEL));
        let init_errors = host.init_errors().to_vec();
        drop(host);
        for error in init_errors {
            self.pure.note(error);
        }
        match answer {
            None => {
                if let Ok(mut silent) = self.pure.silent.lock() {
                    silent.insert((plugin_id.to_owned(), hook));
                }
                DecisionReply::NoHandler
            }
            Some(Ok(Value::Array(mut items))) if items.len() == 1 => match items.remove(0) {
                Value::Null => DecisionReply::Pass,
                answer => DecisionReply::Answer(answer),
            },
            Some(Ok(other)) => DecisionReply::Answer(other),
            Some(Err(error)) => {
                let message = error.message.clone();
                self.pure.note(PluginError {
                    message: format!("decision {decision} keeps the game's answer: {}", error.message),
                    ..error
                });
                DecisionReply::Failed(message)
            }
        }
    }

    fn refused(&self, decision: &str, plugin_id: &str, message: &str) {
        self.pure.note(PluginError {
            plugin_id: plugin_id.to_owned(),
            kind: PluginErrorKind::Threw,
            message: message.to_owned(),
            hook: Some(format!("{DECISION_HOOK_PREFIX}{decision}")),
        });
    }
}
