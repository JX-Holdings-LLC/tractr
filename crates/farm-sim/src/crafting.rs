//! Crafting and machines (port of `Crafting.cs` / crafting.ts).
//!
//! Crafting & machines (M4a). Hand recipes craft instantly; machine recipes load into a placed
//! machine and complete after processingMinutes of game time (absolute-minute comparison makes
//! overnight catch-up automatic).

use crate::effects::{message_levels, Effect};
use crate::engine_types::{Effects, EngineContext};
use crate::events;
use crate::hooks::{HookEvent, RecipeCraftHookPayload};
use crate::inventory;
use crate::messages::{self, Arg, Message};
use crate::mines;
use crate::quests;
use crate::schema::{
    event_triggers, output_qualities, GameState, InventorySlot, MachineProcessing, MachineTypeDefinition, QueuedJob,
    RecipeDefinition, RecipeIngredient, TileMachine,
};
use crate::skills;
use crate::units;
use crate::world::world_movement;
use indexmap::IndexSet;
use serde::Serialize;

/// Why a recipe can't be crafted right now (TS `CraftableStatus.reason`).
pub mod craft_block_reasons {
    pub const LOCKED: &str = "locked";
    pub const INGREDIENTS: &str = "ingredients";
    pub const STATION: &str = "station";
}

/// TS `CraftableStatus`. `reason` is one of [`craft_block_reasons`].
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize)]
pub struct CraftableStatus {
    pub craftable: bool,
    pub reason: Option<String>,
    /// Why it can't be crafted (serialized as its English text).
    pub message: Option<Message>,
    /// For missing ingredients: the first thing still missing, and how many ("Needs 2 more: any
    /// wood.").
    #[serde(skip_serializing_if = "Option::is_none")]
    pub missing: Option<Message>,
}

/// `!string.IsNullOrEmpty(value)`: the string when it is present and non-empty.
fn non_empty(value: Option<&str>) -> Option<&str> {
    value.filter(|s| !s.is_empty())
}

/// Absolute game time since day 1, 00:00, in micro-minutes (24-hour days).
pub fn absolute_minute(state: &GameState) -> i64 {
    absolute_minute_in(units::MINUTES_PER_DAY, state)
}

/// [`absolute_minute`] in days of `day_minutes` minutes (M1).
pub fn absolute_minute_in(day_minutes: u32, state: &GameState) -> i64 {
    (i64::from(state.clock.day) - 1)
        .saturating_mul(i64::from(day_minutes))
        .saturating_mul(i64::from(units::MINUTE))
        .saturating_add(i64::from(state.clock.time_minutes))
}

/// The crafting recipe `recipe_id`.
pub fn recipe_by_id<'a>(ctx: &'a EngineContext, recipe_id: &str) -> Option<&'a RecipeDefinition> {
    ctx.recipe(recipe_id)
}

/// Whether the player meets every requirement of the recipe's `unlock` (skill level, completed
/// quest, season); a recipe without one is always available.
pub fn is_recipe_unlocked(ctx: &EngineContext, state: &GameState, recipe: &RecipeDefinition) -> bool {
    let Some(unlock) = &recipe.unlock else {
        return true;
    };
    if let Some(skill) = &unlock.skill {
        if skills::effective_level(ctx, state, &skill.skill) < skill.level {
            return false;
        }
    }
    if let Some(quest_id) = non_empty(unlock.quest_id.as_deref()) {
        if !state.player.completed_quests.iter().any(|id| id == quest_id) {
            return false;
        }
    }
    if let Some(seasons) = unlock.seasons.as_ref().filter(|seasons| !seasons.is_empty()) {
        if !seasons.contains(&state.clock.season) {
            return false;
        }
    }
    let scope = events::ConditionScope { salt: &recipe.id, ..events::ConditionScope::default() };
    events::conditions_hold(ctx, state, &unlock.conditions, &scope)
}

/// Whether the inventory holds every input, fuel and catalyst of `recipe` in its quantity.
pub fn has_ingredients(ctx: &EngineContext, state: &GameState, recipe: &RecipeDefinition) -> bool {
    plan_craft(ctx, &state.player.inventory, recipe, &[]).is_ok()
}

/// What a recipe takes, and from where: one of a recipe's lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RequirementKind {
    Input,
    Fuel,
    Catalyst,
}

/// The first requirement a craft cannot meet: which list, its place in it, and how many units
/// the inventory still lacks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Shortfall {
    pub kind: RequirementKind,
    pub index: usize,
    pub missing: u32,
}

/// A craft that can go ahead: the inventory once the inputs and fuel are used, the units taken
/// (each with its quality) and the quality the outputs get.
#[derive(Debug, Clone, PartialEq)]
pub struct CraftPlan {
    pub inventory: Vec<InventorySlot>,
    pub used: Vec<RecipeIngredient>,
    pub quality: Option<String>,
}

/// The rank of a crop quality id among the game's tiers (normal, unknown and none: 0).
fn quality_rank(ctx: &EngineContext, quality: Option<&str>) -> usize {
    quality.map_or(0, |quality| ctx.crop_qualities().iter().position(|tier| tier.id == quality).unwrap_or(0))
}

/// Whether `slot` can stand for `requirement`: its item is the requirement's item, one of its
/// alternatives or carries its tag, at its minimum quality or better.
pub fn slot_matches(ctx: &EngineContext, requirement: &RecipeIngredient, slot: &InventorySlot) -> bool {
    item_matches(ctx, requirement, &slot.item.id)
        && requirement
            .min_quality
            .as_deref()
            .is_none_or(|min| quality_rank(ctx, slot.quality.as_deref()) >= quality_rank(ctx, Some(min)))
}

/// Whether the item `item_id` can stand for `requirement`, whatever its quality.
pub fn item_matches(ctx: &EngineContext, requirement: &RecipeIngredient, item_id: &str) -> bool {
    if (!requirement.item_id.is_empty() && requirement.item_id == item_id)
        || requirement.any_of.iter().any(|id| id == item_id)
    {
        return true;
    }
    non_empty(requirement.tag.as_deref()).is_some_and(|tag| ctx.item(item_id).is_some_and(|item| item.has_tag(tag)))
}

/// The items of the game that can stand for `requirement`, in catalog order.
pub fn matching_items<'a>(ctx: &'a EngineContext, requirement: &'a RecipeIngredient) -> impl Iterator<Item = &'a str> {
    ctx.content.items.iter().map(|item| item.id.as_str()).filter(|id| item_matches(ctx, requirement, id))
}

/// A `prefer` entry: an item id, or `itemId@quality` for one quality of it.
fn preferred(ctx: &EngineContext, prefer: &[String], slot: &InventorySlot) -> Option<usize> {
    prefer.iter().position(|entry| match entry.split_once('@') {
        Some((item_id, quality)) => item_id == slot.item.id && ctx.slot_quality(Some(quality)) == slot.quality,
        None => *entry == slot.item.id,
    })
}

/// The slots `requirement` takes from, in the order it takes them: those named in `prefer`
/// first (in its order), then every other matching slot in inventory order.
fn take_order(
    ctx: &EngineContext,
    inventory: &[InventorySlot],
    requirement: &RecipeIngredient,
    prefer: &[String],
) -> Vec<usize> {
    let mut order: Vec<(usize, usize)> = inventory
        .iter()
        .enumerate()
        .filter(|(_, slot)| slot_matches(ctx, requirement, slot))
        .map(|(index, slot)| (preferred(ctx, prefer, slot).unwrap_or(usize::MAX), index))
        .collect();
    order.sort_by_key(|&(preference, index)| (preference, index));
    order.into_iter().map(|(_, index)| index).collect()
}

/// Take `requirement` out of `inventory` (all of it, or nothing): the units taken, or how many
/// were missing.
fn take(
    ctx: &EngineContext,
    inventory: &mut Vec<InventorySlot>,
    requirement: &RecipeIngredient,
    prefer: &[String],
) -> Result<Vec<RecipeIngredient>, u32> {
    let order = take_order(ctx, inventory, requirement, prefer);
    let held: u64 = order.iter().map(|&index| u64::from(inventory[index].quantity)).sum();
    if held < u64::from(requirement.quantity) {
        return Err(requirement.quantity - u32::try_from(held).unwrap_or(u32::MAX).min(requirement.quantity));
    }
    let mut remaining = requirement.quantity;
    let mut used = Vec::new();
    for index in order {
        if remaining == 0 {
            break;
        }
        let slot = &mut inventory[index];
        let taken = slot.quantity.min(remaining);
        slot.quantity -= taken;
        remaining -= taken;
        used.push(RecipeIngredient {
            quality: slot.quality.clone(),
            ..RecipeIngredient::of(slot.item.id.clone(), taken)
        });
    }
    inventory.retain(|slot| slot.quantity > 0);
    Ok(used)
}

/// The quality `recipe`'s outputs get from the input units `used`.
fn output_quality(ctx: &EngineContext, recipe: &RecipeDefinition, used: &[RecipeIngredient]) -> Option<String> {
    let rule = non_empty(recipe.output_quality.as_deref())?;
    let ranks = || used.iter().map(|unit| (quality_rank(ctx, unit.quality.as_deref()), unit.quantity));
    let rank = match rule {
        output_qualities::LOWEST => ranks().map(|(rank, _)| rank).min().unwrap_or(0),
        output_qualities::HIGHEST => ranks().map(|(rank, _)| rank).max().unwrap_or(0),
        output_qualities::AVERAGE => {
            let (sum, units) = ranks().fold((0u64, 0u64), |(sum, units), (rank, quantity)| {
                (sum + rank as u64 * u64::from(quantity), units + u64::from(quantity))
            });
            usize::try_from(sum.checked_div(units).unwrap_or(0)).unwrap_or(0)
        }
        tier => return ctx.slot_quality(Some(tier)),
    };
    ctx.slot_quality(ctx.crop_qualities().get(rank).map(|tier| tier.id.as_str()))
}

/// Plan one craft of `recipe` from `inventory`: inputs first, then fuel, each taken in
/// [`take_order`] so the same unit never counts twice; then the catalysts must still be held.
/// Pure: nothing changes until the caller applies the plan.
pub fn plan_craft(
    ctx: &EngineContext,
    inventory: &[InventorySlot],
    recipe: &RecipeDefinition,
    prefer: &[String],
) -> Result<CraftPlan, Shortfall> {
    let mut working = inventory.to_vec();
    let mut used = Vec::new();
    for (index, input) in recipe.inputs.iter().enumerate() {
        let taken = take(ctx, &mut working, input, prefer).map_err(|missing| Shortfall {
            kind: RequirementKind::Input,
            index,
            missing,
        })?;
        used.extend(taken);
    }
    for (index, fuel) in recipe.fuel.iter().enumerate() {
        take(ctx, &mut working, fuel, prefer).map_err(|missing| Shortfall {
            kind: RequirementKind::Fuel,
            index,
            missing,
        })?;
    }
    for (index, catalyst) in recipe.catalysts.iter().enumerate() {
        let held: u64 =
            working.iter().filter(|slot| slot_matches(ctx, catalyst, slot)).map(|slot| u64::from(slot.quantity)).sum();
        if held < u64::from(catalyst.quantity) {
            let missing = catalyst.quantity - u32::try_from(held).unwrap_or(u32::MAX).min(catalyst.quantity);
            return Err(Shortfall { kind: RequirementKind::Catalyst, index, missing });
        }
    }
    let quality = output_quality(ctx, recipe, &used);
    Ok(CraftPlan { inventory: working, used, quality })
}

/// The requirement a shortfall names.
pub fn shortfall_requirement<'a>(recipe: &'a RecipeDefinition, shortfall: &Shortfall) -> Option<&'a RecipeIngredient> {
    match shortfall.kind {
        RequirementKind::Input => recipe.inputs.get(shortfall.index),
        RequirementKind::Fuel => recipe.fuel.get(shortfall.index),
        RequirementKind::Catalyst => recipe.catalysts.get(shortfall.index),
    }
}

/// How a requirement reads to the player: the item's name, alternatives joined with " / ", or
/// "any {tag}", with its minimum quality.
pub fn requirement_label(ctx: &EngineContext, requirement: &RecipeIngredient) -> Message {
    let name = |id: &str| Arg::text(ctx.item(id).map_or(id, |item| item.name.as_str()));
    let mut names: Vec<Arg> = Vec::new();
    if !requirement.item_id.is_empty() {
        names.push(name(&requirement.item_id));
    }
    names.extend(requirement.any_of.iter().map(|id| name(id)));
    if let Some(tag) = non_empty(requirement.tag.as_deref()) {
        names.push(messages::ANY_TAGGED.with(&[&tag]).into());
    }
    let mut names = names.into_iter();
    let first = names.next().unwrap_or_else(|| Arg::text(""));
    let mut label = names.fold(messages::LABEL.with_args(vec![first]), |label, next| {
        messages::ITEM_OR.with_args(vec![label.into(), next])
    });
    if let Some(min) = non_empty(requirement.min_quality.as_deref()) {
        let tier = ctx.crop_qualities().iter().find(|tier| tier.id == min).map_or(min, |tier| tier.name.as_str());
        label = messages::AT_LEAST_QUALITY.with_args(vec![label.into(), Arg::text(tier)]);
    }
    label
}

/// What the player still needs for `recipe`, as a sentence; `None` when nothing is missing.
pub fn missing_message(ctx: &EngineContext, recipe: &RecipeDefinition, shortfall: &Shortfall) -> Option<Message> {
    let requirement = shortfall_requirement(recipe, shortfall)?;
    let label = requirement_label(ctx, requirement);
    let template = match shortfall.kind {
        RequirementKind::Input => &messages::NEED_INPUT,
        RequirementKind::Fuel => &messages::NEED_FUEL,
        RequirementKind::Catalyst => &messages::NEED_CATALYST,
    };
    Some(template.with_args(vec![Arg::text(shortfall.missing), label.into()]))
}

/// Station categories provided by machines within a 1-tile radius (8-
/// neighborhood, inclusive of the player's own tile) in the current scene.
/// Player tile is floored — correct whether coordinates are integer grid
/// cells or fractional (smooth-movement) positions.
pub fn nearby_station_categories(ctx: &EngineContext, state: &GameState) -> IndexSet<String> {
    let mut categories = IndexSet::new();
    let Some(scene) = world_movement::find_scene(state, &state.player.scene_id) else {
        return categories;
    };

    let player = world_movement::player_tile(state);
    for y in player.y - 1..=player.y + 1 {
        for x in player.x - 1..=player.x + 1 {
            if let Some(machine) = scene.tile(x, y).and_then(|tile| tile.machine.as_ref()) {
                let machine_type = ctx.machine_type(&machine.type_id);
                for category in machine_type.map(|r#type| r#type.station_categories.as_slice()).unwrap_or(&[]) {
                    categories.insert(category.clone());
                }
            }
        }
    }
    categories
}

/// The machine type (if any) that provides a given station category — used to name it in messages/UI.
pub fn station_providing<'a>(ctx: &'a EngineContext, category: &str) -> Option<&'a MachineTypeDefinition> {
    ctx.content.machine_types.iter().find(|r#type| r#type.station_categories.iter().any(|c| c == category))
}

/// Why a hand-craftable recipe can't be crafted right now (locked / missing
/// ingredients / missing station) — shared by the game-shell and editor
/// crafting UIs so they don't duplicate the rules.
pub fn craftable_status(ctx: &EngineContext, state: &GameState, recipe: &RecipeDefinition) -> CraftableStatus {
    if !is_recipe_unlocked(ctx, state, recipe) {
        return CraftableStatus {
            craftable: false,
            reason: Some(craft_block_reasons::LOCKED.to_owned()),
            message: Some(messages::RECIPE_LOCKED.with(&[])),
            missing: None,
        };
    }
    if let Err(shortfall) = plan_craft(ctx, &state.player.inventory, recipe, &[]) {
        return CraftableStatus {
            craftable: false,
            reason: Some(craft_block_reasons::INGREDIENTS.to_owned()),
            message: Some(messages::MISSING_INGREDIENTS.with(&[])),
            missing: missing_message(ctx, recipe, &shortfall),
        };
    }
    if let Some(category) = non_empty(recipe.requires_station_category.as_deref()) {
        if !nearby_station_categories(ctx, state).contains(category) {
            let station = station_providing(ctx, category);
            let message = match station {
                Some(station) => messages::NEED_STATION.with(&[&station.name]),
                None => messages::NEED_STATION_CATEGORY.with(&[&category]),
            };
            return CraftableStatus {
                craftable: false,
                reason: Some(craft_block_reasons::STATION.to_owned()),
                message: Some(message),
                missing: None,
            };
        }
    }
    CraftableStatus { craftable: true, reason: None, message: None, missing: None }
}

/// The inventory after granting every output, and the "Crafted …" messages; `None` when any
/// output doesn't fit. Outputs are all-or-nothing: a recipe with several outputs never grants
/// some of them.
struct GrantedOutputs {
    inventory: Vec<InventorySlot>,
    effects: Effects,
}

/// C# `GrantOutputs`, pure over the inventory. Outputs naming an unknown item are skipped.
fn grant_outputs(
    ctx: &EngineContext,
    inventory: &[InventorySlot],
    max_inventory_size: u32,
    outputs: &[RecipeIngredient],
) -> Option<GrantedOutputs> {
    let mut inventory = inventory.to_vec();
    let mut effects = Vec::new();
    for output in outputs {
        let Some(item) = ctx.item(&output.item_id) else {
            continue;
        };
        let result = inventory::add_item_with_quality(
            &inventory,
            item,
            output.quality.as_deref(),
            output.quantity,
            max_inventory_size,
            None,
        );
        if !result.added {
            return None;
        }
        inventory = result.inventory;
        effects.push(Effect::say(message_levels::SUCCESS, messages::CRAFTED.with(&[&output.quantity, &item.name])));
    }
    Some(GrantedOutputs { inventory, effects })
}

/// Craft objectives count the items made: one progress call per output, with its quantity. A
/// hand craft also reports its recipe id once, as it always did, so objectives written against
/// recipe ids (older hand-written content) keep counting.
fn progress_craft_quests(
    ctx: &EngineContext,
    state: &mut GameState,
    recipe_id: Option<&str>,
    outputs: &[RecipeIngredient],
) -> Effects {
    let mut effects = Vec::new();
    if let Some(recipe_id) = recipe_id {
        effects.extend(quests::progress_quests(ctx, state, "craft", recipe_id, 1));
        effects.extend(crate::skills::grant_action_xp_subject(ctx, state, "craft", recipe_id, "crafting", 0));
    }
    if recipe_id.is_none() {
        if let Some(output) = outputs.first() {
            effects.extend(crate::skills::grant_action_xp_subject(ctx, state, "craft", &output.item_id, "crafting", 0));
        }
    }
    for output in outputs.iter().filter(|output| Some(output.item_id.as_str()) != recipe_id) {
        effects.extend(quests::progress_quests(ctx, state, "craft", &output.item_id, output.quantity));
    }
    effects
}

/// The message for outputs that don't fit.
fn no_room() -> Effect {
    Effect::say(message_levels::ERROR, &messages::INVENTORY_FULL)
}

/// `recipe`'s outputs at the quality a plan gave them: an output's own `quality` wins.
fn outputs_at(ctx: &EngineContext, recipe: &RecipeDefinition, quality: Option<&str>) -> Vec<RecipeIngredient> {
    recipe
        .outputs
        .iter()
        .map(|output| {
            let quality = ctx.slot_quality(non_empty(output.quality.as_deref()).or(quality));
            RecipeIngredient { quality, ..output.clone() }
        })
        .collect()
}

/// Hand-craft an instant recipe once. Nothing happens (no ingredients used, no hooks, no quest
/// progress) unless every output fits in the inventory left after the ingredients are used.
pub fn handle_craft(ctx: &EngineContext, state: &mut GameState, recipe_id: &str) -> Effects {
    handle_craft_batch(ctx, state, recipe_id, 1, &[])
}

/// Hand-craft an instant recipe `count` times (at least once), taking flexible ingredients from
/// the items named in `prefer` first ([`plan_craft`]). It stops at the first craft that cannot go
/// ahead; the crafts before it stand.
pub fn handle_craft_batch(
    ctx: &EngineContext,
    state: &mut GameState,
    recipe_id: &str,
    count: u32,
    prefer: &[String],
) -> Effects {
    trace_blocked(ctx, state, recipe_id, false);
    craft_batch(ctx, state, recipe_id, count, prefer)
}

/// Tell the trace (#248) what stops `recipe_id` now, if anything does: its unlock rules line
/// by line, the first missing input, fuel or catalyst, and (by hand) the station it needs.
fn trace_blocked(ctx: &EngineContext, state: &GameState, recipe_id: &str, in_machine: bool) {
    use crate::trace::{kinds, TraceDetail};
    if !ctx.tracing() {
        return;
    }
    let Some(recipe) = recipe_by_id(ctx, recipe_id) else { return };
    let mut details = Vec::new();
    if let Some(unlock) = &recipe.unlock {
        if let Some(skill) = &unlock.skill {
            let level = skills::effective_level(ctx, state, &skill.skill);
            details.push(TraceDetail::check(
                level >= skill.level,
                format!("{} level at least {}: it is {level}", skill.skill, skill.level),
            ));
        }
        if let Some(quest_id) = non_empty(unlock.quest_id.as_deref()) {
            let done = state.player.completed_quests.iter().any(|id| id == quest_id);
            details.push(TraceDetail::check(
                done,
                format!("quest {quest_id} is completed: it is {}", if done { "completed" } else { "not" }),
            ));
        }
        if let Some(seasons) = unlock.seasons.as_ref().filter(|seasons| !seasons.is_empty()) {
            details.push(TraceDetail::check(
                seasons.contains(&state.clock.season),
                format!("season is one of {}: it is {}", seasons.join(", "), state.clock.season),
            ));
        }
        let scope = events::ConditionScope { salt: &recipe.id, ..events::ConditionScope::default() };
        details.extend(events::explain::conditions(ctx, state, &unlock.conditions, &scope));
    }
    let why = if !is_recipe_unlocked(ctx, state, recipe) {
        "it is locked".to_owned()
    } else if let Err(shortfall) = plan_craft(ctx, &state.player.inventory, recipe, &[]) {
        let missing = missing_message(ctx, recipe, &shortfall).map(|message| message.english());
        let missing = missing.unwrap_or_else(|| "an ingredient is missing".to_owned());
        details.push(TraceDetail::failed(missing.clone()));
        missing
    } else {
        let station = non_empty(recipe.requires_station_category.as_deref())
            .filter(|category| !in_machine && !nearby_station_categories(ctx, state).contains(*category));
        match station {
            Some(category) => {
                details.push(TraceDetail::failed(format!("a {category} station next to the player: there is none")));
                format!("it needs a {category} station nearby")
            }
            None => return,
        }
    };
    let summary = format!("Recipe \"{}\" was not made: {why}", recipe.name);
    ctx.trace(state, kinds::RECIPE, &recipe.id, "blocked", summary, details);
}

fn craft_batch(ctx: &EngineContext, state: &mut GameState, recipe_id: &str, count: u32, prefer: &[String]) -> Effects {
    let Some(recipe) = recipe_by_id(ctx, recipe_id) else {
        return vec![Effect::say(message_levels::ERROR, &messages::UNKNOWN_RECIPE)];
    };
    if non_empty(recipe.machine_type_id.as_deref()).is_some() {
        return vec![Effect::say(message_levels::INFO, &messages::RECIPE_NEEDS_MACHINE)];
    }
    let mut effects = Vec::new();
    let mut made = 0;
    for _ in 0..count.clamp(1, MAX_BATCH) {
        let status = craftable_status(ctx, state, recipe);
        if !status.craftable {
            if made == 0 {
                return vec![Effect::say(
                    message_levels::ERROR,
                    status.message.unwrap_or_else(|| messages::CANNOT_CRAFT.with(&[])),
                )];
            }
            break;
        }
        let Ok(plan) = plan_craft(ctx, &state.player.inventory, recipe, prefer) else { break };
        let outputs = outputs_at(ctx, recipe, plan.quality.as_deref());
        let Some(granted) = grant_outputs(ctx, &plan.inventory, state.player.max_inventory_size, &outputs) else {
            if made == 0 {
                return vec![no_room()];
            }
            break;
        };
        state.player.inventory = granted.inventory;
        ctx.emit(HookEvent::RecipeCraft(RecipeCraftHookPayload { recipe_id: recipe_id.to_owned() }));

        effects.extend(granted.effects);
        effects.extend(progress_craft_quests(ctx, state, Some(recipe_id), &outputs));
        let mut subjects: Vec<&str> = vec![recipe_id];
        subjects.extend(outputs.iter().map(|output| output.item_id.as_str()));
        effects.extend(events::fire_trigger(ctx, state, &events::Trigger::about(event_triggers::CRAFT, &subjects)));
        made += 1;
    }
    if made > 1 {
        effects.push(Effect::say(message_levels::SUCCESS, messages::CRAFTED_TIMES.with(&[&recipe.name, &made])));
    }
    effects
}

/// The most crafts or jobs one command asks for.
pub const MAX_BATCH: u32 = 999;

/// Place a machine (consumes its item) on the facing tile.
pub fn handle_place_machine(ctx: &EngineContext, state: &mut GameState, machine_type_id: &str) -> Effects {
    let Some(machine_type) = ctx.machine_type(machine_type_id) else {
        return vec![Effect::say(message_levels::ERROR, &messages::UNKNOWN_MACHINE)];
    };

    if let Some(item_id) = non_empty(machine_type.item_id.as_deref()) {
        let held = state.player.inventory.iter().any(|slot| slot.item.id == item_id);
        if !held {
            return vec![Effect::say(message_levels::ERROR, messages::NEED_MACHINE_ITEM.with(&[&machine_type.name]))];
        }
    }

    let Some(scene) = world_movement::find_scene(state, &state.player.scene_id) else {
        return Vec::new();
    };
    let world_movement::TilePoint { x, y } = world_movement::facing_target(state);
    // Outside the scene (or a tile a ragged grid lacks): the command is a no-op.
    let Some(tile) = scene.tile(x, y) else {
        return Vec::new();
    };
    if tile.collision || tile.crop.is_some() || tile.node.is_some() || tile.machine.is_some() || tile.item.is_some() {
        return vec![Effect::say(message_levels::ERROR, &messages::NO_ROOM_TO_PLACE)];
    }
    let npc_there =
        state.npcs.values().any(|npc| npc.scene_id == scene.id && npc.x == units::tiles(x) && npc.y == units::tiles(y));
    if npc_there {
        return vec![Effect::say(message_levels::ERROR, &messages::NO_ROOM_TO_PLACE)];
    }
    if keeps_clear(ctx, state, &scene.id, x, y) {
        return vec![Effect::say(message_levels::ERROR, &messages::SPOT_MUST_STAY_CLEAR)];
    }

    let scene_id = scene.id.clone();
    let Some(scene_index) = state.world.scenes.iter().position(|s| s.id == scene_id) else {
        return Vec::new();
    };
    if let Some(tile) = state.world.scenes[scene_index].tile_mut(x, y) {
        tile.machine = Some(TileMachine { type_id: machine_type_id.to_owned(), ..TileMachine::default() });
    }

    if let Some(item_id) = non_empty(machine_type.item_id.as_deref()) {
        state.player.inventory = inventory::remove_item(&state.player.inventory, item_id, 1);
    }

    vec![Effect::say(message_levels::SUCCESS, messages::PLACED.with(&[&machine_type.name]))]
}

/// Tiles a placed machine would make unusable, because the player has to walk onto them or
/// interact with them: a door's tile, a door's arrival tile, the mine entrance, and the exit tile
/// of a mine floor.
pub(crate) fn keeps_clear(ctx: &EngineContext, state: &GameState, scene_id: &str, x: i32, y: i32) -> bool {
    let world = state.world.scenes.iter();
    // Pack scenes join the world on first visit; their doors count already.
    let unvisited = ctx.content.scenes.iter().filter(|scene| world_movement::find_scene(state, &scene.id).is_none());
    for scene in world.chain(unvisited) {
        for transition in &scene.transitions {
            if scene.id == scene_id && transition.from_x == x && transition.from_y == y {
                return true;
            }
            if transition.to_scene_id == scene_id && transition.to_x == x && transition.to_y == y {
                return true;
            }
        }
    }
    if ctx.content.request_boards.iter().any(|board| board.scene_id == scene_id && board.x == x && board.y == y) {
        return true;
    }
    if mines::definitions(&ctx.content).any(|(_, mine)| {
        mine.enabled
            && mine.entrance_scene_id.as_deref() == Some(scene_id)
            && mine.entrance_x == Some(x)
            && mine.entrance_y == Some(y)
    }) {
        return true;
    }

    mines::is_mine_floor(state, scene_id) && (x, y) == mines::FLOOR_ENTRY
}

/// Pick the machine on the facing tile back up: its item returns to the inventory. Only an idle
/// machine can be picked up (collect its output first).
pub fn handle_pick_up_machine(ctx: &EngineContext, state: &mut GameState) -> Effects {
    let Some(scene) = world_movement::find_scene(state, &state.player.scene_id) else {
        return Vec::new();
    };
    let world_movement::TilePoint { x, y } = world_movement::facing_target(state);
    let Some(machine) = scene.tile(x, y).and_then(|tile| tile.machine.as_ref()) else {
        return vec![Effect::say(message_levels::INFO, &messages::NO_MACHINE)];
    };
    if machine.processing.is_some() {
        return vec![Effect::say(message_levels::INFO, &messages::MACHINE_STILL_WORKING)];
    }
    if machine.output.as_ref().is_some_and(|output| !output.is_empty()) {
        return vec![Effect::say(message_levels::INFO, &messages::COLLECT_FIRST)];
    }
    // A chest or bin is emptied first (M5).
    if crate::objects::holds_items(machine) {
        return vec![Effect::say(message_levels::INFO, &messages::EMPTY_IT_FIRST)];
    }

    let scene_id = scene.id.clone();
    let machine_type = ctx.machine_type(&machine.type_id);
    let name = machine_type.map_or("Machine", |r#type| r#type.name.as_str()).to_owned();
    // The item it was placed from comes back; a machine of a removed type, or one placed
    // without an item, is just taken away.
    let item =
        machine_type.and_then(|r#type| non_empty(r#type.item_id.as_deref())).and_then(|item_id| ctx.item(item_id));
    if let Some(item) = item {
        let result = inventory::add_item(&state.player.inventory, item, 1, state.player.max_inventory_size, None);
        if !result.added {
            return vec![Effect::say(message_levels::ERROR, &messages::INVENTORY_FULL)];
        }
        state.player.inventory = result.inventory;
    }

    if let Some(tile) =
        state.world.scenes.iter_mut().find(|scene| scene.id == scene_id).and_then(|scene| scene.tile_mut(x, y))
    {
        tile.machine = None;
    }
    vec![Effect::say(message_levels::SUCCESS, messages::PICKED_UP.with(&[&name]))]
}

/// How long a job of `recipe` runs at the player's crafting speed, in micro-minutes.
fn job_minutes(ctx: &EngineContext, state: &GameState, recipe: &RecipeDefinition) -> i64 {
    i64::from(recipe.processing_minutes)
        * i64::from(units::MINUTE)
        * i64::from(100 - crate::skills::stat_bonus(ctx, state, "craftingSpeed").clamp(-500, 100))
        / 100
}

/// Load a recipe into the machine on the facing tile.
pub fn handle_machine_load(ctx: &EngineContext, state: &mut GameState, recipe_id: &str) -> Effects {
    handle_machine_load_batch(ctx, state, recipe_id, 1, &[])
}

/// Load `count` jobs of a recipe (at least one) into the machine on the facing tile. A machine
/// with a queue ([`MachineTypeDefinition::queue`]) takes jobs while it works and while finished
/// goods wait, until its queue is full; each job's inputs are used as it is loaded. A machine
/// without one takes one job, once its goods are collected.
pub fn handle_machine_load_batch(
    ctx: &EngineContext,
    state: &mut GameState,
    recipe_id: &str,
    count: u32,
    prefer: &[String],
) -> Effects {
    trace_blocked(ctx, state, recipe_id, true);
    let effects = machine_load_batch(ctx, state, recipe_id, count, prefer);
    // A machine that would not take the job says why in its own words.
    if ctx.tracing() {
        let refusals =
            [&messages::MACHINE_BUSY, &messages::COLLECT_FIRST, &messages::QUEUE_FULL, &messages::MACHINE_CANNOT_RUN];
        if let [Effect::Message { text, localized, .. }] = effects.as_slice() {
            let key = localized.0.as_ref().map(Message::key);
            if refusals.iter().any(|refusal| Some(refusal.key) == key) {
                let summary = format!("The machine did not take {recipe_id}: {text}");
                ctx.trace(state, crate::trace::kinds::MACHINE, recipe_id, "blocked", summary, Vec::new());
            }
        }
    }
    effects
}

fn machine_load_batch(
    ctx: &EngineContext,
    state: &mut GameState,
    recipe_id: &str,
    count: u32,
    prefer: &[String],
) -> Effects {
    let Some(scene) = world_movement::find_scene(state, &state.player.scene_id) else {
        return Vec::new();
    };
    let world_movement::TilePoint { x, y } = world_movement::facing_target(state);
    let Some(machine) = scene.tile(x, y).and_then(|tile| tile.machine.as_ref()) else {
        return vec![Effect::say(message_levels::INFO, &messages::NO_MACHINE)];
    };
    let machine_type = ctx.machine_type(&machine.type_id);
    let queue_slots = machine_type.map_or(0, MachineTypeDefinition::queue_slots) as usize;
    if queue_slots == 0 {
        if machine.processing.is_some() {
            return vec![Effect::say(message_levels::INFO, &messages::MACHINE_BUSY)];
        }
        if machine.output.as_ref().is_some_and(|output| !output.is_empty()) {
            return vec![Effect::say(message_levels::INFO, &messages::COLLECT_FIRST)];
        }
    } else if machine.processing.is_some() && machine.queue.len() >= queue_slots {
        return vec![Effect::say(message_levels::INFO, &messages::QUEUE_FULL)];
    }

    let Some(recipe) = recipe_by_id(ctx, recipe_id) else {
        return vec![Effect::say(message_levels::ERROR, &messages::UNKNOWN_RECIPE)];
    };
    if recipe.machine_type_id.as_deref() != Some(machine.type_id.as_str()) {
        return vec![Effect::say(message_levels::ERROR, &messages::MACHINE_CANNOT_RUN)];
    }
    if !is_recipe_unlocked(ctx, state, recipe) {
        return vec![Effect::say(message_levels::ERROR, &messages::RECIPE_LOCKED)];
    }

    let scene_id = scene.id.clone();
    let Some(scene_index) = state.world.scenes.iter().position(|s| s.id == scene_id) else {
        return Vec::new();
    };
    let now = absolute_minute_in(ctx.content.settings.time.minutes_per_day(), state);
    let minutes = job_minutes(ctx, state, recipe);
    let mut loaded: u32 = 0;
    for _ in 0..count.clamp(1, MAX_BATCH) {
        let Some(machine) = state.world.scenes[scene_index].tile(x, y).and_then(|tile| tile.machine.as_ref()) else {
            break;
        };
        let idle = machine.processing.is_none();
        if !idle && (queue_slots == 0 || machine.queue.len() >= queue_slots) {
            break;
        }
        let Ok(plan) = plan_craft(ctx, &state.player.inventory, recipe, prefer) else {
            if loaded == 0 {
                return vec![Effect::say(message_levels::ERROR, &messages::MISSING_INGREDIENTS)];
            }
            break;
        };
        state.player.inventory = plan.inventory;
        let Some(machine) = state.world.scenes[scene_index].tile_mut(x, y).and_then(|tile| tile.machine.as_mut())
        else {
            break;
        };
        if idle {
            machine.processing = Some(MachineProcessing {
                recipe_id: recipe_id.to_owned(),
                completes_at_minute: now + minutes,
                quality: plan.quality,
            });
        } else {
            machine.queue.push(QueuedJob { recipe_id: recipe_id.to_owned(), minutes, quality: plan.quality });
        }
        loaded += 1;
    }

    if loaded == 1 && queue_slots == 0 {
        return vec![Effect::say(message_levels::SUCCESS, messages::STARTED_RECIPE.with(&[&recipe.name]))];
    }
    vec![Effect::say(message_levels::SUCCESS, messages::QUEUED_RECIPE.with(&[&loaded, &recipe.name]))]
}

/// The units of finished goods a machine holds.
fn output_units(machine: &TileMachine) -> u64 {
    machine.output.iter().flatten().map(|goods| u64::from(goods.quantity)).sum()
}

/// Add `goods` to a machine's finished goods, merging units of the same item and quality.
fn add_output(machine: &mut TileMachine, goods: Vec<RecipeIngredient>) {
    let output = machine.output.get_or_insert_with(Vec::new);
    for goods in goods {
        match output.iter_mut().find(|held| held.item_id == goods.item_id && held.quality == goods.quality) {
            Some(held) => held.quantity = held.quantity.saturating_add(goods.quantity),
            None => output.push(goods),
        }
    }
}

/// Settle one machine at `now`: each finished job moves its goods to the output (unless they
/// would overflow its capacity, when it waits, finished) and the next queued job starts when the
/// last one finished, so a night or a long absence catches up job by job.
fn settle_machine(ctx: &EngineContext, machine: &mut TileMachine, now: i64, at: (u32, u32)) {
    let capacity = ctx.machine_type(&machine.type_id).and_then(|kind| kind.output_capacity);
    while let Some(processing) = machine.processing.as_ref() {
        if processing.completes_at_minute > now {
            return;
        }
        let recipe = recipe_by_id(ctx, &processing.recipe_id);
        let goods = recipe.map(|recipe| outputs_at(ctx, recipe, processing.quality.as_deref())).unwrap_or_default();
        let units: u64 = goods.iter().map(|goods| u64::from(goods.quantity)).sum();
        if capacity
            .is_some_and(|capacity| output_units(machine) > 0 && output_units(machine) + units > u64::from(capacity))
        {
            if ctx.tracing() {
                let summary = format!(
                    "A {} waits with {} finished: its output holds {} of {} and the next {units} do not fit. Collect it to go on.",
                    machine.type_id,
                    processing.recipe_id,
                    output_units(machine),
                    capacity.unwrap_or(0),
                );
                ctx.trace_at(at, crate::trace::kinds::MACHINE, &machine.type_id, "waiting", summary, Vec::new());
            }
            return;
        }
        let finished_at = processing.completes_at_minute;
        machine.processing = None;
        add_output(machine, goods);
        if !machine.queue.is_empty() {
            let next = machine.queue.remove(0);
            machine.processing = Some(MachineProcessing {
                recipe_id: next.recipe_id,
                completes_at_minute: finished_at + next.minutes,
                quality: next.quality,
            });
        }
    }
}

/// Settle machine jobs whose completion time has passed (called from ticks
/// and the nightly pass — overnight processing "catches up" for free since
/// completion is an absolute-minute comparison).
///
/// C# `SettleMachines` returned a new state; here it settles in place.
pub fn settle_machines(ctx: &EngineContext, state: &mut GameState) {
    let now = absolute_minute_in(ctx.content.settings.time.minutes_per_day(), state);
    let at = (state.clock.day, units::whole_minute(state.clock.time_minutes));

    for scene in &mut state.world.scenes {
        for row in &mut scene.tiles {
            for tile in row.iter_mut() {
                if let Some(machine) = tile.machine.as_mut().filter(|machine| machine.processing.is_some()) {
                    settle_machine(ctx, machine, now, at);
                }
            }
        }
    }
}

/// Collect finished machine output (invoked from interact). A machine without a queue gives all
/// of it or nothing; one with a queue gives each kind of goods that fits, keeps the rest, and a
/// job that waited for room finishes now, starting the next.
pub fn collect_machine_output(ctx: &EngineContext, state: &mut GameState, scene_id: &str, x: i32, y: i32) -> Effects {
    let now = absolute_minute_in(ctx.content.settings.time.minutes_per_day(), state);
    let at = (state.clock.day, units::whole_minute(state.clock.time_minutes));
    if let Some(machine) = state
        .world
        .scenes
        .iter_mut()
        .find(|scene| scene.id == scene_id)
        .and_then(|scene| scene.tile_mut(x, y))
        .and_then(|tile| tile.machine.as_mut())
        .filter(|machine| machine.processing.is_some())
    {
        settle_machine(ctx, machine, now, at);
    }
    let scene = world_movement::find_scene(state, scene_id);
    let machine = scene.and_then(|scene| scene.tile(x, y)).and_then(|tile| tile.machine.as_ref());
    let Some(machine) = machine else {
        return Vec::new();
    };
    let Some(output) = machine.output.as_ref().filter(|output| !output.is_empty()) else {
        return Vec::new();
    };
    let output = output.clone();
    let queues = ctx.machine_type(&machine.type_id).is_some_and(MachineTypeDefinition::queues);

    let (inventory, taken, kept, effects) = if queues {
        let mut inventory = state.player.inventory.clone();
        let mut taken = Vec::new();
        let mut kept = Vec::new();
        let mut effects = Vec::new();
        for goods in output {
            match grant_outputs(ctx, &inventory, state.player.max_inventory_size, std::slice::from_ref(&goods)) {
                Some(granted) => {
                    inventory = granted.inventory;
                    effects.extend(granted.effects);
                    taken.push(goods);
                }
                None => kept.push(goods),
            }
        }
        if taken.is_empty() {
            return vec![no_room()];
        }
        (inventory, taken, kept, effects)
    } else {
        // All or nothing: the goods stay in the machine until every output fits.
        let Some(granted) = grant_outputs(ctx, &state.player.inventory, state.player.max_inventory_size, &output)
        else {
            return vec![no_room()];
        };
        (granted.inventory, output, Vec::new(), granted.effects)
    };
    let Some(scene_index) = state.world.scenes.iter().position(|s| s.id == scene_id) else {
        return Vec::new();
    };
    state.player.inventory = inventory;
    if let Some(machine) = state.world.scenes[scene_index].tile_mut(x, y).and_then(|tile| tile.machine.as_mut()) {
        machine.output = (!kept.is_empty()).then_some(kept);
        if queues {
            // Every job due by now was settled first, so one still due waited, finished, for
            // room: it ends now, and the queue goes on from here.
            if let Some(processing) = machine.processing.as_mut().filter(|p| p.completes_at_minute < now) {
                processing.completes_at_minute = now;
            }
            settle_machine(ctx, machine, now, at);
        }
    }

    let mut effects = effects;
    effects.extend(progress_craft_quests(ctx, state, None, &taken));
    let subjects: Vec<&str> = taken.iter().map(|goods| goods.item_id.as_str()).collect();
    effects.extend(events::fire_trigger(ctx, state, &events::Trigger::about(event_triggers::CRAFT, &subjects)));
    effects
}
