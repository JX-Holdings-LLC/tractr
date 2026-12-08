//! One running game: the deterministic engine loop of the web shell (`packages/game-shell`
//! `Shell.update`) and the editor's Play Mode (C# `PlaySession`), without any UI or platform.
//!
//! - All gameplay goes through engine commands and ticks. The only exception is
//!   [`PlaySession::debug`], the creator debug drawer, exactly as on the web.
//! - Frame time is fed in by the host ([`PlaySession::update`]) and converted to ticks by the
//!   fixed timestep, so tests drive it deterministically.
//! - Effects become [`SessionEvent`]s (toasts, sound cues, scene changes, new days) and floating
//!   pops; the host drains them once per frame.
//! - Plugins see every step's hook events (engine hooks, then one `onEffect` per effect), and
//!   their mutations enter the command log at one fixed point per tick (right before it), so a
//!   mutation answering tick `k` applies before tick `k + 1` at any frame rate, and a replay of
//!   the command log is deterministic. A step that starts a new day settles at once
//!   ([`PlaySession::settle`]): what plugins answer to the morning is in the state before the
//!   host autosaves it, so a game continued from that save has the morning's rewards exactly once.
//! - Minigames are hosted here: the UI forwards presses and choices, and a finished minigame
//!   enters the command log exactly once as `resolveMinigame`. A kind a pack plugin defines runs
//!   in the plugin sandbox ([`SessionPlugins::start_minigame`]), one `update` and `draw` per
//!   frame with the routed game input and the pointer over its canvas
//!   ([`PlaySession::minigame_pointer`]); the sounds it asks for become [`SessionEvent::Sound`]s
//!   like a `playSound` outcome's. One that fails (a limit, a throw, a malformed answer)
//!   resolves with score 0 and reports the error like any plugin error.

use farm_plugins::{GameView, MinigameControls, MinigameFrame, PackMinigame, PluginError};
use farm_runtime::canvas::CanvasPointer;
use farm_runtime::host::{HostedMinigame, MinigameInput, MinigameView};
use farm_runtime::input::{self, InputManager, Modifiers, MoveVector};
use farm_runtime::timestep::FixedTimestep;
use farm_sim::effects::message_levels;
use farm_sim::hooks::{EffectHookPayload, HookBus, HookEvent};
use farm_sim::messages::{self, Message};
use farm_sim::schema::{GameContent, GameState, Scene};
use farm_sim::world::world_movement;
use farm_sim::{engine, game_time, inventory, quests, state, units, Command, Effect, EngineContext, StartState};
use serde_json::Value;

/// Play-mode tile size in world pixels (web `TILE_SIZE_PLAY`).
pub const TILE_SIZE: f64 = 32.0;
/// World padding around a scene in world pixels (web `CANVAS_PADDING`).
pub const PADDING: f64 = 12.0;
/// Preferred camera viewport in tiles (the editor's 20×13).
pub const VIEW_TILES_X: f64 = 20.0;
pub const VIEW_TILES_Y: f64 = 13.0;
/// Lifetime of a floating pop in ms (web `POP_LIFETIME_MS`).
pub const POP_LIFETIME_MS: f64 = 900.0;

/// Severity of a toast (web `toast.success/error/info`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ToastKind {
    Info,
    Success,
    Error,
}

/// Something the host should react to, in the order it happened.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum SessionEvent {
    /// A `message` effect (or a session notice) to show. `text` is English (or a creator's own
    /// words); `message` is its catalog message, which the player shows in its language.
    Toast {
        text: String,
        kind: ToastKind,
        #[serde(skip)]
        message: Option<Message>,
    },
    /// A sound cue (`farm_runtime::audio` preset name).
    Sound { cue: String },
    /// The player changed scene (the camera snaps; no interpolation across scenes).
    SceneChanged { scene_id: String },
    /// The overnight pass ran (hosts autosave here, as farming games do).
    DayStarted { day: u32, season: String, year: u32 },
    /// A quest was completed.
    QuestCompleted { quest_id: String },
    /// An achievement was unlocked (M6): a platform host (Steam, later) reports it.
    AchievementUnlocked { achievement_id: String },
    /// A plugin failed outside a hook (a pack minigame): `text` is the error as
    /// [`PlaySession::plugin_errors`] lists it.
    PluginError { text: String },
}

/// Floating feedback text ("juice"): presentation only, never simulation state.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Pop {
    /// Where it started, in tile coordinates (the player's position).
    pub x: f64,
    pub y: f64,
    pub text: String,
    /// The interface string `text` is (a `farm_ui::Lang` key), for players that translate it.
    #[serde(skip)]
    pub key: Option<&'static str>,
    pub color: String,
    /// 0 (just spawned) → 1 (expired).
    pub age: f64,
}

/// Host UI toggles requested by one frame's keyboard input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FrameToggles {
    pub inventory: bool,
    pub quests: bool,
    pub crafting: bool,
    pub escape: bool,
}

impl FrameToggles {
    pub fn any(&self) -> bool {
        self.inventory || self.quests || self.crafting || self.escape
    }
}

/// The plugin sandbox as the session sees it (implemented over `farm-plugins`). `Send`, so a
/// session can run on a background thread (the editor steps frames off its UI thread).
pub trait SessionPlugins: Send {
    /// The hook events of one engine step, in order. `depth` is 0 for ticks and the player's
    /// commands, and a plugin mutation's depth + 1 for the step that ran it (plugins do not
    /// hear `onCommand` / `onEffect` from such steps, and deep chains are cut off).
    fn dispatch(&mut self, events: &[HookEvent], depth: u32, game: GameView<'_>);
    /// Plugin mutations to run now, as `pluginMutation` commands with their depth, in arrival
    /// order.
    fn drain_commands(&mut self) -> Vec<(Command, u32)>;
    /// The game is about to run tick `tick` (plugin budgets follow the game clock).
    fn begin_tick(&mut self, _tick: u64) {}
    /// The game started or loaded: each plugin hears `onLoad` with the data it saved (M9).
    fn restore(&mut self, _saved: &indexmap::IndexMap<String, Value>, _game: GameView<'_>) {}
    /// Plugins rebuilt after an overrun since the last call hear `onLoad` again with what they
    /// have saved so far (`saved`).
    fn restore_rebuilt(&mut self, _saved: &indexmap::IndexMap<String, Value>, _game: GameView<'_>) {}
    /// The engine's answer to plugin conditions (#239), for the plugins that define some.
    fn condition_host(&mut self) -> Option<Box<dyn farm_sim::PluginConditions>> {
        None
    }
    /// The engine's answer to decision hooks (#247), over the instances of the condition host
    /// just asked for.
    fn decision_host(&mut self) -> Option<Box<dyn farm_sim::decisions::PluginDecisions>> {
        None
    }
    /// Run a plugin screen's handler (#240): `payload` is `{ op: 'draw' }` or
    /// `{ op: 'action', action }`. `None` when no plugin has the screen.
    fn call_screen(&mut self, _hook: &str, _payload: &str, _game: GameView<'_>) -> Option<Result<Value, PluginError>> {
        None
    }
    /// Queue mutations a screen's action answered, as a game step's answers.
    fn queue_screen_answer(&mut self, _plugin_hook: &str, _answer: &Value, _game: GameView<'_>) {}
    /// The hooks of the plugin screens the plugins may add (`screen:packId:name`, #240).
    fn screen_hooks(&self) -> Vec<String> {
        Vec::new()
    }
    /// The most recent plugin errors (init failures, throws, overruns), oldest first.
    fn recent_errors(&self) -> Vec<String> {
        Vec::new()
    }
    /// Start a session of the pack-defined minigame `kind` (`packId:name`) with the def's
    /// `config` and a seed for its randomness. `None` when no plugin defines the kind (the
    /// session then plays the built-in kind of that name, or the neutral fallback).
    fn start_minigame(
        &mut self,
        _kind: &str,
        _config: &Value,
        _seed: u32,
    ) -> Option<Result<PackMinigame, PluginError>> {
        None
    }
    /// Keep a pack minigame's failure in the recent errors.
    fn report_error(&mut self, _error: PluginError) {}
}

/// A plugin screen the game can open (#240): what its `describe` answered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginScreenEntry {
    /// `screen:packId:name`.
    pub hook: String,
    pub title: String,
    /// The key that opens it (`farm_runtime` key names), if any.
    pub hotkey: Option<String>,
}

/// A plugin error as [`SessionPlugins::recent_errors`] lists it.
pub fn describe_plugin_error(error: &PluginError) -> String {
    format!("{}: [{}] {}", error.plugin_id, error.kind.as_str(), error.message)
}

/// A creator debug-drawer action (web `debugMutate`): tooling, never gameplay.
#[derive(Debug, Clone, PartialEq, serde::Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum DebugAction {
    AddMoney {
        amount: f64,
    },
    FullEnergy,
    AddMinutes {
        minutes: f64,
    },
    SetSeason {
        season: String,
    },
    /// Five of the first item of this type (`seed`, `material`, …).
    GiveFirst {
        item_type: String,
    },
    Teleport {
        scene_id: String,
    },
    SetFlag {
        flag: String,
    },
    SkipDay,
    /// Turns the trace (#248) on or off: why events, actions, recipes, machines and decisions
    /// did or did not run. It never changes the game.
    Trace {
        on: bool,
    },
    /// Forgets what the trace holds.
    ClearTrace,
    /// Puts the game in a test state (#229: "Play from state"; `farm-player --test-state`).
    ApplyTestState {
        state: Box<farm_sim::schema::TestState>,
    },
    /// Opens a screen over the game: one of the game's own by id, or a built-in one by its slot
    /// name (the editor's screen preview). The player answers it; the session has no screens.
    OpenScreen {
        id: String,
    },
    /// Plays a cutscene for the player, giving each question the answer listed for it (the first
    /// without one), until `step` shows its line or is over (the cutscene's end without one):
    /// the editor's stage preview draws that moment.
    StageCutscene {
        cutscene_id: String,
        #[serde(default)]
        choices: Vec<u32>,
        #[serde(default)]
        step: Option<u32>,
    },
}

/// What plays a mounted minigame.
enum MinigameHost {
    /// A built-in kind (or the neutral fallback).
    BuiltIn(HostedMinigame),
    /// A kind a pack plugin defines; `action` is whether interact was held last frame.
    Pack { game: Box<PackMinigame>, action: bool },
    /// A pack minigame that failed (to start or in a frame): it resolves with score 0.
    Failed,
}

struct MountedMinigame {
    /// The `state.minigame` this mount belongs to.
    active: farm_sim::schema::MinigameSession,
    game: MinigameHost,
    view: MinigameView,
    reported: bool,
}

/// The view of a pack minigame: its kind and frame; the rest stays empty (the plugin draws
/// everything itself).
fn pack_view(kind: &str, canvas: Option<farm_runtime::canvas::MinigameCanvas>, score: Option<f64>) -> MinigameView {
    MinigameView {
        kind: kind.to_owned(),
        prompt: String::new(),
        button_text: String::new(),
        is_done: score.is_some(),
        score,
        position: 0.0,
        target_left: 0.0,
        target_size: 0.0,
        status: String::new(),
        log: String::new(),
        choices: Vec::new(),
        notes: Vec::new(),
        meter: 0.0,
        progress: 0.0,
        highlight: String::new(),
        canvas,
        prompt_message: None,
        button_message: None,
        status_message: None,
        log_message: None,
    }
}

/// One running game. `Send` but not shared: one thread at a time drives it.
pub struct PlaySession {
    ctx: EngineContext,
    state: GameState,
    timestep: FixedTimestep,
    input: InputManager,
    last_intent: MoveVector,
    prev_player: Option<(f64, f64, String)>,
    /// Where the camera looked at the tick before (tile units): a cutscene's camera, else the
    /// player. A cutscene's pan is drawn between it and the tick's camera.
    prev_camera: Option<(f64, f64)>,
    pops: Vec<(Pop, f64)>,
    elapsed_ms: f64,
    alpha: f64,
    events: Vec<SessionEvent>,
    minigame: Option<MountedMinigame>,
    plugins: Option<Box<dyn SessionPlugins>>,
    reduced_motion: bool,
    /// Cosmetic randomness for minigames (never the simulation RNG).
    cosmetic: u64,
    /// The last commands run, as JSON with their tick (crash reports).
    recent: std::collections::VecDeque<String>,
    /// What the player holds for planting (seed, fertilizer); see [`Self::set_planting`].
    planting: Option<(Option<String>, Option<String>)>,
    /// The pointer over a pack minigame's canvas, for its next frame.
    pointer: Option<CanvasPointer>,
    /// The player's art whose action clips play (#235), and the clip playing.
    action_art: Option<farm_render::graphics::ArtAsset>,
    action: Option<crate::actions::Playback>,
    /// The plugin screens the game can open (#240).
    plugin_screens: Vec<PluginScreenEntry>,
    /// True while [`Self::settle`] runs (a settling step that starts a day does not nest).
    settling: bool,
    /// Every step's effects since [`Self::record_effects`], for hosts that report them (the
    /// headless run); `None`: not kept.
    recorded: Option<Vec<Effect>>,
}

/// Rounds [`PlaySession::settle`] drains at most. Chains of plugin reactions end at the
/// runtime's mutation depth (three links), so this is never reached by a working host.
const SETTLE_ROUNDS: usize = 8;

/// Commands kept for crash reports.
pub const RECENT_COMMANDS: usize = 64;

impl std::fmt::Debug for PlaySession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PlaySession")
            .field("tick", &self.state.clock.tick)
            .field("scene", &self.state.player.scene_id)
            .field("plugins", &self.plugins.is_some())
            .finish_non_exhaustive()
    }
}

/// A simulation position (1/8192 tile) in tiles, for drawing.
fn tiles(position: i32) -> f64 {
    units::position_to_tiles(position)
}

impl PlaySession {
    /// A session over `content` starting at `state` (a new game or a loaded save). A save written
    /// mid-walk carries a held intent; the first frame releases it (no key is held yet).
    pub fn new(content: GameContent, state: GameState) -> Self {
        let held = MoveVector::new(f64::from(state.player.move_intent.dx), f64::from(state.player.move_intent.dy));
        Self {
            ctx: EngineContext::with_hooks(content, HookBus::new()),
            state,
            timestep: FixedTimestep::new(),
            input: InputManager::new(),
            last_intent: held,
            prev_player: None,
            prev_camera: None,
            pops: Vec::new(),
            elapsed_ms: 0.0,
            alpha: 0.0,
            events: Vec::new(),
            minigame: None,
            plugins: None,
            reduced_motion: false,
            cosmetic: 0x9E37_79B9_7F4A_7C15,
            recent: std::collections::VecDeque::new(),
            planting: None,
            pointer: None,
            action_art: None,
            action: None,
            plugin_screens: Vec::new(),
            settling: false,
            recorded: None,
        }
    }

    /// The player's art whose action clips (#235) play when the player uses a tool or eats
    /// (`farm_render::actions::player_asset`); `None`: no action clips, nothing is deferred.
    pub fn set_action_art(&mut self, art: Option<farm_render::graphics::ArtAsset>) {
        self.action_art = art.filter(|art| art.animations.as_ref().is_some_and(|clips| !clips.is_empty()));
    }

    /// The action clip playing on the player, for the renderer.
    pub fn action_view(&self) -> Option<farm_render::SnapshotAction> {
        self.action.as_ref().map(|playing| playing.view(self.state.clock.tick, self.alpha))
    }

    /// Runs the playing action's command once its impact tick is here, and forgets the action
    /// once it is over.
    fn advance_action(&mut self) {
        let now = self.state.clock.tick;
        if let Some(command) = self.action.as_mut().filter(|playing| playing.due(now)).and_then(|p| p.pending.take()) {
            self.run_command(&command);
        }
        if self.action.as_ref().is_some_and(|playing| playing.over(now)) {
            self.action = None;
        }
    }

    /// A frame's command, through the player's action clips (#235): a tool use with a clip
    /// starts it (the command waits for its impact frame; presses while a locking clip plays are
    /// dropped), eating plays `eat`; anything else, or no clip, runs at once.
    fn run_acted(&mut self, command: &Command) {
        use farm_render::actions::Action;
        let now = self.state.clock.tick;
        let direction = self.state.player.direction.clone();
        let started =
            |clip, pending: Option<Command>, held| crate::actions::Playback { clip, started: now, pending, held };
        match command {
            Command::UseTool { tool } if self.action_art.is_some() => {
                if self.action.as_ref().is_some_and(|playing| playing.locks(now)) {
                    return;
                }
                let tool_action = farm_sim::vocabulary::tools(&self.ctx.content)
                    .iter()
                    .find(|definition| definition.id == *tool)
                    .map(|definition| definition.action.clone());
                let clip = tool_action.as_deref().and_then(|action| {
                    crate::actions::find(self.action_art.as_ref(), Action::Tool(action), &direction)
                });
                match clip {
                    Some(clip) => {
                        self.action = Some(started(clip, Some(command.clone()), None));
                        self.advance_action();
                    }
                    None => self.run_command(command),
                }
            }
            Command::UseItem { item_id } if self.action_art.is_some() => {
                let clip = crate::actions::find(self.action_art.as_ref(), Action::Named("eat"), &direction);
                let held =
                    self.ctx.content.items.iter().find(|item| item.id == *item_id).and_then(|item| item.visual.clone());
                self.run_command(command);
                if let Some(clip) = clip {
                    self.action = Some(started(clip, None, held));
                }
            }
            _ => self.run_command(command),
        }
    }

    /// A new game: the start state (with its default seed unless `seed` is given) with
    /// auto-start quests begun, as hosts do at game start.
    pub fn new_game(content: GameContent, start: &StartState, seed: Option<&str>) -> Self {
        let game_state = state::create_game_state_from_start(start, seed);
        let mut session = Self::new(content, game_state);
        session.auto_start_quests();
        session
    }

    /// Begins the quests that start on their own, as hosts do at game start. Their hook events
    /// stay on the bus until plugins attach (see [`Self::set_plugins`]), as the web and C#
    /// bridges listen before the game starts.
    pub fn auto_start_quests(&mut self) {
        quests::auto_start_quests(&self.ctx, &mut self.state);
        self.sync_minigame();
    }

    /// Attach the plugin sandbox. Each plugin first hears `onLoad` with the data it saved in
    /// this game (M9); then the hook events not yet delivered (those of a new game's
    /// auto-started quests) go to it; then it sees every later step.
    pub fn set_plugins(&mut self, plugins: Option<Box<dyn SessionPlugins>>) {
        self.plugins = plugins;
        // Plugin conditions answer from their own sandbox instances (#239).
        self.ctx.plugin_conditions = self.plugins.as_mut().and_then(|plugins| plugins.condition_host());
        // Decisions (#247) are asked of the same instances, before a rule takes effect.
        self.ctx.decisions = self.plugins.as_mut().and_then(|plugins| plugins.decision_host());
        if let Some(plugins) = self.plugins.as_mut() {
            plugins.restore(&self.state.plugin_data, GameView { ctx: &self.ctx, state: &self.state });
        }
        self.plugin_screens = self.describe_plugin_screens();
        self.dispatch_hooks(&[], 0);
    }

    /// Ask every plugin screen for its title and hotkey.
    fn describe_plugin_screens(&mut self) -> Vec<PluginScreenEntry> {
        let Some(plugins) = self.plugins.as_mut() else { return Vec::new() };
        let mut entries = Vec::new();
        for hook in plugins.screen_hooks() {
            let game = GameView { ctx: &self.ctx, state: &self.state };
            let name = hook.rsplit(':').next().unwrap_or(&hook).to_owned();
            let described = plugins.call_screen(&hook, r#"{"op":"describe"}"#, game);
            let (title, hotkey) = match described {
                Some(Ok(Value::Array(items))) => {
                    let first = items.first().cloned().unwrap_or(Value::Null);
                    let text = |key: &str| {
                        first.get(key).and_then(Value::as_str).filter(|text| !text.is_empty() && text.len() <= 64)
                    };
                    (text("title").unwrap_or(&name).to_owned(), text("hotkey").map(|key| key.to_lowercase()))
                }
                // A plugin that has no handler for it adds no screen.
                None => continue,
                Some(_) => (name, None),
            };
            entries.push(PluginScreenEntry { hook, title, hotkey });
        }
        entries
    }

    /// The plugin screens the game can open (#240), in spec order.
    pub fn plugin_screens(&self) -> &[PluginScreenEntry] {
        &self.plugin_screens
    }

    /// What the plugin screen of `hook` shows now: its `draw` answer, checked, or why there is
    /// none (the error is also reported like any plugin error, once per message).
    pub fn draw_plugin_screen(&mut self, hook: &str) -> Result<farm_runtime::screens::ScreenWidget, String> {
        let Some(plugins) = self.plugins.as_mut() else { return Err("no plugins are running".to_owned()) };
        let game = GameView { ctx: &self.ctx, state: &self.state };
        let answer = match plugins.call_screen(hook, r#"{"op":"draw"}"#, game) {
            None => return Err(format!("no plugin draws {hook}")),
            Some(Err(error)) => return Err(describe_plugin_error(&error)),
            Some(Ok(answer)) => answer,
        };
        let tree = answer.as_array().and_then(|items| items.first()).cloned().unwrap_or(Value::Null);
        farm_runtime::screens::parse_screen(&tree, farm_runtime::screens::ScreenLimits::default())
    }

    /// The player chose `action` on the plugin screen of `hook`: the screen's `action` answers
    /// mutations, which apply at the next tick like any plugin answer.
    pub fn plugin_screen_action(&mut self, hook: &str, action: &str) {
        let Some(plugins) = self.plugins.as_mut() else { return };
        let payload = serde_json::json!({ "op": "action", "action": action }).to_string();
        let game = GameView { ctx: &self.ctx, state: &self.state };
        match plugins.call_screen(hook, &payload, game) {
            Some(Ok(answer)) => {
                let game = GameView { ctx: &self.ctx, state: &self.state };
                plugins.queue_screen_answer(hook, &answer, game);
            }
            Some(Err(error)) => self.report_plugin_error(error),
            None => {}
        }
    }

    pub fn has_plugins(&self) -> bool {
        self.plugins.is_some()
    }

    /// Turn the trace (#248) on or off. It lives beside the game, never in it.
    pub fn set_tracing(&mut self, on: bool) {
        self.ctx.set_tracing(on);
    }

    /// Whether the trace is on.
    pub fn tracing(&self) -> bool {
        self.ctx.tracing()
    }

    /// The trace's entries, oldest first.
    pub fn trace_entries(&self) -> Vec<farm_sim::trace::TraceEntry> {
        self.ctx.trace_entries()
    }

    /// The most recent plugin errors, oldest first (empty without plugins).
    pub fn plugin_errors(&self) -> Vec<String> {
        self.plugins.as_ref().map(|plugins| plugins.recent_errors()).unwrap_or_default()
    }

    /// Seed for cosmetic randomness (minigame target placement); tests pin it.
    pub fn set_cosmetic_seed(&mut self, seed: u64) {
        self.cosmetic = seed | 1;
    }

    pub fn set_reduced_motion(&mut self, reduced: bool) {
        self.reduced_motion = reduced;
        if reduced {
            self.pops.clear();
        }
    }

    pub fn reduced_motion(&self) -> bool {
        self.reduced_motion
    }

    pub fn content(&self) -> &GameContent {
        &self.ctx.content
    }

    /// Replaces the content with the same content in another language (#228: the player chose
    /// one in Settings). Only its texts may differ: ids, numbers and rules stay.
    pub fn set_content_text(&mut self, content: GameContent) {
        self.ctx.content = content;
        self.ctx.reindex();
    }

    pub fn context(&self) -> &EngineContext {
        &self.ctx
    }

    pub fn state(&self) -> &GameState {
        &self.state
    }

    /// The running game as a test state a later playtest can start from (#229).
    pub fn capture_test_state(&self, id: &str, name: &str) -> farm_sim::schema::TestState {
        farm_sim::test_states::capture_test_state(&self.ctx, &self.state, id, name)
    }

    /// Raw keyboard state (the host forwards key events here, in farm-runtime key names).
    pub fn input_mut(&mut self) -> &mut InputManager {
        &mut self.input
    }

    pub fn key_down(&mut self, key: &str) -> bool {
        self.input.key_down(key, Modifiers::NONE)
    }

    pub fn key_up(&mut self, key: &str) {
        self.input.key_up(key);
    }

    /// The last commands run (oldest first), with the tick they ran at: what a crash report
    /// needs to replay the moments before a crash from the last save.
    pub fn recent_commands(&self) -> Vec<String> {
        self.recent.iter().cloned().collect()
    }

    /// Wall-clock time fed in so far, in ms (drives pops).
    pub fn elapsed_ms(&self) -> f64 {
        self.elapsed_ms
    }

    /// Interpolation alpha of the fixed timestep (0..1).
    pub fn alpha(&self) -> f64 {
        self.alpha
    }

    /// The scene the player is in (the first scene when the id is unknown).
    pub fn current_scene(&self) -> Option<&Scene> {
        let scenes = &self.state.world.scenes;
        scenes.iter().find(|scene| scene.id == self.state.player.scene_id).or_else(|| scenes.first())
    }

    /// True while an engine-owned modal (dialogue, shop, minigame, cutscene) is open.
    pub fn engine_modal_open(&self) -> bool {
        farm_sim::engine::modal_open(&self.state)
    }

    /// What the running cutscene shows (`None` without one): its line, camera, fade and emotes.
    pub fn cutscene_view(&self) -> Option<farm_sim::cutscenes::CutsceneView> {
        farm_sim::cutscenes::view(&self.ctx.content, &self.state)
    }

    /// Events since the last call, in order.
    pub fn drain_events(&mut self) -> Vec<SessionEvent> {
        std::mem::take(&mut self.events)
    }

    /// Live pops with their current age (none under reduced motion).
    pub fn pops(&self) -> Vec<Pop> {
        if self.reduced_motion {
            return Vec::new();
        }
        self.pops
            .iter()
            .map(|(pop, born)| Pop { age: (self.elapsed_ms - born) / POP_LIFETIME_MS, ..pop.clone() })
            .collect()
    }

    /// Run one command from the UI and react to its effects.
    pub fn run_command(&mut self, command: &Command) {
        self.run_step(command, 0);
    }

    /// Run a command as a step at plugin depth `depth` (see [`SessionPlugins::dispatch`]).
    fn run_step(&mut self, command: &Command, depth: u32) {
        if self.recent.len() >= RECENT_COMMANDS {
            self.recent.pop_front();
        }
        let json = serde_json::to_string(command).unwrap_or_default();
        self.recent.push_back(format!("tick {}: {json}", self.state.clock.tick));
        let effects = engine::apply_command(&self.ctx, &mut self.state, command);
        self.after_step(effects, depth);
    }

    /// The fixed point before each tick: queued plugin mutations enter the command log, each
    /// as a step one level deeper than the mutation. Then a plugin rebuilt after an overrun
    /// hears `onLoad` again with the data it has saved, its own `saveData` answers included.
    fn apply_plugin_mutations(&mut self) {
        let Some(plugins) = self.plugins.as_mut() else { return };
        plugins.begin_tick(self.state.clock.tick);
        for (command, depth) in plugins.drain_commands() {
            self.run_step(&command, depth.saturating_add(1));
        }
        if let Some(plugins) = self.plugins.as_mut() {
            plugins.restore_rebuilt(&self.state.plugin_data, GameView { ctx: &self.ctx, state: &self.state });
        }
    }

    /// Applies every queued plugin mutation now, and the mutations those steps set off, until
    /// none is left: the state then holds everything plugins have answered so far. The session
    /// settles by itself after a step that starts a new day; hosts call this before they write
    /// the state somewhere it outlives the session (a save, a kept playtest, a report), because
    /// the queue is not part of the state and a mutation still in it would be lost.
    pub fn settle(&mut self) {
        if self.settling || self.plugins.is_none() {
            return;
        }
        self.settling = true;
        for _ in 0..SETTLE_ROUNDS {
            let drained = self.plugins.as_mut().map(|plugins| plugins.drain_commands()).unwrap_or_default();
            if drained.is_empty() {
                break;
            }
            for (command, depth) in drained {
                self.run_step(&command, depth.saturating_add(1));
            }
        }
        if let Some(plugins) = self.plugins.as_mut() {
            plugins.restore_rebuilt(&self.state.plugin_data, GameView { ctx: &self.ctx, state: &self.state });
        }
        self.settling = false;
    }

    /// Advances the simulation `ticks` ticks without a display frame or input, one tick at a
    /// time with the plugin mutations before each, exactly as [`Self::update`] does (the
    /// headless run and tests).
    pub fn step_ticks(&mut self, ticks: u64) {
        for _ in 0..ticks {
            self.apply_plugin_mutations();
            let effects = engine::advance_tick(&self.ctx, &mut self.state, 1);
            self.after_step(effects, 0);
        }
    }

    /// Keeps every later step's effects for [`Self::take_effects`].
    pub fn record_effects(&mut self) {
        self.recorded.get_or_insert_with(Vec::new);
    }

    /// The effects recorded since the last call, in order.
    pub fn take_effects(&mut self) -> Vec<Effect> {
        self.recorded.as_mut().map(std::mem::take).unwrap_or_default()
    }

    /// Puts the game in a test state (#229) and answers what the game lacks for it.
    pub fn apply_test_state(&mut self, test: &farm_sim::schema::TestState) -> Vec<String> {
        let notes = farm_sim::test_states::apply_test_state(&self.ctx, &mut self.state, test);
        self.after_debug();
        notes
    }

    /// Runs a headless debug shortcut (`farm_sim::test_states::DebugOp`) as a step plugins hear,
    /// and answers what it could not apply.
    pub fn apply_debug_op(&mut self, op: &farm_sim::test_states::DebugOp) -> Vec<String> {
        let (effects, notes) = farm_sim::test_states::apply_debug(&self.ctx, &mut self.state, op);
        self.after_step(effects, 0);
        self.after_debug();
        notes
    }

    /// One display frame: sync the held movement intent, advance the fixed-timestep
    /// simulation one tick at a time (queued plugin mutations apply before each tick), then
    /// turn this frame's one-shot key presses into commands. `host_modal_open` is true while a
    /// host panel (inventory, quests, crafting, a menu) is open: world input pauses. Non-finite
    /// or negative frame times count as zero.
    pub fn update(&mut self, delta_seconds: f64, host_modal_open: bool) -> FrameToggles {
        let delta = if delta_seconds.is_finite() { delta_seconds.max(0.0) } else { 0.0 };
        self.elapsed_ms += delta * 1000.0;
        self.pops.retain(|(_, born)| self.elapsed_ms - born < POP_LIFETIME_MS);

        // Free movement: only CHANGES of the held intent become commands; zero while any
        // modal is open.
        let locked = self.action.as_ref().is_some_and(|playing| playing.locks(self.state.clock.tick));
        let intent = if host_modal_open || locked {
            MoveVector::default()
        } else {
            input::move_intent(&self.input, &self.state, None)
        };
        let mut ticks = self.timestep.advance(delta);
        self.alpha = self.timestep.alpha();
        // With `time.pauseInModals` a menu stops the game clock like a dialogue does (#37).
        if host_modal_open && self.ctx.content.settings.time.pauses_in_modals() {
            ticks = 0;
        }
        if intent != self.last_intent {
            self.last_intent = intent;
            // The intent is −1, 0 or 1 on each axis.
            self.run_command(&Command::SetMoveIntent { dx: intent.dx as i32, dy: intent.dy as i32 });
        }
        // One tick at a time, so plugin mutations answering tick k apply before tick k + 1
        // whether the frame holds one tick or five: the same input reaches the same state at
        // any frame rate. (advance_tick(n) is exactly n × advance_tick(1).)
        for tick in 0..ticks {
            // An action's command at its impact tick (#235), like a command sent before the tick.
            if self.action.is_some() {
                self.advance_action();
            }
            self.apply_plugin_mutations();
            if tick == 0 {
                let (x, y) = (tiles(self.state.player.x), tiles(self.state.player.y));
                self.prev_player = Some((x, y, self.state.player.scene_id.clone()));
                self.prev_camera = Some(self.camera_now().unwrap_or((x, y)));
            }
            let effects = engine::advance_tick(&self.ctx, &mut self.state, 1);
            self.after_step(effects, 0);
        }

        let frame = input::poll_play_frame(&self.input, &self.state, &self.ctx.content, host_modal_open);
        for command in &frame.commands {
            match (command, &self.planting) {
                (Command::Interact, Some((seed, fertilizer))) => self.run_command(&Command::InteractWith {
                    seed_item_id: seed.clone(),
                    fertilizer_item_id: fertilizer.clone(),
                }),
                _ => self.run_acted(command),
            }
        }
        if self.action.is_some() {
            self.advance_action();
        }
        self.update_minigame(delta);
        self.input.end_frame();
        FrameToggles {
            inventory: frame.toggle_inventory,
            quests: frame.toggle_quests,
            crafting: frame.toggle_crafting,
            escape: frame.escape,
        }
    }

    /// What the player holds for planting, `(seed, fertilizer)`. While set, interact presses
    /// become `interactWith` commands: open soil gets the held seed (else the first seed that
    /// grows this season) and the held fertilizer (else none). Unset (the default), they are
    /// plain `interact`, which also uses the first fertilizer held.
    pub fn set_planting(&mut self, planting: Option<(Option<String>, Option<String>)>) {
        self.planting = planting;
    }

    /// Clears held keys and the sent intent (focus loss, opening a menu, leaving play).
    pub fn release_input(&mut self) {
        self.input.clear();
        self.pointer = None;
        if self.last_intent != MoveVector::default() {
            self.last_intent = MoveVector::default();
            self.run_command(&Command::SetMoveIntent { dx: 0, dy: 0 });
        }
    }

    /// The player's position between the last two tick states (tile units), for rendering.
    pub fn interpolated_player(&self) -> (f64, f64) {
        let player = &self.state.player;
        let (px, py) = (tiles(player.x), tiles(player.y));
        match &self.prev_player {
            Some((x, y, scene)) if *scene == player.scene_id => (x + (px - x) * self.alpha, y + (py - y) * self.alpha),
            _ => (px, py),
        }
    }

    /// The running cutscene's camera now (tile units); `None` while the camera follows the player.
    fn camera_now(&self) -> Option<(f64, f64)> {
        farm_sim::cutscenes::camera(&self.state).map(|(x, y)| (tiles(x), tiles(y)))
    }

    /// Where a cutscene's camera looks between the last two tick states (tile units), for
    /// rendering; `None` while the camera follows the player ([`Self::interpolated_player`]).
    /// A pan moves smoothly between ticks, as the player does.
    pub fn interpolated_camera(&self) -> Option<(f64, f64)> {
        let (cx, cy) = self.camera_now()?;
        Some(match self.prev_camera {
            Some((x, y)) => (x + (cx - x) * self.alpha, y + (cy - y) * self.alpha),
            None => (cx, cy),
        })
    }

    /// World size of the current scene in pixels (contiguous tiles, padding on every side).
    pub fn world_size(&self) -> (f64, f64) {
        let (w, h) = self.current_scene().map_or((1.0, 1.0), |scene| (f64::from(scene.width), f64::from(scene.height)));
        (w * TILE_SIZE + PADDING * 2.0, h * TILE_SIZE + PADDING * 2.0)
    }

    /// The camera viewport in world pixels for a host area at `zoom`: never larger than the
    /// world (which is then centered).
    pub fn viewport_for(&self, host_width: f64, host_height: f64, zoom: f64) -> (f64, f64) {
        let (world_w, world_h) = self.world_size();
        (world_w.min((host_width / zoom).max(TILE_SIZE)), world_h.min((host_height / zoom).max(TILE_SIZE)))
    }

    /// The mounted minigame's view (after the host mounted it through [`Self::update`]).
    pub fn minigame_view(&self) -> Option<&MinigameView> {
        self.minigame.as_ref().map(|mounted| &mounted.view)
    }

    /// Forward a press/release/choice to the running minigame. A finished minigame reports its
    /// score through the command log exactly once.
    /// Pack minigames read the game input instead ([`MinigameControls`]), so this does nothing
    /// for them.
    pub fn minigame_input(&mut self, input: MinigameInput) {
        let Some(mounted) = self.minigame.as_mut() else { return };
        if mounted.reported || mounted.view.is_done {
            return;
        }
        let MinigameHost::BuiltIn(game) = &mut mounted.game else { return };
        if let Ok(view) = game.apply(input) {
            mounted.view = view;
        }
        self.report_minigame();
    }

    /// The pointer over a pack minigame's canvas (the game UI reports it each frame it is there):
    /// the minigame's next frame gets it as `input.pointer`, then it is gone until reported
    /// again. Reports before one frame merge (the last position, every press and release).
    /// Nothing happens without a running pack minigame.
    pub fn minigame_pointer(&mut self, pointer: CanvasPointer) {
        let running = self.minigame.as_ref().is_some_and(|mounted| {
            !mounted.reported && !mounted.view.is_done && matches!(mounted.game, MinigameHost::Pack { .. })
        });
        if running {
            self.pointer = Some(self.pointer.map_or(pointer, |earlier| earlier.then(pointer)));
        }
    }

    /// Creator debug tooling: bypasses the command pipeline on purpose. Never used by gameplay.
    pub fn debug(&mut self, action: &DebugAction) {
        match action {
            DebugAction::AddMoney { amount } if amount.is_finite() => {
                // Money is whole gold.
                self.state.player.money = self.state.player.money.saturating_add(amount.round() as i64);
            }
            DebugAction::FullEnergy => self.state.player.energy = self.state.player.max_energy,
            DebugAction::AddMinutes { minutes } if minutes.is_finite() => {
                // Stays inside the day window: the clock stops at the day's end, where the next
                // tick ends the day the way it does in play (it never jumps past it).
                let minute = i64::from(units::MINUTE);
                let (start, end) = farm_sim::game_time::clock_window(&self.ctx);
                let (start, end) = (i64::from(start) * minute, i64::from(end) * minute);
                let micro = i64::from(self.state.clock.time_minutes)
                    .saturating_add((minutes * f64::from(units::MINUTE)).round() as i64);
                let micro = micro.min(end).max(start.min(end)).max(0);
                self.state.clock.time_minutes = u32::try_from(micro).unwrap_or(u32::MAX);
            }
            DebugAction::SetSeason { season } => {
                self.state.clock.season.clone_from(season);
                farm_sim::game_time::reconcile_clock(&self.ctx.content.settings.calendar, &mut self.state.clock);
            }
            DebugAction::GiveFirst { item_type } => {
                let Some(item) = self.ctx.content.items.iter().find(|item| &item.r#type == item_type) else {
                    return;
                };
                // The same add as every item source in play: stack caps and the slot limit hold.
                let player = &self.state.player;
                let added = inventory::add_item(&player.inventory, item, 5, player.max_inventory_size, None);
                if added.added_quantity > 0 {
                    self.state.player.inventory = added.inventory;
                }
                if !added.added {
                    let message = Message::from(&messages::INVENTORY_FULL);
                    self.events.push(SessionEvent::Toast {
                        text: message.english(),
                        kind: ToastKind::Error,
                        message: Some(message),
                    });
                }
            }
            DebugAction::Teleport { scene_id } => {
                let Some(scene) = self.state.world.scenes.iter().find(|scene| &scene.id == scene_id) else {
                    return;
                };
                // Free movement: land on the center tile's center.
                let (x, y) =
                    (units::tile_center(scene.width.div_euclid(2)), units::tile_center(scene.height.div_euclid(2)));
                // The same move to another scene as a door's: music an event chose ends.
                world_movement::put_player(&mut self.state, scene_id, x, y);
            }
            DebugAction::SetFlag { flag } => {
                let flag = flag.trim();
                if !flag.is_empty() {
                    self.state.flags.insert(flag.to_owned(), Value::Bool(true));
                }
            }
            DebugAction::Trace { on } => self.set_tracing(*on),
            DebugAction::ClearTrace => self.ctx.clear_trace(),
            DebugAction::SkipDay => {
                game_time::perform_sleep(&self.ctx, &mut self.state, game_time::SleepOptions { collapsed: false });
                self.dispatch_hooks(&[], 0);
                // A morning like any other: what plugins answer to it is in the state at once.
                self.settle();
            }
            DebugAction::ApplyTestState { state } => {
                // What the game lacks is skipped; the creator reads why (Problems lists it too).
                for note in farm_sim::test_states::apply_test_state(&self.ctx, &mut self.state, state) {
                    self.events.push(SessionEvent::Toast { text: note, kind: ToastKind::Error, message: None });
                }
            }
            DebugAction::StageCutscene { cutscene_id, choices, step } => {
                for note in crate::rehearsal::stage(self, cutscene_id, choices, *step) {
                    self.events.push(SessionEvent::Toast { text: note, kind: ToastKind::Error, message: None });
                }
            }
            DebugAction::AddMoney { .. } | DebugAction::AddMinutes { .. } | DebugAction::OpenScreen { .. } => {}
        }
        self.after_debug();
    }

    /// The state changed under the session (debug tooling): nothing interpolates across it.
    fn after_debug(&mut self) {
        self.prev_player = None;
        self.prev_camera = None;
        self.sync_minigame();
    }

    /// Replace the state as it is (creator tools, loading a save). Minigame mounts, held input
    /// and interpolation reset.
    pub fn replace_state(&mut self, state: GameState) {
        self.state = state;
        self.prev_player = None;
        self.prev_camera = None;
        self.minigame = None;
        self.timestep.reset();
        self.input.clear();
        self.pointer = None;
        let intent = &self.state.player.move_intent;
        if intent.dx != 0 || intent.dy != 0 {
            // A save written mid-walk carries a held intent; the keys aren't held any more.
            self.last_intent = MoveVector::new(f64::from(intent.dx), f64::from(intent.dy));
            self.release_input();
        } else {
            self.last_intent = MoveVector::default();
        }
    }

    fn after_step(&mut self, effects: Vec<Effect>, depth: u32) {
        self.dispatch_hooks(&effects, depth);
        if let Some(recorded) = self.recorded.as_mut() {
            recorded.extend(effects.iter().cloned());
        }
        let day_started = effects.iter().any(|effect| matches!(effect, Effect::DayStarted { .. }));
        for effect in &effects {
            if let Some(cue) = farm_runtime::audio::sfx_for_effect(effect) {
                self.events.push(SessionEvent::Sound { cue: cue.to_owned() });
            }
            match effect {
                Effect::CropHarvested { quantity, .. } => {
                    self.add_pop(format!("+{quantity}"), None, "#8fd06c");
                }
                Effect::QuestCompleted { quest_id } => {
                    self.add_pop("Quest \u{2713}".to_owned(), Some("pop.questDone"), "#ffd94a");
                    self.events.push(SessionEvent::QuestCompleted { quest_id: quest_id.clone() });
                }
                Effect::Message { level, text, localized } => {
                    let kind = match level.as_str() {
                        message_levels::SUCCESS => ToastKind::Success,
                        message_levels::ERROR => ToastKind::Error,
                        _ => ToastKind::Info,
                    };
                    self.events.push(SessionEvent::Toast { text: text.clone(), kind, message: localized.0.clone() });
                }
                Effect::SceneChanged { scene_id, .. } => {
                    // Teleports/transitions never interpolate across scenes.
                    self.prev_player = None;
                    self.prev_camera = None;
                    self.events.push(SessionEvent::SceneChanged { scene_id: scene_id.clone() });
                }
                Effect::DayStarted { day, season, year } => {
                    self.events.push(SessionEvent::DayStarted { day: *day, season: season.clone(), year: *year });
                }
                Effect::PlayerHurt { amount } => {
                    self.add_pop(format!("-{amount}"), None, "#ff6b5a");
                }
                Effect::AchievementUnlocked { achievement_id } => {
                    self.events.push(SessionEvent::AchievementUnlocked { achievement_id: achievement_id.clone() });
                }
                Effect::PlayerMoved { .. } | Effect::Sound { .. } => {}
            }
        }
        self.sync_minigame();
        // The morning's answers (a script's daily reward) enter the state with the morning, so
        // the autosave the host writes on `DayStarted` holds them.
        if day_started {
            self.settle();
        }
    }

    /// Engine hooks of the step, then one `onEffect` per effect (the order plugins see on the
    /// web and in the C# bridge).
    fn dispatch_hooks(&mut self, effects: &[Effect], depth: u32) {
        let mut events = self.ctx.drain_hook_events();
        let Some(plugins) = self.plugins.as_mut() else { return };
        events.extend(
            effects.iter().map(|e| HookEvent::Effect(EffectHookPayload { effect_type: e.type_name().to_owned() })),
        );
        if !events.is_empty() {
            plugins.dispatch(&events, depth, GameView { ctx: &self.ctx, state: &self.state });
        }
    }

    fn add_pop(&mut self, text: String, key: Option<&'static str>, color: &str) {
        if self.reduced_motion {
            return;
        }
        let (x, y) = (tiles(self.state.player.x), tiles(self.state.player.y));
        let pop = Pop { x, y, text, key, color: color.to_owned(), age: 0.0 };
        self.pops.push((pop, self.elapsed_ms));
    }

    /// Mount a minigame when the engine opened one; drop a mount the engine closed.
    fn sync_minigame(&mut self) {
        match self.state.minigame.clone() {
            None => self.minigame = None,
            Some(active) => {
                if self.minigame.as_ref().is_some_and(|mounted| mounted.active == active) {
                    return;
                }
                let random = self.next_cosmetic();
                let definition = self.ctx.content.minigames.iter().find(|def| def.id == active.minigame_id);
                if let Some(def) = definition {
                    // A pack-defined kind runs in its plugin's sandbox.
                    let seed = (random * f64::from(u32::MAX)) as u32;
                    let config = serde_json::to_value(&def.config).unwrap_or(Value::Null);
                    let started =
                        self.plugins.as_mut().and_then(|plugins| plugins.start_minigame(&def.kind, &config, seed));
                    match started {
                        Some(Ok(game)) => {
                            let view = pack_view(&def.kind, Some(game.canvas().clone()), None);
                            let game = MinigameHost::Pack { game: Box::new(game), action: self.action_held() };
                            self.minigame = Some(MountedMinigame { active, game, view, reported: false });
                            return;
                        }
                        Some(Err(error)) => {
                            let view = pack_view(&def.kind, None, Some(0.0));
                            let game = MinigameHost::Failed;
                            self.minigame = Some(MountedMinigame { active, game, view, reported: false });
                            self.report_plugin_error(error);
                            return;
                        }
                        None => {}
                    }
                }
                match HostedMinigame::mount(definition, random) {
                    Ok(game) => {
                        let view = game.view();
                        let game = MinigameHost::BuiltIn(game);
                        self.minigame = Some(MountedMinigame { active, game, view, reported: false });
                    }
                    Err(_) => self.minigame = None,
                }
            }
        }
    }

    /// Interact (E, Space, Enter, gamepad A after rebinding) is held.
    fn action_held(&self) -> bool {
        input::bindings::INTERACT_KEYS.iter().any(|key| self.input.pressed(key))
    }

    /// This frame's game input as a pack minigame reads it; `was_held` is whether interact was
    /// held in the previous frame, `pointer` what the UI reported over its canvas.
    fn minigame_controls(&self, was_held: bool, pointer: Option<CanvasPointer>) -> MinigameControls {
        let keys = |names: [&str; 2]| names.iter().any(|key| self.input.pressed(key));
        let action = self.action_held();
        // A tap that went down and up within one frame still counts as a press and a release.
        let tapped = input::bindings::INTERACT_KEYS.iter().any(|key| self.input.just_pressed(key));
        MinigameControls {
            up: keys(["arrowup", "w"]),
            down: keys(["arrowdown", "s"]),
            left: keys(["arrowleft", "a"]),
            right: keys(["arrowright", "d"]),
            action,
            action_pressed: tapped || (action && !was_held),
            action_released: (was_held || tapped) && !action,
            pointer,
        }
    }

    fn report_plugin_error(&mut self, error: PluginError) {
        let text = describe_plugin_error(&error);
        if let Some(plugins) = self.plugins.as_mut() {
            plugins.report_error(error);
        }
        self.events.push(SessionEvent::PluginError { text });
    }

    fn update_minigame(&mut self, delta: f64) {
        let pointer = self.pointer.take();
        let controls = match self.minigame.as_ref().map(|mounted| &mounted.game) {
            Some(MinigameHost::Pack { action, .. }) => self.minigame_controls(*action, pointer),
            _ => MinigameControls::default(),
        };
        let mut failure = None;
        let mut sounds = Vec::new();
        if let Some(mounted) = self.minigame.as_mut() {
            if !mounted.reported && !mounted.view.is_done {
                match &mut mounted.game {
                    MinigameHost::BuiltIn(game) => {
                        if let Ok(view) = game.apply(MinigameInput::Update { seconds: delta }) {
                            mounted.view = view;
                        }
                    }
                    MinigameHost::Pack { game, action } => {
                        *action = controls.action;
                        match game.frame(&controls, delta) {
                            Ok(frame) => {
                                let score = match frame {
                                    MinigameFrame::Running => None,
                                    MinigameFrame::Finished { score } => Some(score),
                                };
                                mounted.view = pack_view(game.kind(), Some(game.canvas().clone()), score);
                                sounds.extend_from_slice(game.sounds());
                            }
                            Err(error) => {
                                // Ends as failed; the last frame stays up until the engine closes it.
                                mounted.view.score = Some(0.0);
                                mounted.view.is_done = true;
                                mounted.game = MinigameHost::Failed;
                                failure = Some(error);
                            }
                        }
                    }
                    MinigameHost::Failed => {}
                }
            }
        }
        // Played exactly like a `playSound` outcome's sound.
        self.events.extend(sounds.into_iter().map(|cue| SessionEvent::Sound { cue }));
        if let Some(error) = failure {
            self.report_plugin_error(error);
        }
        self.report_minigame();
    }

    fn report_minigame(&mut self) {
        let score = match self.minigame.as_mut() {
            Some(mounted) if !mounted.reported => match mounted.view.score {
                Some(score) => {
                    mounted.reported = true;
                    score
                }
                None => return,
            },
            _ => return,
        };
        // The host scores 0–1 as a double; the command carries it on the probability grid.
        self.run_command(&Command::ResolveMinigame { score: units::chance(score) });
    }

    /// Uniform [0, 1) from a xorshift64* stream (cosmetic only).
    fn next_cosmetic(&mut self) -> f64 {
        let mut x = self.cosmetic;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.cosmetic = x;
        (x.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 11) as f64 / (1u64 << 53) as f64
    }
}
