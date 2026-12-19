//! Player settings: language, display, audio, controls and accessibility. They are plain data
//! with serde (the desktop player stores them as TOML in the config folder, apart from the
//! saves); every field has a default, so older or partial files load.
//!
//! Controls are data too. [`Bindings`] maps each [`BindAction`] to keyboard keys (rebindable in
//! the settings screen) and gamepad buttons to actions. The game engine only knows the default
//! keys (farm-runtime's bindings), so the player translates a pressed key into the action's
//! *canonical* key ([`BindAction::canonical_key`]) before the engine sees it.

use crate::i18n::Lang;
use crate::input::GamepadButton;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Everything the settings screen edits.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Settings {
    /// The interface language's code (`en`, `es`); empty follows the system, then the game
    /// ([`Lang::resolve`]).
    pub language: String,
    pub display: DisplaySettings,
    pub audio: AudioSettings,
    pub controls: Bindings,
    pub accessibility: AccessibilitySettings,
}

impl Settings {
    /// Repairs numbers a hand-edited settings file can hold that the game cannot use: `nan` and
    /// `inf` (TOML allows both) become the defaults, volumes stay in 0–1 and the text size in
    /// 0.5–3. A NaN volume or scale would silence the game or blank the interface.
    pub fn repair_numbers(&mut self) {
        fn finite_or(value: &mut f32, default: f32, range: std::ops::RangeInclusive<f32>) {
            *value = if value.is_finite() { value.clamp(*range.start(), *range.end()) } else { default };
        }
        let defaults = Self::default();
        finite_or(&mut self.display.ui_scale, defaults.display.ui_scale, 0.5..=2.0);
        finite_or(&mut self.audio.master, defaults.audio.master, 0.0..=1.0);
        finite_or(&mut self.audio.music, defaults.audio.music, 0.0..=1.0);
        finite_or(&mut self.audio.effects, defaults.audio.effects, 0.0..=1.0);
        finite_or(&mut self.accessibility.text_size, defaults.accessibility.text_size, 0.5..=3.0);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct DisplaySettings {
    /// Borderless fullscreen instead of a window.
    pub fullscreen: bool,
    /// Scale the pixel art by whole numbers only (crisp pixels, possible borders).
    pub integer_scaling: bool,
    /// Size of the interface (1 = 100 %).
    pub ui_scale: f32,
    /// Which renderer the desktop game draws with (no settings screen row: it is for the
    /// settings file, next to the `--renderer` flag).
    pub renderer: RendererChoice,
    /// Open the pause menu when the game's window (or browser tab) loses focus.
    pub pause_in_background: bool,
}

impl Default for DisplaySettings {
    fn default() -> Self {
        Self {
            fullscreen: false,
            integer_scaling: true,
            ui_scale: 1.0,
            renderer: RendererChoice::Auto,
            pause_in_background: true,
        }
    }
}

/// The desktop game's renderer. Other hosts (the editor, the web) always draw on the CPU.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", from = "String", into = "String")]
pub enum RendererChoice {
    /// The GPU when a hardware adapter works, else the CPU.
    #[default]
    Auto,
    /// The CPU rasterizer.
    Cpu,
    /// The GPU, software adapters included; the CPU when none works.
    Gpu,
}

impl RendererChoice {
    /// `auto`, `cpu` or `gpu` (any case); `None` for anything else.
    pub fn parse(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "auto" => Some(Self::Auto),
            "cpu" => Some(Self::Cpu),
            "gpu" => Some(Self::Gpu),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Cpu => "cpu",
            Self::Gpu => "gpu",
        }
    }
}

/// An unknown value in a settings file means `auto` (the rest of the file still loads).
impl From<String> for RendererChoice {
    fn from(text: String) -> Self {
        Self::parse(&text).unwrap_or_default()
    }
}

impl From<RendererChoice> for String {
    fn from(choice: RendererChoice) -> Self {
        choice.name().to_owned()
    }
}

/// Volumes in 0..=1 (defaults from farm-runtime's audio model).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct AudioSettings {
    pub master: f32,
    pub music: f32,
    pub effects: f32,
    pub muted: bool,
}

impl Default for AudioSettings {
    fn default() -> Self {
        let defaults = farm_runtime::audio::DEFAULT_SETTINGS;
        Self {
            master: defaults.master as f32,
            music: defaults.music as f32,
            effects: defaults.sfx as f32,
            muted: defaults.muted,
        }
    }
}

impl AudioSettings {
    /// The gain of sound effects (0 when muted).
    pub fn effects_gain(&self) -> f32 {
        if self.muted {
            0.0
        } else {
            (self.master.clamp(0.0, 1.0) * self.effects.clamp(0.0, 1.0)).clamp(0.0, 1.0)
        }
    }

    /// The gain of music and ambience (0 when muted).
    pub fn music_gain(&self) -> f32 {
        if self.muted {
            0.0
        } else {
            (self.master.clamp(0.0, 1.0) * self.music.clamp(0.0, 1.0)).clamp(0.0, 1.0)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct AccessibilitySettings {
    /// Multiplies every font size (1 = default).
    pub text_size: f32,
    /// No floating pops, fades or screen flashes.
    pub reduced_motion: bool,
    /// Draw the interface in Atkinson Hyperlegible instead of Inter.
    pub readable_font: bool,
}

impl Default for AccessibilitySettings {
    fn default() -> Self {
        Self { text_size: 1.0, reduced_motion: false, readable_font: false }
    }
}

/// Text sizes offered by the settings screen (names are [`crate::i18n`] keys).
pub const TEXT_SIZES: [(&str, f32); 4] = [
    ("settings.textSmall", 0.9),
    ("settings.textDefault", 1.0),
    ("settings.textLarge", 1.2),
    ("settings.textLargest", 1.4),
];
/// Interface scales offered by the settings screen.
pub const UI_SCALES: [(&str, f32); 6] =
    [("75%", 0.75), ("90%", 0.9), ("100%", 1.0), ("110%", 1.1), ("125%", 1.25), ("150%", 1.5)];

/// The option index closest to `value`.
pub fn nearest_option(options: &[(&str, f32)], value: f32) -> usize {
    options
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| (a.1 - value).abs().total_cmp(&(b.1 - value).abs()))
        .map_or(0, |(index, _)| index)
}

/// A rebindable game action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum BindAction {
    MoveUp,
    MoveDown,
    MoveLeft,
    MoveRight,
    Interact,
    Water,
    Till,
    Axe,
    Pickaxe,
    Scythe,
    Sleep,
    Inventory,
    Quests,
    Craft,
    /// The goals panel (M6): collections, bundles, achievements, the shipping log.
    Goals,
    /// The mailbox (M6).
    Mail,
    Menu,
}

impl BindAction {
    pub const ALL: [BindAction; 17] = [
        BindAction::MoveUp,
        BindAction::MoveDown,
        BindAction::MoveLeft,
        BindAction::MoveRight,
        BindAction::Interact,
        BindAction::Water,
        BindAction::Till,
        BindAction::Axe,
        BindAction::Pickaxe,
        BindAction::Scythe,
        BindAction::Sleep,
        BindAction::Inventory,
        BindAction::Quests,
        BindAction::Craft,
        BindAction::Goals,
        BindAction::Mail,
        BindAction::Menu,
    ];

    /// The action of the name a game's `UiControls` uses (`moveUp`, `interact`: F#
    /// `UiControlActions`).
    pub fn from_name(name: &str) -> Option<BindAction> {
        Some(match name {
            "moveUp" => BindAction::MoveUp,
            "moveDown" => BindAction::MoveDown,
            "moveLeft" => BindAction::MoveLeft,
            "moveRight" => BindAction::MoveRight,
            "interact" => BindAction::Interact,
            "water" => BindAction::Water,
            "till" => BindAction::Till,
            "axe" => BindAction::Axe,
            "pickaxe" => BindAction::Pickaxe,
            "scythe" => BindAction::Scythe,
            "sleep" => BindAction::Sleep,
            "inventory" => BindAction::Inventory,
            "quests" => BindAction::Quests,
            "craft" => BindAction::Craft,
            "goals" => BindAction::Goals,
            "mail" => BindAction::Mail,
            "menu" => BindAction::Menu,
            _ => return None,
        })
    }

    /// Actions the player itself answers (its own panels), which the engine never hears of:
    /// their keys reach the game as they are, so a creator's hotkey on the same key still works.
    pub fn host_only(self) -> bool {
        matches!(self, BindAction::Goals | BindAction::Mail)
    }

    /// The key the engine's bindings (farm-runtime `input::bindings`) know this action by; for a
    /// [`BindAction::host_only`] action, its default key (the engine never gets it).
    pub fn canonical_key(self) -> &'static str {
        match self {
            BindAction::MoveUp => "w",
            BindAction::MoveDown => "s",
            BindAction::MoveLeft => "a",
            BindAction::MoveRight => "d",
            BindAction::Interact => "e",
            BindAction::Water => "q",
            BindAction::Till => "t",
            BindAction::Axe => "r",
            BindAction::Pickaxe => "f",
            BindAction::Scythe => "c",
            BindAction::Sleep => "z",
            BindAction::Inventory => "i",
            BindAction::Quests => "j",
            BindAction::Craft => "x",
            BindAction::Goals => "g",
            BindAction::Mail => "m",
            BindAction::Menu => "escape",
        }
    }

    /// The action's name in the settings screen.
    pub fn label(self, lang: Lang) -> &'static str {
        lang.tr(match self {
            BindAction::MoveUp => "bind.moveUp",
            BindAction::MoveDown => "bind.moveDown",
            BindAction::MoveLeft => "bind.moveLeft",
            BindAction::MoveRight => "bind.moveRight",
            BindAction::Interact => "bind.interact",
            BindAction::Water => "bind.water",
            BindAction::Till => "bind.till",
            BindAction::Axe => "bind.axe",
            BindAction::Pickaxe => "bind.pickaxe",
            BindAction::Scythe => "bind.scythe",
            BindAction::Sleep => "bind.sleep",
            BindAction::Inventory => "bind.inventory",
            BindAction::Quests => "bind.quests",
            BindAction::Craft => "bind.craft",
            BindAction::Goals => "bind.goals",
            BindAction::Mail => "bind.mail",
            BindAction::Menu => "bind.menu",
        })
    }

    /// Short label for the controls hint row.
    pub fn hint(self, lang: Lang) -> &'static str {
        lang.tr(match self {
            BindAction::MoveUp | BindAction::MoveDown | BindAction::MoveLeft | BindAction::MoveRight => "hint.move",
            BindAction::Interact => "hint.interact",
            BindAction::Water => "hint.water",
            BindAction::Till => "hint.till",
            BindAction::Axe => "hint.axe",
            BindAction::Pickaxe => "hint.pickaxe",
            BindAction::Scythe => "hint.scythe",
            BindAction::Sleep => "hint.sleep",
            BindAction::Inventory => "hint.inventory",
            BindAction::Quests => "hint.quests",
            BindAction::Craft => "hint.craft",
            BindAction::Goals => "hint.goals",
            BindAction::Mail => "hint.mail",
            BindAction::Menu => "hint.menu",
        })
    }

    fn default_keys(self) -> &'static [&'static str] {
        match self {
            BindAction::MoveUp => &["w", "arrowup"],
            BindAction::MoveDown => &["s", "arrowdown"],
            BindAction::MoveLeft => &["a", "arrowleft"],
            BindAction::MoveRight => &["d", "arrowright"],
            BindAction::Interact => &["e", " ", "enter"],
            BindAction::Menu => &["escape"],
            BindAction::Water => &["q"],
            BindAction::Till => &["t"],
            BindAction::Axe => &["r"],
            BindAction::Pickaxe => &["f"],
            BindAction::Scythe => &["c"],
            BindAction::Sleep => &["z"],
            BindAction::Inventory => &["i"],
            BindAction::Quests => &["j"],
            BindAction::Craft => &["x"],
            BindAction::Goals => &["g"],
            BindAction::Mail => &["m"],
        }
    }

    fn default_button(self) -> Option<GamepadButton> {
        Some(match self {
            // Every button is taken: a pad reaches these through the settings or the toolbar.
            BindAction::Goals | BindAction::Mail => return None,
            BindAction::Interact => GamepadButton::South,
            BindAction::Menu => GamepadButton::Start,
            BindAction::Water => GamepadButton::West,
            BindAction::Till => GamepadButton::North,
            BindAction::Axe => GamepadButton::LeftShoulder,
            BindAction::Pickaxe => GamepadButton::RightShoulder,
            BindAction::Scythe => GamepadButton::LeftTrigger,
            BindAction::Craft => GamepadButton::RightTrigger,
            BindAction::Inventory => GamepadButton::Select,
            BindAction::Quests => GamepadButton::RightStick,
            BindAction::Sleep => GamepadButton::LeftStick,
            BindAction::MoveUp => GamepadButton::DpadUp,
            BindAction::MoveDown => GamepadButton::DpadDown,
            BindAction::MoveLeft => GamepadButton::DpadLeft,
            BindAction::MoveRight => GamepadButton::DpadRight,
        })
    }
}

/// What the player does with a pressed key before the engine sees it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyRoute {
    /// A bound action: the engine gets the action's canonical key.
    Action(BindAction),
    /// A default game key that was rebound elsewhere: swallowed so it no longer acts.
    Drop,
    /// Anything else (digits, creator hotkeys): passed through unchanged.
    Pass,
}

/// Keyboard and gamepad bindings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "kebab-case")]
pub struct Bindings {
    /// Keys per action (farm-runtime key names); the first is the one shown in prompts.
    pub keyboard: BTreeMap<BindAction, Vec<String>>,
    /// The action of each gamepad button. The B button always closes and goes back.
    pub gamepad: BTreeMap<GamepadButton, BindAction>,
}

impl Default for Bindings {
    fn default() -> Self {
        Self {
            keyboard: BindAction::ALL
                .iter()
                .map(|action| (*action, action.default_keys().iter().map(|key| (*key).to_owned()).collect()))
                .collect(),
            gamepad: BindAction::ALL
                .iter()
                .filter_map(|action| action.default_button().map(|button| (button, *action)))
                .collect(),
        }
    }
}

/// The gamepad button of a name in a game's interface (`south`, `leftShoulder`: F#
/// `UiGamepadButtons`).
pub fn gamepad_button(name: &str) -> Option<GamepadButton> {
    serde_json::from_value(serde_json::Value::String(name.to_owned())).ok()
}

impl Bindings {
    /// The bindings a game starts with: the built-in ones with the game's `UiControls` over
    /// them. A key or button the game gives to a screen or to an input of its own is taken
    /// from the built-in action that had it, so it does one thing.
    pub fn for_game(interface: Option<&farm_sim::schema::UiInterface>) -> Self {
        let mut bindings = Self::default();
        let Some(interface) = interface else { return bindings };
        let take_key = |bindings: &mut Self, key: &str| {
            for keys in bindings.keyboard.values_mut() {
                keys.retain(|bound| bound != key);
            }
        };
        if let Some(controls) = &interface.controls {
            for (name, keys) in &controls.keyboard {
                let Some(action) = BindAction::from_name(name) else { continue };
                let keys: Vec<String> =
                    keys.iter().map(|key| key.to_lowercase()).filter(|key| !key.is_empty()).collect();
                for key in &keys {
                    take_key(&mut bindings, key);
                }
                bindings.keyboard.insert(action, keys);
            }
            for (button, name) in &controls.gamepad {
                let Some(button) = gamepad_button(button) else { continue };
                match BindAction::from_name(name) {
                    Some(action) => {
                        bindings.gamepad.insert(button, action);
                    }
                    // An empty or unknown action leaves the button free.
                    None => {
                        bindings.gamepad.remove(&button);
                    }
                }
            }
        }
        let inputs = interface.controls.iter().flat_map(|controls| &controls.inputs);
        let keys = inputs
            .clone()
            .flat_map(|input| input.keys.iter())
            .chain(interface.screens.iter().filter_map(|screen| screen.hotkey.as_ref()));
        for key in keys {
            take_key(&mut bindings, &key.to_lowercase());
        }
        let buttons = inputs
            .filter_map(|input| input.button.as_ref())
            .chain(interface.screens.iter().filter_map(|screen| screen.button.as_ref()));
        for button in buttons.filter_map(|name| gamepad_button(name)) {
            bindings.gamepad.remove(&button);
        }
        bindings
    }

    /// Gives every action missing from `self.keyboard` its keys in `defaults`, minus keys
    /// another action already has. A settings file written before an action existed lists
    /// only the actions of its time, and `serde(default)` replaces the whole map, so without
    /// this a newer action (Goals and Mail came in 0.8.0) would have no key. An action that is
    /// present with no keys stays unbound: the player unbound it.
    pub fn fill_missing(&mut self, defaults: &Self) {
        for action in BindAction::ALL {
            if self.keyboard.contains_key(&action) {
                continue;
            }
            let keys: Vec<String> =
                defaults.keys(action).iter().filter(|key| self.action_for_key(key).is_none()).cloned().collect();
            self.keyboard.insert(action, keys);
        }
    }

    /// The keys bound to `action` (none when the player unbound them all).
    pub fn keys(&self, action: BindAction) -> &[String] {
        self.keyboard.get(&action).map_or(&[], Vec::as_slice)
    }

    /// The action a key triggers.
    pub fn action_for_key(&self, key: &str) -> Option<BindAction> {
        self.keyboard.iter().find(|(_, keys)| keys.iter().any(|bound| bound == key)).map(|(action, _)| *action)
    }

    /// What happens to a pressed key (see [`KeyRoute`]).
    pub fn route(&self, key: &str) -> KeyRoute {
        if let Some(action) = self.action_for_key(key) {
            return KeyRoute::Action(action);
        }
        if farm_runtime::input::bindings::RESERVED_ACTION_KEYS.contains(&key) {
            KeyRoute::Drop
        } else {
            KeyRoute::Pass
        }
    }

    /// Binds `key` as the primary key of `action`, taking it away from any other action.
    pub fn rebind(&mut self, action: BindAction, key: &str) {
        for keys in self.keyboard.values_mut() {
            keys.retain(|bound| bound != key);
        }
        let keys = self.keyboard.entry(action).or_default();
        if keys.is_empty() {
            keys.push(key.to_owned());
        } else {
            keys[0] = key.to_owned();
        }
    }

    /// The action of a gamepad button.
    pub fn gamepad_action(&self, button: GamepadButton) -> Option<BindAction> {
        self.gamepad.get(&button).copied()
    }

    /// The first gamepad button bound to `action`.
    pub fn button_for(&self, action: BindAction) -> Option<GamepadButton> {
        self.gamepad.iter().find(|(_, bound)| **bound == action).map(|(button, _)| *button)
    }

    /// The prompt for an action: its first key.
    pub fn key_label(&self, action: BindAction) -> String {
        self.key_label_in(action, Lang::En)
    }

    /// [`Bindings::key_label`] with keycap names in `lang`.
    pub fn key_label_in(&self, action: BindAction, lang: Lang) -> String {
        self.keys(action).first().map_or_else(|| "—".to_owned(), |key| key_label_in(key, lang))
    }
}

/// How a key name is shown on a keycap.
pub fn key_label(key: &str) -> String {
    key_label_in(key, Lang::En)
}

/// [`key_label`] with the names of named keys in `lang` (`Espacio`, `Intro`).
pub fn key_label_in(key: &str, lang: Lang) -> String {
    let named = match key {
        " " => "key.space",
        "enter" => "key.enter",
        "backspace" => "key.backspace",
        "delete" => "key.delete",
        "shift" => "key.shift",
        "pageup" => "key.pageUp",
        "pagedown" => "key.pageDown",
        "home" => "key.home",
        "end" => "key.end",
        "arrowup" => return "\u{2191}".to_owned(),
        "arrowdown" => return "\u{2193}".to_owned(),
        "arrowleft" => return "\u{2190}".to_owned(),
        "arrowright" => return "\u{2192}".to_owned(),
        "escape" => return "Esc".to_owned(),
        "tab" => return "Tab".to_owned(),
        "control" => return "Ctrl".to_owned(),
        "alt" => return "Alt".to_owned(),
        "meta" => return "Meta".to_owned(),
        other => return other.to_uppercase(),
    };
    lang.tr(named).to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_bindings_match_the_engine_keys() {
        let bindings = Bindings::default();
        for action in BindAction::ALL {
            assert_eq!(bindings.keys(action)[0], action.canonical_key(), "{action:?}");
            assert_eq!(bindings.route(action.canonical_key()), KeyRoute::Action(action));
        }
        assert_eq!(bindings.route("arrowup"), KeyRoute::Action(BindAction::MoveUp));
        assert_eq!(bindings.route("1"), KeyRoute::Pass);
        assert_eq!(bindings.gamepad_action(GamepadButton::South), Some(BindAction::Interact));
        assert_eq!(bindings.button_for(BindAction::Menu), Some(GamepadButton::Start));
    }

    #[test]
    fn rebinding_moves_a_key_and_frees_the_old_one() {
        let mut bindings = Bindings::default();
        bindings.rebind(BindAction::Water, "e");
        assert_eq!(bindings.route("e"), KeyRoute::Action(BindAction::Water));
        assert_eq!(bindings.keys(BindAction::Interact), [" ", "enter"]);
        // The old water key is a default game key now bound to nothing: swallowed.
        assert_eq!(bindings.route("q"), KeyRoute::Drop);
        bindings.rebind(BindAction::Inventory, "tab");
        assert_eq!(bindings.route("tab"), KeyRoute::Action(BindAction::Inventory));
        assert_eq!(bindings.route("i"), KeyRoute::Drop);
        assert_eq!(bindings.key_label(BindAction::Inventory), "Tab");
        assert_eq!(bindings.key_label(BindAction::Water), "E");
    }

    #[test]
    fn labels_and_named_keys_follow_the_language() {
        let bindings = Bindings::default();
        assert_eq!(BindAction::Water.label(Lang::En), "Watering can");
        assert_eq!(BindAction::Water.label(Lang::Es), "Regadera");
        assert_eq!(BindAction::MoveLeft.hint(Lang::Es), "Moverse");
        assert_eq!(key_label(" "), "Space");
        assert_eq!(key_label_in(" ", Lang::Es), "Espacio");
        assert_eq!(key_label_in("enter", Lang::Es), "Intro");
        assert_eq!(key_label_in("q", Lang::Es), "Q");
        assert_eq!(key_label_in("arrowup", Lang::Es), "\u{2191}");
        assert_eq!(bindings.key_label_in(BindAction::Interact, Lang::Es), "E");
        for action in BindAction::ALL {
            for lang in Lang::ALL {
                assert!(!action.label(lang).contains('.'), "{action:?} has no {lang:?} label");
                assert!(!action.hint(lang).contains('.'), "{action:?} has no {lang:?} hint");
            }
        }
        for (key, _) in TEXT_SIZES {
            assert_ne!(Lang::Es.tr(key), key);
        }
    }

    #[test]
    fn language_and_readable_font_default_off_and_round_trip() {
        let settings = Settings::default();
        assert_eq!(settings.language, "");
        assert!(!settings.accessibility.readable_font);
        let old: Settings = serde_json::from_str(r#"{"accessibility":{"text-size":1.2}}"#).unwrap();
        assert_eq!(old.language, "");
        assert!(!old.accessibility.readable_font);
        let chosen = Settings {
            language: "es".to_owned(),
            accessibility: AccessibilitySettings { readable_font: true, ..AccessibilitySettings::default() },
            ..Settings::default()
        };
        let json = serde_json::to_string(&chosen).unwrap();
        assert!(json.contains(r#""language":"es""#) && json.contains(r#""readable-font":true"#), "{json}");
        assert_eq!(serde_json::from_str::<Settings>(&json).unwrap(), chosen);
    }

    #[test]
    fn settings_survive_json_with_missing_fields() {
        let settings: Settings = serde_json::from_str(r#"{"audio":{"master":0.5},"display":{}}"#).unwrap();
        assert_eq!(settings.audio.master, 0.5);
        assert_eq!(settings.audio.effects, AudioSettings::default().effects);
        assert_eq!(settings.controls, Bindings::default());
        let json = serde_json::to_string(&Settings::default()).unwrap();
        assert_eq!(serde_json::from_str::<Settings>(&json).unwrap(), Settings::default());
        assert_eq!(AudioSettings { muted: true, ..AudioSettings::default() }.effects_gain(), 0.0);
        assert_eq!(nearest_option(&TEXT_SIZES, 1.19), 2);
    }

    #[test]
    fn numbers_the_game_cannot_use_are_repaired() {
        let mut settings = Settings::default();
        settings.audio.master = f32::NAN;
        settings.audio.music = 4.0;
        settings.display.ui_scale = f32::INFINITY;
        settings.accessibility.text_size = 1e30;
        settings.repair_numbers();
        let defaults = Settings::default();
        assert_eq!(settings.audio.master, defaults.audio.master);
        assert_eq!(settings.audio.music, 1.0);
        assert_eq!(settings.display.ui_scale, defaults.display.ui_scale);
        assert_eq!(settings.accessibility.text_size, 3.0);
    }

    #[test]
    fn actions_missing_from_an_older_keyboard_map_get_their_free_default_keys() {
        // An older file: no Goals or Mail, "g" given to Till, Quests unbound on purpose.
        let mut keyboard: BTreeMap<BindAction, Vec<String>> = Bindings::default().keyboard;
        keyboard.remove(&BindAction::Goals);
        keyboard.remove(&BindAction::Mail);
        keyboard.insert(BindAction::Till, vec!["g".to_owned()]);
        keyboard.insert(BindAction::Quests, Vec::new());
        let json = serde_json::to_string(&serde_json::json!({ "controls": { "keyboard": keyboard } })).unwrap();
        let mut settings: Settings = serde_json::from_str(&json).unwrap();
        assert!(settings.controls.keys(BindAction::Mail).is_empty());
        settings.controls.fill_missing(&Bindings::default());
        assert_eq!(settings.controls.keys(BindAction::Mail), ["m"]);
        assert!(settings.controls.keys(BindAction::Goals).is_empty(), "g stays with Till");
        assert_eq!(settings.controls.route("g"), KeyRoute::Action(BindAction::Till));
        assert!(settings.controls.keys(BindAction::Quests).is_empty(), "an unbound action stays unbound");
    }
}
