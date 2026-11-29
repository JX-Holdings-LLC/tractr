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
    let _ = UiInput::default();
}
