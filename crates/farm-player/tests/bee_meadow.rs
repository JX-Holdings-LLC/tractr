//! The example project Bee Meadow (`docs/examples/bee-meadow`), the gate of roadmap milestone E:
//! a pack's pollination minigame kind (its own drawing, a score, honey as the reward) and a
//! project script that turns a storm into rain before the night waters the beds, both bound by
//! the game's own minigame, actions and event. Its cartridge is compiled by the authoring core
//! (`fixtures/golden/cartridges/bee-meadow.cart`, kept current by the F# tests), so these runs
//! go the whole way an exported game does: project files → cartridge → player.

use farm_player::session::{PlaySession, SessionEvent};
use farm_player::{run_cartridge, HeadlessRun, ReplayFile};
use farm_sim::{hash_state, state};
use std::path::PathBuf;

const FRAME: f64 = 1.0 / 60.0;

fn root() -> PathBuf {
    [env!("CARGO_MANIFEST_DIR"), "..", ".."].iter().collect()
}

fn cartridge() -> Vec<u8> {
    std::fs::read(root().join("fixtures").join("golden").join("cartridges").join("bee-meadow.cart")).unwrap()
}

fn replay(name: &str) -> ReplayFile {
    let path = root().join("docs").join("examples").join("bee-meadow").join("replays").join(name);
    ReplayFile::parse(&std::fs::read_to_string(&path).unwrap()).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn run(name: &str) -> HeadlessRun {
    let run = run_cartridge(&cartridge(), &replay(name), None).unwrap();
    assert!(run.report.plugin_errors.is_empty(), "{:?}", run.report.plugin_errors);
    run
}

fn save(run: &HeadlessRun) -> serde_json::Value {
    serde_json::from_str(&run.save_json).unwrap()
}

/// How many of the farm's tiles are watered soil.
fn watered(save: &serde_json::Value) -> usize {
    let scenes = save["state"]["world"]["scenes"].as_array().unwrap();
    let farm = scenes.iter().find(|scene| scene["id"] == "scene-farm").unwrap();
    farm["tiles"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|row| row.as_array().unwrap())
        .filter(|tile| tile["soilMoisture"].as_f64().unwrap_or(0.0) > 0.0)
        .count()
}

/// The first night of this seed rolls a hailstorm. With the vane raised, the script's answer to
/// the weather decision makes it rain instead, before the night: the beds are watered by rain.
#[test]
fn the_vane_turns_the_storm_into_rain_before_the_night() {
    let stormy = run("storm.json");
    assert_eq!(save(&stormy)["state"]["clock"]["weatherId"], "storm");

    let calmed = run("storm-with-vane.json");
    let after = save(&calmed);
    assert_eq!(after["state"]["clock"]["weatherId"], "rain");
    assert!(watered(&after) > 0, "the rain watered the beds");
    assert_eq!(calmed.report.flags.get("vane-hummed"), Some(&serde_json::json!(true)));

    // The trace says who changed the weather, and that it was a script of the game.
    let decision = calmed.report.trace.iter().find(|entry| entry.kind == "decision").expect("the decision is traced");
    assert_eq!(decision.subject, "weather");
    assert!(decision.summary.contains("storm") && decision.summary.contains("rain"), "{}", decision.summary);
    assert!(
        decision.details.iter().any(|detail| detail.text.contains("script/storm-vane answered")),
        "{:?}",
        decision.details
    );
    assert_ne!(stormy.report.state_hash, calmed.report.state_hash);
}

/// Without the vane, the trace says why the dawn event did not run; and keeping a trace changes
/// nothing in the game.
#[test]
fn the_trace_says_why_the_dawn_event_did_not_fire() {
    let traced = run("why-no-hum.json");
    let skipped = traced.report.trace.iter().find(|entry| entry.subject == "vane-hums").expect("the event is traced");
    assert_eq!((skipped.kind.as_str(), skipped.result.as_str()), ("event", "skipped"));
    assert_eq!(skipped.details[0].ok, Some(false));
    assert!(skipped.details[0].text.contains("flag vane-raised is set: it is not set"), "{:?}", skipped.details);

    let untraced =
        run_cartridge(&cartridge(), &ReplayFile { trace: false, ..replay("why-no-hum.json") }, None).unwrap();
    assert!(untraced.report.trace.is_empty());
    assert_eq!(untraced.report.state_hash, traced.report.state_hash);
}

/// Saved between raising the vane and the stormy night, then loaded (as JSON and as a binary
/// save), the game ends exactly as when played without stopping; and a second run of the same
/// replay gives the same state.
#[test]
fn reload_and_replay_give_the_same_game() {
    let cart = cartridge();
    let whole = replay("storm-with-vane.json");
    let split = whole.inputs.len() - 2;
    let first = ReplayFile { inputs: whole.inputs[..split].to_vec(), expect: Vec::new(), ..whole.clone() };
    let second = ReplayFile { inputs: whole.inputs[split..].to_vec(), seed: None, ..whole.clone() };
    let uninterrupted = run_cartridge(&cart, &whole, None).unwrap();
    assert_eq!(run_cartridge(&cart, &whole, None).unwrap().report.state_hash, uninterrupted.report.state_hash);
    let saved = run_cartridge(&cart, &first, None).unwrap();
    for bytes in [saved.save_json.as_bytes(), &saved.save_binary[..]] {
        let resumed = run_cartridge(&cart, &second, Some(bytes)).unwrap();
        assert_eq!(resumed.report.state_hash, uninterrupted.report.state_hash);
        assert_eq!(resumed.report.flags, uninterrupted.report.flags);
    }
}

fn session() -> PlaySession {
    let cart = farm_cart::load_cartridge(&cartridge()).unwrap();
    let scripts = cart.content.settings.scripts.clone();
    let initial = state::create_game_state_from_start(&cart.start, Some("meadow"));
    let mut session = PlaySession::new(cart.content, initial);
    session.set_plugins(farm_player::plugins::for_cartridge(&cart.plugins, Default::default(), scripts.as_ref()));
    session.set_cosmetic_seed(7);
    assert!(session.plugin_errors().is_empty(), "{:?}", session.plugin_errors());
    session
}

fn honey(session: &PlaySession) -> u32 {
    session.state().player.inventory.iter().filter(|slot| slot.item.id == "honey").map(|slot| slot.quantity).sum()
}

/// Plays the meadow round from the game's action key, steering the bee to the nearest flower
/// the frame shows; returns the state hash, the honey won and the frames it took.
fn play_meadow_round(steer: bool) -> (String, u32, usize) {
    let mut session = session();
    session.drain_events();
    session.key_down("b");
    session.update(FRAME, false);
    session.key_up("b");
    let view = session.minigame_view().expect("the minigame is mounted").clone();
    assert_eq!(view.kind, "pollination:pollinate");
    let canvas = view.canvas.expect("the pack draws its own frame");
    let frame = serde_json::to_value(&canvas.commands).unwrap();
    assert!(frame.as_array().unwrap().len() > 20, "a meadow, five flowers and a bee: {frame}");

    let mut frames = 0;
    let mut held: Vec<&str> = Vec::new();
    while session.state().minigame.is_some() {
        assert!(frames < 3_000, "the round ends");
        // A slow figure of eight over the meadow reaches every flower in time.
        let want: Vec<&str> = if steer {
            let column = (frames / 150) % 2 == 0;
            let row = (frames / 40) % 2 == 0;
            vec![if column { "a" } else { "d" }, if row { "w" } else { "s" }]
        } else {
            Vec::new()
        };
        if want != held {
            for key in held.drain(..) {
                session.key_up(key);
            }
            for key in &want {
                session.key_down(key);
            }
            held = want;
        }
        session.update(FRAME, false);
        frames += 1;
    }
    assert!(session.plugin_errors().is_empty(), "{:?}", session.plugin_errors());
    let toasts: Vec<String> = session
        .drain_events()
        .into_iter()
        .filter_map(|event| match event {
            SessionEvent::Toast { text, .. } => Some(text),
            _ => None,
        })
        .collect();
    let won = honey(&session);
    let lost = toasts.iter().any(|toast| toast == "The bees lose interest.");
    assert_eq!(lost, won == 0, "{toasts:?}");
    (hash_state(session.state()), won, frames)
}

/// The minigame scores the share of flowers visited, and the game's own tiers pay it in honey.
#[test]
fn the_pollination_round_pays_in_honey_by_its_score() {
    let (_, idle, frames) = play_meadow_round(false);
    assert_eq!(idle, 0, "a bee that never moves visits no flower");
    assert!(frames > 60 * 19, "the round ran its 20 seconds: {frames}");

    let played = play_meadow_round(true);
    assert!(played.1 >= 1, "steering reaches flowers: {played:?}");
    assert_eq!(play_meadow_round(true), played, "the same keys play the same round");
}

/// The pack in the example is the standalone file a player would install.
#[test]
fn the_installed_pack_is_the_standalone_fixture() {
    let cart = farm_cart::load_cartridge(&cartridge()).unwrap();
    let fixture: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(root().join("fixtures/projects/pollination-mod.json")).unwrap())
            .unwrap();
    let source = fixture["plugins"][0]["source"].as_str().unwrap();
    assert!(cart.plugins.iter().any(|plugin| plugin.source == source), "the cartridge runs the fixture's source");
}
