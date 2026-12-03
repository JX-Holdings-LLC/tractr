//! The example project Harvest Fair (`docs/examples/harvest-fair`), rehearsed: a festival whose
//! cutscene is staged across two maps and whose dialogue and ending change with a relationship
//! and a quest. Its cartridge is compiled by the authoring core
//! (`fixtures/golden/cartridges/harvest-fair.cart`, kept current by the F# tests), so the
//! rehearsal goes the whole way: project files → cartridge → player.
//!
//! Every test state of the project plays every branch, skips it and plays it again: each play
//! ends, the skip leaves the same result, and a second play gives nothing.

use farm_player::rehearsal::{self, CutsceneReport, LineShown, PathReport, RehearsalRequest};
use farm_sim::schema::TestState;
use farm_sim::units;
use std::path::PathBuf;

const FAIR: &str = "cutscene-fair";

fn root() -> PathBuf {
    [env!("CARGO_MANIFEST_DIR"), "..", ".."].iter().collect()
}

fn cartridge() -> Vec<u8> {
    std::fs::read(root().join("fixtures").join("golden").join("cartridges").join("harvest-fair.cart")).unwrap()
}

/// A test state of the project, by id.
fn test_state(id: &str) -> TestState {
    let path = root().join("docs").join("examples").join("harvest-fair").join("project.json");
    let project: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let state = project["testStates"]
        .as_array()
        .unwrap()
        .iter()
        .find(|state| state["id"] == id)
        .unwrap_or_else(|| panic!("no test state {id}"));
    serde_json::from_value(state.clone()).unwrap()
}

fn rehearse(state: &str, locale: Option<&str>) -> CutsceneReport {
    let request = RehearsalRequest {
        cutscene_id: FAIR.to_owned(),
        test_state: Some(test_state(state)),
        locale: locale.map(str::to_owned),
        ..RehearsalRequest::default()
    };
    let rehearsal = rehearsal::rehearse_cartridge(&cartridge(), &request).unwrap();
    assert!(rehearsal.notes.is_empty(), "{state}: {:?}", rehearsal.notes);
    assert!(rehearsal.ok, "{state}: {:?}", rehearsal.cutscenes[0].findings);
    rehearsal.cutscenes.into_iter().next().unwrap()
}

fn texts(path: &PathReport) -> Vec<&str> {
    path.lines.iter().map(|line| line.text.as_str()).collect()
}

fn line<'a>(path: &'a PathReport, text: &str) -> &'a LineShown {
    path.lines
        .iter()
        .find(|line| line.text.starts_with(text))
        .unwrap_or_else(|| panic!("no line {text}: {:?}", texts(path)))
}

/// Every state plays both answers; every play ends back on the fairground, skips to the same
/// result, and gives nothing the second time.
#[test]
fn every_branch_plays_skips_and_replays_from_every_state() {
    for state in ["fair-strangers", "fair-friends", "fair-windfalls", "fair-both"] {
        let report = rehearse(state, None);
        assert!(report.findings.is_empty(), "{state}: {:?}", report.findings);
        assert!(!report.truncated);
        let answers: Vec<Vec<&str>> = report
            .paths
            .iter()
            .map(|path| path.choices.iter().map(|choice| choice.answer.as_str()).collect())
            .collect();
        assert_eq!(answers, [vec!["Stay"], vec!["Head home"]], "{state}");
        for path in &report.paths {
            assert_eq!(path.outcome, "ended", "{state}");
            assert_eq!((path.end.scene_id.as_str(), path.end.x, path.end.y), ("scene-fair", 7, 5), "{state}");
            let skipped = path.skipped.as_ref().expect("the fair may be skipped");
            assert!(skipped.same, "{state}: skipped {:?}, played {:?}", skipped.changes, path.changes);
            assert_eq!(skipped.end, path.end);
            // The second play is the judge saying it is over: nothing is given again.
            assert!(path.again.is_empty(), "{state}: {:?}", path.again);
            assert_eq!(path.changes.flags.get("fair-judged"), Some(&serde_json::Value::Bool(true)));
        }
    }
}

/// The relationship changes the welcome, the quest changes the verdict and the ending, and the
/// rewards follow: the ribbon with the quest, the cider only for who stays with a ribbon.
#[test]
fn a_relationship_and_a_quest_change_the_dialogue_and_the_ending() {
    let strangers = rehearse("fair-strangers", None);
    let stay = &strangers.paths[0];
    assert!(texts(stay).contains(&"Oh. You came. Stand wherever you like."));
    assert!(texts(stay).contains(&"Even without a ribbon, this is my favourite night of the year."));
    assert!(stay.changes.items.is_empty() && !stay.changes.gives());
    assert!(texts(&strangers.paths[1]).contains(&"Mind the path down. Good night."));

    let friends = rehearse("fair-friends", None);
    assert!(texts(&friends.paths[0]).contains(&"There you are! I kept the place beside me."));
    assert!(!texts(&friends.paths[0]).contains(&"Oh. You came. Stand wherever you like."));
    assert!(friends.paths[0].changes.items.is_empty());

    let windfalls = rehearse("fair-windfalls", None);
    let won = &windfalls.paths[0];
    assert!(texts(won).iter().any(|text| text.contains("takes the blue ribbon")));
    assert!(texts(won).contains(&"A ribbon and a bonfire. I'll remember this one."));
    assert_eq!(won.changes.items.get("fair-ribbon"), Some(&1));
    assert_eq!(won.changes.items.get("cider-jug"), Some(&1));
    // Heading home keeps the ribbon and leaves the cider.
    let home = &windfalls.paths[1];
    assert_eq!(home.changes.items.get("fair-ribbon"), Some(&1));
    assert_eq!(home.changes.items.get("cider-jug"), None);

    let both = rehearse("fair-both", None);
    assert!(texts(&both.paths[0]).contains(&"There you are! I kept the place beside me."));
    assert_eq!(both.paths[0].changes.items.get("fair-ribbon"), Some(&1));
    // Four states, two answers: eight different plays.
    let mut seen: Vec<Vec<&str>> = Vec::new();
    for report in [&strangers, &friends, &windfalls, &both] {
        for path in &report.paths {
            assert!(!seen.contains(&texts(path)));
            seen.push(texts(path));
        }
    }
}

/// The scene moves from the fairground to the hill and back: who stands where, which way they
/// face, where the camera looks and which portrait a line shows.
#[test]
fn actors_camera_and_portraits_follow_the_scene_across_two_maps() {
    let report = rehearse("fair-both", None);
    let stay = &report.paths[0];

    // On the fairground: the player walked up to the judging and looks at it.
    let verdict = line(stay, "And this year's cider");
    assert_eq!(verdict.stage.scene_id, "scene-fair");
    let player = verdict.stage.actors.iter().find(|mark| mark.actor == "player").unwrap();
    assert_eq!((player.x, player.y, player.direction.as_str()), (6, 5, "up"));
    // The festival put its guests on the grounds.
    let odile = verdict.stage.actors.iter().find(|mark| mark.actor == "npc-odile").unwrap();
    assert_eq!((odile.x, odile.y), (5, 4));
    let warm = line(stay, "There you are!");
    assert_eq!(warm.expression.as_deref(), Some("happy"));
    assert_eq!(warm.speaker_name.as_deref(), Some("Odile"));

    // On the hill: the cut landed the player, Odile appeared beside them, the camera frames
    // the bonfire and the fade has cleared.
    let ask = line(stay, "Will you stay for the bonfire?");
    assert_eq!(ask.options, ["Stay", "Head home"]);
    assert_eq!(ask.stage.scene_id, "scene-hill");
    let marks: Vec<(&str, i32, i32, &str)> =
        ask.stage.actors.iter().map(|mark| (mark.actor.as_str(), mark.x, mark.y, mark.direction.as_str())).collect();
    assert_eq!(marks, [("player", 5, 6, "up"), ("npc-odile", 6, 6, "up")]);
    assert_eq!((ask.stage.camera.x, ask.stage.camera.y), (units::tile_center(5), units::tile_center(3)));
    assert_eq!(ask.stage.fade, 0.0);
    // The judge stayed on the fairground.
    assert!(!ask.stage.actors.iter().any(|mark| mark.actor == "npc-bram"));
    let moved = line(stay, "A ribbon and a bonfire.");
    assert_eq!(moved.expression.as_deref(), Some("moved"));
    assert_eq!(moved.stage.scene_id, "scene-hill");
}

/// The German translation plays in context: every line and answer is the translated text, long
/// ones included, on the same stage as the source.
#[test]
fn the_translation_plays_in_context() {
    let source = rehearse("fair-both", None);
    let german = rehearse("fair-both", Some("de"));
    assert_eq!(german.paths.len(), source.paths.len());
    for (translated, original) in german.paths.iter().zip(&source.paths) {
        assert_eq!(translated.lines.len(), original.lines.len());
        assert_eq!(translated.changes, original.changes);
        for (shown, written) in translated.lines.iter().zip(&original.lines) {
            assert_ne!(shown.text, written.text, "not translated: {}", written.text);
            assert_eq!(shown.step, written.step);
            assert_eq!(shown.stage, written.stage);
            assert_eq!(shown.expression, written.expression);
            assert!(shown.options.iter().zip(&written.options).all(|(a, b)| a != b));
        }
    }
    let longest = german.paths[0].lines.iter().map(|line| line.text.chars().count()).max().unwrap();
    assert!(longest > 150, "the example keeps a long translated line: {longest}");
    assert_eq!(german.paths[0].choices[0].answer, "Bleiben");
}
