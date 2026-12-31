//! Play screen tests: every button runs the right engine command, disabled states follow the
//! engine's numbers, keys and gamepad navigation reach the same buttons as the mouse.

use super::test_support::Fixture;
use super::{GameAction, Panel, ShopTab, ToastKind};
use crate::input::NavAction;
use crate::ui::WidgetId;
use farm_runtime::host::MinigameInput;
use farm_sim::schema::{
    DialogueState, GamePanel, GamePanelEntry, InventorySlot, MinigameSession, RecipeIngredient, ShopSession,
    TileMachine,
};
use farm_sim::Command;

fn command(actions: &[GameAction]) -> Option<&Command> {
    actions.iter().find_map(|action| match action {
        GameAction::Command(command) => Some(command),
        _ => None,
    })
}

#[test]
fn hud_buff_icons_and_time_disappear_at_expiration() {
    let mut fixture = Fixture::starter();
    let images = |fixture: &Fixture| {
        fixture.last.commands.iter().filter(|command| matches!(command, farm_render::DrawCmd::Image { .. })).count()
    };
    fixture.idle();
    let before = images(&fixture);
    farm_sim::buffs::apply(
        &fixture.ctx,
        &mut fixture.state,
        &farm_sim::schema::BuffDefinition {
            id: "lucky-soup".into(),
            stat: "luck".into(),
            amount: 20,
            duration_minutes: 10,
            icon: Some("seed-wheat".into()),
            ..Default::default()
        },
        "soup",
    );
    fixture.idle();
    assert_eq!(images(&fixture), before + 1, "the authored item icon is drawn");
    assert!(fixture.texts().iter().any(|text| text == "lucky-soup"));
    assert!(fixture.texts().iter().any(|text| text == "10 min"));
    fixture.state.clock.time_minutes += farm_sim::units::minutes(10);
    fixture.idle();
    assert_eq!(images(&fixture), before);
    assert!(!fixture.texts().iter().any(|text| text == "lucky-soup"));
}

#[test]
fn skill_reward_stats_follow_the_players_language() {
    let mut fixture = Fixture::with(|project| {
        project.settings.skill_definitions = Some(vec![farm_sim::schema::SkillDefinition {
            id: "gardening".into(),
            name: "Gardening".into(),
            rewards: vec![farm_sim::schema::SkillReward {
                level: 1,
                stat: "maxHealth".into(),
                amount: 5,
                ..Default::default()
            }],
            ..Default::default()
        }]);
    });
    fixture.game_ui.panel = Some(Panel::Inventory);
    for (language, expected) in [(crate::i18n::Lang::En, "Maximum health"), (crate::i18n::Lang::Es, "Salud máxima")] {
        fixture.ui.set_lang(language);
        fixture.idle();
        assert!(fixture.texts().iter().any(|text| text.contains(expected)));
        assert!(!fixture.texts().iter().any(|text| text.contains("maxHealth")));
    }
}

fn with_dialogue(fixture: &mut Fixture, npc: &str, dialogue: &str) {
    fixture.state.dialogue = Some(DialogueState { npc_id: npc.into(), dialogue_id: dialogue.into(), line: None });
    fixture.idle();
}

#[test]
fn dialogue_options_pick_by_click_digit_and_navigation() {
    let mut fixture = Fixture::starter();
    with_dialogue(&mut fixture, "npc-merchant", "dialogue-merchant-greeting");
    let second = WidgetId::new("dialogue-option").with("dialogue-merchant-greeting").with(1usize);
    assert_eq!(command(&fixture.click(second)), Some(&Command::ChooseDialogueOption { index: 1 }));
    assert_eq!(command(&fixture.keys(&["1"])), Some(&Command::ChooseDialogueOption { index: 0 }));
    // A digit past the visible options does nothing.
    assert_eq!(command(&fixture.keys(&["9"])), None);
    fixture.nav(&[NavAction::Down]);
    assert_eq!(command(&fixture.nav(&[NavAction::Accept])), Some(&Command::ChooseDialogueOption { index: 1 }));
    let texts = fixture.texts();
    assert!(texts.iter().any(|text| text == "Merchant Mia"), "{texts:?}");
}

#[test]
fn the_dialogue_portrait_shows_the_npcs_art() {
    let mut fixture = Fixture::starter();
    let images = |fixture: &Fixture| {
        fixture.last.commands.iter().filter(|command| matches!(command, farm_render::DrawCmd::Image { .. })).count()
    };
    fixture.idle();
    let without = images(&fixture);
    // The merchant has no art of its own: the built-in art for its appearance stands in.
    with_dialogue(&mut fixture, "npc-merchant", "dialogue-merchant-greeting");
    assert_eq!(images(&fixture), without + 1, "the portrait is drawn from the NPC's art");
    let portrait = fixture.last.commands.iter().rev().find_map(|command| match command {
        farm_render::DrawCmd::Image { dst, .. } if dst.width <= 48.0 && dst.height <= 48.0 => Some(*dst),
        _ => None,
    });
    assert!(portrait.is_some_and(|dst| dst.width >= 16.0), "{portrait:?}");
}

#[test]
fn a_dialogue_without_options_says_goodbye() {
    let mut fixture = Fixture::starter();
    // The farmer's crop talk has one option; hide it behind a flag the player lacks.
    let npc = fixture.ctx.content.npcs.iter_mut().find(|npc| npc.id == "npc-farmer").unwrap();
    npc.dialogue[1].options[0].requires_flag = Some("never-set".into());
    with_dialogue(&mut fixture, "npc-farmer", "dialogue-farmer-crops");
    let actions = fixture.click(WidgetId::new("dialogue-goodbye"));
    assert_eq!(command(&actions), Some(&Command::CloseDialogue));
}

#[test]
fn long_dialogue_text_wraps_inside_the_card() {
    let mut fixture = Fixture::starter();
    let npc = fixture.ctx.content.npcs.iter_mut().find(|npc| npc.id == "npc-farmer").unwrap();
    npc.dialogue[0].text = "word ".repeat(200);
    with_dialogue(&mut fixture, "npc-farmer", "dialogue-farmer-greeting");
    let lines = fixture.texts().iter().filter(|text| text.starts_with("word")).count();
    assert!(lines > 5, "{lines} lines");
    let width = |text: &str| farm_render::text::measure(farm_render::FontId::Regular, 15.0, text);
    assert!(fixture.texts().iter().filter(|text| text.starts_with("word")).all(|line| width(line) <= 680.0));
}

#[test]
fn a_dialogue_taller_than_the_screen_scrolls_to_the_focused_option() {
    let mut fixture = Fixture::starter();
    fixture.size = (1280.0, 400.0);
    let npc = fixture.ctx.content.npcs.iter_mut().find(|npc| npc.id == "npc-merchant").unwrap();
    let dialogue = npc.dialogue.iter_mut().find(|dialogue| dialogue.id == "dialogue-merchant-greeting").unwrap();
    dialogue.text = "word ".repeat(120);
    let option = dialogue.options[0].clone();
    dialogue.options = (0..6)
        .map(|index| farm_sim::schema::DialogueOption { text: format!("Option {index}"), ..option.clone() })
        .collect();
    with_dialogue(&mut fixture, "npc-merchant", "dialogue-merchant-greeting");
    fixture.idle();
    let scroll = WidgetId::new("dialogue-scroll").with("dialogue-merchant-greeting");
    let (offset, content, view) = fixture.ui.scroll_metrics(scroll).expect("the card scrolls");
    assert!(content > view && view <= 400.0, "{content} in {view}");
    assert_eq!(offset, 0.0);
    // The last option starts out of view; moving the focus down to it scrolls it in.
    let last = WidgetId::new("dialogue-option").with("dialogue-merchant-greeting").with(5usize);
    for _ in 0..5 {
        fixture.nav(&[NavAction::Down]);
    }
    fixture.idle();
    let (offset, _, _) = fixture.ui.scroll_metrics(scroll).unwrap();
    assert!(offset > 0.0, "scrolled to the focused option");
    let rect = fixture.ui.last_rect(last).unwrap();
    assert!(rect.y >= 0.0 && rect.bottom() <= 400.0, "{rect:?}");
    assert_eq!(command(&fixture.nav(&[NavAction::Accept])), Some(&Command::ChooseDialogueOption { index: 5 }));
}

#[test]
fn shop_buys_sells_and_repairs_through_commands() {
    let mut fixture = Fixture::starter();
    fixture.state.shop = Some(ShopSession { shop_id: "shop-general".into() });
    fixture.idle();
    let buy = WidgetId::new("shop-buy").with("seed-wheat");
    assert_eq!(command(&fixture.click(buy)), Some(&Command::BuyItem { item_id: "seed-wheat".into(), quantity: 1 }));
    assert_eq!(
        command(&fixture.click(buy.with("5"))),
        Some(&Command::BuyItem { item_id: "seed-wheat".into(), quantity: 5 })
    );
    // Without money the buttons are disabled: a click does nothing.
    fixture.state.player.money = 0;
    fixture.idle();
    assert!(fixture.ui.last_rect(buy).is_none(), "disabled buttons take no input");
    let rect = fixture.ui.last_rect(buy.with("5"));
    assert!(rect.is_none());

    // Tab switches to Sell (keyboard Tab / gamepad RB).
    fixture.nav(&[NavAction::TabNext]);
    assert_eq!(fixture.game_ui.shop_tab, ShopTab::Sell);
    fixture.idle();
    let sell = WidgetId::new("shop-sell").with("seed-wheat");
    assert_eq!(
        command(&fixture.click(sell)),
        Some(&Command::SellItem { item_id: "seed-wheat".into(), quantity: 1, quality: Some("normal".into()) })
    );
    assert_eq!(
        command(&fixture.click(sell.with("all"))),
        Some(&Command::SellItem { item_id: "seed-wheat".into(), quantity: 10, quality: Some("normal".into()) })
    );

    // Repair a worn hoe.
    let hoe = fixture.state.player.inventory.iter_mut().find(|slot| slot.item.id == "tool-hoe").unwrap();
    hoe.item.durability = Some(40);
    fixture.state.player.money = 1000;
    fixture.click(WidgetId::new("shop-tab").with("Repair"));
    assert_eq!(fixture.game_ui.shop_tab, ShopTab::Repair);
    fixture.idle();
    let actions = fixture.click(WidgetId::new("shop-repair").with("tool-hoe"));
    assert_eq!(command(&actions), Some(&Command::RepairTool { item_id: "tool-hoe".into() }));
    assert_eq!(command(&fixture.click(WidgetId::new("shop").with("close"))), Some(&Command::CloseShop));
}

#[test]
fn daily_limits_disable_purchases_past_what_is_left() {
    let mut fixture = Fixture::starter();
    fixture.state.shop = Some(ShopSession { shop_id: "shop-general".into() });
    fixture.state.player.money = 10_000;
    let limited =
        fixture.ctx.content.shops[0].stock.iter().find(|entry| entry.daily_limit.is_some()).unwrap().item_id.clone();
    fixture.idle();
    fixture.idle();
    let buy = WidgetId::new("shop-buy").with(&limited);
    assert!(fixture.ui.last_rect(buy).is_some());
    // Buy out today's stock: the engine's remaining count disables the button.
    let limit =
        fixture.ctx.content.shops[0].stock.iter().find(|entry| entry.item_id == limited).unwrap().daily_limit.unwrap();
    for _ in 0..limit as usize {
        let effects = farm_sim::apply_command(
            &fixture.ctx,
            &mut fixture.state,
            &Command::BuyItem { item_id: limited.clone(), quantity: 1 },
        );
        let _ = effects;
    }
    fixture.idle();
    assert!(fixture.ui.last_rect(buy).is_none(), "sold out today");
    assert!(fixture.texts().iter().any(|text| text.contains("0/")), "{:?}", fixture.texts());
}

#[test]
fn crafting_crafts_loads_machines_and_places_them() {
    let mut fixture = Fixture::starter();
    fixture.game_ui.panel = Some(Panel::Crafting);
    let item = |id: &str, quantity: u32| {
        let item = fixture_item(id);
        InventorySlot::new(item, quantity)
    };
    fn fixture_item(id: &str) -> farm_sim::schema::Item {
        let project = super::test_support::starter_project();
        let content = farm_sim::create_content_from_project(&project);
        content.items.iter().find(|item| item.id == id).unwrap_or_else(|| panic!("{id}")).clone()
    }
    fixture.state.player.inventory.push(item("material-fiber", 3));
    fixture.idle();
    fixture.idle();
    let hay = WidgetId::new("craft").with("recipe-craft-hay");
    fixture.scroll_to(hay);
    assert_eq!(
        command(&fixture.click(hay)),
        Some(&Command::Craft { recipe_id: "recipe-craft-hay".into(), count: None, prefer: Vec::new() })
    );
    // Without the stone and copper, the furnace can't be crafted and says why.
    assert!(fixture.ui.last_rect(WidgetId::new("craft").with("recipe-craft-furnace")).is_none());

    // Place a machine the player holds on the faced tile.
    fixture.state.player.inventory.push(item("machine-furnace", 1));
    fixture.idle();
    let place = WidgetId::new("craft-place").with("machine-furnace");
    fixture.scroll_to(place);
    assert_eq!(
        command(&fixture.click(place)),
        Some(&Command::PlaceMachine { machine_type_id: "machine-furnace".into() })
    );

    // Facing a furnace: load it.
    let facing = farm_sim::world::world_movement::facing_target(&fixture.state);
    let scene = fixture.state.world.scenes.iter_mut().find(|scene| scene.id == fixture.state.player.scene_id).unwrap();
    scene.tiles[facing.y as usize][facing.x as usize].machine =
        Some(TileMachine { type_id: "machine-furnace".into(), ..TileMachine::default() });
    fixture.state.player.inventory.push(item("ore-copper", 3));
    fixture.state.player.inventory.push(item("material-wood", 1));
    fixture.idle();
    fixture.idle();
    let load = WidgetId::new("craft-load").with("recipe-smelt-copper");
    fixture.scroll_to(load);
    assert_eq!(
        command(&fixture.click(load)),
        Some(&Command::MachineLoad { recipe_id: "recipe-smelt-copper".into(), count: None, prefer: Vec::new() })
    );
    assert!(fixture.ui.last_rect(WidgetId::new("craft-load").with("recipe-smelt-iron")).is_none(), "no iron ore");
    // An idle machine can be picked back up.
    let pick_up = WidgetId::new("craft-pick-up");
    fixture.scroll_to(pick_up);
    assert_eq!(command(&fixture.click(pick_up)), Some(&Command::PickUpMachine));
    assert_eq!(fixture.click(WidgetId::new("crafting").with("close")), [GameAction::ClosePanel]);
}

#[test]
fn a_queueing_machine_shows_its_queue_and_fills_it() {
    let mut fixture = Fixture::with(|project| {
        let furnace = project.machine_types.iter_mut().find(|kind| kind.id == "machine-furnace").unwrap();
        furnace.queue = Some(3);
    });
    fixture.game_ui.panel = Some(Panel::Crafting);
    let content = farm_sim::create_content_from_project(&super::test_support::starter_project());
    let item = |id: &str, quantity: u32| {
        InventorySlot::new(content.items.iter().find(|item| item.id == id).unwrap().clone(), quantity)
    };
    let facing = farm_sim::world::world_movement::facing_target(&fixture.state);
    let scene = fixture.state.world.scenes.iter_mut().find(|scene| scene.id == fixture.state.player.scene_id).unwrap();
    scene.tiles[facing.y as usize][facing.x as usize].machine = Some(TileMachine {
        type_id: "machine-furnace".into(),
        processing: Some(farm_sim::schema::MachineProcessing {
            recipe_id: "recipe-smelt-copper".into(),
            completes_at_minute: i64::MAX,
            quality: None,
        }),
        output: Some(vec![RecipeIngredient { quality: Some("gold".into()), ..RecipeIngredient::of("bar-copper", 2) }]),
        queue: vec![farm_sim::schema::QueuedJob { recipe_id: "recipe-smelt-copper".into(), ..Default::default() }],
        ..TileMachine::default()
    });
    fixture.state.player.inventory.push(item("ore-copper", 9));
    fixture.state.player.inventory.push(item("material-wood", 3));
    fixture.idle();
    fixture.idle();
    let texts = fixture.texts();
    assert!(texts.iter().any(|text| text.contains("1 of 3 waiting")), "{texts:?}");
    assert!(texts.iter().any(|text| text.starts_with("Finished: 2x Copper Bar")), "{texts:?}");
    let fill = WidgetId::new("craft-fill").with("recipe-smelt-copper");
    fixture.scroll_to(fill);
    assert_eq!(
        command(&fixture.click(fill)),
        Some(&Command::MachineLoad { recipe_id: "recipe-smelt-copper".into(), count: Some(2), prefer: Vec::new() })
    );
}

#[test]
fn inventory_uses_and_gifts_items() {
    let mut fixture = Fixture::starter();
    fixture.game_ui.panel = Some(Panel::Inventory);
    fixture.idle();
    fixture.idle();
    let index = fixture.state.player.inventory.iter().position(|slot| slot.item.id == "snack-trail-mix").unwrap();
    let snack = WidgetId::new("inventory").with(index).with("snack-trail-mix");
    assert_eq!(
        fixture.click(snack.with("use")),
        [GameAction::ClosePanel, GameAction::Command(Command::UseItem { item_id: "snack-trail-mix".into() })]
    );
    let gift = fixture.click(snack.with("gift"));
    assert_eq!(command(&gift), Some(&Command::GiveGift { item_id: "snack-trail-mix".into() }));
    // Tools can't be gifted; items without an action can't be used.
    let hoe_index = fixture.state.player.inventory.iter().position(|slot| slot.item.id == "tool-hoe").unwrap();
    assert!(fixture.ui.last_rect(WidgetId::new("inventory").with(hoe_index).with("tool-hoe").with("gift")).is_none());
    assert!(fixture.texts().iter().any(|text| text.starts_with("Total value: $")));
    assert_eq!(fixture.click(WidgetId::new("inventory-close")), [GameAction::ClosePanel]);
}

#[test]
fn quest_log_lists_active_quests_with_progress() {
    let mut fixture = Fixture::starter();
    farm_sim::quests::auto_start_quests(&fixture.ctx, &mut fixture.state);
    fixture.game_ui.panel = Some(Panel::Quests);
    fixture.idle();
    fixture.idle();
    let texts = fixture.texts();
    assert!(texts.iter().any(|text| text == "ACTIVE QUESTS"), "{texts:?}");
    assert!(texts.iter().any(|text| text.starts_with("Rewards: ")), "{texts:?}");
    assert_eq!(fixture.click(WidgetId::new("quests").with("close")), [GameAction::ClosePanel]);
}

#[test]
fn hud_toolbar_and_creator_panels_run_their_actions() {
    let mut fixture = Fixture::starter();
    fixture.panels = vec![GamePanel {
        id: "panel-1".into(),
        title: "Farm".into(),
        entries: vec![
            GamePanelEntry { kind: "money".into(), label: "Gold".into(), ..GamePanelEntry::default() },
            GamePanelEntry { kind: "action".into(), label: "Bless".into(), value: "action-growth-blessing".into() },
        ],
        ..GamePanel::default()
    }];
    fixture.idle();
    assert_eq!(command(&fixture.click(WidgetId::new("hud").with("sleep"))), Some(&Command::Sleep));
    assert_eq!(fixture.click(WidgetId::new("hud").with("quests")), [GameAction::TogglePanel(Panel::Quests)]);
    assert_eq!(fixture.click(WidgetId::new("hud").with("menu")), [GameAction::OpenMenu]);
    let bless = WidgetId::new("panel").with("panel-1").with(1usize);
    assert_eq!(
        command(&fixture.click(bless)),
        Some(&Command::PerformAction { action_id: "action-growth-blessing".into() })
    );
    assert!(fixture.texts().iter().any(|text| text == "Gold: 100"), "{:?}", fixture.texts());
    assert!(fixture.texts().iter().any(|text| text == "Made with Tractr"));
    // While a panel is open, creator actions are disabled (and the HUD is under its backdrop).
    fixture.game_ui.panel = Some(Panel::Inventory);
    fixture.idle();
    assert!(fixture.ui.last_rect(bless).is_none());
    // The HUD takes no keyboard focus: navigation stays in the panel.
    fixture.nav(&[NavAction::Up, NavAction::Up]);
    assert!(fixture.ui.focused().is_some_and(|focus| focus != WidgetId::new("hud").with("sleep")));
}

#[test]
fn minigames_press_release_choose_and_give_up() {
    let mut fixture = Fixture::starter();
    fixture.state.minigame = Some(MinigameSession { minigame_id: "fishing".into(), ..MinigameSession::default() });
    fixture.mount_minigame();
    fixture.idle();
    fixture.idle();
    let primary = WidgetId::new("minigame-primary");
    let actions = fixture.click(primary);
    assert_eq!(actions, [GameAction::Minigame(MinigameInput::Press), GameAction::Minigame(MinigameInput::Release)]);
    assert_eq!(command(&fixture.click(WidgetId::new("minigame-give-up"))), Some(&Command::CancelMinigame));
    // Keyboard accept on the hold button is the host's job (it forwards Space/Enter itself).
    assert!(fixture.nav(&[NavAction::Accept]).is_empty());

    // A battle offers its choices as buttons.
    fixture.ctx.content.minigames.push(farm_sim::schema::MinigameDef {
        id: "duel".into(),
        name: "Duel".into(),
        kind: "simple-battle".into(),
        ..Default::default()
    });
    fixture.state.minigame = Some(MinigameSession { minigame_id: "duel".into(), ..MinigameSession::default() });
    fixture.mount_minigame();
    fixture.idle();
    fixture.idle();
    let guard = WidgetId::new("minigame-choice").with("guard");
    assert_eq!(fixture.click(guard), [GameAction::Minigame(MinigameInput::Act { choice: "guard".into() })]);
    // Focus starts on the first choice; accept picks it.
    let actions = fixture.nav(&[NavAction::Accept]);
    assert!(matches!(actions.as_slice(), [GameAction::Minigame(MinigameInput::Act { .. })]), "{actions:?}");
}

#[test]
fn every_built_in_kind_draws_and_speaks_the_players_language() {
    for (kind, english, spanish) in [
        ("rhythm-tap", "Tap! (Space)", "\u{a1}Pulsa! (Espacio)"),
        ("moving-target", "Hold to move (Space)", "Mant\u{e9}n para mover (Espacio)"),
        ("memory-sequence", "Watch closely\u{2026}", "Mira con atenci\u{f3}n\u{2026}"),
        ("simple-battle", "Attack", "Atacar"),
    ] {
        for (lang, text) in [(crate::i18n::Lang::En, english), (crate::i18n::Lang::Es, spanish)] {
            let mut fixture = Fixture::starter();
            fixture.ui.set_lang(lang);
            fixture.ctx.content.minigames.push(farm_sim::schema::MinigameDef {
                id: "game".into(),
                name: "Game".into(),
                kind: kind.into(),
                ..Default::default()
            });
            fixture.state.minigame = Some(MinigameSession { minigame_id: "game".into(), ..MinigameSession::default() });
            fixture.mount_minigame();
            fixture.idle();
            fixture.idle();
            let texts = fixture.texts();
            assert!(texts.iter().any(|shown| shown == text), "{kind} {lang:?}: {texts:?}");
        }
    }
    // A memory game offers its symbols as choices.
    let mut fixture = Fixture::starter();
    fixture.ctx.content.minigames.push(farm_sim::schema::MinigameDef {
        id: "memory".into(),
        name: "Memory".into(),
        kind: "memory-sequence".into(),
        ..Default::default()
    });
    fixture.state.minigame = Some(MinigameSession { minigame_id: "memory".into(), ..MinigameSession::default() });
    fixture.mount_minigame();
    fixture.idle();
    fixture.idle();
    let moon = WidgetId::new("minigame-choice").with("moon");
    assert_eq!(fixture.click(moon), [GameAction::Minigame(MinigameInput::Act { choice: "moon".into() })]);
}

#[test]
fn timing_bar_draws_its_marker_inside_the_track() {
    let mut fixture = Fixture::starter();
    fixture.state.minigame = Some(MinigameSession { minigame_id: "fishing".into(), ..MinigameSession::default() });
    fixture.mount_minigame();
    fixture.idle();
    let marker = fixture.last.commands.iter().any(|command| {
        matches!(command, farm_render::DrawCmd::FillRect { rect, .. } if rect.width == 3.0 && rect.height == 26.0)
    });
    assert!(marker, "the marker is drawn");
}

#[test]
fn toasts_collapse_and_draw_under_the_hud() {
    let mut fixture = Fixture::starter();
    fixture.game_ui.toasts.push("Watered!", ToastKind::Success);
    fixture.game_ui.toasts.push("Watered!", ToastKind::Success);
    fixture.idle();
    let texts = fixture.texts();
    assert!(texts.iter().any(|text| text == "Watered!") && texts.iter().any(|text| text == "\u{00d7}2"), "{texts:?}");
    assert!(fixture.game_ui.toasts.top > 40.0);
}

/// A toast's box holds every line of its text, at every interface scale: the editor's Play Mode
/// draws the game at scales like 0.86, where a line that measures exactly the box's width used
/// to wrap again when it was drawn and hang out under the box.
#[test]
fn a_toast_s_box_holds_every_line_of_its_text() {
    let long = "The greenhouse on the hill needs forty planks, twelve panes of glass and a patient carpenter before the first frost.";
    for step in 0..=60 {
        let scale = 0.75 + step as f32 * 0.0125;
        for text in ["Planted Wheat! Water it so it grows.", "Watered!", long] {
            let mut fixture = Fixture::starter();
            fixture.scale = scale;
            fixture.size = (1280.0, 690.0);
            fixture.game_ui.toasts.push(text, ToastKind::Success);
            fixture.game_ui.toasts.push("Below it", ToastKind::Success);
            fixture.game_ui.toasts.push(text, ToastKind::Success);
            fixture.idle();
            let ids: Vec<usize> = fixture.game_ui.toasts.visible().iter().map(|toast| toast.id as usize).collect();
            let rects: Vec<farm_render::Rect> =
                ids.iter().map(|id| fixture.ui.last_rect(WidgetId::new("toast").with(*id)).unwrap()).collect();
            // The stack: each toast starts under the one above it.
            assert!(rects[1].y >= rects[0].bottom() && rects[2].y >= rects[1].bottom(), "{rects:?} at {scale}");
            for rect in [rects[0], rects[2]] {
                let lines: Vec<(f32, &str)> = fixture
                    .last
                    .commands
                    .iter()
                    .filter_map(|command| match command {
                        farm_render::DrawCmd::Text { text: line, x, y, .. }
                            if *x >= rect.x
                                && *y >= rect.y - 4.0
                                && *y < rect.bottom() + 60.0
                                && text.contains(line.as_str()) =>
                        {
                            Some((*y, line.as_str()))
                        }
                        _ => None,
                    })
                    .collect();
                let drawn = lines.iter().map(|(_, line)| *line).collect::<Vec<_>>().join(" ");
                assert_eq!(drawn, text, "every word is drawn at scale {scale}");
                for (baseline, line) in &lines {
                    assert!(
                        *baseline > rect.y && *baseline < rect.bottom() - 4.0,
                        "\"{line}\" at {baseline} is inside {rect:?} at scale {scale}"
                    );
                }
            }
        }
    }
}

#[test]
fn ui_scale_and_text_size_scale_hit_areas() {
    let mut fixture = Fixture::starter();
    fixture.size = (2560.0, 1600.0);
    fixture.scale = 2.0;
    fixture.idle();
    let sleep = WidgetId::new("hud").with("sleep");
    let logical = fixture.ui.last_rect(sleep).unwrap();
    // The click helper converts logical centers to physical pixels at scale 2.
    assert_eq!(command(&fixture.click(sleep)), Some(&Command::Sleep));
    fixture.text_scale = 1.4;
    fixture.idle();
    fixture.idle();
    let larger = fixture.ui.last_rect(sleep).unwrap();
    assert!(larger.width > logical.width * 1.2, "{logical:?} → {larger:?}");
}

#[test]
fn narrow_screens_wrap_the_hud_and_hints_without_overlap() {
    let mut fixture = Fixture::starter();
    fixture.size = (800.0, 600.0);
    fixture.idle();
    fixture.idle();
    let tools: Vec<_> = ["inventory", "quests", "craft", "sleep", "menu"]
        .iter()
        .map(|key| fixture.ui.last_rect(WidgetId::new("hud").with(*key)).unwrap())
        .collect();
    for (a, b) in tools.iter().zip(tools.iter().skip(1)) {
        assert!(a.right() <= b.x || a.bottom() <= b.y, "{a:?} overlaps {b:?}");
    }
    assert!(tools.iter().all(|rect| rect.right() <= 800.0), "{tools:?}");
}

#[test]
fn spanish_translates_the_hud_toolbar_and_panels() {
    let mut fixture = Fixture::starter();
    fixture.ui.set_lang(crate::i18n::Lang::Es);
    // Wide enough for the full labels (longer in Spanish) on one row.
    fixture.size = (1920.0, 1080.0);
    fixture.idle();
    fixture.idle();
    let texts = fixture.texts();
    // Season and weather names come from the game's content, not the tables.
    for expected in
        ["Dinero:", "Estaci\u{f3}n:", "D\u{ed}a:", "A\u{f1}o:", "Hora:", "Misiones (J)", "Regar", "Guada\u{f1}a"]
    {
        assert!(texts.iter().any(|text| text == expected), "{expected} missing from {texts:?}");
    }
    assert!(!texts.iter().any(|text| text == "Money:" || text == "Quests (J)"), "{texts:?}");
    // Widget ids don't depend on the language: the same buttons run the same actions.
    assert_eq!(command(&fixture.click(WidgetId::new("hud").with("sleep"))), Some(&Command::Sleep));
    fixture.game_ui.panel = Some(Panel::Inventory);
    fixture.idle();
    fixture.idle();
    let texts = fixture.texts();
    assert!(texts.iter().any(|text| text == "Inventario"), "{texts:?}");
    assert!(texts.iter().any(|text| text.starts_with("Valor total: $")), "{texts:?}");
    assert_eq!(fixture.click(WidgetId::new("inventory-close")), [GameAction::ClosePanel]);
}

#[test]
fn readable_font_draws_the_interface_in_atkinson_hyperlegible() {
    use farm_render::{DrawCmd, FontId};
    let fonts = |fixture: &Fixture| -> Vec<FontId> {
        fixture
            .last
            .commands
            .iter()
            .filter_map(|command| match command {
                DrawCmd::Text { font, .. } => Some(*font),
                _ => None,
            })
            .collect()
    };
    let mut fixture = Fixture::starter();
    fixture.idle();
    fixture.idle();
    // The built-in game lettering by default (Inter where it lacks a glyph).
    let builtin = crate::skin::SkinFonts::builtin();
    let game = [builtin.heading, builtin.body].map(Option::unwrap);
    let lettering = fonts(&fixture);
    assert!(
        lettering.iter().all(|font| game.contains(font) || matches!(font, FontId::Regular | FontId::Bold)),
        "{lettering:?}"
    );
    assert!(lettering.contains(&game[0]) && lettering.contains(&game[1]), "{lettering:?}");
    let default_width = fixture.ui.last_rect(WidgetId::new("hud").with("quests")).unwrap().width;

    fixture.ui.set_readable_font(true);
    fixture.idle();
    fixture.idle();
    let readable = fonts(&fixture);
    assert!(readable.contains(&FontId::ReadableRegular) && readable.contains(&FontId::ReadableBold), "{readable:?}");
    // Text the readable face can't draw stays in Inter.
    assert_eq!(fixture.ui.face(FontId::Bold, "Harvest"), FontId::ReadableBold);
    assert_eq!(fixture.ui.face(FontId::Regular, "\u{7530}"), FontId::Regular);
    // Layout measures the face it draws: the toolbar button follows its label's new width.
    let width = fixture.ui.last_rect(WidgetId::new("hud").with("quests")).unwrap().width;
    assert_ne!(width, default_width);
    assert_eq!(command(&fixture.click(WidgetId::new("hud").with("sleep"))), Some(&Command::Sleep));
}

#[test]
fn inventory_holds_seeds_and_fertilizer_for_planting() {
    let mut fixture = Fixture::starter();
    fixture.game_ui.panel = Some(Panel::Inventory);
    fixture.idle();
    fixture.idle();
    let slot_id = |fixture: &Fixture, id: &str| {
        let index = fixture.state.player.inventory.iter().position(|slot| slot.item.id == id).unwrap();
        WidgetId::new("inventory").with(index).with(id)
    };
    let seed = slot_id(&fixture, "seed-tomato");
    assert_eq!(fixture.click(seed.with("hold")), [GameAction::Hold("seed-tomato".into())]);
    // The host toggles what is held; the button then reads "Held".
    fixture.game_ui.planting.toggle(&fixture.ctx.content, "seed-tomato");
    fixture.game_ui.planting.toggle(&fixture.ctx.content, "fertilizer-basic");
    fixture.idle();
    assert!(fixture.texts().iter().any(|text| text == "Held"));
    assert_eq!(fixture.game_ui.planting.seed.as_deref(), Some("seed-tomato"));
    assert_eq!(fixture.game_ui.planting.fertilizer.as_deref(), Some("fertilizer-basic"));
    // Tools can't be held; toggling again puts the seed away.
    let hoe = slot_id(&fixture, "tool-hoe");
    assert!(fixture.ui.last_rect(hoe.with("hold")).is_none());
    fixture.game_ui.planting.toggle(&fixture.ctx.content, "tool-hoe");
    fixture.game_ui.planting.toggle(&fixture.ctx.content, "seed-tomato");
    assert_eq!(fixture.game_ui.planting.seed, None);
    // Running out puts it away.
    fixture.state.player.inventory.retain(|slot| slot.item.id != "fertilizer-basic");
    fixture.idle();
    assert_eq!(fixture.game_ui.planting.fertilizer, None);
}

#[test]
fn a_pack_minigame_draws_its_own_frame_scaled_into_the_window() {
    use farm_runtime::canvas::{parse_canvas, CanvasLimits, MinigameCanvas, CANVAS_HEIGHT, CANVAS_WIDTH};
    let mut fixture = Fixture::starter();
    fixture.ctx.content.minigames.push(farm_sim::schema::MinigameDef {
        id: "glow:catch".into(),
        name: "Lantern Catch".into(),
        kind: "glow:lantern-catch".into(),
        ..Default::default()
    });
    fixture.state.minigame = Some(MinigameSession { minigame_id: "glow:catch".into(), ..MinigameSession::default() });
    let raw = serde_json::json!([
        { "type": "rect", "x": 0, "y": 0, "w": 400, "h": 240, "color": "#102030" },
        { "type": "rect", "x": 100, "y": 50, "w": 40, "h": 20, "radius": 4, "color": "accent" },
        { "type": "text", "x": 200, "y": 30, "text": "Caught 2 / 6", "align": "center", "bold": true },
        { "type": "sprite", "x": 10, "y": 10, "w": 32, "h": 32, "item": "parsnip-seeds" },
        { "type": "rect", "x": 390, "y": 230, "w": 500, "h": 500, "color": "#ff0000" },
    ]);
    let commands = parse_canvas(&raw, &CanvasLimits::default()).unwrap();
    let mut view = farm_runtime::host::HostedMinigame::mount(None, 0.5).unwrap().view();
    view.kind = "glow:lantern-catch".into();
    view.canvas = Some(MinigameCanvas { pack_id: "glow".into(), commands });
    fixture.minigame = Some(view);
    fixture.idle();
    fixture.idle();
    assert!(fixture.texts().iter().any(|text| text == "Caught 2 / 6"), "{:?}", fixture.texts());
    // The background fills the canvas, scaled to the window's width.
    let background = fixture.last.commands.iter().find_map(|command| match command {
        farm_render::DrawCmd::FillRect { rect, color, .. } if *color == farm_render::Color::rgb(0x10, 0x20, 0x30) => {
            Some(*rect)
        }
        _ => None,
    });
    let background = background.expect("the background is drawn");
    let scale = background.width / CANVAS_WIDTH;
    assert!(scale > 0.5 && scale <= 2.0, "{background:?}");
    assert!((background.height - CANVAS_HEIGHT * scale).abs() < 0.01);
    // What reaches past the canvas is clipped to it.
    let clipped = fixture.last.commands.iter().any(|command| {
        matches!(command, farm_render::DrawCmd::ClipRect { rect } if (rect.width - background.width).abs() < 0.01)
    });
    assert!(clipped, "the canvas is clipped");
    // No primary button: input comes from the game keys. Give up still cancels, and Space or
    // Enter never reach it (it takes no focus).
    assert!(fixture.ui.last_rect(WidgetId::new("minigame-primary")).is_none());
    for nav in [NavAction::Down, NavAction::Right, NavAction::Up, NavAction::Accept] {
        assert!(fixture.nav(&[nav]).is_empty(), "{nav:?}");
    }
    assert!(fixture.ui.focused().is_none());
    assert_eq!(command(&fixture.click(WidgetId::new("minigame-give-up"))), Some(&Command::CancelMinigame));
}

#[test]
fn the_pointer_over_a_pack_minigame_reaches_it_in_canvas_units() {
    use crate::input::UiInput;
    use farm_runtime::canvas::{CanvasPointer, MinigameCanvas, CANVAS_WIDTH};
    let mut fixture = Fixture::starter();
    fixture.ctx.content.minigames.push(farm_sim::schema::MinigameDef {
        id: "glow:catch".into(),
        name: "Lantern Catch".into(),
        kind: "glow:lantern-catch".into(),
        ..Default::default()
    });
    fixture.state.minigame = Some(MinigameSession { minigame_id: "glow:catch".into(), ..MinigameSession::default() });
    let mut view = farm_runtime::host::HostedMinigame::mount(None, 0.5).unwrap().view();
    view.kind = "glow:lantern-catch".into();
    view.canvas = Some(MinigameCanvas { pack_id: "glow".into(), commands: Vec::new() });
    fixture.minigame = Some(view);
    fixture.idle();
    fixture.idle();
    let frame = fixture.ui.last_rect(WidgetId::new("minigame-canvas")).expect("the canvas takes the pointer");
    let (scale, ui_scale) = (frame.width / CANVAS_WIDTH, fixture.scale);
    let physical = |x: f32, y: f32| Some(((frame.x + x * scale) * ui_scale, (frame.y + y * scale) * ui_scale));
    let pointers = |actions: Vec<GameAction>| -> Vec<CanvasPointer> {
        actions
            .into_iter()
            .filter_map(|action| match action {
                GameAction::MinigamePointer(pointer) => Some(pointer),
                _ => None,
            })
            .collect()
    };
    let near = |pointer: &CanvasPointer, x: f32, y: f32| (pointer.x - x).abs() < 0.01 && (pointer.y - y).abs() < 0.01;
    // Hovering, pressing, dragging off the canvas (held: it stays on the edge) and letting go.
    let hover = pointers(fixture.frame(UiInput { pointer: physical(100.0, 50.0), ..UiInput::default() }));
    assert!(matches!(&hover[..], [p] if near(p, 100.0, 50.0) && !p.down && !p.pressed && !p.released), "{hover:?}");
    let press =
        UiInput { pointer: physical(200.0, 120.0), pointer_pressed: true, pointer_down: true, ..UiInput::default() };
    let pressed = pointers(fixture.frame(press));
    assert!(matches!(&pressed[..], [p] if near(p, 200.0, 120.0) && p.down && p.pressed && !p.released), "{pressed:?}");
    let drag = UiInput { pointer: physical(-50.0, 120.0), pointer_down: true, ..UiInput::default() };
    let dragged = pointers(fixture.frame(drag));
    assert!(matches!(&dragged[..], [p] if near(p, 0.0, 120.0) && p.down && !p.pressed), "{dragged:?}");
    let up = UiInput { pointer: physical(-50.0, 120.0), pointer_released: true, ..UiInput::default() };
    let released = pointers(fixture.frame(up));
    assert!(matches!(&released[..], [p] if !p.down && p.released), "{released:?}");
    // A tap within one frame is a press and a release.
    let tap =
        UiInput { pointer: physical(10.0, 20.0), pointer_pressed: true, pointer_released: true, ..UiInput::default() };
    let tapped = pointers(fixture.frame(tap));
    assert!(matches!(&tapped[..], [p] if near(p, 10.0, 20.0) && p.pressed && p.released && !p.down), "{tapped:?}");
    // Off the canvas, nothing is reported: not hovering, not a press, not its release.
    let outside = physical(-50.0, 120.0);
    assert!(pointers(fixture.frame(UiInput { pointer: outside, ..UiInput::default() })).is_empty());
    let press = UiInput { pointer: outside, pointer_pressed: true, pointer_down: true, ..UiInput::default() };
    assert!(pointers(fixture.frame(press)).is_empty());
    let drag = UiInput { pointer: physical(100.0, 50.0), pointer_down: true, ..UiInput::default() };
    let dragged_in = pointers(fixture.frame(drag));
    assert!(matches!(&dragged_in[..], [p] if !p.down && !p.pressed), "hovering only: {dragged_in:?}");
    let up = UiInput { pointer: physical(100.0, 50.0), pointer_released: true, ..UiInput::default() };
    assert!(pointers(fixture.frame(up)).iter().all(|p| !p.released && !p.pressed));
}

#[test]
fn failed_request_log_shows_deadline_and_actual_rolled_objective() {
    use farm_sim::schema::{Quest, QuestObjective};
    let mut fixture = Fixture::with(|project| {
        project.quests = vec![Quest {
            id: "request".into(),
            name: "Request".into(),
            objectives: vec![QuestObjective {
                id: "collect".into(),
                r#type: "collect".into(),
                description: "Outdated template target".into(),
                target_item_id: Some("material-wood".into()),
                target_item_quantity: Some(9),
                ..Default::default()
            }],
            ..Default::default()
        }];
    });
    let request = fixture.ctx.content.quests[0].clone();
    let progress = fixture.state.quests.get_mut("request").unwrap();
    progress.status = "failed".into();
    progress.deadline_day = Some(5);
    progress.request = Some(Box::new(request));
    fixture.game_ui.panel = Some(Panel::Quests);
    fixture.idle();
    fixture.idle();
    let texts = fixture.texts();
    assert!(texts.iter().any(|text| text == "FAILED QUESTS"), "{texts:?}");
    assert!(texts.iter().any(|text| text.contains("Deadline: day 5")), "{texts:?}");
    assert!(texts.iter().any(|text| text.contains("Collect 9 ×")), "{texts:?}");
    assert!(!texts.iter().any(|text| text.contains("Outdated template target")), "{texts:?}");
}

/// A game with goals (a collection) and mail, like the full farming sample.
fn with_goals_and_mail(project: &mut farm_sim::GameProject) {
    let item = project.items[0].id.clone();
    project.collections =
        Some(vec![
            serde_json::from_value(serde_json::json!({ "id": "museum", "name": "Museum", "items": [item] })).unwrap()
        ]);
    project.mail = Some(vec![serde_json::from_value(
        serde_json::json!({ "id": "welcome", "subject": "Welcome", "text": "Hello." }),
    )
    .unwrap()]);
}

/// #5 of the roadmap's fixes: with Goals and Mail the toolbar no longer drops to a second row
/// at 1280×800. Every button is there, on the stats' row, inside the screen.
#[test]
fn goals_and_mail_keep_the_toolbar_on_one_row_at_1280x800() {
    let mut fixture = Fixture::with(with_goals_and_mail);
    fixture.size = (1280.0, 800.0);
    fixture.idle();
    fixture.idle();
    let keys = ["inventory", "quests", "craft", "goals", "mail", "sleep", "menu"];
    let tools: Vec<_> = keys
        .iter()
        .map(|key| fixture.ui.last_rect(WidgetId::new("hud").with(*key)).unwrap_or_else(|| panic!("no {key} button")))
        .collect();
    let row = tools[0].y;
    assert!(tools.iter().all(|rect| (rect.y - row).abs() < 0.5), "one row: {tools:?}");
    assert!(tools.iter().all(|rect| rect.x >= 0.0 && rect.right() <= 1280.0), "{tools:?}");
    for (a, b) in tools.iter().zip(tools.iter().skip(1)) {
        assert!(a.right() <= b.x, "{a:?} overlaps {b:?}");
    }
    // The stats share the row: the bar is one row high (its bottom is where toasts start).
    assert!(fixture.game_ui.toasts.top < 70.0, "the bar is one row: toasts start at {}", fixture.game_ui.toasts.top);
    // The buttons still do their jobs.
    assert_eq!(fixture.click(WidgetId::new("hud").with("goals")), [GameAction::TogglePanel(Panel::Goals)]);
    assert_eq!(fixture.click(WidgetId::new("hud").with("mail")), [GameAction::TogglePanel(Panel::Mail)]);
    assert_eq!(command(&fixture.click(WidgetId::new("hud").with("sleep"))), Some(&Command::Sleep));

    // Larger text keeps the words and wraps instead: nothing is cut off or lost.
    fixture.text_scale = 1.4;
    fixture.idle();
    fixture.idle();
    let larger: Vec<_> =
        keys.iter().map(|key| fixture.ui.last_rect(WidgetId::new("hud").with(*key)).unwrap()).collect();
    assert!(larger.iter().all(|rect| rect.x >= 0.0 && rect.right() <= 1280.0), "{larger:?}");
    assert!(fixture.texts().iter().any(|text| text == "Goals"), "{:?}", fixture.texts());
}

/// A game without sleep or farming (#243) has no Sleep button and no hints for their keys.
#[test]
fn the_hud_follows_the_games_rules() {
    let mut fixture = Fixture::with(|project| {
        project.settings.rules = Some(farm_sim::schema::GameRules {
            sleep: Some("none".into()),
            farming: Some(false),
            ..Default::default()
        });
    });
    fixture.size = (1920.0, 1080.0);
    fixture.idle();
    fixture.idle();
    assert!(fixture.ui.last_rect(WidgetId::new("hud").with("sleep")).is_none());
    assert!(fixture.ui.last_rect(WidgetId::new("hud").with("menu")).is_some());
    let texts = fixture.texts();
    assert!(!texts.iter().any(|text| text.starts_with("Sleep") || text == "Water" || text == "Till"), "{texts:?}");
    // The classic game has all three.
    let mut classic = Fixture::starter();
    classic.size = (1920.0, 1080.0);
    classic.idle();
    classic.idle();
    let texts = classic.texts();
    assert!(
        texts.iter().any(|text| text.starts_with("Sleep")) && texts.iter().any(|text| text == "Water"),
        "{texts:?}"
    );
}

/// Properties (#244) with a HUD style show beside energy: the player's, and the value of the
/// scene the player is in.
#[test]
fn properties_show_on_the_hud() {
    let mut fixture = Fixture::with(|project| {
        let scene = project.scenes[0].id.clone();
        project.properties = Some(vec![
            serde_json::from_value(serde_json::json!({
                "id": "oxygen", "name": "Oxygen", "scope": "player", "unit": "%", "initial": 80, "hud": "meter"
            }))
            .unwrap(),
            serde_json::from_value(serde_json::json!({
                "id": "pressure", "name": "Pressure", "scope": "scene", "unit": "kPa", "initial": 55,
                "scenes": [scene], "hud": "number"
            }))
            .unwrap(),
            serde_json::from_value(serde_json::json!({ "id": "hidden", "name": "Hidden", "scope": "player" })).unwrap(),
        ]);
    });
    fixture.size = (1920.0, 1080.0);
    fixture.idle();
    fixture.idle();
    let texts = fixture.texts();
    for expected in ["Oxygen:", "80%", "Pressure:", "55 kPa", "Energy:"] {
        assert!(texts.iter().any(|text| text == expected), "{expected} missing from {texts:?}");
    }
    assert!(!texts.iter().any(|text| text.starts_with("Hidden")), "{texts:?}");
    // The HUD follows the value, and a scene without the property shows none.
    fixture.state.flags.insert("oxygen".into(), serde_json::json!(12.5));
    fixture.state.player.scene_id = "somewhere-else".into();
    fixture.idle();
    let texts = fixture.texts();
    assert!(texts.iter().any(|text| text == "12%"), "{texts:?}");
    assert!(!texts.iter().any(|text| text == "Pressure:"), "{texts:?}");
}
