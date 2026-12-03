//! Rehearsals: a cutscene played down every branch on the game's own session, without a window.
//!
//! A cutscene's lines, questions, jumps and outcomes are checked the only way that is the same
//! as the game: by playing it. A rehearsal starts a new game from the cartridge (its project
//! scripts and pack plugins attached, as in [`crate::headless`]), puts it in a test state, starts
//! the cutscene and answers for the player: it moves past every line and gives every question
//! each of its answers in turn, one play for each way through. For each way it then does two
//! more things a player can do:
//!
//! - it **skips** the same play from a new game and compares what the player was left with
//!   (items, money, flags, quests, friendship) and where they stand;
//! - it **plays it again** in the game the first play left behind, and reports what the second
//!   time gave, so a prize a cutscene should give once is seen to be given once.
//!
//! The report carries every line as the game showed it (speaker, portrait expression and text,
//! in the language asked for), with the stage at that moment: the scene, the camera and where
//! each actor stood. `farm-player --headless --rehearse` prints it; the editor's Story window
//! shows it; tests read it.
//!
//! [`stage`] is the same driver on a running session: it plays a cutscene up to a step so the
//! editor can draw that moment with the game's player.

use crate::session::PlaySession;
use farm_plugins::PluginHostOptions;
use farm_sim::cutscenes::{self, PLAYER};
use farm_sim::schema::{GameState, TestState};
use farm_sim::test_states::{self, DebugOp};
use farm_sim::{hash, state, units, Command};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::VecDeque;

/// The most ticks one play runs: ten minutes of cutscene.
pub const MAX_TICKS: u64 = 10 * 60 * units::TICKS_PER_SECOND as u64;

/// The most lines and answers one play passes (a cutscene that loops without waiting on time).
pub const MAX_WAITS: u32 = 2000;

/// The most ways through a cutscene a rehearsal plays, unless the request says otherwise.
pub const MAX_PATHS: usize = 64;

/// Ticks a rehearsal lets the game run after a play ends, so what the end sets off (an event,
/// a quest) is in the result.
const SETTLE_TICKS: u64 = units::TICKS_PER_SECOND as u64;

/// What to rehearse.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RehearsalRequest {
    /// The cutscene; empty: every cutscene of the game.
    pub cutscene_id: String,
    /// Where the game is when the cutscene starts; absent: a new game.
    pub test_state: Option<TestState>,
    pub seed: Option<String>,
    /// The language of the lines (one the game has a translation for); absent: the game's own.
    pub locale: Option<String>,
    /// The most ways through one cutscene to play ([`MAX_PATHS`] when absent).
    pub max_paths: Option<usize>,
}

/// The rehearsal of a game: one report for each cutscene asked for.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rehearsal {
    /// No play failed to end and no skip left the player with something else.
    pub ok: bool,
    pub cutscenes: Vec<CutsceneReport>,
    /// What the test state could not apply (content the game lacks).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CutsceneReport {
    pub cutscene_id: String,
    pub name: String,
    pub skippable: bool,
    /// One play for each way through, in the order of the answers.
    pub paths: Vec<PathReport>,
    /// More ways exist than the rehearsal played.
    #[serde(skip_serializing_if = "is_false")]
    pub truncated: bool,
    pub findings: Vec<Finding>,
}

/// Something a rehearsal found. `error` findings make the rehearsal fail.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    /// `notEnded`, `skipDiffers`, `rewardsAgain` or `pluginError`.
    pub kind: String,
    pub error: bool,
    /// The play it was found in (an index into `paths`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<usize>,
    pub text: String,
}

/// One way through a cutscene.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PathReport {
    /// The answers given, in order.
    pub choices: Vec<ChoiceTaken>,
    /// Every line and question shown, in order.
    pub lines: Vec<LineShown>,
    /// `ended`, `held` (a dialogue, shop or minigame opened and nobody answers it), `timeout` or
    /// `loop`.
    pub outcome: String,
    #[serde(with = "farm_sim::units::ticks")]
    pub ticks: u64,
    /// What the play changed for the player.
    pub changes: Changes,
    /// Where the player stood when it ended.
    pub end: Place,
    /// The same answers with the cutscene skipped; absent when it may not be skipped.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skipped: Option<SkipReport>,
    /// What playing it a second time changed, in the game the first play left.
    pub again: Changes,
    /// The state's hash after the play.
    pub state_hash: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkipReport {
    /// The skipped play left the player with the same things in the same place.
    pub same: bool,
    pub changes: Changes,
    pub end: Place,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChoiceTaken {
    pub step: u32,
    pub question: String,
    pub index: u32,
    pub answer: String,
    /// How many answers the question had.
    pub of: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LineShown {
    pub step: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speaker: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub speaker_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expression: Option<String>,
    pub text: String,
    /// The answers of a question (empty for a line).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
    pub stage: Stage,
}

/// The stage at a moment: the scene, the camera and the actors.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Stage {
    pub scene_id: String,
    /// The centre of the view, in tiles.
    pub camera: Point,
    /// The screen's fade (1: opaque); 0 when clear.
    pub fade: f64,
    /// The player and every actor the cutscene names that is in the scene.
    pub actors: Vec<ActorMark>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Point {
    #[serde(with = "farm_sim::units::position")]
    pub x: i32,
    #[serde(with = "farm_sim::units::position")]
    pub y: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActorMark {
    pub actor: String,
    /// The tile it stands on.
    pub x: i32,
    pub y: i32,
    pub direction: String,
}

/// Where the player is.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Place {
    pub scene_id: String,
    pub x: i32,
    pub y: i32,
}

/// What a play changed for the player: only what changed is listed.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Changes {
    #[serde(skip_serializing_if = "is_zero", with = "farm_sim::units::money")]
    pub money: i64,
    /// Units of each item gained (or, below zero, lost).
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub items: IndexMap<String, i64>,
    /// Flags and variables with their new value (`false`: cleared).
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub flags: IndexMap<String, Value>,
    /// Quests with their new status.
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub quests: IndexMap<String, String>,
    /// Friendship points gained or lost, by NPC.
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub friendship: IndexMap<String, i64>,
}

impl Changes {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// Items or money gained.
    pub fn gives(&self) -> bool {
        self.money > 0 || self.items.values().any(|quantity| *quantity > 0)
    }

    /// "+2 lantern, +50 money, flag festival-won" for a report line.
    pub fn describe(&self) -> String {
        let mut parts = Vec::new();
        for (item, quantity) in &self.items {
            parts.push(format!("{quantity:+} {item}"));
        }
        if self.money != 0 {
            parts.push(format!("{:+} money", self.money));
        }
        for (flag, value) in &self.flags {
            parts.push(match value {
                Value::Bool(true) => format!("flag {flag}"),
                Value::Bool(false) => format!("flag {flag} cleared"),
                other => format!("{flag} = {other}"),
            });
        }
        for (quest, status) in &self.quests {
            parts.push(format!("quest {quest} {status}"));
        }
        for (npc, points) in &self.friendship {
            parts.push(format!("{points:+} friendship with {npc}"));
        }
        if parts.is_empty() {
            "nothing".to_owned()
        } else {
            parts.join(", ")
        }
    }
}

fn is_false(value: &bool) -> bool {
    !*value
}

fn is_zero(value: &i64) -> bool {
    *value == 0
}

/// What a player has, for [`Changes`].
struct Tally {
    money: i64,
    items: IndexMap<String, i64>,
    flags: IndexMap<String, Value>,
    quests: IndexMap<String, String>,
    friendship: IndexMap<String, i64>,
}

impl Tally {
    fn of(session: &PlaySession) -> Self {
        let state = session.state();
        let mut items: IndexMap<String, i64> = IndexMap::new();
        for slot in &state.player.inventory {
            *items.entry(slot.item.id.clone()).or_default() += i64::from(slot.quantity);
        }
        Self {
            money: state.player.money,
            items,
            flags: state.flags.clone(),
            quests: session
                .content()
                .quests
                .iter()
                .map(|quest| (quest.id.clone(), test_states::quest_status(state, &quest.id).to_owned()))
                .collect(),
            friendship: state.social.iter().map(|(npc, social)| (npc.clone(), i64::from(social.friendship))).collect(),
        }
    }

    fn changes_to(&self, after: &Self) -> Changes {
        let mut changes = Changes { money: after.money - self.money, ..Changes::default() };
        for id in self.items.keys().chain(after.items.keys()) {
            let delta = after.items.get(id).copied().unwrap_or(0) - self.items.get(id).copied().unwrap_or(0);
            if delta != 0 {
                changes.items.insert(id.clone(), delta);
            }
        }
        for (flag, value) in &after.flags {
            if self.flags.get(flag) != Some(value) {
                changes.flags.insert(flag.clone(), value.clone());
            }
        }
        for flag in self.flags.keys() {
            if !after.flags.contains_key(flag) {
                changes.flags.insert(flag.clone(), Value::Bool(false));
            }
        }
        for (quest, status) in &after.quests {
            if self.quests.get(quest) != Some(status) {
                changes.quests.insert(quest.clone(), status.clone());
            }
        }
        for npc in self.friendship.keys().chain(after.friendship.keys()) {
            let delta =
                after.friendship.get(npc).copied().unwrap_or(0) - self.friendship.get(npc).copied().unwrap_or(0);
            if delta != 0 {
                changes.friendship.insert(npc.clone(), delta);
            }
        }
        changes
    }
}

fn place_of(state: &GameState) -> Place {
    Place {
        scene_id: state.player.scene_id.clone(),
        x: units::tile_of(state.player.x),
        y: units::tile_of(state.player.y),
    }
}

/// The stage as the session shows it now.
pub fn stage_of(session: &PlaySession, cutscene_id: &str) -> Stage {
    let state = session.state();
    let view = session.cutscene_view();
    let camera = cutscenes::camera(state).unwrap_or((state.player.x, state.player.y));
    let mut actors = vec![PLAYER.to_owned()];
    if let Some(cutscene) = session.content().cutscenes.iter().find(|cutscene| cutscene.id == cutscene_id) {
        for step in &cutscene.steps {
            for actor in [step.actor.as_deref(), step.speaker.as_deref()].into_iter().flatten() {
                if !actor.is_empty() && !actors.iter().any(|known| known == actor) {
                    actors.push(actor.to_owned());
                }
            }
        }
    }
    let direction = |actor: &str| {
        if actor == PLAYER {
            return state.player.direction.clone();
        }
        view.as_ref()
            .and_then(|view| view.actors.iter().find(|shown| shown.actor == actor))
            .map_or_else(|| "down".to_owned(), |shown| shown.direction.clone())
    };
    let actors = actors
        .iter()
        .filter_map(|actor| {
            let (x, y) = if actor == PLAYER {
                (state.player.x, state.player.y)
            } else {
                let npc = state.npcs.get(actor).filter(|npc| npc.scene_id == state.player.scene_id)?;
                (npc.x, npc.y)
            };
            Some(ActorMark {
                actor: actor.clone(),
                x: units::tile_of(x),
                y: units::tile_of(y),
                direction: direction(actor),
            })
        })
        .collect();
    Stage {
        scene_id: state.player.scene_id.clone(),
        camera: Point { x: camera.0, y: camera.1 },
        fade: view
            .as_ref()
            .and_then(|view| view.fade.as_ref())
            .map_or(0.0, |fade| f64::from(fade.alpha) / f64::from(units::MILLI_ONE)),
        actors,
    }
}

/// How a play goes.
#[derive(Debug, Clone, Copy, Default)]
struct Direction<'a> {
    /// The answer to each question, in order (the first answer once they run out).
    choices: &'a [u32],
    /// Skip whenever the game lets the player.
    skip: bool,
    /// Stop when this step shows its line or is over.
    until: Option<u32>,
}

/// How a play stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stop {
    Ended,
    Held,
    Timeout,
    Loop,
    /// The step asked for was reached.
    Step,
}

impl Stop {
    fn name(self) -> &'static str {
        match self {
            Self::Ended | Self::Step => "ended",
            Self::Held => "held",
            Self::Timeout => "timeout",
            Self::Loop => "loop",
        }
    }
}

struct Trace {
    choices: Vec<ChoiceTaken>,
    /// For each answer given: whether its question had been asked before in this play.
    repeated: Vec<bool>,
    lines: Vec<LineShown>,
    stop: Stop,
    ticks: u64,
}

/// Plays the running cutscene for the player until it ends or stops.
fn drive(session: &mut PlaySession, cutscene_id: &str, direction: Direction<'_>) -> Trace {
    let mut trace = Trace { choices: Vec::new(), repeated: Vec::new(), lines: Vec::new(), stop: Stop::Ended, ticks: 0 };
    let mut waits = 0u32;
    let mut on_target = false;
    while let Some(view) = session.cutscene_view() {
        if view.cutscene_id != cutscene_id {
            // Its end started another one: this one is over.
            break;
        }
        if let Some(until) = direction.until {
            let here = view.step == until;
            // The step shows its line, or it is over (or was passed without being seen).
            let passed = !here && (on_target || view.step > until);
            if (here && view.line.is_some()) || passed {
                trace.stop = Stop::Step;
                break;
            }
            on_target = here;
        }
        let state = session.state();
        if state.dialogue.is_some() || state.shop.is_some() || state.minigame.is_some() {
            trace.stop = Stop::Held;
            break;
        }
        if let Some(line) = view.line {
            waits += 1;
            if waits > MAX_WAITS {
                trace.stop = Stop::Loop;
                break;
            }
            let shown = LineShown {
                step: view.step,
                speaker: line.speaker.clone(),
                speaker_name: line.speaker_name.clone(),
                expression: line.expression.clone(),
                text: line.text.clone(),
                options: line.options.clone(),
                stage: stage_of(session, cutscene_id),
            };
            trace.lines.push(shown);
            if line.options.is_empty() {
                let command =
                    if direction.skip && view.skippable { Command::SkipCutscene } else { Command::AdvanceCutscene };
                session.run_command(&command);
            } else {
                let count = u32::try_from(line.options.len()).unwrap_or(u32::MAX);
                let index = direction.choices.get(trace.choices.len()).copied().unwrap_or(0).min(count - 1);
                trace.repeated.push(trace.choices.iter().any(|taken| taken.step == view.step));
                trace.choices.push(ChoiceTaken {
                    step: view.step,
                    question: line.text.clone(),
                    index,
                    answer: line.options.get(index as usize).cloned().unwrap_or_default(),
                    of: count,
                });
                session.run_command(&Command::ChooseCutsceneOption { index: i32::try_from(index).unwrap_or(0) });
            }
            continue;
        }
        if direction.skip && view.skippable {
            waits += 1;
            if waits > MAX_WAITS {
                trace.stop = Stop::Loop;
                break;
            }
            session.run_command(&Command::SkipCutscene);
            continue;
        }
        if trace.ticks >= MAX_TICKS {
            trace.stop = Stop::Timeout;
            break;
        }
        session.step_ticks(1);
        trace.ticks += 1;
    }
    trace
}

/// Starts `cutscene_id` in the session (in place of one that plays).
fn start(session: &mut PlaySession, cutscene_id: &str) -> Vec<String> {
    session.apply_debug_op(&DebugOp::StartCutscene { cutscene_id: cutscene_id.to_owned() })
}

/// Plays `cutscene_id` in a running session with these answers until `step` shows its line or is
/// over (the cutscene's end without one), so a host can draw that moment. The session is left
/// there, mid-cutscene. Returns what could not be done.
pub fn stage(session: &mut PlaySession, cutscene_id: &str, choices: &[u32], step: Option<u32>) -> Vec<String> {
    let notes = start(session, cutscene_id);
    if notes.is_empty() {
        drive(session, cutscene_id, Direction { choices, skip: false, until: step });
    }
    notes
}

/// A new game of the cartridge in the request's test state, as the headless run makes one.
fn open_cartridge(bytes: &[u8], request: &RehearsalRequest) -> Result<(PlaySession, Vec<String>), String> {
    let cart = farm_cart::load_cartridge(bytes)?;
    let scripts = cart.content.settings.scripts.clone();
    let locale = request.locale.as_deref().filter(|locale| !locale.is_empty());
    let content = cart.presentation.localized(&cart.content, locale);
    let seed = request.seed.as_deref().filter(|seed| !seed.is_empty());
    let initial = state::create_game_state_from_start(&cart.start, seed);
    let mut session = PlaySession::new(content, initial);
    session.auto_start_quests();
    session.set_plugins(crate::plugins::for_cartridge(&cart.plugins, PluginHostOptions::default(), scripts.as_ref()));
    let notes = match &request.test_state {
        Some(test) => session.apply_test_state(test),
        None => Vec::new(),
    };
    session.settle();
    Ok((session, notes))
}

/// Makes a new game where the cutscene starts, with what could not be applied to it.
pub type Open<'a> = &'a dyn Fn() -> Result<(PlaySession, Vec<String>), String>;

/// One play from a new game: the trace, what it changed and the session it left.
fn play(
    open: Open<'_>,
    cutscene_id: &str,
    choices: &[u32],
    skip: bool,
) -> Result<(Trace, Changes, PlaySession), String> {
    let (mut session, _) = open()?;
    let before = Tally::of(&session);
    start(&mut session, cutscene_id);
    let trace = drive(&mut session, cutscene_id, Direction { choices, skip, until: None });
    if trace.stop == Stop::Ended {
        session.step_ticks(SETTLE_TICKS);
    }
    session.settle();
    let changes = before.changes_to(&Tally::of(&session));
    Ok((trace, changes, session))
}

fn rehearse_cutscene(open: Open<'_>, cutscene_id: &str, max_paths: usize) -> Result<CutsceneReport, String> {
    let (probe, _) = open()?;
    let cutscene = probe
        .content()
        .cutscenes
        .iter()
        .find(|cutscene| cutscene.id == cutscene_id)
        .ok_or_else(|| format!("No cutscene '{cutscene_id}'."))?
        .clone();
    drop(probe);
    let max_paths = max_paths.max(1);
    let mut report = CutsceneReport {
        cutscene_id: cutscene.id.clone(),
        name: cutscene.name.clone(),
        skippable: cutscene.skippable,
        paths: Vec::new(),
        truncated: false,
        findings: Vec::new(),
    };
    let mut pending: VecDeque<Vec<u32>> = VecDeque::from([Vec::new()]);
    let mut plugin_errors: Vec<String> = Vec::new();
    while let Some(prefix) = pending.pop_front() {
        if report.paths.len() >= max_paths {
            report.truncated = true;
            break;
        }
        let (trace, changes, mut session) = play(open, cutscene_id, &prefix, false)?;
        // Every other answer of each question first asked past the answers given.
        for depth in prefix.len()..trace.choices.len() {
            if trace.repeated.get(depth).copied().unwrap_or(false) {
                continue;
            }
            for other in 1..trace.choices[depth].of {
                let mut path: Vec<u32> = trace.choices[..depth].iter().map(|taken| taken.index).collect();
                path.push(other);
                pending.push_back(path);
            }
        }
        let index = report.paths.len();
        let answers: Vec<u32> = trace.choices.iter().map(|taken| taken.index).collect();
        let end = place_of(session.state());
        let state_hash = hash::hash_state(session.state());
        if trace.stop != Stop::Ended {
            let why = match trace.stop {
                Stop::Held => "a dialogue, shop or minigame it opened waits for the player",
                Stop::Timeout => "it was still playing after ten minutes",
                _ => "its lines repeat without end",
            };
            report.findings.push(Finding {
                kind: "notEnded".to_owned(),
                error: true,
                path: Some(index),
                text: format!("{} did not end: {why}.", describe_path(&trace.choices)),
            });
        }
        let skipped = if cutscene.skippable && trace.stop == Stop::Ended {
            let (skip_trace, skip_changes, skip_session) = play(open, cutscene_id, &answers, true)?;
            let skip_end = place_of(skip_session.state());
            let same = skip_trace.stop == Stop::Ended && skip_changes == changes && skip_end == end;
            if !same {
                let text = if skip_trace.stop != Stop::Ended {
                    format!("{} does not end when skipped.", describe_path(&trace.choices))
                } else if skip_changes != changes {
                    format!(
                        "{} leaves the player with something else when skipped: played, {}; skipped, {}.",
                        describe_path(&trace.choices),
                        changes.describe(),
                        skip_changes.describe()
                    )
                } else {
                    format!(
                        "{} leaves the player somewhere else when skipped: played, {} ({}, {}); skipped, {} ({}, {}).",
                        describe_path(&trace.choices),
                        end.scene_id,
                        end.x,
                        end.y,
                        skip_end.scene_id,
                        skip_end.x,
                        skip_end.y
                    )
                };
                report.findings.push(Finding { kind: "skipDiffers".to_owned(), error: true, path: Some(index), text });
            }
            Some(SkipReport { same, changes: skip_changes, end: skip_end })
        } else {
            None
        };
        // The second time, in the game the first left.
        let again = if trace.stop == Stop::Ended {
            let before = Tally::of(&session);
            start(&mut session, cutscene_id);
            let second = drive(&mut session, cutscene_id, Direction { choices: &answers, skip: false, until: None });
            if second.stop == Stop::Ended {
                session.step_ticks(SETTLE_TICKS);
            }
            session.settle();
            before.changes_to(&Tally::of(&session))
        } else {
            Changes::default()
        };
        if again.gives() && changes.gives() {
            report.findings.push(Finding {
                kind: "rewardsAgain".to_owned(),
                error: false,
                path: Some(index),
                text: format!(
                    "{} gives again when it plays a second time: {}.",
                    describe_path(&trace.choices),
                    Changes { money: again.money.max(0), items: again.items.clone(), ..Changes::default() }.describe()
                ),
            });
        }
        for error in session.plugin_errors() {
            if !plugin_errors.contains(&error) {
                plugin_errors.push(error);
            }
        }
        report.paths.push(PathReport {
            choices: trace.choices,
            lines: trace.lines,
            outcome: trace.stop.name().to_owned(),
            ticks: trace.ticks,
            changes,
            end,
            skipped,
            again,
            state_hash,
        });
    }
    for error in plugin_errors {
        report.findings.push(Finding { kind: "pluginError".to_owned(), error: false, path: None, text: error });
    }
    Ok(report)
}

/// "The play that answers "Yes", "Stay"" (or "The play" for a cutscene without questions).
fn describe_path(choices: &[ChoiceTaken]) -> String {
    if choices.is_empty() {
        return "The play".to_owned();
    }
    let answers: Vec<String> = choices.iter().map(|taken| format!("\u{201c}{}\u{201d}", taken.answer)).collect();
    format!("The play that answers {}", answers.join(", "))
}

/// Rehearses `cutscene_id` (every cutscene when empty) in new games made by `open`, playing at
/// most `max_paths` ways through each.
pub fn rehearse(open: Open<'_>, cutscene_id: &str, max_paths: usize) -> Result<Rehearsal, String> {
    let (probe, notes) = open()?;
    let ids: Vec<String> = if cutscene_id.is_empty() {
        probe.content().cutscenes.iter().map(|cutscene| cutscene.id.clone()).collect()
    } else {
        vec![cutscene_id.to_owned()]
    };
    drop(probe);
    let mut cutscenes = Vec::with_capacity(ids.len());
    for id in &ids {
        cutscenes.push(rehearse_cutscene(open, id, max_paths)?);
    }
    let ok = cutscenes.iter().all(|report| report.findings.iter().all(|finding| !finding.error));
    Ok(Rehearsal { ok, cutscenes, notes })
}

/// Rehearses the request's cutscene (or every cutscene) of a cartridge.
pub fn rehearse_cartridge(bytes: &[u8], request: &RehearsalRequest) -> Result<Rehearsal, String> {
    rehearse(&|| open_cartridge(bytes, request), &request.cutscene_id, request.max_paths.unwrap_or(MAX_PATHS))
}

/// [`rehearse_cartridge`] with the request and the answer as JSON (hosts).
pub fn rehearse_json(bytes: &[u8], request: &[u8]) -> Result<String, String> {
    let request: RehearsalRequest =
        serde_json::from_slice(request).map_err(|error| format!("rehearsal request JSON: {error}"))?;
    let rehearsal = rehearse_cartridge(bytes, &request)?;
    serde_json::to_string(&rehearsal).map_err(|error| error.to_string())
}
