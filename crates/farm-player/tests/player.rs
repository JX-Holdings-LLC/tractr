//! The graphical player driven headlessly with a fixed frame time: the game shell's flows, saves,
//! settings, the pause menu, embedded mode, plugins, minigames and gamepads.

mod common;

use common::{click, hold, idle, key_down, key_up, press, Stores, FRAME, SIZE};
use farm_cart::save_file;
use farm_player::{
    DebugAction, GamepadAxis, GamepadButton, InputEvent, Player, PlayerError, PlayerMode, PlayerRequest, ScreenKind,
};
use farm_sim::{hash_state, Command};
use farm_ui::game::{Panel, ToastKind};
use farm_ui::WidgetId;

fn new_game(stores: &Stores) -> Player {
    let mut player = stores.standalone(&common::starter());
    idle(&mut player, 1);
    press(&mut player, "enter");
    assert_eq!(player.screen(), ScreenKind::Playing);
    player
}

fn tick(player: &Player) -> u64 {
    player.state().unwrap().clock.tick
}

fn saved_state(stores: &Stores, player: &Player, slot: u32) -> farm_sim::GameState {
    let bytes = farm_player::SaveStore::read(&stores.saves, slot).unwrap();
    let target = save_file::SaveTarget::for_project(&common::starter(), player.session().unwrap().content());
    let loaded = save_file::load_save_bytes(&bytes, &target, player.session().unwrap().content());
    assert!(loaded.ok, "{:?}", loaded.errors);
    loaded.state.unwrap()
}

#[test]
fn new_game_walk_sleep_autosave_quit_and_continue() {
    let stores = Stores::new();
    let mut player = stores.standalone(&common::starter());
    assert_eq!(player.screen(), ScreenKind::Title);
    idle(&mut player, 1);
    // No saves yet: New Game has focus; Enter starts in the first free slot.
    press(&mut player, "enter");
    assert_eq!(player.screen(), ScreenKind::Playing);
    assert_eq!(player.current_slot(), Some(1));

    let start = player.state().unwrap().player.x;
    hold(&mut player, "d", 30);
    idle(&mut player, 3);
    assert!(player.state().unwrap().player.x > start, "walked right");
    assert_eq!(player.state().unwrap().player.move_intent.dx, 0);

    press(&mut player, "z");
    assert_eq!(player.state().unwrap().clock.day, 2);
    assert_eq!(stores.saves.filled(), [1], "autosaved on the new day");
    assert!(player
        .toast_history()
        .iter()
        .any(|(text, kind)| text == "Autosaved (slot 1)" && *kind == ToastKind::Success));
    let saved = saved_state(&stores, &player, 1);
    assert_eq!(saved.clock.day, 2);
    let preview = player.slot_previews()[0].clone().unwrap();
    assert_eq!(preview.farm_name, "My Farming Game");
    assert_eq!(preview.day, 2.0);
    assert!(preview.play_seconds >= 0.0 && preview.saved_at > 0);
    assert!(preview.thumbnail_png.starts_with(b"\x89PNG"), "a thumbnail of the scene");

    // Play on a little, then quit to title without saving.
    idle(&mut player, 30);
    press(&mut player, "escape");
    assert_eq!(player.screen(), ScreenKind::Pause);
    click(&mut player, WidgetId::new("pause").with("Quit to title"));
    assert_eq!(player.screen(), ScreenKind::Confirm);
    // Cancel has focus; Right, then Enter confirms.
    press(&mut player, "arrowright");
    press(&mut player, "enter");
    assert_eq!(player.screen(), ScreenKind::Title);
    assert!(player.state().is_none());

    // Continue (focused now that a save exists) restores the saved game exactly.
    idle(&mut player, 1);
    player.step(FRAME, &[key_down("enter")], SIZE.0, SIZE.1).unwrap();
    assert_eq!(player.screen(), ScreenKind::Playing);
    assert_eq!(hash_state(player.state().unwrap()), hash_state(&saved));
    player.step(FRAME, &[key_up("enter")], SIZE.0, SIZE.1).unwrap();
    assert_eq!(player.current_slot(), Some(1));
}

/// A project script's morning reward (the roadmap's carp): the day's autosave holds it, so a game
/// continued from any morning's save has had every reward exactly once.
#[test]
fn a_scripted_morning_reward_survives_quit_and_continue() {
    let mut project = common::starter();
    let item = project.items[0].id.clone();
    let source = format!(
        "api.on('onDayStart', function () {{ return [{{ type: 'giveItem', itemId: '{item}', quantity: 1 }}]; }});"
    );
    project.scripts =
        Some(vec![serde_json::from_value(serde_json::json!({ "id": "carp", "source": source })).unwrap()]);
    let held = |state: &farm_sim::GameState| -> u32 {
        state.player.inventory.iter().filter(|slot| slot.item.id == item).map(|slot| slot.quantity).sum()
    };
    let saved = |stores: &Stores, player: &Player| {
        let bytes = farm_player::SaveStore::read(&stores.saves, 1).unwrap();
        let content = player.session().unwrap().content();
        let loaded =
            save_file::load_save_bytes(&bytes, &save_file::SaveTarget::for_project(&project, content), content);
        assert!(loaded.ok, "{:?}", loaded.errors);
        loaded.state.unwrap()
    };

    // Uninterrupted: two sleeps, two carp, and the day-three autosave agrees.
    let stores = Stores::new();
    let mut player = common::new_game_of(&stores, &project);
    assert!(player.plugin_errors().is_empty(), "{:?}", player.plugin_errors());
    let before = held(player.state().unwrap());
    press(&mut player, "z");
    let day_two = farm_player::SaveStore::read(&stores.saves, 1).unwrap();
    assert_eq!(held(&saved(&stores, &player)), before + 1, "the day-two autosave holds the first carp");
    press(&mut player, "z");
    assert_eq!(player.state().unwrap().clock.day, 3);
    assert_eq!(held(player.state().unwrap()), before + 2);
    let uninterrupted = saved(&stores, &player);
    assert_eq!(held(&uninterrupted), before + 2);

    // Resumed: quit, Continue from the day-two autosave (twice over), sleep once.
    for _ in 0..2 {
        let stores = Stores::new();
        let mut saves = stores.saves.clone();
        farm_player::SaveStore::write(&mut saves, 1, &day_two).unwrap();
        let mut player = stores.standalone(&project);
        idle(&mut player, 1);
        press(&mut player, "enter");
        assert_eq!(player.screen(), ScreenKind::Playing);
        assert_eq!(player.state().unwrap().clock.day, 2);
        assert_eq!(held(player.state().unwrap()), before + 1, "loading gives nothing again");
        press(&mut player, "z");
        assert_eq!(held(player.state().unwrap()), before + 2);
        assert_eq!(held(&saved(&stores, &player)), before + 2, "the resumed day-three autosave");
    }
}

#[test]
fn closing_the_window_during_a_game_asks_first() {
    let stores = Stores::new();
    let mut title = stores.standalone(&common::starter());
    assert!(title.request_close(), "nothing to lose on the title screen");

    let mut player = new_game(&stores);
    assert!(!player.request_close());
    idle(&mut player, 2);
    assert_eq!(player.screen(), ScreenKind::Confirm);
    // Cancel (focused) goes back to the paused game.
    press(&mut player, "enter");
    assert_eq!(player.screen(), ScreenKind::Pause);
    // Asking again and confirming quits.
    assert!(!player.request_close());
    idle(&mut player, 2);
    let rect = player.widget_rect(WidgetId::new("confirm-yes")).unwrap();
    let (x, y) = (rect.x + rect.width / 2.0, rect.y + rect.height / 2.0);
    let mut requests = Vec::new();
    for events in [
        vec![InputEvent::PointerMove { x, y }, InputEvent::PointerDown { x, y, button: Default::default() }],
        vec![InputEvent::PointerUp { x, y, button: Default::default() }],
        vec![],
    ] {
        requests.extend(player.step(FRAME, &events, SIZE.0, SIZE.1).unwrap().requests);
    }
    assert!(requests.contains(&PlayerRequest::Quit), "confirming sends Quit: {requests:?}");
    // Closing twice while the question is up closes at once.
    let mut other = new_game(&stores);
    assert!(!other.request_close());
    assert!(other.request_close());
}

#[test]
fn a_damaged_save_falls_back_to_the_one_before() {
    let stores = Stores::new();
    let mut player = new_game(&stores);
    press(&mut player, "z");
    let saved = saved_state(&stores, &player, 1);
    assert_eq!(saved.clock.day, 2);
    // The next save goes bad (a power loss mid-write on a careless file system).
    let mut saves = stores.saves.clone();
    farm_player::SaveStore::write(&mut saves, 1, b"FGSV\0garbage").unwrap();

    // The slot still shows, and Continue loads the save before the damaged one, saying so.
    let mut player = stores.standalone(&common::starter());
    assert_eq!(player.slot_previews()[0].as_ref().map(|preview| preview.day), Some(2.0));
    idle(&mut player, 1);
    player.step(FRAME, &[key_down("enter")], SIZE.0, SIZE.1).unwrap();
    assert_eq!(player.screen(), ScreenKind::Playing);
    assert_eq!(hash_state(player.state().unwrap()), hash_state(&saved));
    assert!(player.toast_history().iter().any(|(text, kind)| text
        == "Slot 1 was damaged, so its previous save was loaded."
        && *kind == ToastKind::Error));

    // Without a backup the slot shows as unreadable, as before.
    let empty = Stores::new();
    let mut saves = empty.saves.clone();
    farm_player::SaveStore::write(&mut saves, 1, b"garbage").unwrap();
    let player = empty.standalone(&common::starter());
    assert!(player.slot_previews()[0].is_none());
}

#[test]
fn save_slots_hold_previews_and_load_them() {
    let stores = Stores::new();
    let mut player = new_game(&stores);
    player.run_command(&Command::Sleep).unwrap();
    press(&mut player, "escape");
    click(&mut player, WidgetId::new("pause").with("Save"));
    assert_eq!(player.screen(), ScreenKind::SaveSlots);
    click(&mut player, WidgetId::new("slot").with(2u32).with("primary"));
    assert_eq!(player.screen(), ScreenKind::Pause);
    assert_eq!(stores.saves.filled(), [1, 2]);
    assert_eq!(player.current_slot(), Some(2));
    let previews = player.slot_previews();
    assert!(previews[2].is_none());
    let (first, second) = (previews[0].clone().unwrap(), previews[1].clone().unwrap());
    assert!(second.saved_at > first.saved_at);

    // Saving over another game's slot asks first.
    click(&mut player, WidgetId::new("pause").with("Save"));
    click(&mut player, WidgetId::new("slot").with(1u32).with("primary"));
    assert_eq!(player.screen(), ScreenKind::Confirm);
    click(&mut player, WidgetId::new("confirm-no"));
    assert_eq!(player.screen(), ScreenKind::SaveSlots);
    press(&mut player, "escape");
    assert_eq!(player.screen(), ScreenKind::Pause);

    // Load the first slot from the pause menu.
    let first_state = saved_state(&stores, &player, 1);
    click(&mut player, WidgetId::new("pause").with("Load"));
    assert_eq!(player.screen(), ScreenKind::LoadSlots);
    click(&mut player, WidgetId::new("slot").with(1u32).with("primary"));
    assert_eq!(player.screen(), ScreenKind::Playing);
    assert_eq!(hash_state(player.state().unwrap()), hash_state(&first_state));
    assert_eq!(player.current_slot(), Some(1));

    // Delete a slot (confirmed).
    press(&mut player, "escape");
    click(&mut player, WidgetId::new("pause").with("Load"));
    click(&mut player, WidgetId::new("slot").with(2u32).with("delete"));
    click(&mut player, WidgetId::new("confirm-yes"));
    assert_eq!(stores.saves.filled(), [1]);
}

#[test]
fn settings_persist_between_runs() {
    let stores = Stores::new();
    let mut player = stores.standalone(&common::starter());
    idle(&mut player, 1);
    press(&mut player, "arrowdown");
    press(&mut player, "enter");
    assert_eq!(player.screen(), ScreenKind::Settings);
    // Audio tab: lower the master volume with the keyboard.
    press(&mut player, "tab");
    idle(&mut player, 1);
    press(&mut player, "arrowdown");
    press(&mut player, "arrowleft");
    press(&mut player, "arrowleft");
    let master = player.settings().audio.master;
    assert!((master - 0.6).abs() < 1e-4, "{master}");
    // Controls: rebind the watering can to K.
    click(&mut player, WidgetId::new("settings-tab").with("Controls"));
    click(&mut player, WidgetId::new("rebind").with("q"));
    press(&mut player, "k");
    assert_eq!(player.settings().controls.keys(farm_ui::BindAction::Water)[0], "k");
    // Accessibility: text size up.
    click(&mut player, WidgetId::new("settings-tab").with("Accessibility"));
    idle(&mut player, 1);
    press(&mut player, "arrowdown");
    press(&mut player, "arrowright");
    assert_eq!(player.settings().accessibility.text_size, 1.2);
    press(&mut player, "escape");
    assert_eq!(player.screen(), ScreenKind::Title);

    let text = stores.settings.text().unwrap();
    assert!(text.contains("[audio]") && text.contains("text-size = 1.2"), "{text}");
    let again = stores.standalone(&common::starter());
    assert_eq!(again.settings(), player.settings());

    // The new key waters in game.
    let mut game = new_game(&stores);
    press(&mut game, "k");
    let commands = game.session().unwrap().recent_commands();
    assert!(commands.iter().any(|command| command.contains("watering-can")), "{commands:?}");
}

#[test]
fn the_pause_menu_stops_time_and_fullscreen_toggles() {
    let stores = Stores::new();
    let mut player = new_game(&stores);
    idle(&mut player, 5);
    press(&mut player, "escape");
    assert_eq!(player.screen(), ScreenKind::Pause);
    let paused = tick(&player);
    idle(&mut player, 30);
    assert_eq!(tick(&player), paused, "time stands still");
    press(&mut player, "escape");
    assert_eq!(player.screen(), ScreenKind::Playing);
    idle(&mut player, 30);
    assert!(tick(&player) > paused);

    let output = player.step(FRAME, &[key_down("f11")], SIZE.0, SIZE.1).unwrap();
    assert_eq!(output.requests, [PlayerRequest::SetFullscreen(true)]);
    assert!(player.settings().display.fullscreen);
    assert!(stores.settings.text().unwrap().contains("fullscreen = true"));
    // Quit from the pause menu asks, then asks the host to close.
    player.step(FRAME, &[key_up("f11")], SIZE.0, SIZE.1).unwrap();
    press(&mut player, "escape");
    click(&mut player, WidgetId::new("pause").with("Quit game"));
    let rect = player.widget_rect(WidgetId::new("confirm-yes")).unwrap();
    let (x, y) = (rect.x + 4.0, rect.y + 4.0);
    player
        .step(
            FRAME,
            &[InputEvent::PointerMove { x, y }, InputEvent::PointerDown { x, y, button: Default::default() }],
            SIZE.0,
            SIZE.1,
        )
        .unwrap();
    let output =
        player.step(FRAME, &[InputEvent::PointerUp { x, y, button: Default::default() }], SIZE.0, SIZE.1).unwrap();
    assert!(output.requests.contains(&PlayerRequest::Quit));
}

#[test]
fn losing_focus_pauses_the_game_unless_turned_off() {
    let stores = Stores::new();
    let mut player = new_game(&stores);
    idle(&mut player, 5);
    player.step(FRAME, &[InputEvent::FocusLost], SIZE.0, SIZE.1).unwrap();
    assert_eq!(player.screen(), ScreenKind::Pause);
    let paused = tick(&player);
    idle(&mut player, 30);
    assert_eq!(tick(&player), paused, "the game waits in the background");
    // Losing focus again over a menu leaves it alone.
    player.step(FRAME, &[InputEvent::FocusLost], SIZE.0, SIZE.1).unwrap();
    press(&mut player, "escape");
    assert_eq!(player.screen(), ScreenKind::Playing);

    // Turned off in Display, the game runs on.
    let mut settings = player.settings().clone();
    settings.display.pause_in_background = false;
    player.set_settings(settings);
    player.step(FRAME, &[InputEvent::FocusLost], SIZE.0, SIZE.1).unwrap();
    idle(&mut player, 5);
    assert_eq!(player.screen(), ScreenKind::Playing);
    assert!(stores.settings.text().unwrap().contains("pause-in-background = false"));

    // The editor's Play Mode keeps running while the creator works in the editor.
    let mut embedded = Player::from_project(common::starter(), stores.options(PlayerMode::Embedded)).unwrap();
    idle(&mut embedded, 1);
    embedded.step(FRAME, &[InputEvent::FocusLost], SIZE.0, SIZE.1).unwrap();
    assert_eq!(embedded.screen(), ScreenKind::Playing);
}

#[test]
fn screenshots_redraw_the_last_frame_and_say_so() {
    let stores = Stores::new();
    let mut player = new_game(&stores);
    // After a frame drawn on the CPU, as the desktop game takes them.
    let shown = player.frame(FRAME, &[], SIZE.0, SIZE.1).unwrap().pixels.data().to_vec();
    let shot = player.compose_pixels().unwrap();
    assert_eq!((shot.width(), shot.height()), SIZE);
    assert!(shot.data() == shown.as_slice(), "the screenshot is the frame on screen");
    // And after a frame that was only laid out.
    player.step(FRAME, &[], 640, 400).unwrap();
    let shot = player.compose_pixels().unwrap();
    assert_eq!((shot.width(), shot.height()), (640, 400));
    // The host reports where it went.
    player.notify("Screenshot saved: shot.png", ToastKind::Success);
    idle(&mut player, 1);
    assert!(player.toasts().iter().any(|toast| toast.text == "Screenshot saved: shot.png"));
}

#[test]
fn panels_open_from_the_toolbar_and_close_with_their_key() {
    let stores = Stores::new();
    let mut player = new_game(&stores);
    click(&mut player, WidgetId::new("hud").with("inventory"));
    assert_eq!(player.panel(), Some(Panel::Inventory));
    press(&mut player, "i");
    assert_eq!(player.panel(), None);
    press(&mut player, "j");
    assert_eq!(player.panel(), Some(Panel::Quests));
    // Escape closes the panel before it opens the menu.
    press(&mut player, "escape");
    assert_eq!(player.panel(), None);
    assert_eq!(player.screen(), ScreenKind::Playing);
    // The toolbar's Sleep runs the engine command.
    click(&mut player, WidgetId::new("hud").with("sleep"));
    assert_eq!(player.state().unwrap().clock.day, 2);
}

#[test]
fn play_mode_warns_about_text_the_fonts_cannot_show() {
    // The starter's text is all covered: no warning.
    let stores = Stores::new();
    let player = Player::from_project(common::starter(), stores.options(PlayerMode::Embedded)).unwrap();
    assert!(player.toast_history().is_empty(), "{:?}", player.toast_history());
    let content = player.session().unwrap().content();
    assert_eq!(farm_player::player::missing_glyph("Ферма", content), None, "Cyrillic is covered");

    // Japanese dialogue would draw as boxes: the creator hears about it once, at the start.
    let mut project = common::starter();
    let npc = project.npcs.iter_mut().find(|npc| !npc.dialogue.is_empty()).unwrap();
    npc.dialogue[0].text = "こんにちは".into();
    let player = Player::from_project(project, stores.options(PlayerMode::Embedded)).unwrap();
    let warnings: Vec<_> = player.toast_history().iter().filter(|(_, kind)| *kind == ToastKind::Error).collect();
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].0.contains("\"こ\"") && warnings[0].0.contains(".text"), "{warnings:?}");
    // Players of an exported game can't fix it: no warning there.
    let mut project = common::starter();
    project.npcs.iter_mut().find(|npc| !npc.dialogue.is_empty()).unwrap().dialogue[0].text = "こんにちは".into();
    let standalone = stores.standalone(&project);
    assert!(standalone.toast_history().is_empty());
}

#[test]
fn embedded_mode_starts_in_game_and_serves_the_editor() {
    let stores = Stores::new();
    let mut player = Player::from_project(common::starter(), stores.options(PlayerMode::Embedded)).unwrap();
    assert_eq!(player.screen(), ScreenKind::Playing);
    let output = player.step(FRAME, &[], SIZE.0, SIZE.1).unwrap();
    assert_eq!(output.requests, [PlayerRequest::SetTitle("My Farming Game".into())]);
    player.debug(&DebugAction::AddMoney { amount: 250.0 }).unwrap();
    let money = player.state().unwrap().player.money;
    assert_eq!(player.synced_project().unwrap().player.money, money, "keep changes writes the state back");
    let mut state = player.state().unwrap().clone();
    state.clock.day = 9;
    player.replace_state(state).unwrap();
    assert_eq!(player.state().unwrap().clock.day, 9);
    // Sleeping never autosaves in the editor.
    player.run_command(&Command::Sleep).unwrap();
    assert!(stores.saves.filled().is_empty());
    // The pause menu has no save slots or quitting.
    press(&mut player, "escape");
    assert_eq!(player.screen(), ScreenKind::Pause);
    assert!(player.widget_rect(WidgetId::new("pause").with("Resume")).is_some());
    assert!(player.widget_rect(WidgetId::new("pause").with("Save")).is_none());
    assert!(player.widget_rect(WidgetId::new("pause").with("Quit to title")).is_none());
    assert!(player.plugin_errors().is_empty());

    // From a cartridge too.
    let cart = Player::from_cartridge_bytes(&common::cartridge(), stores.options(PlayerMode::Embedded)).unwrap();
    assert_eq!(cart.screen(), ScreenKind::Playing);
    assert!(cart.synced_project().is_none(), "a cartridge has no project to write back to");
    // A title screen has no game for the debug drawer.
    let mut title = stores.standalone(&common::starter());
    assert_eq!(title.debug(&DebugAction::FullEnergy), Err(PlayerError::NoGame));
    assert!(Player::from_cartridge_bytes(b"not a cartridge", stores.options(PlayerMode::Standalone)).is_err());
}

#[test]
fn pack_plugins_run_in_the_player() {
    let fixture: serde_json::Value = serde_json::from_str(
        &std::fs::read_to_string(common::root().join("fixtures/golden/replays/content-packs-and-plugins.json"))
            .unwrap(),
    )
    .unwrap();
    let project: farm_sim::GameProject = serde_json::from_value(fixture["project"].clone()).unwrap();
    let stores = Stores::new();
    let mut player = Player::from_project(project, stores.options(PlayerMode::Embedded)).unwrap();
    assert!(player.session().unwrap().has_plugins());
    player.run_command(&Command::Sleep).unwrap();
    // The plugin's answer applies before the next tick (20 a second, so within 3 frames).
    idle(&mut player, 4);
    assert!(player.plugin_errors().is_empty(), "{:?}", player.plugin_errors());
    assert!(
        player.toast_history().iter().any(|(text, _)| text.contains("glowshrooms hum")),
        "{:?}",
        player.toast_history()
    );
}

/// Opens a minigame as a plugin can (the `startMinigame` command is refused under the player's
/// rules: minigames open from actions, items, tools and plugins).
fn open_minigame(id: &str) -> Command {
    Command::PluginMutation {
        plugin_id: "test".into(),
        mutation: farm_sim::schema::PluginMutation::StartMinigame { minigame_id: id.into() },
    }
}

#[test]
fn a_minigame_plays_through_the_overlay() {
    let stores = Stores::new();
    let mut player = new_game(&stores);
    player.run_command(&open_minigame("fishing")).unwrap();
    idle(&mut player, 2);
    assert!(player.session().unwrap().minigame_view().is_some());
    assert!(player.widget_rect(WidgetId::new("minigame-primary")).is_some());
    // Space presses and releases the timing bar's button: the score enters the command log once.
    press(&mut player, " ");
    assert!(player.state().unwrap().minigame.is_none());
    let resolved = player.session().unwrap().recent_commands().iter().filter(|c| c.contains("resolveMinigame")).count();
    assert_eq!(resolved, 1);

    // Give up from the overlay.
    player.run_command(&open_minigame("fishing")).unwrap();
    idle(&mut player, 2);
    click(&mut player, WidgetId::new("minigame-give-up"));
    assert!(player.state().unwrap().minigame.is_none());
}

#[test]
fn a_gamepad_plays_the_whole_game() {
    let stores = Stores::new();
    let mut player = stores.standalone(&common::starter());
    idle(&mut player, 1);
    let button = |button, pressed| InputEvent::GamepadButton { button, pressed };
    player.step(FRAME, &[button(GamepadButton::South, true)], SIZE.0, SIZE.1).unwrap();
    player.step(FRAME, &[button(GamepadButton::South, false)], SIZE.0, SIZE.1).unwrap();
    assert_eq!(player.screen(), ScreenKind::Playing);
    let start = player.state().unwrap().player.x;
    player.step(FRAME, &[InputEvent::GamepadAxis { axis: GamepadAxis::LeftX, value: 1.0 }], SIZE.0, SIZE.1).unwrap();
    idle(&mut player, 20);
    player.step(FRAME, &[InputEvent::GamepadAxis { axis: GamepadAxis::LeftX, value: 0.0 }], SIZE.0, SIZE.1).unwrap();
    assert!(player.state().unwrap().player.x > start);
    // Select opens the inventory, B closes it; Start pauses, B resumes.
    player.step(FRAME, &[button(GamepadButton::Select, true)], SIZE.0, SIZE.1).unwrap();
    player.step(FRAME, &[button(GamepadButton::Select, false)], SIZE.0, SIZE.1).unwrap();
    assert_eq!(player.panel(), Some(Panel::Inventory));
    player.step(FRAME, &[button(GamepadButton::East, true)], SIZE.0, SIZE.1).unwrap();
    player.step(FRAME, &[button(GamepadButton::East, false)], SIZE.0, SIZE.1).unwrap();
    assert_eq!(player.panel(), None);
    player.step(FRAME, &[button(GamepadButton::Start, true)], SIZE.0, SIZE.1).unwrap();
    player.step(FRAME, &[button(GamepadButton::Start, false)], SIZE.0, SIZE.1).unwrap();
    assert_eq!(player.screen(), ScreenKind::Pause);
    idle(&mut player, 1);
    player.step(FRAME, &[button(GamepadButton::East, true)], SIZE.0, SIZE.1).unwrap();
    player.step(FRAME, &[button(GamepadButton::East, false)], SIZE.0, SIZE.1).unwrap();
    assert_eq!(player.screen(), ScreenKind::Playing);
}

/// Presses and releases a gamepad button, then lets two frames pass.
fn pad(player: &mut Player, button: GamepadButton) {
    player.step(FRAME, &[InputEvent::GamepadButton { button, pressed: true }], SIZE.0, SIZE.1).unwrap();
    player.step(FRAME, &[InputEvent::GamepadButton { button, pressed: false }], SIZE.0, SIZE.1).unwrap();
    idle(player, 2);
}

/// Moves focus with a D-pad direction until `target` has it.
fn pad_to(player: &mut Player, direction: GamepadButton, target: WidgetId) {
    for _ in 0..16 {
        if player.focused_widget() == Some(target) {
            return;
        }
        pad(player, direction);
    }
    panic!("the D-pad never reached {target:?}");
}

/// A gamepad has no button left for Goals and Mail (M6), and the toolbar is the mouse's: the
/// pause menu offers both, at the default and at a larger text size.
#[test]
fn a_gamepad_reaches_goals_and_mail_through_the_pause_menu() {
    let mut project = common::starter();
    let item = project.items[0].id.clone();
    project.collections =
        Some(vec![
            serde_json::from_value(serde_json::json!({ "id": "museum", "name": "Museum", "items": [item] })).unwrap()
        ]);
    project.mail = Some(vec![serde_json::from_value(
        serde_json::json!({ "id": "welcome", "subject": "Welcome", "text": "Hello." }),
    )
    .unwrap()]);
    for text_size in [1.0, 1.5] {
        let stores = Stores::new();
        let mut player = stores.standalone(&project);
        let mut settings = player.settings().clone();
        settings.accessibility.text_size = text_size;
        player.set_settings(settings);
        idle(&mut player, 1);
        pad(&mut player, GamepadButton::South);
        assert_eq!(player.screen(), ScreenKind::Playing);
        for (entry, panel) in [("Goals", Panel::Goals), ("Mail", Panel::Mail)] {
            pad(&mut player, GamepadButton::Start);
            assert_eq!(player.screen(), ScreenKind::Pause);
            pad_to(&mut player, GamepadButton::DpadDown, WidgetId::new("pause").with(entry));
            pad(&mut player, GamepadButton::South);
            assert_eq!(player.screen(), ScreenKind::Playing, "{entry} at text size {text_size}");
            assert_eq!(player.panel(), Some(panel));
            // B closes the panel again.
            pad(&mut player, GamepadButton::East);
            assert_eq!(player.panel(), None);
        }
    }
    // A game without goals or mail has neither entry.
    let stores = Stores::new();
    let mut player = new_game(&stores);
    press(&mut player, "escape");
    assert_eq!(player.screen(), ScreenKind::Pause);
    assert!(player.widget_rect(WidgetId::new("pause").with("Goals")).is_none());
    assert!(player.widget_rect(WidgetId::new("pause").with("Mail")).is_none());
    assert!(player.widget_rect(WidgetId::new("pause").with("Settings")).is_some());
}

#[test]
fn a_gamepad_enters_and_leaves_the_rebind_prompt() {
    let stores = Stores::new();
    let mut player = stores.standalone(&common::starter());
    idle(&mut player, 1);
    pad_to(&mut player, GamepadButton::DpadDown, WidgetId::new("title").with("Settings"));
    pad(&mut player, GamepadButton::South);
    assert_eq!(player.screen(), ScreenKind::Settings);
    // RB twice: Display → Audio → Controls; then down to Reset controls and right into the
    // column of key buttons.
    pad(&mut player, GamepadButton::RightShoulder);
    pad(&mut player, GamepadButton::RightShoulder);
    pad_to(&mut player, GamepadButton::DpadDown, WidgetId::new("rebind-reset"));
    pad(&mut player, GamepadButton::DpadRight);
    let focused = player.focused_widget();
    assert!(
        farm_ui::BindAction::ALL.iter().any(|bind| focused == Some(WidgetId::new("rebind").with(bind.canonical_key()))),
        "{focused:?}"
    );
    let before = player.settings().controls.clone();
    let prompt = "Press a key\u{2026} (Esc or B cancels)";

    // A starts the capture; the D-pad and A are swallowed while it waits; B cancels it.
    pad(&mut player, GamepadButton::South);
    assert!(shows(&player, prompt), "{:?}", ui_texts(&player));
    pad(&mut player, GamepadButton::DpadDown);
    pad(&mut player, GamepadButton::South);
    assert!(shows(&player, prompt));
    pad(&mut player, GamepadButton::East);
    assert!(!shows(&player, prompt));
    assert_eq!(player.screen(), ScreenKind::Settings, "B only cancelled the capture");
    // Start cancels too, and nothing was rebound.
    pad(&mut player, GamepadButton::South);
    assert!(shows(&player, prompt));
    pad(&mut player, GamepadButton::Start);
    assert!(!shows(&player, prompt));
    assert_eq!(player.settings().controls, before);
    // B again leaves the settings.
    pad(&mut player, GamepadButton::East);
    assert_eq!(player.screen(), ScreenKind::Title);
}

#[test]
fn a_player_runs_on_another_thread() {
    let stores = Stores::new();
    let player = new_game(&stores);
    let handle = std::thread::spawn(move || {
        let mut player = player;
        let output = player.frame(FRAME, &[], 320, 200).unwrap();
        (output.pixels.width(), player)
    });
    let (width, player) = handle.join().unwrap();
    assert_eq!(width, 320);
    assert!(player.crash_report().contains("Recent commands"));
}

/// The text of every text command of the last UI frame, with its font.
fn ui_texts(player: &Player) -> Vec<(String, farm_render::FontId)> {
    player
        .ui_draw_list()
        .commands
        .iter()
        .filter_map(|command| match command {
            farm_render::DrawCmd::Text { text, font, .. } => Some((text.clone(), *font)),
            _ => None,
        })
        .collect()
}

fn shows(player: &Player, text: &str) -> bool {
    ui_texts(player).iter().any(|(shown, _)| shown == text)
}

#[test]
fn the_language_follows_the_setting_then_the_system_then_the_game() {
    // No system locale and an English game: English.
    let stores = Stores::new();
    let mut player = stores.standalone(&common::starter());
    idle(&mut player, 2);
    assert_eq!(player.lang(), farm_ui::Lang::En);
    assert!(shows(&player, "New Game"), "{:?}", ui_texts(&player));

    // The system's language while the setting is automatic.
    let mut options = stores.options(PlayerMode::Standalone);
    options.system_locale = Some("es_ES.UTF-8".into());
    let mut spanish = Player::from_project(common::starter(), options).unwrap();
    idle(&mut spanish, 2);
    assert_eq!(spanish.lang(), farm_ui::Lang::Es);
    assert!(shows(&spanish, "Nueva partida") && shows(&spanish, "Ajustes"), "{:?}", ui_texts(&spanish));
    // Widget ids stay English: the same click opens the settings.
    click(&mut spanish, WidgetId::new("title").with("Settings"));
    assert_eq!(spanish.screen(), ScreenKind::Settings);
    click(&mut spanish, WidgetId::new("settings-tab").with("Accessibility"));
    assert!(shows(&spanish, "Idioma") && shows(&spanish, "Autom\u{e1}tico"), "{:?}", ui_texts(&spanish));

    // The player's choice wins, and is stored.
    let mut settings = spanish.settings().clone();
    settings.language = "en".into();
    spanish.set_settings(settings);
    idle(&mut spanish, 2);
    assert!(shows(&spanish, "Language") && shows(&spanish, "English"), "{:?}", ui_texts(&spanish));
    assert!(stores.settings.text().unwrap().contains("language = \"en\""));

    // A game whose locale has a table picks it when the system gives none.
    let mut project = common::starter();
    project.settings.locale = "es".into();
    let mut game = Player::from_project(project, Stores::new().options(PlayerMode::Standalone)).unwrap();
    idle(&mut game, 2);
    assert_eq!(game.lang(), farm_ui::Lang::Es);
}

#[test]
fn music_follows_the_screen_the_clock_the_weather_and_the_volume() {
    let stores = Stores::new();
    let mut player = stores.standalone(&common::starter());
    let title = player.step(FRAME, &[], SIZE.0, SIZE.1).unwrap().music;
    assert_eq!((title.music, title.ambience), (Some("day"), None));
    press(&mut player, "enter");
    let day = player.music_cue();
    assert_eq!((day.music, day.ambience), (Some("day"), Some("birds")));
    // Evening: night music and crickets.
    let mut state = player.state().unwrap().clone();
    state.clock.time_minutes = 21 * 60 * farm_sim::units::MINUTE;
    player.replace_state(state).unwrap();
    let night = player.music_cue();
    assert_eq!((night.music, night.ambience), (Some("night"), Some("crickets")));
    // Rain drowns the crickets out.
    let mut state = player.state().unwrap().clone();
    state.clock.weather_id = "rain".into();
    player.replace_state(state).unwrap();
    assert_eq!(player.music_cue().ambience, Some("rain"));
    // The Music volume (and mute) set the gains.
    let mut settings = player.settings().clone();
    settings.audio.muted = true;
    player.set_settings(settings);
    assert_eq!(player.music_cue(), farm_player::MusicCue::default());
}

/// A `data:` URL of a short mono 16-bit WAV file.
fn wav_data_url(rate: u32) -> String {
    let spec =
        hound::WavSpec { channels: 1, sample_rate: rate, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut bytes = std::io::Cursor::new(Vec::new());
    let mut writer = hound::WavWriter::new(&mut bytes, spec).unwrap();
    for i in 0..rate / 10 {
        writer.write_sample(((i % 50) as i16 - 25) * 400).unwrap();
    }
    writer.finalize().unwrap();
    let mut table = farm_cart::AssetTable::default();
    table.insert("wav", "audio/wav", bytes.into_inner());
    let mut url = serde_json::Value::from("asset:wav");
    farm_cart::cartridge::inline_assets(&mut url, &table);
    url.as_str().unwrap().to_owned()
}

#[test]
fn the_games_own_sounds_and_music_play_instead_of_the_built_in_ones() {
    use farm_sim::schema::{custom_asset_types, CustomAsset, EventOutcome, GameEvent};
    let asset = |id: &str, kind: &str, data_url: String| CustomAsset {
        id: id.to_owned(),
        name: id.to_owned(),
        r#type: kind.to_owned(),
        data_url,
        ..CustomAsset::default()
    };
    let mut project = common::starter();
    project.custom_assets.extend([
        asset("chime", custom_asset_types::SOUND, wav_data_url(22_050)),
        asset("theme", custom_asset_types::MUSIC, wav_data_url(44_100)),
        asset("event-song", custom_asset_types::MUSIC, wav_data_url(8000)),
        asset("broken", custom_asset_types::MUSIC, "data:audio/ogg;base64,T2dnUw==".to_owned()),
    ]);
    project.scenes[0].music = Some("theme".to_owned());
    let outcome = |kind: &str, sound: &str| EventOutcome {
        r#type: kind.to_owned(),
        sound_id: Some(sound.to_owned()),
        ..EventOutcome::default()
    };
    project.events.push(GameEvent {
        id: "welcome".to_owned(),
        name: "Welcome".to_owned(),
        trigger: "tick".to_owned(),
        outcomes: vec![outcome("playSound", "chime"), outcome("playSound", "coin")],
        active: true,
        ..GameEvent::default()
    });
    let stores = Stores::new();
    let mut player = Player::from_project(project, stores.options(PlayerMode::Embedded)).unwrap();
    let audio = player.audio_assets();
    assert!(audio.sound("chime").is_some() && audio.music("theme").is_some());
    assert_eq!(audio.failed().iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>(), ["broken"]);

    // playSound (tick events run once a game minute): the sound asset carries its samples; a
    // built-in cue does not.
    let mut sounds = Vec::new();
    for _ in 0..600 {
        sounds.extend(player.step(FRAME, &[], SIZE.0, SIZE.1).unwrap().sounds);
        if !sounds.is_empty() {
            break;
        }
    }
    let chime = sounds.iter().find(|sound| sound.cue == "chime").expect("the chime played");
    assert_eq!(chime.file.as_ref().map(|file| file.sample_rate), Some(22_050));
    assert!(sounds.iter().any(|sound| sound.cue == "coin" && sound.file.is_none()));

    // The scene's music plays instead of the built-in day music, which stays the fallback.
    let cue = player.music_cue();
    assert_eq!(cue.asset.as_ref().map(|asset| &*asset.id), Some("theme"));
    assert_eq!((cue.music, cue.ambience), (Some("day"), Some("birds")));
    // Music an event chose comes first.
    let mut state = player.state().unwrap().clone();
    state.music = Some("event-song".to_owned());
    player.replace_state(state).unwrap();
    assert_eq!(player.music_cue().asset.map(|asset| asset.id), Some("event-song".into()));
    // Music that did not decode (or does not exist) leaves the built-in music playing.
    for missing in ["broken", "chime", "nowhere"] {
        let mut state = player.state().unwrap().clone();
        state.music = Some(missing.to_owned());
        player.replace_state(state).unwrap();
        let cue = player.music_cue();
        assert!(cue.asset.is_none() && cue.music == Some("day"), "{missing}");
    }
    // Muted: nothing plays.
    let mut state = player.state().unwrap().clone();
    state.music = None;
    player.replace_state(state).unwrap();
    let mut settings = player.settings().clone();
    settings.audio.muted = true;
    player.set_settings(settings);
    assert_eq!(player.music_cue(), farm_player::MusicCue::default());
}

#[test]
fn spanish_confirmations_and_toasts() {
    let stores = Stores::new();
    let mut player = new_game(&stores);
    let mut settings = player.settings().clone();
    settings.language = "es".into();
    player.set_settings(settings);
    press(&mut player, "z");
    idle(&mut player, 30);
    let toasts: Vec<&String> = player.toast_history().iter().map(|(text, _)| text).collect();
    assert!(toasts.iter().any(|text| text.starts_with("Guardado autom\u{e1}tico (ranura 1)")), "{toasts:?}");
    // The engine's own messages are in Spanish too (the simulation records them in English).
    assert!(toasts.iter().any(|text| text.starts_with("D\u{ed}a 2 de primavera, a\u{f1}o 1")), "{toasts:?}");
    assert!(!toasts.iter().any(|text| text.starts_with("Day ")), "{toasts:?}");
    assert!(player.session().unwrap().recent_commands().iter().any(|command| command.contains("sleep")));
    // And the built-in minigames' texts.
    player.run_command(&open_minigame("fishing")).unwrap();
    idle(&mut player, 2);
    assert!(shows(&player, "\u{a1}Para! (Espacio)"), "{:?}", ui_texts(&player));
    click(&mut player, WidgetId::new("minigame-give-up"));
    press(&mut player, "escape");
    assert!(shows(&player, "Pausa") && shows(&player, "Reanudar"), "{:?}", ui_texts(&player));
    click(&mut player, WidgetId::new("pause").with("Quit to title"));
    assert_eq!(player.screen(), ScreenKind::Confirm);
    assert!(shows(&player, "\u{bf}Volver al t\u{ed}tulo?") && shows(&player, "Cancelar"), "{:?}", ui_texts(&player));
}

#[test]
fn the_readable_font_setting_switches_the_interface_font() {
    use farm_render::FontId;
    let stores = Stores::new();
    let mut player = stores.standalone(&common::starter());
    idle(&mut player, 1);
    click(&mut player, WidgetId::new("title").with("Settings"));
    click(&mut player, WidgetId::new("settings-tab").with("Accessibility"));
    let builtin = farm_ui::skin::SkinFonts::builtin();
    let game = [builtin.heading, builtin.body].map(Option::unwrap);
    assert!(ui_texts(&player)
        .iter()
        .all(|(_, font)| game.contains(font) || matches!(font, FontId::Regular | FontId::Bold)));
    click(&mut player, WidgetId::new("setting").with("readable-font"));
    assert!(player.settings().accessibility.readable_font);
    idle(&mut player, 1);
    let fonts: Vec<FontId> = ui_texts(&player).into_iter().map(|(_, font)| font).collect();
    assert!(fonts.contains(&FontId::ReadableRegular) && fonts.contains(&FontId::ReadableBold), "{fonts:?}");
    assert!(stores.settings.text().unwrap().contains("readable-font = true"));
    // It persists, and the rendered frame changes.
    let mut again = stores.standalone(&common::starter());
    idle(&mut again, 1);
    let readable = again.frame(FRAME, &[], 640, 400).unwrap().pixels.clone();
    let mut settings = again.settings().clone();
    settings.accessibility.readable_font = false;
    again.set_settings(settings);
    let inter = again.frame(FRAME, &[], 640, 400).unwrap().pixels.clone();
    assert_ne!(readable.data(), inter.data());
}
