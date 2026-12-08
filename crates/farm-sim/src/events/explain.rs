//! Conditions in words, for the trace (#248): what each condition wanted and what the game
//! held when it was checked. Only called with the trace on; everything here reads the state
//! and nothing else, so explaining a condition never changes a game.

use super::{condition_holds, flag_value, variable_number, variable_text, ConditionScope};
use crate::engine_types::EngineContext;
use crate::schema::{EventCondition, GameState};
use crate::trace::{kinds, TraceDetail};
use crate::units;
use serde_json::Value;

/// One line per condition, in order, each marked with whether it holds.
pub fn conditions(
    ctx: &EngineContext,
    state: &GameState,
    conditions: &[EventCondition],
    scope: &ConditionScope<'_>,
) -> Vec<TraceDetail> {
    let mut lines = Vec::new();
    for condition in conditions {
        explain(ctx, state, condition, scope, 0, &mut lines);
    }
    lines
}

fn explain(
    ctx: &EngineContext,
    state: &GameState,
    condition: &EventCondition,
    scope: &ConditionScope<'_>,
    depth: usize,
    lines: &mut Vec<TraceDetail>,
) {
    let holds = condition_holds(ctx, state, condition, scope);
    let indent = "  ".repeat(depth);
    let group = |word: &str, inner: &[EventCondition], lines: &mut Vec<TraceDetail>| {
        lines.push(TraceDetail::check(holds, format!("{indent}{word}:")));
        if depth < 4 {
            for condition in inner {
                explain(ctx, state, condition, scope, depth + 1, lines);
            }
        }
    };
    match condition {
        EventCondition::All { conditions } => group("all of", conditions, lines),
        EventCondition::Any { conditions } => group("any of", conditions, lines),
        EventCondition::Not { conditions } => group("none of", conditions, lines),
        other => {
            lines.push(TraceDetail::check(holds, format!("{indent}{}", describe(ctx, state, other, scope, holds))))
        }
    }
}

/// A thousandths value as the number a creator typed.
fn milli(value: i64) -> String {
    let one = i64::from(units::MILLI_ONE);
    if value % one == 0 {
        return (value / one).to_string();
    }
    let sign = if value < 0 { "-" } else { "" };
    let fraction = format!("{:03}", (value % one).abs());
    format!("{sign}{}.{}", (value / one).abs(), fraction.trim_end_matches('0'))
}

fn range<T: std::fmt::Display>(min: Option<T>, max: Option<T>) -> String {
    match (min, max) {
        (Some(min), Some(max)) => format!("from {min} to {max}"),
        (Some(min), None) => format!("at least {min}"),
        (None, Some(max)) => format!("at most {max}"),
        (None, None) => "any".to_owned(),
    }
}

/// `condition` and what the game holds, in a sentence.
fn describe(
    ctx: &EngineContext,
    state: &GameState,
    condition: &EventCondition,
    scope: &ConditionScope<'_>,
    holds_now: bool,
) -> String {
    match condition {
        EventCondition::HasItem { item_id, quantity } => {
            let held = state
                .player
                .inventory
                .iter()
                .filter(|slot| slot.item.id == *item_id)
                .fold(0_u64, |sum, slot| sum + u64::from(slot.quantity));
            format!("has {quantity} of {item_id}: the player has {held}")
        }
        EventCondition::Flag { flag, value } => {
            let now = match flag_value(state, flag) {
                None => "not set".to_owned(),
                Some(held) => format!("{held}"),
            };
            format!("flag {flag} is {}: it is {now}", if *value { "set" } else { "not set" })
        }
        EventCondition::Variable { name, compare, value, text } => match text {
            Some(text) => format!("variable {name} {compare} \"{text}\": it is \"{}\"", variable_text(state, name)),
            None => {
                let number = match crate::properties::definition(&ctx.content, super::property_id(name)) {
                    Some(_) => crate::properties::read(ctx, state, name),
                    None => Some(variable_number(state, name)),
                };
                let now = number.map_or_else(|| "not there (read as 0)".to_owned(), milli);
                format!("variable {name} {compare} {}: it is {now}", milli(value.unwrap_or(0)))
            }
        },
        EventCondition::Money { min } => format!("money at least {min}: the player has {}", state.player.money),
        EventCondition::Season { seasons } => {
            format!("season is one of {}: it is {}", seasons.join(", "), state.clock.season)
        }
        EventCondition::Weather { weather_ids } => {
            format!("weather is one of {}: it is {}", weather_ids.join(", "), state.clock.weather_id)
        }
        EventCondition::Scene { scene_ids } => {
            format!("the player is in one of {}: they are in {}", scene_ids.join(", "), state.player.scene_id)
        }
        EventCondition::DayRange { min_day, max_day } => {
            format!("day {}: it is day {}", range(*min_day, *max_day), state.clock.day)
        }
        EventCondition::YearRange { min_year, max_year } => {
            format!("year {}: it is year {}", range(*min_year, *max_year), state.clock.year)
        }
        EventCondition::DayOfSeason { min_day, max_day } => {
            let day = crate::game_time::clock_date(&ctx.content.settings.calendar, &state.clock).day_of_season;
            format!("day of the season {}: it is {day}", range(*min_day, *max_day))
        }
        EventCondition::TimeOfDay { min_minute, max_minute } => {
            let clock = |micro: u32| {
                let minute = units::whole_minute(micro);
                format!("{}:{:02}", minute / 60, minute % 60)
            };
            format!(
                "time from {} to {}: it is {}",
                clock(*min_minute),
                clock(*max_minute),
                clock(state.clock.time_minutes)
            )
        }
        EventCondition::QuestStatus { quest_id, status } => {
            let now = state.quests.get(quest_id).map_or("not-started", |progress| progress.status.as_str());
            format!("quest {quest_id} is {status}: it is {now}")
        }
        EventCondition::Friendship { npc_id, min } => {
            let now = state.social.get(npc_id).map_or(0, |social| social.friendship);
            format!("friendship with {npc_id} at least {min}: it is {now}")
        }
        EventCondition::Hearts { npc_id, min, max } => {
            let who = if npc_id.is_empty() { scope.speaker.unwrap_or("") } else { npc_id };
            let now = crate::social::hearts(crate::social::friendship_with(state, who));
            format!(
                "hearts with {} {}: there are {now}",
                if who.is_empty() { "(nobody)" } else { who },
                range(*min, *max)
            )
        }
        EventCondition::Chance { .. } => {
            format!("{}: today's roll {}", compact(condition), if holds_now { "came up" } else { "did not come up" })
        }
        EventCondition::Plugin { condition: name, args } => {
            let answer = if ctx.plugin_conditions.is_none() {
                "no script or plugin is running to answer it"
            } else if holds_now {
                "the code answered true"
            } else {
                "the code answered false (or failed: see the script errors)"
            };
            format!("code condition {name} {args}: {answer}")
        }
        EventCondition::EnterTile { .. } | EventCondition::InteractTile { .. } => {
            let at = scope.pos.map_or_else(|| "no tile".to_owned(), |pos| format!("{},{}", pos.x, pos.y));
            format!("{}: the tile was {at}", compact(condition))
        }
        other => compact(other),
    }
}

/// A condition without words of its own: its type and fields as written in the project.
fn compact(condition: &EventCondition) -> String {
    match serde_json::to_value(condition) {
        Ok(Value::Object(mut fields)) => {
            let kind = fields.remove("type").and_then(|kind| kind.as_str().map(str::to_owned)).unwrap_or_default();
            let rest: Vec<String> = fields.iter().map(|(key, value)| format!("{key} {value}")).collect();
            if rest.is_empty() {
                kind
            } else {
                format!("{kind} ({})", rest.join(", "))
            }
        }
        _ => "a condition".to_owned(),
    }
}

/// What the flag or variable `name` holds, for [`trace_change`]; `None` with the trace off.
pub fn traced_value(ctx: &EngineContext, state: &GameState, name: &str) -> Option<Option<Value>> {
    ctx.tracing().then(|| flag_value(state, name).cloned())
}

/// Tell the trace that `name` changed from `before` ([`traced_value`]) to what it holds now.
pub fn trace_change(ctx: &EngineContext, state: &GameState, name: &str, before: Option<Option<Value>>) {
    let Some(before) = before else { return };
    let after = flag_value(state, name).cloned();
    let show = |value: &Option<Value>| value.as_ref().map_or_else(|| "not set".to_owned(), Value::to_string);
    let (result, summary) = if before == after {
        ("unchanged", format!("{name} was set to {} again", show(&after)))
    } else {
        ("changed", format!("{name} changed from {} to {}", show(&before), show(&after)))
    };
    ctx.trace(state, kinds::VARIABLE, name, result, summary, Vec::new());
}
