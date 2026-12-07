//! Decision hooks (#247): the points where the engine asks the game's code what a rule decides
//! *before* it takes effect, instead of telling it afterwards.
//!
//! A decision has a name ([`decision_names`]), a **proposal** (a JSON object: what the engine
//! would do by itself, with what it is about) and **decided fields** a plugin may answer. The
//! engine asks every plugin that answers the decision, one after another, in load order (the
//! packs in the game's load order, then the project's scripts); each sees the proposal as the
//! ones before it left it, so the last valid answer wins and the game's own scripts have the
//! final say. An answer that throws, runs out of budget or names something the game does not
//! have changes nothing: the proposal stays as it was, and the host notes why.
//!
//! Decisions are pure. A handler reads the game as it is at the decision point and answers; it
//! cannot change anything else, and the engine uses its answer at once, so nothing has to be
//! undone afterwards. Like plugin conditions, decisions are asked again when a command log is
//! replayed, so a replay of a game that uses them needs its plugins.
//!
//! | Decision | Asked | Proposal | Decided |
//! |---|---|---|---|
//! | `weather` | As a night begins, before it waters or damages anything | `weatherId`, `rolled`, `day`, `season`, `year` (the new day's) | `weatherId` |
//! | `growth` | As a night begins, once per crop type in each scene | `cropType`, `sceneId`, `day`, `season`, `weatherId`, `grows`, `withers` | `grows`, `withers` |
//! | `price` | Whenever a shop quotes a price | `shopId`, `itemId`, `selling`, `base`, `price` | `price` |
//! | `depletion` | When the player's energy runs out, and while they stand at zero | `consequence`, `sceneId` | `consequence` |

use crate::engine_types::EngineContext;
use crate::schema::GameState;
use crate::trace::TraceDetail;
use serde_json::{Map, Value};

/// The decisions the engine asks.
pub mod decision_names {
    /// The new day's weather, before the night uses it.
    pub const WEATHER: &str = "weather";
    /// Whether a crop type grows, and whether it withers, in a scene tonight.
    pub const GROWTH: &str = "growth";
    /// The price a shop quotes for an item.
    pub const PRICE: &str = "price";
    /// What running out of energy does.
    pub const DEPLETION: &str = "depletion";
    /// Every decision, in the order the documentation lists them.
    pub const ALL: [&str; 4] = [WEATHER, GROWTH, PRICE, DEPLETION];
}

/// What running out of energy does ([`decision_names::DEPLETION`]).
pub mod depletion_consequences {
    /// The player falls: the day ends with the collapse penalty.
    pub const COLLAPSE: &str = "collapse";
    /// The player is worn out: the day goes on, and nothing that costs energy works.
    pub const WORN_OUT: &str = "wornOut";
}

/// The most a `price` decision may answer, in whole gold.
pub const MAX_DECIDED_PRICE: i64 = 1_000_000_000;

/// What one plugin said to a decision.
#[derive(Debug, Clone, PartialEq)]
pub enum DecisionReply {
    /// It has no handler for this decision after all: it is not asked again.
    NoHandler,
    /// No opinion: its handler answered nothing.
    Pass,
    /// Its answer (any JSON; the engine reads the decided fields of an object).
    Answer(Value),
    /// It failed (threw, overran its budget): the host has noted the error already.
    Failed(String),
}

/// Answers decisions synchronously while the engine runs. The plugin host implements it with
/// sandboxed instances that only run conditions and decisions; a game without one decides
/// everything by itself. Implementations must be deterministic: an answer may depend only on
/// the decision, its proposal, the content and the state.
pub trait PluginDecisions: Send + std::fmt::Debug {
    /// The plugins that answer `decision`, in the order they are asked.
    fn deciders(&self, decision: &str) -> Vec<String>;

    /// Ask `plugin_id` about `decision` with the proposal as it stands.
    fn ask(
        &self,
        ctx: &EngineContext,
        state: &GameState,
        decision: &str,
        plugin_id: &str,
        proposal: &Value,
    ) -> DecisionReply;

    /// The engine refused `plugin_id`'s answer to `decision` (a weather the game does not have,
    /// a price that is not a number): keep `message` with the plugin's errors.
    fn refused(&self, decision: &str, plugin_id: &str, message: &str);
}

/// Whether some plugin answers `decision` (so the engine can skip building a proposal).
pub fn decided(ctx: &EngineContext, decision: &str) -> bool {
    ctx.decisions.as_ref().is_some_and(|host| !host.deciders(decision).is_empty())
}

/// Takes one field of an answer into the proposal, or says why it cannot be used.
pub type Accept<'a> = dyn Fn(&mut Map<String, Value>, &str, &Value) -> Result<(), String> + 'a;

/// Ask `decision`: every decider in order sees `proposal` and may change its decided fields
/// through `accept`, which takes the proposal and one decided field of an answer, checks it,
/// and either writes it into the proposal or says why not. Returns the proposal as decided.
pub fn decide(
    ctx: &EngineContext,
    state: &GameState,
    decision: &str,
    subject: &str,
    proposal: Value,
    fields: &[&str],
    accept: &Accept<'_>,
) -> Value {
    let Some(host) = ctx.decisions.as_ref() else { return proposal };
    let deciders = host.deciders(decision);
    if deciders.is_empty() {
        return proposal;
    }
    let Value::Object(mut current) = proposal else { return proposal };
    let before = current.clone();
    let mut details = Vec::new();
    let mut asked = false;
    for plugin_id in &deciders {
        let view = Value::Object(current.clone());
        let reply = host.ask(ctx, state, decision, plugin_id, &view);
        asked |= reply != DecisionReply::NoHandler;
        match reply {
            DecisionReply::NoHandler => {}
            DecisionReply::Pass => details.push(TraceDetail::note(format!("{plugin_id} had no opinion"))),
            DecisionReply::Failed(message) => {
                details.push(TraceDetail::failed(format!("{plugin_id} failed, so its answer was left out: {message}")));
            }
            DecisionReply::Answer(Value::Object(answer)) => {
                let mut said = Vec::new();
                for field in fields {
                    let Some(value) = answer.get(*field) else { continue };
                    match accept(&mut current, field, value) {
                        Ok(()) => said.push(format!("{field} = {value}")),
                        Err(reason) => {
                            let message = format!("decision {decision}: {field} {value} was refused: {reason}");
                            host.refused(decision, plugin_id, &message);
                            details.push(TraceDetail::failed(format!("{plugin_id}: {message}")));
                        }
                    }
                }
                if said.is_empty() {
                    details.push(TraceDetail::note(format!("{plugin_id} answered none of: {}", fields.join(", "))));
                } else {
                    details.push(TraceDetail::passed(format!("{plugin_id} answered {}", said.join(", "))));
                }
            }
            DecisionReply::Answer(other) => {
                let message = format!("decision {decision}: the answer must be an object, not {other}");
                host.refused(decision, plugin_id, &message);
                details.push(TraceDetail::failed(format!("{plugin_id}: {message}")));
            }
        }
    }
    if asked && ctx.tracing() {
        let changed: Vec<String> = fields
            .iter()
            .filter(|field| before.get(**field) != current.get(**field))
            .map(|field| {
                format!(
                    "{field}: {} → {}",
                    before.get(*field).unwrap_or(&Value::Null),
                    current.get(*field).unwrap_or(&Value::Null)
                )
            })
            .collect();
        let (result, summary) = if changed.is_empty() {
            ("default", format!("The {decision} decision kept the game's own answer"))
        } else {
            ("decided", format!("The {decision} decision changed {}", changed.join(", ")))
        };
        let name = if subject.is_empty() { decision.to_owned() } else { format!("{decision}:{subject}") };
        ctx.trace(state, crate::trace::kinds::DECISION, &name, result, summary, details);
    }
    Value::Object(current)
}

/// A decided boolean field.
pub fn accept_bool(proposal: &mut Map<String, Value>, field: &str, value: &Value) -> Result<(), String> {
    if !value.is_boolean() {
        return Err("it must be true or false".to_owned());
    }
    proposal.insert(field.to_owned(), value.clone());
    Ok(())
}

/// What running out of energy does to the player now: the game's rule, unless a `depletion`
/// decision says otherwise. `true`: the player collapses; `false`: they are worn out.
pub fn exhaustion_collapses(ctx: &EngineContext, state: &GameState) -> bool {
    let by_rule = crate::schema::Rules::of(&ctx.content.settings).exhaustion_collapses;
    if !decided(ctx, decision_names::DEPLETION) {
        return by_rule;
    }
    let word = |collapses: bool| {
        if collapses {
            depletion_consequences::COLLAPSE
        } else {
            depletion_consequences::WORN_OUT
        }
    };
    let proposal = serde_json::json!({ "consequence": word(by_rule), "sceneId": state.player.scene_id });
    let answer =
        decide(ctx, state, decision_names::DEPLETION, "", proposal, &["consequence"], &|proposal, field, value| {
            match value.as_str() {
                Some(depletion_consequences::COLLAPSE | depletion_consequences::WORN_OUT) => {
                    proposal.insert(field.to_owned(), value.clone());
                    Ok(())
                }
                _ => Err("it must be \"collapse\" or \"wornOut\"".to_owned()),
            }
        });
    answer.get("consequence").and_then(Value::as_str) == Some(depletion_consequences::COLLAPSE)
}

/// The price `shop_id` quotes for `item_id` after the `price` decision: `price` is what the
/// shop's own modifiers came to, `base` what they started from.
pub fn decided_price(
    ctx: &EngineContext,
    state: &GameState,
    shop_id: &str,
    item_id: &str,
    selling: bool,
    base: i64,
    price: i64,
) -> i64 {
    if !decided(ctx, decision_names::PRICE) {
        return price;
    }
    let proposal = serde_json::json!({
        "shopId": shop_id, "itemId": item_id, "selling": selling, "base": base, "price": price,
    });
    let subject = format!("{shop_id}/{item_id}");
    let answer = decide(
        ctx,
        state,
        decision_names::PRICE,
        &subject,
        proposal,
        &["price"],
        &|proposal, field, value| match value.as_i64() {
            Some(gold) if (0..=MAX_DECIDED_PRICE).contains(&gold) => {
                proposal.insert(field.to_owned(), Value::from(gold));
                Ok(())
            }
            _ => Err(format!("it must be a whole number of gold from 0 to {MAX_DECIDED_PRICE}")),
        },
    );
    answer.get("price").and_then(Value::as_i64).unwrap_or(price)
}
