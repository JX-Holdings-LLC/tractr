//! Crafting rules (#246): ingredients matched by tag or alternatives and by quality, catalysts
//! that stay in the inventory, fuel, output quality from the inputs used, batch crafts, unlock
//! conditions, and machine queues that survive a save. Recipes without the new fields behave as
//! before (tests/crafting.rs and the golden replays).

mod fixture_project;

use farm_sim::crafting::{
    absolute_minute, craftable_status, handle_craft_batch, handle_machine_load_batch, plan_craft, recipe_by_id,
    requirement_label, settle_machines, RequirementKind, Shortfall,
};
use farm_sim::engine::apply_command;
use farm_sim::schema::{
    EventCondition, GameProject, GameState, InventorySlot, Item, MachineTypeDefinition, RecipeDefinition,
    RecipeIngredient, RecipeUnlock, TileMachine,
};
use farm_sim::{hash_state, units, Command, EngineContext};
use fixture_project::{at, find_item, give, has_message, make_engine, message_texts};
use serde_json::json;

const SMELT: &str = "recipe-smelt-any";
const HAND: &str = "recipe-ingot-by-hand";

fn tag(item: &mut Item, tag: &str) {
    item.extra.insert("tags".to_owned(), json!([tag]));
}

fn item(id: &str, name: &str) -> Item {
    Item {
        id: id.to_owned(),
        name: name.to_owned(),
        r#type: "material".to_owned(),
        stackable: true,
        max_stack: 999,
        value: 10,
        ..Item::default()
    }
}

/// The starter farm with copper and iron ore tagged `ore`, smithing tongs, a furnace that queues
/// three jobs and holds two bars, and two ore recipes: one smelted (any two ore, wood as fuel,
/// tongs held, best quality kept) and one made by hand.
fn forge() -> (EngineContext, GameState) {
    make_engine("crafting-rules", forge_project)
}

fn forge_project(project: &mut GameProject) {
    for ore in project.items.iter_mut().filter(|item| item.id.starts_with("ore-")) {
        tag(ore, "ore");
    }
    project.items.push(item("tool-tongs", "Tongs"));
    let furnace = project.machine_types.iter_mut().find(|kind| kind.id == "machine-furnace").expect("furnace");
    furnace.queue = Some(3);
    furnace.output_capacity = Some(2);
    let any_ore = RecipeIngredient { tag: Some("ore".to_owned()), ..RecipeIngredient::of("", 2) };
    project.recipes.push(RecipeDefinition {
        id: SMELT.to_owned(),
        name: "Smelt Any Ore".to_owned(),
        inputs: vec![any_ore.clone()],
        outputs: vec![RecipeIngredient::of("bar-iron", 1)],
        processing_minutes: 60,
        machine_type_id: Some("machine-furnace".to_owned()),
        fuel: vec![RecipeIngredient::of("material-wood", 1)],
        catalysts: vec![RecipeIngredient::of("tool-tongs", 1)],
        output_quality: Some("highest".to_owned()),
        ..RecipeDefinition::default()
    });
    project.recipes.push(RecipeDefinition {
        id: HAND.to_owned(),
        name: "Hammered Ingot".to_owned(),
        inputs: vec![RecipeIngredient {
            any_of: vec!["ore-iron".to_owned(), "ore-copper".to_owned()],
            min_quality: Some("silver".to_owned()),
            ..RecipeIngredient::of("", 1)
        }],
        outputs: vec![RecipeIngredient::of("bar-copper", 1)],
        catalysts: vec![RecipeIngredient::of("tool-tongs", 1)],
        output_quality: Some("lowest".to_owned()),
        ..RecipeDefinition::default()
    });
}

fn give_at(ctx: &EngineContext, state: &mut GameState, item_id: &str, quantity: u32, quality: Option<&str>) {
    let item = find_item(ctx, item_id).clone();
    state
        .player
        .inventory
        .push(InventorySlot { quality: quality.map(str::to_owned), ..InventorySlot::new(item, quantity) });
}

fn held(state: &GameState, item_id: &str, quality: Option<&str>) -> u64 {
    state
        .player
        .inventory
        .iter()
        .filter(|slot| slot.item.id == item_id && slot.quality.as_deref() == quality)
        .map(|slot| u64::from(slot.quantity))
        .sum()
}

fn recipe<'a>(ctx: &'a EngineContext, id: &str) -> &'a RecipeDefinition {
    recipe_by_id(ctx, id).expect("recipe")
}

#[test]
fn a_tagged_input_takes_any_matching_item_in_inventory_order_and_keeps_the_tongs() {
    let (ctx, mut state) = forge();
    give_at(&ctx, &mut state, "ore-iron", 1, Some("gold"));
    give(&ctx, &mut state, "ore-copper", 3);
    give(&ctx, &mut state, "material-wood", 1);
    give(&ctx, &mut state, "tool-tongs", 1);

    let plan = plan_craft(&ctx, &state.player.inventory, recipe(&ctx, SMELT), &[]).expect("can smelt");
    // The first ore in the bag first: the gold iron, then one copper; the best of them is kept.
    assert_eq!(
        plan.used,
        vec![
            RecipeIngredient { quality: Some("gold".to_owned()), ..RecipeIngredient::of("ore-iron", 1) },
            RecipeIngredient::of("ore-copper", 1),
        ]
    );
    assert_eq!(plan.quality.as_deref(), Some("gold"));
    let after = GameState {
        player: farm_sim::schema::PlayerState { inventory: plan.inventory, ..state.player.clone() },
        ..state.clone()
    };
    assert_eq!(held(&after, "ore-copper", None), 2);
    assert_eq!(held(&after, "material-wood", None), 0, "fuel is used up");
    assert_eq!(held(&after, "tool-tongs", None), 1, "a catalyst stays");

    // Preferring copper leaves the gold iron alone, and the bar is normal.
    let plan = plan_craft(&ctx, &state.player.inventory, recipe(&ctx, SMELT), &["ore-copper".to_owned()]).unwrap();
    assert_eq!(plan.used, vec![RecipeIngredient::of("ore-copper", 2)]);
    assert_eq!(plan.quality, None);
    // `item@quality` picks one quality of an item.
    let plan = plan_craft(&ctx, &state.player.inventory, recipe(&ctx, SMELT), &["ore-iron@gold".to_owned()]).unwrap();
    assert_eq!(plan.used[0].item_id, "ore-iron");
}

#[test]
fn a_missing_catalyst_fuel_or_input_is_named() {
    let (ctx, mut state) = forge();
    give(&ctx, &mut state, "ore-copper", 1);
    let smelt = recipe(&ctx, SMELT);
    assert_eq!(
        plan_craft(&ctx, &state.player.inventory, smelt, &[]),
        Err(Shortfall { kind: RequirementKind::Input, index: 0, missing: 1 })
    );
    give(&ctx, &mut state, "ore-iron", 1);
    assert_eq!(
        plan_craft(&ctx, &state.player.inventory, smelt, &[]),
        Err(Shortfall { kind: RequirementKind::Fuel, index: 0, missing: 1 })
    );
    give(&ctx, &mut state, "material-wood", 1);
    assert_eq!(
        plan_craft(&ctx, &state.player.inventory, smelt, &[]),
        Err(Shortfall { kind: RequirementKind::Catalyst, index: 0, missing: 1 })
    );

    let hand = recipe(&ctx, HAND);
    let status = craftable_status(&ctx, &state, hand);
    assert_eq!(status.reason.as_deref(), Some("ingredients"));
    assert_eq!(status.message.map(|m| m.english()).as_deref(), Some("Missing ingredients."));
    assert_eq!(
        status.missing.map(|m| m.english()).as_deref(),
        Some("Needs 1 more: Iron Ore / Copper Ore (Silver or better).")
    );
    assert_eq!(requirement_label(&ctx, &smelt.inputs[0]).english(), "any ore");
    give(&ctx, &mut state, "ore-iron", 1);
    let normal_only = craftable_status(&ctx, &state, hand);
    assert!(normal_only.missing.is_some(), "normal ore is below the silver minimum");
    give_at(&ctx, &mut state, "ore-iron", 1, Some("silver"));
    let no_tongs = craftable_status(&ctx, &state, hand);
    assert_eq!(no_tongs.missing.map(|m| m.english()).as_deref(), Some("Needs Tongs to hold (not used up)."));
}

#[test]
fn a_batch_hand_craft_stops_when_the_inputs_run_out_and_carries_quality() {
    let (ctx, mut state) = forge();
    give(&ctx, &mut state, "tool-tongs", 1);
    give_at(&ctx, &mut state, "ore-iron", 2, Some("silver"));
    give_at(&ctx, &mut state, "ore-copper", 1, Some("gold"));
    give(&ctx, &mut state, "ore-copper", 5);

    let effects = handle_craft_batch(&ctx, &mut state, HAND, 10, &[]);
    assert!(has_message(&effects, |t| t == "Made Hammered Ingot 3 times."), "{:?}", message_texts(&effects));
    // Lowest quality of the input used: silver for both silver irons, gold for the gold copper.
    assert_eq!(held(&state, "bar-copper", Some("silver")), 2);
    assert_eq!(held(&state, "bar-copper", Some("gold")), 1);
    assert_eq!(held(&state, "ore-copper", None), 5, "normal copper is below the minimum");
    assert_eq!(held(&state, "tool-tongs", None), 1);

    // The same through the command, as a replay sends it.
    let before = state.clone();
    let none_left = apply_command(
        &ctx,
        &mut state,
        &Command::Craft { recipe_id: HAND.to_owned(), count: Some(2), prefer: Vec::new() },
    );
    assert_eq!(message_texts(&none_left), vec!["Missing ingredients.".to_owned()]);
    assert_eq!(state, before);
}

#[test]
fn unlock_conditions_use_the_shared_vocabulary() {
    let (ctx, mut state) = make_engine("crafting-rules", |project| {
        forge_project(project);
        let hand = project.recipes.iter_mut().find(|recipe| recipe.id == HAND).unwrap();
        hand.unlock = Some(RecipeUnlock {
            conditions: vec![EventCondition::Flag { flag: "forge-lit".to_owned(), value: true }],
            ..RecipeUnlock::default()
        });
    });
    give(&ctx, &mut state, "tool-tongs", 1);
    give_at(&ctx, &mut state, "ore-iron", 1, Some("silver"));
    assert_eq!(craftable_status(&ctx, &state, recipe(&ctx, HAND)).reason.as_deref(), Some("locked"));
    state.flags.insert("forge-lit".to_owned(), json!(true));
    assert!(craftable_status(&ctx, &state, recipe(&ctx, HAND)).craftable);
}

/// Stamp a furnace and face it.
fn furnace_at(state: &mut GameState, x: usize, y: usize) {
    state.world.scenes[0].tiles[y][x].machine =
        Some(TileMachine { type_id: "machine-furnace".to_owned(), ..TileMachine::default() });
}

fn machine(state: &GameState, x: usize, y: usize) -> &TileMachine {
    state.world.scenes[0].tiles[y][x].machine.as_ref().expect("machine")
}

fn advance_minutes(ctx: &EngineContext, state: &mut GameState, minutes: u32) {
    state.clock.time_minutes += units::minutes(minutes);
    settle_machines(ctx, state);
}

/// Bars in the bag and in both furnaces (finished, running and queued), counted as the ore pairs
/// they were made from.
fn bars_everywhere(ctx: &EngineContext, state: &GameState) -> u64 {
    let in_bag: u64 =
        state.player.inventory.iter().filter(|s| s.item.id == "bar-iron").map(|s| u64::from(s.quantity)).sum();
    let in_machines: u64 = [(8, 8), (9, 8)]
        .iter()
        .map(|&(x, y)| {
            let machine = machine(state, x, y);
            let finished: u64 = machine.output.iter().flatten().map(|goods| u64::from(goods.quantity)).sum();
            finished + u64::from(machine.processing.is_some()) + machine.queue.len() as u64
        })
        .sum();
    let _ = ctx;
    in_bag + in_machines
}

#[test]
fn two_furnaces_run_their_own_queues_wait_when_full_and_resume_after_a_reload() {
    let (ctx, mut state) = forge();
    furnace_at(&mut state, 8, 8);
    furnace_at(&mut state, 9, 8);
    give(&ctx, &mut state, "tool-tongs", 1);
    give(&ctx, &mut state, "ore-copper", 10);
    give_at(&ctx, &mut state, "ore-iron", 6, Some("gold"));
    give(&ctx, &mut state, "material-wood", 20);

    // Furnace A takes copper only: one running and three queued; a fifth job does not fit.
    at(&mut state, 8, 9, "up");
    let effects = handle_machine_load_batch(&ctx, &mut state, SMELT, 5, &["ore-copper".to_owned()]);
    assert_eq!(message_texts(&effects), vec!["Queued 4× Smelt Any Ore".to_owned()]);
    assert!(machine(&state, 8, 8).processing.is_some());
    assert_eq!(machine(&state, 8, 8).queue.len(), 3);
    assert_eq!(held(&state, "ore-copper", None), 2);
    let full = apply_command(
        &ctx,
        &mut state,
        &Command::MachineLoad { recipe_id: SMELT.to_owned(), count: None, prefer: Vec::new() },
    );
    assert_eq!(message_texts(&full), vec!["Its queue is full.".to_owned()]);

    // Furnace B takes the gold iron first (inventory order puts copper first, so prefer it).
    at(&mut state, 9, 9, "up");
    handle_machine_load_batch(&ctx, &mut state, SMELT, 2, &["ore-iron".to_owned()]);
    assert_eq!(machine(&state, 9, 8).processing.as_ref().and_then(|p| p.quality.as_deref()), Some("gold"));
    assert_eq!(held(&state, "material-wood", None), 14);
    assert_eq!(bars_everywhere(&ctx, &state), 6);

    // Ninety minutes: A finished one and runs its second; B finished one.
    advance_minutes(&ctx, &mut state, 90);
    assert_eq!(machine(&state, 8, 8).output, Some(vec![RecipeIngredient::of("bar-iron", 1)]));
    assert_eq!(machine(&state, 8, 8).queue.len(), 2);
    let b_output = machine(&state, 9, 8).output.clone();
    assert_eq!(
        b_output,
        Some(vec![RecipeIngredient { quality: Some("gold".to_owned()), ..RecipeIngredient::of("bar-iron", 1) }])
    );

    // Save in the middle of production and load it: the same game.
    let saved = serde_json::to_string(&state).expect("save");
    let mut loaded: GameState = serde_json::from_str(&saved).expect("load");
    assert_eq!(hash_state(&loaded), hash_state(&state));

    // Five hours later both games agree. A holds two bars (its capacity) and waits, finished,
    // with its third job; B is done.
    for game in [&mut state, &mut loaded] {
        advance_minutes(&ctx, game, 300);
    }
    assert_eq!(hash_state(&loaded), hash_state(&state));
    let a = machine(&state, 8, 8);
    assert_eq!(a.output, Some(vec![RecipeIngredient::of("bar-iron", 2)]));
    assert!(a.processing.as_ref().is_some_and(|p| p.completes_at_minute < absolute_minute(&state)), "waiting for room");
    assert_eq!(a.queue.len(), 1);
    assert!(machine(&state, 9, 8).processing.is_none());
    assert_eq!(bars_everywhere(&ctx, &state), 6);

    // Collecting from A frees room: the waiting job finishes now and the last one starts now.
    at(&mut state, 8, 9, "up");
    let now = absolute_minute(&state);
    apply_command(&ctx, &mut state, &Command::Interact);
    assert_eq!(held(&state, "bar-iron", None), 2);
    let a = machine(&state, 8, 8);
    assert_eq!(a.output, Some(vec![RecipeIngredient::of("bar-iron", 1)]));
    assert_eq!(a.processing.as_ref().map(|p| p.completes_at_minute), Some(now + 60 * i64::from(units::MINUTE)));
    assert!(a.queue.is_empty());
    assert_eq!(bars_everywhere(&ctx, &state), 6);
    assert_eq!(held(&state, "tool-tongs", None), 1);
}

#[test]
fn a_machine_without_a_queue_still_takes_one_job_at_a_time() {
    let (ctx, mut state) = make_engine("crafting-rules", |project| {
        forge_project(project);
        let furnace = project.machine_types.iter_mut().find(|kind| kind.id == "machine-furnace").unwrap();
        *furnace = MachineTypeDefinition { queue: None, output_capacity: None, ..furnace.clone() };
    });
    furnace_at(&mut state, 8, 8);
    give(&ctx, &mut state, "tool-tongs", 1);
    give(&ctx, &mut state, "ore-copper", 6);
    give(&ctx, &mut state, "material-wood", 3);
    at(&mut state, 8, 9, "up");
    let effects = handle_machine_load_batch(&ctx, &mut state, SMELT, 3, &[]);
    assert_eq!(message_texts(&effects), vec!["Started Smelt Any Ore".to_owned()]);
    assert_eq!(held(&state, "ore-copper", None), 4);
    let busy = handle_machine_load_batch(&ctx, &mut state, SMELT, 1, &[]);
    assert_eq!(message_texts(&busy), vec!["It is already working.".to_owned()]);
}
