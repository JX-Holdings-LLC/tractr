//! Rehearsals (`farm_player::rehearsal`): every branch of a cutscene played on the session,
//! skipped and played again.

use farm_player::rehearsal::{self, Rehearsal};
use farm_player::session::{DebugAction, PlaySession};
use farm_sim::schema::{Cutscene, GameProject, TestState};
use farm_sim::{state, units, StartState};
use serde_json::{json, Value};

fn starter() -> GameProject {
    let fixture: Value =
        serde_json::from_str(include_str!("../../../fixtures/golden/content/starter-farm.json")).unwrap();
    serde_json::from_value(fixture["project"].clone()).unwrap()
}

/// The starter farm with one cutscene `scene` of these steps.
fn project(steps: Value, skippable: bool) -> GameProject {
    let mut project = starter();
    let cutscene: Cutscene =
        serde_json::from_value(json!({"id": "scene", "name": "Scene", "steps": steps, "skippable": skippable}))
            .unwrap();
    project.cutscenes = Some(vec![cutscene]);
    project
}

fn session(project: &GameProject, test: Option<&TestState>) -> (PlaySession, Vec<String>) {
    let content = state::create_content_from_project(project);
    let mut session = PlaySession::new_game(content, &StartState::from_project(project), Some("rehearsal-test"));
    let notes = test.map(|test| session.apply_test_state(test)).unwrap_or_default();
    (session, notes)
}

fn rehearse(project: &GameProject) -> Rehearsal {
    rehearsal::rehearse(&|| Ok(session(project, None)), "scene", rehearsal::MAX_PATHS).unwrap()
}

fn give(item: &str) -> Value {
    json!({"type": "outcomes", "outcomes": [{"type": "giveItem", "itemId": item, "itemQuantity": 1}]})
}

fn set_flag(name: &str) -> Value {
    json!({"type": "outcomes", "outcomes": [{"type": "setFlag", "flagName": name}]})
}

fn first_item(project: &GameProject) -> String {
    project.items[0].id.clone()
}

#[test]
fn every_answer_of_every_question_is_a_play() {
    let project = project(
        json!([
            {"type": "say", "speaker": "npc-merchant", "text": "Evening."},
            {"type": "choice", "text": "Stay?", "options": [{"text": "Yes", "goto": "stay"}, {"text": "No", "goto": "go"}]},
            {"type": "choice", "label": "stay", "text": "Tea?", "options": [{"text": "Please"}, {"text": "Later"}]},
            set_flag("stayed"),
            {"type": "end"},
            {"type": "say", "label": "go", "text": "Another time."},
        ]),
        true,
    );
    let rehearsal = rehearse(&project);
    assert!(rehearsal.ok, "{:?}", rehearsal.cutscenes[0].findings);
    let report = &rehearsal.cutscenes[0];
    let answers: Vec<Vec<&str>> =
        report.paths.iter().map(|path| path.choices.iter().map(|taken| taken.answer.as_str()).collect()).collect();
    assert_eq!(answers, [vec!["Yes", "Please"], vec!["No"], vec!["Yes", "Later"]]);
    assert!(report.paths.iter().all(|path| path.outcome == "ended"));
    // The lines are the game's: the speaker's name, each question with its answers.
    let first = &report.paths[0].lines;
    assert_eq!(first[0].speaker_name.as_deref(), Some("Merchant Mia"));
    assert_eq!((first[1].text.as_str(), first[1].options.len()), ("Stay?", 2));
    assert_eq!(report.paths[1].lines.last().unwrap().text, "Another time.");
    assert_eq!(report.paths[0].changes.flags.get("stayed"), Some(&Value::Bool(true)));
    assert!(report.paths[1].changes.is_empty(), "{:?}", report.paths[1].changes);
    // The same way through, skipped, leaves the same.
    assert!(report.paths.iter().all(|path| path.skipped.as_ref().is_some_and(|skipped| skipped.same)));
}

#[test]
fn a_question_asked_again_is_not_branched_on_for_ever() {
    let project = project(
        json!([
            {"type": "choice", "label": "ask", "text": "Ready?", "options": [{"text": "Not yet", "goto": "ask"}, {"text": "Ready"}]},
            {"type": "say", "text": "Off we go."},
        ]),
        true,
    );
    let rehearsal = rehearse(&project);
    let report = &rehearsal.cutscenes[0];
    assert!(!report.truncated);
    // "Not yet" for ever is a loop the rehearsal names; "Ready" ends.
    assert_eq!(report.paths.len(), 2);
    assert_eq!(report.paths[0].outcome, "loop");
    assert_eq!(report.paths[1].outcome, "ended");
    assert!(!rehearsal.ok);
    assert!(report.findings.iter().any(|finding| finding.kind == "notEnded" && finding.path == Some(0)));
}

#[test]
fn a_prize_given_on_every_play_is_found_and_one_behind_a_flag_is_not() {
    let base = starter();
    let item = first_item(&base);
    let unguarded = project(json!([{"type": "say", "text": "Well done."}, give(&item)]), true);
    let report = &rehearse(&unguarded).cutscenes[0];
    assert_eq!(report.paths[0].changes.items.get(&item), Some(&1));
    assert_eq!(report.paths[0].again.items.get(&item), Some(&1));
    let finding = report.findings.iter().find(|finding| finding.kind == "rewardsAgain").expect("found");
    assert!(!finding.error && finding.text.contains(&item), "{}", finding.text);

    let guarded = project(
        json!([
            {"type": "jump", "goto": "done", "conditions": [{"type": "flag", "flag": "prize"}]},
            {"type": "say", "text": "Well done."},
            give(&item),
            set_flag("prize"),
            {"type": "end"},
            {"type": "say", "label": "done", "text": "You have yours."},
        ]),
        true,
    );
    let rehearsal = rehearse(&guarded);
    let report = &rehearsal.cutscenes[0];
    assert!(rehearsal.ok && report.findings.is_empty(), "{:?}", report.findings);
    assert_eq!(report.paths[0].changes.items.get(&item), Some(&1));
    assert!(report.paths[0].again.is_empty(), "{:?}", report.paths[0].again);
}

#[test]
fn a_held_play_fails_and_unskippable_cutscenes_have_no_skipped_play() {
    // A dialogue an outcome opens waits for a player the rehearsal is not.
    let held = project(
        json!([
            {"type": "outcomes", "outcomes": [{"type": "startDialogue", "npcId": "npc-merchant"}]},
            {"type": "say", "text": "After."},
        ]),
        true,
    );
    let rehearsal = rehearse(&held);
    assert!(!rehearsal.ok);
    assert_eq!(rehearsal.cutscenes[0].paths[0].outcome, "held");
    assert!(rehearsal.cutscenes[0].paths[0].skipped.is_none());

    // A cutscene that may not be skipped has no skipped play.
    let unskippable = project(json!([{"type": "say", "text": "Stay."}]), false);
    let rehearsal = rehearse(&unskippable);
    assert!(rehearsal.ok);
    assert!(rehearsal.cutscenes[0].paths[0].skipped.is_none());
}

#[test]
fn lines_carry_the_stage_and_a_test_state_decides_the_branch() {
    let project = project(
        json!([
            {"type": "move", "actor": "player", "x": 3, "y": 4},
            {"type": "camera", "x": 6, "y": 5, "seconds": 0.5},
            {"type": "jump", "goto": "friend", "conditions": [{"type": "flag", "flag": "met"}]},
            {"type": "say", "speaker": "npc-merchant", "text": "Who are you?"},
            {"type": "end"},
            {"type": "say", "label": "friend", "speaker": "npc-merchant", "expression": "happy", "text": "You again!"},
        ]),
        true,
    );
    let report = &rehearse(&project).cutscenes[0];
    let line = &report.paths[0].lines[0];
    assert_eq!(line.text, "Who are you?");
    let player = line.stage.actors.iter().find(|actor| actor.actor == "player").unwrap();
    assert_eq!((player.x, player.y), (3, 4));
    assert_eq!((line.stage.camera.x, line.stage.camera.y), (units::tile_center(6), units::tile_center(5)));
    assert_eq!(report.paths[0].end.x, 3);

    let met: TestState = serde_json::from_value(json!({"id": "met", "flags": {"met": true}})).unwrap();
    let rehearsal = rehearsal::rehearse(&|| Ok(session(&project, Some(&met))), "scene", rehearsal::MAX_PATHS).unwrap();
    let line = &rehearsal.cutscenes[0].paths[0].lines[0];
    assert_eq!((line.text.as_str(), line.expression.as_deref()), ("You again!", Some("happy")));
}

#[test]
fn rehearsals_repeat_exactly_and_unknown_cutscenes_are_errors() {
    let project = project(json!([{"type": "wait", "seconds": 0.5}, {"type": "say", "text": "Hm."}]), true);
    let (first, second) = (rehearse(&project), rehearse(&project));
    assert_eq!(first, second);
    // The step starts on the first tick and waits ten more.
    assert_eq!(first.cutscenes[0].paths[0].ticks, 11);
    let missing = rehearsal::rehearse(&|| Ok(session(&project, None)), "nope", 4);
    assert_eq!(missing.unwrap_err(), "No cutscene 'nope'.");
    // Every cutscene when none is named.
    let all = rehearsal::rehearse(&|| Ok(session(&project, None)), "", 4).unwrap();
    assert_eq!(all.cutscenes.len(), 1);
    // The report is camelCase JSON with tiles for positions.
    let json = serde_json::to_value(&first).unwrap();
    assert_eq!(json["cutscenes"][0]["paths"][0]["lines"][0]["stage"]["camera"]["x"], json!(first_camera_x(&first)));
}

fn first_camera_x(rehearsal: &Rehearsal) -> f64 {
    f64::from(rehearsal.cutscenes[0].paths[0].lines[0].stage.camera.x) / f64::from(units::TILE)
}

#[test]
fn staging_plays_up_to_a_step_and_leaves_the_session_there() {
    let project = project(
        json!([
            {"type": "say", "text": "One."},
            {"type": "choice", "text": "Which?", "options": [{"text": "A", "goto": "a"}, {"text": "B", "goto": "b"}]},
            {"type": "say", "label": "a", "text": "Chose A."},
            {"type": "end"},
            {"type": "move", "label": "b", "actor": "player", "x": 2, "y": 4},
            {"type": "say", "text": "Chose B."},
        ]),
        true,
    );
    let (mut session, _) = session(&project, None);
    session.debug(&DebugAction::StageCutscene { cutscene_id: "scene".into(), choices: vec![1], step: Some(5) });
    let view = session.cutscene_view().expect("still playing");
    assert_eq!((view.step, view.line.unwrap().text.as_str()), (5, "Chose B."));
    assert_eq!(units::tile_of(session.state().player.x), 2);

    // A timed step is shown when it is over: the walk has arrived.
    session.debug(&DebugAction::StageCutscene { cutscene_id: "scene".into(), choices: vec![1], step: Some(4) });
    assert_eq!(units::tile_of(session.state().player.x), 2);
    assert_eq!(session.cutscene_view().unwrap().step, 5);

    // Without a step: to the end.
    session.debug(&DebugAction::StageCutscene { cutscene_id: "scene".into(), choices: vec![], step: None });
    assert!(session.cutscene_view().is_none());
}
