//! Screens of the game's own (`UiScreen`): they stand in for the built-in screens, read the
//! same game the built-in ones do, and every choice is an engine command or a game action.

use super::test_support::{starter_project, Fixture};
use super::{GameAction, GameScope, Panel, SOURCES, VALUES};
use crate::input::{InputDevice, NavAction, UiInput};
use crate::i18n::Lang;
use crate::layout::RectExt;
use farm_runtime::screen_bind::BindScope;
use farm_sim::schema::{DialogueState, GameProject, ShopSession, UiInterface, UiScreen};
use farm_sim::Command;
use serde_json::{json, Value};

fn screen(value: Value) -> UiScreen {
    serde_json::from_value(value).unwrap()
}

fn with_screens(screens: Vec<Value>) -> Fixture {
    let mut project: GameProject = starter_project();
    project.interface =
        Some(UiInterface { screens: screens.into_iter().map(screen).collect(), ..Default::default() });
    Fixture::of_project(project)
}

/// A cargo grid with a detail pane: the roadmap's example of a replaced backpack.
fn cargo() -> Value {
    json!({
        "id": "cargo", "title": "Cargo ({inventory.used}/{inventory.size})", "replaces": "inventory",
        "root": { "type": "row", "gap": 16, "children": [
            { "type": "slots", "source": "inventory", "columns": 4, "count": "inventory.size", "fit": true,
              "slot": { "itemId": "{id}", "quantity": "{quantity}", "tooltip": "{name}",
                        "selected": "index == local.picked", "action": "set:picked={index}",
                        "focusAction": "set:hover={index}" } },
            { "type": "repeat", "source": "inventory", "filter": "index == local.picked",
              "empty": { "type": "text", "text": "Pick something", "muted": true },
              "template": { "type": "box", "frame": "slot", "children": [
                  { "type": "text", "text": "{name}", "bold": true },
                  { "type": "text", "text": "{description}", "muted": true },
                  { "type": "text", "text": "Worth {price}" },
                  { "type": "button", "label": "Eat", "when": "canUse",
                    "action": [{ "type": "useItem", "itemId": "{id}" }, "close"] },
                  { "type": "button", "label": "Hold", "when": "canHold", "primary": "held",
                    "action": "hold:{id}" }
              ] } }
        ] }
    })
}

#[test]
fn a_screen_stands_in_for_the_inventory() {
    let mut fixture = with_screens(vec![cargo()]);
    fixture.game_ui.panel = Some(Panel::Inventory);
    fixture.idle();
    fixture.idle();
    let texts = fixture.texts();
    assert!(texts.contains(&"Cargo (6/20)".to_owned()), "{texts:?}");
    assert!(texts.contains(&"Pick something".to_owned()));
    // The built-in inventory is not drawn.
    assert!(!texts.iter().any(|text| text.contains("slots used")), "{texts:?}");
    // Stack sizes sit on the slots.
    assert!(texts.contains(&"10".to_owned()));

    // Choosing the sixth slot (the trail mix) fills the detail pane.
    let hit = fixture
        .ui
        .hits()
        .iter()
        .filter(|hit| hit.focusable && hit.rect.width == 48.0)
        .nth(5)
        .copied()
        .expect("six item slots");
    let (x, y) = hit.rect.center();
    assert!(fixture.click_at((x, y)).is_empty(), "a set action is the screen's own business");
    fixture.idle();
    let texts = fixture.texts();
    assert!(texts.contains(&"Trail Mix".to_owned()), "{texts:?}");
    assert!(!texts.contains(&"Pick something".to_owned()));
    assert_eq!(fixture.game_ui.locals["cargo"]["picked"], json!(5));

    // Its button runs the engine command, then closes the screen.
    let actions = fixture.click_text("Eat");
    assert_eq!(
        actions,
        [
            GameAction::Command(Command::UseItem { item_id: "snack-trail-mix".into() }),
            GameAction::ClosePanel
        ]
    );
    // The header's close button closes the panel too.
    fixture.game_ui.panel = None;
    fixture.idle();
    assert!(fixture.game_ui.locals.is_empty(), "a closed screen forgets its variables");
}

#[test]
fn seeds_are_held_through_the_screen() {
    let mut fixture = with_screens(vec![cargo()]);
    fixture.game_ui.panel = Some(Panel::Inventory);
    fixture.game_ui.locals.entry("cargo".into()).or_default().insert("picked".into(), json!(0));
    fixture.idle();
    fixture.idle();
    assert_eq!(fixture.click_text("Hold"), [GameAction::Hold("seed-wheat".into())]);
}

#[test]
fn a_gamepad_reaches_a_screens_widgets_and_tooltips_follow_the_focus() {
    let mut fixture = with_screens(vec![cargo()]);
    fixture.game_ui.panel = Some(Panel::Inventory);
    fixture.idle();
    fixture.idle();
    fixture.nav(&[NavAction::Right]);
    fixture.idle();
    // The focused slot's tooltip names its item, and its focus action set the screen's variable.
    let texts = fixture.texts();
    assert!(texts.iter().any(|text| text == "Tomato Seeds" || text == "Wheat Seeds"), "{texts:?}");
    assert!(fixture.game_ui.locals["cargo"].contains_key("hover"));
    // Accept chooses it.
    fixture.nav(&[NavAction::Accept]);
    fixture.idle();
    assert!(fixture.game_ui.locals["cargo"].contains_key("picked"));
}

#[test]
fn an_overlay_stands_in_for_the_hud() {
    let hud = json!({
        "id": "status", "title": "Status", "kind": "overlay", "replaces": "hud", "anchor": "topRight",
        "frame": "hud", "width": 220,
        "root": { "type": "column", "gap": 4, "children": [
            { "type": "text", "text": "Purse {money}", "bold": true },
            { "type": "progress", "value": "player.energyRatio", "label": "Energy {player.energy}/{player.maxEnergy}" },
            { "type": "button", "label": "Bag", "action": "toggle:inventory" },
            { "type": "button", "label": "Pause", "action": "menu" }
        ] }
    });
    let badge = json!({
        "id": "rich", "title": "", "kind": "overlay", "anchor": "bottomLeft", "visibleWhen": "player.money >= 500",
        "root": { "type": "text", "text": "Rich!" }
    });
    let mut fixture = with_screens(vec![hud, badge]);
    fixture.idle();
    fixture.idle();
    let texts = fixture.texts();
    assert!(texts.contains(&"Purse $100".to_owned()), "{texts:?}");
    assert!(texts.contains(&"Energy 100/100".to_owned()), "{texts:?}");
    // The built-in bar and toolbar are gone.
    assert!(!texts.iter().any(|text| text.starts_with("Money") || text.starts_with("Inventory")), "{texts:?}");
    assert!(!texts.contains(&"Rich!".to_owned()));
    // An overlay does not take the keys: the game is not behind a modal.
    assert!(!fixture.game_ui.host_modal_open());
    assert_eq!(fixture.click_text("Bag"), [GameAction::ToggleScreen("inventory".into())]);
    assert_eq!(fixture.click_text("Pause"), [GameAction::OpenMenu]);
    // The badge shows once its condition holds.
    fixture.state.player.money = 500;
    fixture.idle();
    assert!(fixture.texts().contains(&"Rich!".to_owned()));
    // Its bottom-left anchor puts it under everything else.
    let (_, y) = fixture.text_point("Rich!").unwrap();
    assert!(y > 700.0, "{y}");
}

#[test]
fn a_screen_stands_in_for_the_shop() {
    let shop = json!({
        "id": "counter", "title": "{shop.name}", "replaces": "shop", "width": 520,
        "root": { "type": "column", "gap": 8, "children": [
            { "type": "text", "text": "You have {money}" },
            { "type": "list", "source": "shopStock", "limit": 3,
              "item": { "text": "{name}", "detail": "{price}", "icon": "{id}",
                        "action": { "type": "buyItem", "itemId": "{id}", "quantity": 1 } } },
            { "type": "heading", "text": "Sell" },
            { "type": "repeat", "source": "shopSell", "limit": 1, "template":
              { "type": "button", "label": "Sell all {name}",
                "action": { "type": "sellItem", "itemId": "{id}", "quantity": "{quantity}", "quality": "{quality}" } } },
            { "type": "button", "label": "Leave", "action": "close" }
        ] }
    });
    let mut fixture = with_screens(vec![shop]);
    fixture.state.shop = Some(ShopSession { shop_id: "shop-general".into() });
    fixture.idle();
    fixture.idle();
    let texts = fixture.texts();
    assert!(texts.contains(&"General Store".to_owned()), "{texts:?}");
    assert!(texts.contains(&"You have $100".to_owned()));
    // The built-in shop's tabs are not there.
    assert!(!texts.contains(&"Buy".to_owned()), "{texts:?}");
    assert_eq!(
        fixture.click_text("Wheat Seeds"),
        [GameAction::Command(Command::BuyItem { item_id: "seed-wheat".into(), quantity: 1 })]
    );
    assert_eq!(
        fixture.click_text("Sell all Wheat Seeds"),
        [GameAction::Command(Command::SellItem {
            item_id: "seed-wheat".into(),
            quantity: 10,
            quality: Some("normal".into())
        })]
    );
    // Closing a screen in place of the shop leaves the shop.
    assert_eq!(fixture.click_text("Leave"), [GameAction::Command(Command::CloseShop)]);
}

#[test]
fn a_screen_stands_in_for_the_dialogue_box() {
    let talk = json!({
        "id": "talk", "title": "", "replaces": "dialogue", "anchor": "bottom", "y": -24, "width": 640,
        "frame": "dialogue", "header": false,
        "root": { "type": "column", "gap": 8, "children": [
            { "type": "portrait", "npcId": "{dialogue.npc}", "expression": "{dialogue.expression}" },
            { "type": "text", "text": "{dialogue.text}" },
            { "type": "repeat", "source": "dialogueOptions", "template":
              { "type": "button", "label": "{number}. {text}",
                "action": { "type": "chooseDialogueOption", "index": "{index}" } },
              "empty": { "type": "button", "label": "{tr.dialogue.goodbye}", "action": "close", "focus": true } }
        ] }
    });
    let mut fixture = with_screens(vec![talk]);
    fixture.state.dialogue =
        Some(DialogueState { npc_id: "npc-merchant".into(), dialogue_id: "dialogue-merchant-greeting".into(), line: None });
    fixture.idle();
    fixture.idle();
    let options = farm_sim::overlay::overlay_view(&fixture.ctx, &fixture.state).visible_dialogue_options;
    assert!(options.len() >= 2);
    let texts = fixture.texts();
    assert!(texts.contains(&"Merchant Mia".to_owned()), "{texts:?}");
    let second = format!("2. {}", options[1].text);
    assert_eq!(
        fixture.click_text(&second),
        [GameAction::Command(Command::ChooseDialogueOption { index: 1 })]
    );
    // Number keys still pick.
    assert_eq!(fixture.keys(&["1"]), [GameAction::Command(Command::ChooseDialogueOption { index: 0 })]);
    // A dialogue without options: the creator's goodbye button closes it, in the player's language.
    fixture.state.dialogue =
        Some(DialogueState { npc_id: "npc-farmer".into(), dialogue_id: "dialogue-farmer-crops".into(), line: None });
    fixture.idle();
    if farm_sim::overlay::overlay_view(&fixture.ctx, &fixture.state).visible_dialogue_options.is_empty() {
        fixture.idle();
        assert_eq!(fixture.click_text("Goodbye"), [GameAction::Command(Command::CloseDialogue)]);
    }
}

#[test]
fn a_screen_of_its_own_opens_as_a_panel_and_reports_what_is_wrong() {
    let almanac = json!({
        "id": "almanac", "title": "Almanac", "hotkey": "k",
        "root": { "type": "column", "gap": 6, "children": [
            { "type": "text", "text": "{clock.season}, day {clock.day} of {clock.seasonDays}" },
            { "type": "text", "text": "{clock.wether}" },
            { "type": "button", "label": "Ring", "action": "action:ring-bell" },
            { "type": "button", "label": "Ledger", "action": "script:ledger:tip" },
            { "type": "button", "label": "Dance", "action": "dance" },
            { "type": "button", "label": "Crafting", "action": "open:crafting" }
        ] }
    });
    let broken = json!({ "id": "broken", "title": "Broken", "root": { "type": "carousel" } });
    let mut fixture = with_screens(vec![almanac, broken]);
    fixture.game_ui.panel = Some(Panel::Custom);
    fixture.game_ui.custom = Some("almanac".into());
    fixture.idle();
    fixture.idle();
    assert!(fixture.game_ui.host_modal_open());
    let texts = fixture.texts();
    assert!(texts.contains(&"Spring, day 1 of 28".to_owned()), "{texts:?}");
    assert_eq!(
        fixture.click_text("Ring"),
        [GameAction::Command(Command::PerformAction { action_id: "ring-bell".into() })]
    );
    assert_eq!(
        fixture.click_text("Ledger"),
        [GameAction::ScriptScreen { screen: "ledger".into(), action: "tip".into() }]
    );
    assert_eq!(fixture.click_text("Crafting"), [GameAction::OpenScreen("crafting".into())]);
    // An action that is none: nothing happens, and the creator is told.
    assert!(fixture.click_text("Dance").is_empty());
    assert!(fixture.game_ui.toasts.history().iter().any(|(text, _)| text.contains("unknown action")));

    // A tree that does not parse shows why in the screen's place.
    fixture.game_ui.custom = Some("broken".into());
    fixture.idle();
    fixture.idle();
    assert!(fixture.texts().iter().any(|text| text.contains("unknown widget")), "{:?}", fixture.texts());
    // A screen that is not there closes the panel.
    fixture.game_ui.custom = Some("gone".into());
    fixture.idle();
    assert_eq!(fixture.game_ui.panel, None);
}

#[test]
fn every_listed_name_and_source_answers() {
    let mut fixture = Fixture::starter();
    fixture.state.shop = Some(ShopSession { shop_id: "shop-general".into() });
    fixture.idle();
    let overlay = farm_sim::overlay::overlay_view(&fixture.ctx, &fixture.state);
    let calendar = farm_runtime::host::calendar_view(&fixture.ctx.content, &fixture.state);
    let bindings = crate::settings::Bindings::default();
    let planting = super::Planting::default();
    let info = super::GameInfoView::default();
    let view = super::GameView {
        state: &fixture.state,
        content: &fixture.ctx.content,
        ctx: &fixture.ctx,
        overlay: &overlay,
        calendar: &calendar,
        panels: &[],
        minigame: None,
        art: super::ItemArt { assets: &[], pixel_art: true, builtin: None },
        bindings: &bindings,
        show_made_with: false,
        keys_active: true,
        planting: &planting,
        screens: &[],
        info: &info,
        hints: &[],
        script_screens: &[],
    };
    let scope = GameScope { view: &view, lang: Lang::default(), device: InputDevice::Keyboard };
    for (name, _) in VALUES {
        let path = match name.strip_suffix(".*") {
            // Names that take an id: any id answers for flags and counts.
            Some("local") => continue,
            Some("key") => "key.interact".to_owned(),
            Some("tr") => "tr.common.close".to_owned(),
            Some("property") => continue,
            Some(prefix) => format!("{prefix}.anything"),
            None => (*name).to_owned(),
        };
        assert!(scope.value(&path).is_some(), "{path} is listed and answers nothing");
    }
    assert_eq!(scope.value("tr.common.close"), Some(json!("Close")));
    assert_eq!(scope.value("key.interact"), Some(json!("E")));
    assert_eq!(scope.value("count.seed-wheat"), Some(json!(10)));
    assert_eq!(scope.value("player.nothing"), None);
    for (source, fields) in SOURCES {
        let rows = scope.rows(source).unwrap_or_else(|| panic!("{source} is listed and is no source"));
        for row in &rows {
            let mut keys: Vec<&str> = row.keys().map(String::as_str).collect();
            let mut listed: Vec<&str> = fields.to_vec();
            keys.sort();
            listed.sort();
            assert_eq!(keys, listed, "the fields of {source}");
        }
    }
    assert!(!scope.rows("inventory").unwrap().is_empty());
    assert!(!scope.rows("shopStock").unwrap().is_empty());
    assert!(!scope.rows("recipes").unwrap().is_empty());
    assert!(!scope.rows("tools").unwrap().is_empty());
    assert!(scope.rows("pockets").is_none());
}

#[test]
fn rows_and_layers_lay_their_children_out() {
    let layout = json!({
        "id": "layout", "title": "", "kind": "overlay", "anchor": "fill",
        "root": { "type": "layer", "height": 300, "children": [
            { "type": "text", "text": "corner", "anchor": "bottomRight", "x": -10, "y": -10 },
            { "type": "row", "anchor": "topLeft", "width": 400, "gap": 10, "children": [
                { "type": "text", "text": "left", "width": 100 },
                { "type": "text", "text": "middle", "grow": 1, "align": "start" },
                { "type": "button", "label": "fit", "action": "close", "fit": true }
            ] }
        ] }
    });
    let mut fixture = with_screens(vec![layout]);
    fixture.idle();
    let point = |fixture: &Fixture, text: &str| fixture.text_point(text).unwrap();
    // The overlay fills the safe area inside its margin (12): the row starts there.
    let (left_x, _) = point(&fixture, "left");
    assert!((12.0..20.0).contains(&left_x), "{left_x}");
    // The fixed 100, then the gap, then what grows.
    let (middle_x, _) = point(&fixture, "middle");
    assert!((122.0..130.0).contains(&middle_x), "{middle_x}");
    // The button takes the width it needs at the row's end (400 wide from x = 12).
    let (fit_x, _) = point(&fixture, "fit");
    assert!(fit_x > 340.0 && fit_x < 412.0, "{fit_x}");
    // The corner text sits 10 from the bottom right of the screen the overlay fills.
    let (corner_x, corner_y) = point(&fixture, "corner");
    assert!(corner_x > 1180.0, "{corner_x}");
    assert!((740.0..780.0).contains(&corner_y), "{corner_y}");
}

#[test]
fn a_script_draws_a_screen_in_place_of_a_built_in_one() {
    let scripted = json!({ "id": "bag", "title": "Bag", "replaces": "inventory", "script": "bag" });
    let mut fixture = with_screens(vec![scripted]);
    fixture.game_ui.panel = Some(Panel::Inventory);
    let state = fixture.state.clone();
    let backed = fixture.game_ui.script_backed(&fixture.screens, &state);
    assert_eq!(backed.iter().map(|screen| screen.id.as_str()).collect::<Vec<_>>(), ["bag"]);
    // Until its script answers, the screen says so.
    fixture.idle();
    fixture.idle();
    assert!(fixture.texts().iter().any(|text| text.contains("drew nothing")), "{:?}", fixture.texts());
    let tree = farm_runtime::screens::parse_screen(
        &json!({ "type": "column", "children": [
            { "type": "text", "text": "From the script", "tooltip": "Drawn by code" },
            { "type": "button", "label": "Sort", "action": "sort:by-name" }
        ] }),
        farm_runtime::screens::ScreenLimits::default(),
    );
    fixture.script_screens = vec![("bag".to_owned(), tree)];
    fixture.idle();
    fixture.idle();
    // Its actions are the script's own words, sent to the script by its name.
    assert_eq!(
        fixture.click_text("Sort"),
        [GameAction::ScriptScreen { screen: "bag".into(), action: "sort:by-name".into() }]
    );
    // The pointer over a widget shows its tooltip.
    let point = fixture.text_point("From the script").unwrap();
    fixture.hover(point);
    fixture.hover(point);
    assert!(fixture.texts().contains(&"Drawn by code".to_owned()), "{:?}", fixture.texts());
    // With the panel closed no script is asked.
    fixture.game_ui.panel = None;
    assert!(fixture.game_ui.script_backed(&fixture.screens, &state).is_empty());
}

#[test]
fn the_hint_row_names_the_games_own_keys() {
    let mut project: GameProject = starter_project();
    project.interface = Some(
        serde_json::from_value(json!({
            "screens": [
                { "id": "almanac", "title": "Almanac", "hotkey": "B", "button": "north", "root": { "type": "divider" } },
                { "id": "badge", "title": "Badge", "kind": "overlay", "hotkey": "v", "root": { "type": "divider" } }
            ],
            "controls": { "inputs": [
                { "id": "whistle", "label": "Whistle", "keys": ["h"], "action": "action:whistle", "hint": true },
                { "id": "quiet", "label": "Quiet", "keys": ["u"], "action": "close" }
            ] }
        }))
        .unwrap(),
    );
    let mut fixture = Fixture::of_project(project);
    fixture.idle();
    let texts = fixture.texts();
    for label in ["Almanac", "Whistle", "B", "H"] {
        assert!(texts.contains(&label.to_owned()), "{label}: {texts:?}");
    }
    // An overlay does not open, and an input that asks for no hint gets none.
    assert!(!texts.contains(&"Badge".to_owned()) && !texts.contains(&"Quiet".to_owned()));
    // On a gamepad the hint names the button.
    fixture.frame(UiInput { device: InputDevice::Gamepad, ..UiInput::default() });
    assert!(fixture.texts().contains(&"Y".to_owned()), "{:?}", fixture.texts());
}

/// `fixtures/interface/vocabulary.json`, recorded by the editor's side (F# `InterfaceTests`):
/// its vocabularies and its screen templates.
fn recorded_vocabulary() -> Value {
    let path: std::path::PathBuf =
        [env!("CARGO_MANIFEST_DIR"), "..", "..", "fixtures", "interface", "vocabulary.json"].iter().collect();
    serde_json::from_str(&std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display())))
        .unwrap()
}

fn strings(value: &Value) -> Vec<String> {
    value.as_array().expect("a list").iter().map(|item| item.as_str().expect("a text").to_owned()).collect()
}

#[test]
fn interface_vocabulary_is_the_one_the_editor_checks_against() {
    use farm_sim::schema as s;
    let recorded = recorded_vocabulary();
    let same = |key: &str, ours: &[&str]| {
        assert_eq!(strings(&recorded[key]), ours, "{key}: the editor (SchemaConstants.fs) and the game differ");
    };
    same("widgetTypes", farm_runtime::screens::WIDGET_TYPES);
    same("screenKinds", s::ui_screen_kinds::ALL);
    same("screenSlots", s::ui_screen_slots::ALL);
    same("anchors", s::ui_anchors::ALL);
    same("gamepadButtons", s::ui_gamepad_buttons::ALL);
    same("controlActions", s::ui_control_actions::ALL);
    same("screenActions", farm_runtime::screen_bind::SCREEN_ACTION_TYPES);
    same("commands", farm_runtime::screen_bind::COMMAND_TYPES);
    same("icons", &crate::icons::Icon::NAMES.iter().map(|(name, _)| *name).collect::<Vec<_>>());
    same("values", &VALUES.iter().map(|(name, _)| *name).collect::<Vec<_>>());
    let sources = recorded["sources"].as_object().unwrap();
    assert_eq!(sources.keys().map(String::as_str).collect::<Vec<_>>(), SOURCES.iter().map(|(name, _)| *name).collect::<Vec<_>>());
    for (name, fields) in SOURCES {
        assert_eq!(strings(&sources[*name]), *fields, "the fields of {name}");
    }
    // Every name the lists hold parses where the game parses it.
    for name in s::ui_anchors::ALL {
        assert!(farm_runtime::screens::Anchor::parse(name).is_some(), "{name}");
    }
    for name in s::ui_gamepad_buttons::ALL {
        assert!(crate::settings::gamepad_button(name).is_some(), "{name}");
    }
    assert_eq!(s::ui_gamepad_buttons::ALL.len(), crate::input::GamepadButton::ALL.len());
    for name in s::ui_control_actions::ALL {
        let action = crate::settings::BindAction::from_name(name).unwrap_or_else(|| panic!("{name}"));
        // The keys the editor shows as built in are the player's defaults.
        let keys: Vec<String> = crate::settings::Bindings::default()
            .keys(action)
            .iter()
            .map(|key| if key == " " { "space".to_owned() } else { key.clone() })
            .collect();
        assert_eq!(recorded["builtinKeys"][*name], json!(keys.join(", ")), "the built-in keys of {name}");
    }
    assert_eq!(s::ui_control_actions::ALL.len(), crate::settings::BindAction::ALL.len());
    for kind in farm_runtime::screen_bind::COMMAND_TYPES {
        // A command type is no screen action, and the other way round.
        assert!(!farm_runtime::screen_bind::SCREEN_ACTION_TYPES.contains(kind), "{kind}");
    }
}

#[test]
fn every_template_binds_and_draws_in_a_running_game() {
    let recorded = recorded_vocabulary();
    let templates = recorded["templates"].as_array().unwrap();
    assert!(templates.len() >= 12);
    for template in templates {
        let id = template["id"].as_str().unwrap();
        let screen: UiScreen = serde_json::from_value(template["screen"].clone()).unwrap();
        // What the editor wrote is what the game writes back.
        assert_eq!(serde_json::to_value(&screen).unwrap(), template["screen"], "{id} round-trips");
        let slot = screen.replaces.clone();
        let overlay = super::screens::is_overlay(&screen);
        let shell = matches!(slot.as_deref(), Some("title" | "pause"));
        let mut project: GameProject = starter_project();
        project.interface = Some(UiInterface { screens: vec![screen.clone()], ..Default::default() });
        let mut fixture = Fixture::of_project(project);
        // The state its screen shows in.
        match slot.as_deref() {
            Some("shop") => fixture.state.shop = Some(ShopSession { shop_id: "shop-general".into() }),
            Some("dialogue") => {
                fixture.state.dialogue = Some(DialogueState {
                    npc_id: "npc-merchant".into(),
                    dialogue_id: "dialogue-merchant-greeting".into(),
                    line: None,
                });
            }
            Some("storage") => {
                fixture.state.storage = Some(farm_sim::schema::StorageSession::default());
            }
            Some(slot) => fixture.game_ui.panel = Panel::of_slot(slot),
            None if !overlay => {
                fixture.game_ui.panel = Some(Panel::Custom);
                fixture.game_ui.custom = Some(screen.id.clone());
            }
            None => {}
        }
        // Bound against the game, the tree has no unknown names and parses.
        let overlay_view = farm_sim::overlay::overlay_view(&fixture.ctx, &fixture.state);
        let calendar = farm_runtime::host::calendar_view(&fixture.ctx.content, &fixture.state);
        let bindings = crate::settings::Bindings::default();
        let planting = super::Planting::default();
        let info = super::GameInfoView { title: "Game".into(), standalone: true, ..Default::default() };
        let view = super::GameView {
            state: &fixture.state,
            content: &fixture.ctx.content,
            ctx: &fixture.ctx,
            overlay: &overlay_view,
            calendar: &calendar,
            panels: &[],
            minigame: None,
            art: super::ItemArt { assets: &[], pixel_art: true, builtin: None },
            bindings: &bindings,
            show_made_with: false,
            keys_active: true,
            planting: &planting,
            screens: &[],
            info: &info,
            hints: &[],
            script_screens: &[],
        };
        let game = GameScope { view: &view, lang: Lang::default(), device: InputDevice::Keyboard };
        let shell_scope = super::ShellScope { info: &info, lang: Lang::default() };
        let scope: &dyn BindScope = if shell { &shell_scope } else { &game };
        let mut locals = farm_runtime::screen_bind::Locals::new();
        // With a row picked and each tab chosen, so every branch binds.
        for tab in [Value::Null, json!("sell")] {
            locals.insert("tab".to_owned(), tab);
            locals.insert("picked".to_owned(), json!(0));
            let bound = farm_runtime::screen_bind::bind(&screen.root, scope, &locals);
            assert_eq!(bound.problems, Vec::<String>::new(), "{id}");
            let tree = farm_runtime::screen_bind::bind_screen(&screen.root, scope, &locals)
                .unwrap_or_else(|error| panic!("{id}: {error}"));
            // Every action it can send is one the game runs.
            for action in tree.actions() {
                farm_runtime::screen_bind::ScreenAction::parse(&action)
                    .unwrap_or_else(|error| panic!("{id}: {action}: {error}"));
            }
        }
        if shell {
            continue;
        }
        // Drawn in the game it shows something and says nothing is wrong.
        let before = fixture.game_ui.toasts.history().len();
        fixture.idle();
        fixture.idle();
        assert_eq!(fixture.game_ui.toasts.history().len(), before, "{id}: {:?}", fixture.game_ui.toasts.history());
        assert!(!fixture.texts().iter().any(|text| text.starts_with("screen")), "{id}: {:?}", fixture.texts());
        assert!(fixture.last.commands.len() > 4, "{id} draws");
    }
}
