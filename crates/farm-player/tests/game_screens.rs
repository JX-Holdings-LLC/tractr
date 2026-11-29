//! A game's own interface in the running player (`UiInterface`): screens that open with their
//! key or button, stand in for the built-in screens, the pause menu and the title screen, are
//! drawn by a script, and the keys and inputs a game starts with.

mod common;

use common::{idle, press, Stores, FRAME, SIZE};
use farm_player::{DebugAction, GamepadButton, InputEvent, Player, PlayerMode, ScreenKind};
use farm_sim::schema::{GameProject, ProjectScript, UiInterface};
use farm_ui::game::Panel;
use serde_json::{json, Value};

fn project_with(interface: Value) -> GameProject {
    let mut project = common::starter();
    project.interface = Some(serde_json::from_value::<UiInterface>(interface).unwrap());
    project
}

fn playing(stores: &Stores, project: &GameProject) -> Player {
    let mut player = Player::from_project(project.clone(), stores.options(PlayerMode::Embedded)).unwrap();
    idle(&mut player, 2);
    assert_eq!(player.screen(), ScreenKind::Playing);
    player
}

/// Clicks the widget that shows `text`, then lets two frames pass.
fn click_text(player: &mut Player, text: &str) {
    let (x, y) = player
        .interface_text_point(text)
        .unwrap_or_else(|| panic!("no \"{text}\" on screen: {:?}", player.interface_texts()));
    player
        .step(
            FRAME,
            &[InputEvent::PointerMove { x, y }, InputEvent::PointerDown { x, y, button: Default::default() }],
            SIZE.0,
            SIZE.1,
        )
        .unwrap();
    player.step(FRAME, &[InputEvent::PointerUp { x, y, button: Default::default() }], SIZE.0, SIZE.1).unwrap();
    idle(player, 2);
}

fn shows(player: &Player, text: &str) -> bool {
    player.interface_texts().iter().any(|shown| shown == text)
}

fn almanac() -> Value {
    json!({
        "id": "almanac", "title": "Almanac", "hotkey": "b", "button": "north",
        "root": { "type": "column", "gap": 8, "children": [
            { "type": "text", "text": "{clock.season} {clock.day}, year {clock.year}" },
            { "type": "text", "text": "Purse: {money}" },
            { "type": "button", "label": "To bed", "action": [{ "type": "sleep" }, "close"] },
            { "type": "button", "label": "Open the bag", "action": "open:inventory" },
            { "type": "button", "label": "Save the game", "action": "shell:save" }
        ] }
    })
}

#[test]
fn a_screen_opens_and_closes_with_its_key_and_button() {
    let stores = Stores::new();
    let mut player = playing(&stores, &project_with(json!({ "screens": [almanac()] })));
    press(&mut player, "b");
    assert_eq!(player.panel(), Some(Panel::Custom));
    assert_eq!(player.open_own_screen(), Some("almanac"));
    assert!(shows(&player, "Almanac") && shows(&player, "Spring 1, year 1"), "{:?}", player.interface_texts());
    assert!(shows(&player, "Purse: $100"));
    // The same key closes it; so does Escape, without opening the pause menu.
    press(&mut player, "b");
    assert_eq!(player.panel(), None);
    press(&mut player, "b");
    press(&mut player, "escape");
    assert_eq!((player.panel(), player.screen()), (None, ScreenKind::Playing));
    // The gamepad button it names opens it too, and no longer tills.
    let tilled = player.state().unwrap().clone();
    let button = |pressed| InputEvent::GamepadButton { button: GamepadButton::North, pressed };
    player.step(FRAME, &[button(true)], SIZE.0, SIZE.1).unwrap();
    player.step(FRAME, &[button(false)], SIZE.0, SIZE.1).unwrap();
    idle(&mut player, 2);
    assert_eq!(player.open_own_screen(), Some("almanac"));
    assert_eq!(player.state().unwrap().world, tilled.world, "the button belongs to the screen");

    // Its buttons run engine commands and close it…
    click_text(&mut player, "To bed");
    assert_eq!(player.state().unwrap().clock.day, 2);
    assert_eq!(player.panel(), None);
    // … open built-in screens…
    press(&mut player, "b");
    click_text(&mut player, "Open the bag");
    assert_eq!(player.panel(), Some(Panel::Inventory));
    press(&mut player, "escape");
    // … and reach the game shell (nothing to save to in the editor's Play Mode, so the menu's
    // save slots: the screen is the save list over the pause menu).
    press(&mut player, "b");
    click_text(&mut player, "Save the game");
    assert_eq!(player.screen(), ScreenKind::SaveSlots);
}

#[test]
fn the_editor_opens_a_screen_for_its_preview() {
    let stores = Stores::new();
    let mut player = playing(&stores, &project_with(json!({ "screens": [almanac()] })));
    player.debug(&DebugAction::OpenScreen { id: "almanac".into() }).unwrap();
    idle(&mut player, 2);
    assert_eq!(player.open_own_screen(), Some("almanac"));
    player.debug(&DebugAction::OpenScreen { id: "crafting".into() }).unwrap();
    assert_eq!(player.panel(), Some(Panel::Crafting));
    // A screen in place of the shop previews with the game's first shop open.
    let counter = json!({
        "id": "counter", "title": "{shop.name}", "replaces": "shop",
        "root": { "type": "list", "source": "shopStock", "item": { "text": "{name}" } }
    });
    let mut shop = playing(&stores, &project_with(json!({ "screens": [counter] })));
    shop.debug(&DebugAction::OpenScreen { id: "counter".into() }).unwrap();
    idle(&mut shop, 2);
    assert!(shop.state().unwrap().shop.is_some());
    assert!(shows(&shop, "General Store") && shows(&shop, "Wheat Seeds"), "{:?}", shop.interface_texts());
    // A name that is no screen says so and opens nothing.
    player.debug(&DebugAction::OpenScreen { id: "nowhere".into() }).unwrap();
    assert_eq!(player.panel(), None);
    assert!(player.toast_history().iter().any(|(text, _)| text.contains("no screen \"nowhere\"")));
}

#[test]
fn a_screen_in_place_of_the_inventory_uses_items_through_the_engine() {
    let cargo = json!({
        "id": "cargo", "title": "Cargo", "replaces": "inventory",
        "root": { "type": "repeat", "source": "inventory", "filter": "canUse", "template":
            { "type": "button", "label": "Eat {name} ({quantity})", "action": { "type": "useItem", "itemId": "{id}" } } }
    });
    let stores = Stores::new();
    let mut player = playing(&stores, &project_with(json!({ "screens": [cargo] })));
    let held = |player: &Player| {
        player
            .state()
            .unwrap()
            .player
            .inventory
            .iter()
            .find(|slot| slot.item.id == "snack-trail-mix")
            .map_or(0, |slot| slot.quantity)
    };
    assert_eq!(held(&player), 2);
    // The inventory key opens the game's own screen: it is the inventory now.
    press(&mut player, "i");
    assert_eq!(player.panel(), Some(Panel::Inventory));
    assert!(shows(&player, "Cargo") && !player.interface_texts().iter().any(|text| text.contains("slots used")));
    click_text(&mut player, "Eat Trail Mix (2)");
    assert_eq!(held(&player), 1);
    assert!(shows(&player, "Eat Trail Mix (1)"), "{:?}", player.interface_texts());
    press(&mut player, "i");
    assert_eq!(player.panel(), None);
}

#[test]
fn a_game_starts_with_its_own_keys_and_inputs() {
    let interface = json!({
        "screens": [almanac()],
        "controls": {
            "keyboard": { "inventory": ["tab"], "sleep": [] },
            "gamepad": { "west": "inventory" },
            "inputs": [
                { "id": "nap", "label": "Nap", "keys": ["n"], "action": { "type": "sleep" } },
                { "id": "book", "label": "Almanac", "keys": ["h"], "button": "select", "action": "toggle:almanac" }
            ]
        }
    });
    let stores = Stores::new();
    let mut player = playing(&stores, &project_with(interface));
    // Tab is the inventory now; I is no key at all.
    press(&mut player, "i");
    assert_eq!(player.panel(), None);
    press(&mut player, "tab");
    assert_eq!(player.panel(), Some(Panel::Inventory));
    press(&mut player, "tab");
    assert_eq!(player.panel(), None);
    assert_eq!(player.settings().controls.keys(farm_ui::BindAction::Inventory), ["tab"]);
    assert_eq!(player.settings().controls.gamepad_action(GamepadButton::West), Some(farm_ui::BindAction::Inventory));
    // The buttons the game's own screens and inputs take are theirs alone.
    assert_eq!(player.settings().controls.gamepad_action(GamepadButton::Select), None);
    assert_eq!(player.settings().controls.gamepad_action(GamepadButton::North), None);
    // Z no longer sleeps; the game's own input does.
    press(&mut player, "z");
    assert_eq!(player.state().unwrap().clock.day, 1);
    press(&mut player, "n");
    assert_eq!(player.state().unwrap().clock.day, 2);
    // An input opens a screen, and does nothing while one is open.
    press(&mut player, "h");
    assert_eq!(player.open_own_screen(), Some("almanac"));
    press(&mut player, "n");
    assert_eq!(player.state().unwrap().clock.day, 2, "inputs wait while a screen is open");
}

#[test]
fn screens_stand_in_for_the_pause_menu_and_the_title_screen() {
    let pause = json!({
        "id": "rest", "title": "Resting", "replaces": "pause", "width": 320,
        "root": { "type": "column", "gap": 8, "children": [
            { "type": "text", "text": "{game.title}", "bold": true },
            { "type": "button", "label": "Back to work", "action": "shell:resume", "focus": true },
            { "type": "button", "label": "Keep a save", "action": "shell:save", "when": "game.standalone" },
            { "type": "button", "label": "Options", "action": "shell:settings" },
            { "type": "button", "label": "Leave", "action": "shell:title", "when": "game.standalone" }
        ] }
    });
    let title = json!({
        "id": "front", "title": "", "replaces": "title", "frame": "none", "anchor": "bottom", "y": -80, "width": 300,
        "root": { "type": "column", "gap": 8, "children": [
            { "type": "text", "text": "{game.title}", "size": 28, "bold": true, "align": "center" },
            { "type": "button", "label": "Begin", "action": "shell:newGame", "focus": true },
            { "type": "button", "label": "Go on", "action": "shell:continue", "enabled": "game.hasSave" },
            { "type": "button", "label": "Setup", "action": "shell:settings" }
        ] }
    });
    let project = project_with(json!({ "screens": [pause, title] }));
    let stores = Stores::new();
    let mut player = stores.standalone(&project);
    idle(&mut player, 2);
    assert_eq!(player.screen(), ScreenKind::Title);
    let texts = player.interface_texts();
    assert!(texts.contains(&"Begin".to_owned()) && !texts.contains(&"New Game".to_owned()), "{texts:?}");
    click_text(&mut player, "Setup");
    assert_eq!(player.screen(), ScreenKind::Settings);
    press(&mut player, "escape");
    assert_eq!(player.screen(), ScreenKind::Title);
    // The focused button answers Enter, as on the built-in title screen.
    press(&mut player, "enter");
    assert_eq!(player.screen(), ScreenKind::Playing);

    press(&mut player, "escape");
    assert_eq!(player.screen(), ScreenKind::Pause);
    let texts = player.interface_texts();
    assert!(texts.contains(&"Back to work".to_owned()) && !texts.contains(&"Resume".to_owned()), "{texts:?}");
    click_text(&mut player, "Keep a save");
    assert_eq!(player.screen(), ScreenKind::SaveSlots);
    press(&mut player, "escape");
    assert_eq!(player.screen(), ScreenKind::Pause);
    click_text(&mut player, "Back to work");
    assert_eq!(player.screen(), ScreenKind::Playing);
    // Escape closes the game's own pause menu like the built-in one.
    press(&mut player, "escape");
    press(&mut player, "escape");
    assert_eq!(player.screen(), ScreenKind::Playing);
    press(&mut player, "escape");
    click_text(&mut player, "Leave");
    assert_eq!(player.screen(), ScreenKind::Confirm);
}

#[test]
fn a_script_draws_the_inventory_and_hears_its_actions() {
    let mut project = project_with(json!({
        "screens": [{ "id": "bag", "title": "Bag", "replaces": "inventory", "script": "bag" }]
    }));
    project.scripts = Some(vec![ProjectScript {
        id: "bag".into(),
        name: None,
        source: "api.screen('bag', { \
                   draw: (state) => ({ type: 'column', gap: 8, children: [ \
                     { type: 'text', text: 'Coins ' + state.player().money }, \
                     { type: 'box', frame: 'slot', children: [{ type: 'icon', name: 'coin' }] }, \
                     { type: 'button', label: 'Find a coin', action: 'find' } ] }), \
                   action: (action) => action === 'find' ? [{ type: 'giveMoney', amount: 1 }] : [] });"
            .into(),
        disabled: false,
    }]);
    let stores = Stores::new();
    let mut player = playing(&stores, &project);
    assert!(player.plugin_errors().is_empty(), "{:?}", player.plugin_errors());
    press(&mut player, "i");
    assert_eq!(player.panel(), Some(Panel::Inventory));
    assert!(shows(&player, "Coins 100"), "{:?}", player.interface_texts());
    click_text(&mut player, "Find a coin");
    // What the script answers applies at the next tick: the clock waits while a menu is open.
    press(&mut player, "i");
    idle(&mut player, 3);
    assert_eq!(player.state().unwrap().player.money, 101, "{:?}", player.plugin_errors());
    press(&mut player, "i");
    assert!(shows(&player, "Coins 101"), "{:?}", player.interface_texts());
}
