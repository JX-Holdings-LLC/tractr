//! Decision hooks (#247) and the trace (#248) with real plugins in a `farm-sim` session: a
//! decision is asked before its rule takes effect, the last valid answer wins, a failing one
//! leaves the game's own answer, and tracing changes nothing.

mod common;

use common::starter_farm_project;
use farm_plugins::{PluginHostOptions, PluginRuntime};
use farm_sim::schema::{
    ContentPack, Crop, GameProject, GameState, PackInstallation, PackManifest, PackPermissions, PackPlugin,
    ProjectScript,
};
use farm_sim::{apply_command, hash_state, state, Command, EngineContext, HookBus};

struct Game {
    ctx: EngineContext,
    state: GameState,
    plugins: Option<PluginRuntime>,
}

fn game_of(project: &GameProject) -> Game {
    game(project)
}

fn game(project: &GameProject) -> Game {
    let mut ctx = EngineContext::with_hooks(state::create_content_from_project(project), HookBus::new());
    let state = state::create_game_state(project, Some("decisions"));
    let mut plugins = PluginRuntime::from_project(project, PluginHostOptions::default());
    if let Some(plugins) = plugins.as_mut() {
        ctx.plugin_conditions =
            plugins.condition_host().map(|host| Box::new(host) as Box<dyn farm_sim::PluginConditions>);
        ctx.decisions =
            plugins.decision_host().map(|host| Box::new(host) as Box<dyn farm_sim::decisions::PluginDecisions>);
    }
    Game { ctx, state, plugins }
}

impl Game {
    fn errors(&mut self) -> Vec<String> {
        let plugins = self.plugins.as_mut().expect("plugins");
        plugins.collect_condition_errors().into_iter().map(|error| error.message).collect()
    }

    fn sleep(&mut self) {
        apply_command(&self.ctx, &mut self.state, &Command::Sleep);
    }

    /// An outdoor soil tile of the farm, tilled dry, as `(x, y)`.
    fn dry_soil(&mut self) -> (usize, usize) {
        let soil = farm_sim::vocabulary::terrains(&self.ctx.content)
            .iter()
            .find(|terrain| terrain.plantable && !terrain.indoor)
            .expect("a plantable terrain")
            .id
            .clone();
        let scene = self.state.world.scenes.iter_mut().find(|scene| scene.id == "scene-farm").expect("the farm");
        let tile = &mut scene.tiles[3][3];
        tile.background = soil;
        tile.overlay = None;
        tile.object = None;
        tile.soil_moisture = 0;
        (3, 3)
    }

    fn farm_tile(&self, (x, y): (usize, usize)) -> &farm_sim::schema::Tile {
        &self.state.world.scenes.iter().find(|scene| scene.id == "scene-farm").expect("the farm").tiles[y][x]
    }
}

fn script(id: &str, source: &str) -> ProjectScript {
    ProjectScript { id: id.to_owned(), source: source.to_owned(), ..Default::default() }
}

fn scripted(scripts: &[(&str, &str)]) -> GameProject {
    let mut project = starter_farm_project();
    project.scripts = Some(scripts.iter().map(|(id, source)| script(id, source)).collect());
    project
}

fn pack(id: &str, decisions: &[&str], permitted: &[&str], source: &str) -> ContentPack {
    let list = |names: &[&str]| Some(names.iter().map(|name| (*name).to_owned()).collect::<Vec<_>>());
    ContentPack {
        manifest: PackManifest {
            id: id.to_owned(),
            name: id.to_owned(),
            version: "1.0.0".to_owned(),
            permissions: PackPermissions { decisions: list(permitted), ..Default::default() },
            ..Default::default()
        },
        plugins: vec![PackPlugin {
            id: "rules".to_owned(),
            source: source.to_owned(),
            decisions: list(decisions),
            ..Default::default()
        }],
        ..Default::default()
    }
}

#[test]
fn a_weather_decision_changes_the_weather_the_night_waters_with() {
    // Without the decision a night of sun leaves tilled soil dry.
    let mut dry = game(&scripted(&[("sunny", "api.decide('weather', () => ({ weatherId: 'sun' }));")]));
    let tile = dry.dry_soil();
    dry.sleep();
    assert_eq!(dry.state.clock.weather_id, "sun");
    assert_eq!(dry.farm_tile(tile).soil_moisture, 0);

    // The same night decided as rain waters it: the answer was used by the night itself.
    let mut wet = game(&scripted(&[(
        "rainmaker",
        "api.decide('weather', (p, state) => ({ weatherId: state.date().weather === p.rolled || p.day > 1 ? 'rain' : 'sun' }));",
    )]));
    wet.ctx.set_tracing(true);
    let tile = wet.dry_soil();
    wet.sleep();
    assert_eq!(wet.state.clock.weather_id, "rain");
    assert_eq!(wet.farm_tile(tile).soil_moisture, 100, "the night's rain watered the soil");
    assert!(wet.errors().is_empty());
    let trace = wet.ctx.trace_entries();
    let entry = trace.iter().find(|entry| entry.kind == "decision").expect("the decision is traced");
    assert_eq!((entry.subject.as_str(), entry.day), ("weather", 1));
    assert!(entry.details.iter().any(|detail| detail.text.contains("script/rainmaker answered weatherId")));
}

#[test]
fn packs_are_asked_in_load_order_and_the_games_own_script_has_the_last_word() {
    let mut project = scripted(&[(
        "final",
        "api.decide('weather', p => p.weatherId === 'storm' ? { weatherId: 'snow' } : undefined);",
    )]);
    project.content_packs = vec![
        pack("first", &["weather"], &["weather"], "api.decide('weather', () => ({ weatherId: 'rain' }));"),
        pack(
            "second",
            &["weather"],
            &["weather"],
            "api.decide('weather', p => ({ weatherId: p.weatherId === 'rain' ? 'storm' : 'sun' }));",
        ),
        // Not permitted by its manifest: never asked.
        pack("third", &["weather"], &[], "api.decide('weather', () => ({ weatherId: 'sun' }));"),
    ]
    .into_iter()
    .map(|pack| PackInstallation { pack, enabled: true })
    .collect();
    let mut game = game(&project);
    game.sleep();
    assert_eq!(game.state.clock.weather_id, "snow", "rain, then storm, then the script's snow");
}

#[test]
fn a_failing_or_invalid_answer_keeps_the_games_own() {
    let rolled = {
        let mut plain = game(&starter_farm_project());
        plain.sleep();
        (plain.state.clock.weather_id.clone(), hash_state(&plain.state))
    };
    let mut game = game(&scripted(&[
        ("typo", "api.decide('weather', () => ({ weatherId: 'hail' }));"),
        ("broken", "api.decide('weather', () => { throw new Error('kaput'); });"),
        ("spin", "api.decide('weather', () => { for (;;) {} });"),
        ("shape", "api.decide('weather', () => 'rain');"),
    ]));
    game.sleep();
    assert_eq!(game.state.clock.weather_id, rolled.0);
    assert_eq!(hash_state(&game.state), rolled.1, "nothing else changed either");
    let errors = game.errors();
    assert!(
        errors.iter().any(|m| m.contains("hail") && m.contains("not one of the game's weather types")),
        "{errors:?}"
    );
    assert!(errors.iter().any(|m| m.contains("kaput")), "{errors:?}");
    assert!(errors.iter().any(|m| m.contains("fuel")), "{errors:?}");
    assert!(errors.iter().any(|m| m.contains("must be an object")), "{errors:?}");
    // Each is noted once, however often it happens.
    game.sleep();
    assert!(game.errors().iter().all(|m| m.contains("fuel") || m.contains("restart")), "only overruns repeat");
}

#[test]
fn a_depletion_decision_avoids_the_collapse_instead_of_undoing_it() {
    let spend_all = |game: &mut Game| {
        let all = game.state.player.max_energy;
        farm_sim::energy::spend_energy(&game.ctx, &mut game.state, all)
    };
    let mut classic = game(&starter_farm_project());
    assert!(spend_all(&mut classic).collapsed, "the starter farm collapses the player");
    assert_eq!(classic.state.clock.day, 2);

    let mut gentle = game(&scripted(&[(
        "gentle",
        "api.decide('depletion', (p, state) => state.player().sceneId === p.sceneId ? { consequence: 'wornOut' } : undefined);",
    )]));
    let spent = spend_all(&mut gentle);
    assert!(!spent.collapsed);
    assert_eq!((gentle.state.clock.day, gentle.state.player.energy), (1, 0), "the day goes on at zero");
    assert!(farm_sim::energy::too_tired(&gentle.ctx, &gentle.state, 1), "and costly work waits");
    assert!(gentle.errors().is_empty());
}

#[test]
fn a_price_decision_has_the_last_word_on_a_quote() {
    let source =
        "api.decide('price', p => p.selling && p.itemId === 'crop-wheat' ? { price: p.price * 2 } : undefined);";
    let mut game = game(&scripted(&[("market", source)]));
    let shop = game.ctx.shop("shop-general").expect("the general shop").clone();
    let quote = |game: &Game, item: &str, selling: bool| {
        farm_sim::commerce::price(&game.ctx, &game.state, &shop, item, 25, selling)
    };
    assert_eq!(quote(&game, "crop-wheat", true), 50);
    assert_eq!(quote(&game, "crop-wheat", false), 25);
    assert_eq!(quote(&game, "crop-corn", true), 25);
    assert!(game.errors().is_empty());
}

#[test]
fn a_growth_decision_holds_a_crop_back_or_keeps_it_through_a_season() {
    let plant = |game: &mut Game| {
        let tile = game.dry_soil();
        let scene = game.state.world.scenes.iter_mut().find(|scene| scene.id == "scene-farm").unwrap();
        scene.tiles[tile.1][tile.0].crop =
            Some(Crop { r#type: "wheat".to_owned(), watered: true, days_grown: Some(0), ..Default::default() });
        tile
    };
    let mut plain = game(&starter_farm_project());
    let tile = plant(&mut plain);
    plain.sleep();
    assert_eq!(plain.farm_tile(tile).crop.as_ref().unwrap().days_grown, Some(1));

    let mut held = game(&scripted(&[(
        "frost",
        "api.decide('growth', p => p.cropType === 'wheat' && p.sceneId === 'scene-farm' ? { grows: false } : undefined);",
    )]));
    let tile = plant(&mut held);
    held.sleep();
    assert_eq!(held.farm_tile(tile).crop.as_ref().unwrap().days_grown, Some(0), "held back for the night");
    assert!(held.errors().is_empty());
}

#[test]
fn tracing_explains_events_without_changing_the_game() {
    let mut project = starter_farm_project();
    let event = |id: &str, flag: &str| {
        serde_json::from_value::<farm_sim::schema::GameEvent>(serde_json::json!({
            "id": id, "name": id, "sceneId": "", "trigger": "dayStart", "active": true, "repeatable": true,
            "conditions": [{ "type": "flag", "flag": flag, "value": true }, { "type": "money", "min": 50 }],
            "outcomes": [{ "type": "setVariable", "variable": "greeted", "amount": 2 }],
        }))
        .unwrap()
    };
    project.events = vec![event("greeting", "met-mayor"), event("welcome", "arrived")];
    let run = |tracing: bool| {
        let mut game = game(&project);
        game.ctx.set_tracing(tracing);
        game.state.flags.insert("arrived".to_owned(), serde_json::json!(true));
        for _ in 0..3 {
            game.sleep();
        }
        (hash_state(&game.state), game.ctx.trace_entries())
    };
    let (plain, none) = run(false);
    let (traced, trace) = run(true);
    assert_eq!(plain, traced, "the trace is not part of the game");
    assert!(none.is_empty());

    let skipped = trace.iter().find(|entry| entry.subject == "greeting").expect("the event that did not fire");
    assert_eq!((skipped.kind.as_str(), skipped.result.as_str()), ("event", "skipped"));
    assert!(skipped.summary.contains("a condition does not hold"));
    assert_eq!(skipped.details[0].ok, Some(false));
    assert!(skipped.details[0].text.contains("flag met-mayor is set: it is not set"), "{:?}", skipped.details);
    assert_eq!(skipped.details[1].ok, Some(true), "the money condition held");

    let fired = trace.iter().find(|entry| entry.subject == "welcome").expect("the event that fired");
    assert_eq!(fired.result, "fired");
    let change = trace.iter().find(|entry| entry.kind == "variable").expect("what changed the variable");
    assert_eq!(change.cause.as_deref(), Some("event welcome"));
    assert!(change.summary.contains("greeted changed from not set to 2"), "{}", change.summary);
}

#[test]
fn errors_point_at_the_line_of_the_script_they_came_from() {
    let source = "// A comment on the first line.\nfunction boom(p) {\n  return p.missing.field;\n}\n\
                  api.on('onDayStart', p => boom(p));\napi.decide('weather', p => boom(p));";
    let mut game = game(&scripted(&[("rules", source)]));
    game.sleep();
    let events = game.ctx.drain_hook_events();
    let view = farm_plugins::GameView { ctx: &game.ctx, state: &game.state };
    let errors = game.plugins.as_mut().unwrap().handle_step_in(&events, &[], 0, Some(view));
    let hook = &errors.first().expect("the handler threw").message;
    assert!(hook.starts_with("threw in onDayStart: cannot read property 'field' of undefined"), "{hook}");
    assert!(hook.contains("at boom (scripts/rules.js:3:"), "{hook}");
    assert!(hook.contains("(scripts/rules.js:5:"), "{hook}");
    assert!(!hook.contains("plugin.js"), "the sandbox's own frames are left out: {hook}");
    let decision = game.errors().join("\n");
    assert!(decision.contains("decide weather") && decision.contains("at boom (scripts/rules.js:3:"), "{decision}");

    // A script that does not parse says where.
    let broken = game_of(&scripted(&[("typo", "var x = 1;\nvar y = ;\n")]));
    let start: Vec<_> = broken.plugins.as_ref().unwrap().recent_errors().map(|error| error.message.clone()).collect();
    assert!(start.iter().any(|m| m.contains("unexpected token") && m.contains("at scripts/typo.js:2:")), "{start:?}");
}
