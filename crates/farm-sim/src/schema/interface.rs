//! Port of `Interface.cs` (packages/engine-schemas/src/interface.ts).

use super::graphics::VisualRef;
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// TS `GamePanelSchema.entries[].kind` enum.
pub mod game_panel_entry_kinds {
    pub const TEXT: &str = "text";
    pub const MONEY: &str = "money";
    pub const ENERGY: &str = "energy";
    pub const DAY: &str = "day";
    pub const ITEM: &str = "item";
    pub const FLAG: &str = "flag";
    pub const ACTION: &str = "action";

    pub const ALL: &[&str] = &[TEXT, MONEY, ENERGY, DAY, ITEM, FLAG, ACTION];
}

/// TS `GamePanelSchema.entries` item (inline object).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GamePanelEntry {
    pub label: String,
    /// One of [`game_panel_entry_kinds`].
    pub kind: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GamePanel {
    pub id: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub visible_flag: Option<String>,
    /// At most 40 entries.
    pub entries: Vec<GamePanelEntry>,
}

/// The look of a game's interface (F# `UiSkin`): fonts, 9-slice panel art, icons, colours,
/// layout and title screen. Absent parts keep the built-in look. Read by `farm-ui` only; the
/// simulation never looks at it.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UiSkin {
    /// A `font` asset for headings, titles and buttons.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub heading_font: Option<String>,
    /// A `font` asset for body text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub body_font: Option<String>,
    /// A `font` asset for numbers (money, the clock, quantities).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub number_font: Option<String>,
    /// Colours by palette role ([`ui_palette_roles`]): `#rrggbb` or `#rrggbbaa`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub colors: Option<IndexMap<String, String>>,
    /// 9-slice art by part ([`ui_skin_parts`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub panels: Option<IndexMap<String, UiNineSlice>>,
    /// Icons by name ([`ui_skin_icons`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icons: Option<IndexMap<String, VisualRef>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layout: Option<UiLayout>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<UiTitleScreen>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Panel art drawn in nine parts: the corners keep their size, the edges stretch along one side
/// and the middle both ways.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UiNineSlice {
    pub visual: VisualRef,
    /// Source pixels of each edge that do not stretch.
    #[serde(with = "crate::units::screen")]
    pub left: f64,
    #[serde(with = "crate::units::screen")]
    pub top: f64,
    #[serde(with = "crate::units::screen")]
    pub right: f64,
    #[serde(with = "crate::units::screen")]
    pub bottom: f64,
    /// UI pixels per source pixel of the edges (1..8; absent: 1).
    #[serde(skip_serializing_if = "Option::is_none", with = "crate::units::screen::opt")]
    pub scale: Option<f64>,
}

/// Where the interface puts things.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UiLayout {
    /// One of [`ui_hud_positions`]; absent: top.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hud_position: Option<String>,
    /// Show the toolbar buttons; absent: shown.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub toolbar: Option<bool>,
    /// One of [`ui_clock_styles`]; absent: `12h`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clock_style: Option<String>,
    /// One of [`ui_dialogue_positions`]; absent: bottom.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dialogue_position: Option<String>,
    /// The side of a portrait in the dialogue box, in UI pixels (32..160; absent: 48).
    #[serde(skip_serializing_if = "Option::is_none", with = "crate::units::screen::opt")]
    pub portrait_size: Option<f64>,
}

/// The title screen: what is behind it, the logo and where the menu sits.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UiTitleScreen {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub background: Option<VisualRef>,
    /// A scene drawn behind the menu instead of the start scene.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scene: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub logo: Option<VisualRef>,
    /// One of [`ui_menu_positions`]; absent: center.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub menu_position: Option<String>,
}

/// F# `UiPaletteRoles`.
pub mod ui_palette_roles {
    pub const ALL: &[&str] = &[
        "backdrop",
        "background",
        "panel",
        "panelBorder",
        "panelHeader",
        "hud",
        "hudBorder",
        "row",
        "rowBorder",
        "text",
        "muted",
        "faint",
        "accent",
        "onAccent",
        "accentText",
        "primary",
        "secondary",
        "warning",
        "error",
        "successTint",
        "errorTint",
        "button",
        "buttonHover",
        "buttonPressed",
        "buttonBorder",
        "focus",
        "track",
        "shadow",
    ];
}

/// F# `UiSkinParts`.
pub mod ui_skin_parts {
    pub const PANEL: &str = "panel";
    pub const HUD: &str = "hud";
    pub const BUTTON: &str = "button";
    pub const BUTTON_HOVER: &str = "buttonHover";
    pub const BUTTON_PRESSED: &str = "buttonPressed";
    pub const BUTTON_DISABLED: &str = "buttonDisabled";
    pub const SLOT: &str = "slot";
    pub const TOOLTIP: &str = "tooltip";
    pub const DIALOGUE: &str = "dialogue";
    pub const PORTRAIT_FRAME: &str = "portraitFrame";

    pub const ALL: &[&str] =
        &[PANEL, HUD, BUTTON, BUTTON_HOVER, BUTTON_PRESSED, BUTTON_DISABLED, SLOT, TOOLTIP, DIALOGUE, PORTRAIT_FRAME];
}

/// F# `UiSkinIcons`.
pub mod ui_skin_icons {
    pub const ALL: &[&str] = &[
        "money",
        "energy",
        "health",
        "season",
        "day",
        "weather",
        "time",
        "inventory",
        "quests",
        "craft",
        "goals",
        "mail",
        "sleep",
        "menu",
    ];
}

/// F# `UiHudPositions`.
pub mod ui_hud_positions {
    pub const TOP: &str = "top";
    pub const BOTTOM: &str = "bottom";
    pub const ALL: &[&str] = &[TOP, BOTTOM];
}

/// F# `UiClockStyles`.
pub mod ui_clock_styles {
    pub const TWELVE_HOUR: &str = "12h";
    pub const TWENTY_FOUR_HOUR: &str = "24h";
    pub const HIDDEN: &str = "hidden";
    pub const ALL: &[&str] = &[TWELVE_HOUR, TWENTY_FOUR_HOUR, HIDDEN];
}

/// F# `UiDialoguePositions`.
pub mod ui_dialogue_positions {
    pub const BOTTOM: &str = "bottom";
    pub const TOP: &str = "top";
    pub const ALL: &[&str] = &[BOTTOM, TOP];
}

/// F# `UiMenuPositions`.
pub mod ui_menu_positions {
    pub const CENTER: &str = "center";
    pub const LEFT: &str = "left";
    pub const RIGHT: &str = "right";
    pub const BOTTOM: &str = "bottom";
    pub const ALL: &[&str] = &[CENTER, LEFT, RIGHT, BOTTOM];
}

/// The game's own screens and controls (F# `UiInterface`): screens built from widgets that
/// stand beside or in place of the built-in ones, and the keys and buttons the game starts
/// with. Read by `farm-ui` and the player only; the simulation never looks at it.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UiInterface {
    pub screens: Vec<UiScreen>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub controls: Option<UiControls>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// A screen of the game's own (F# `UiScreen`): a tree of widgets with texts, lists and actions
/// bound to the running game (`farm_ui::game::bind`). It opens with its key or button, from
/// another screen's `open` action, or in place of the built-in screen it `replaces`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UiScreen {
    pub id: String,
    pub title: String,
    /// One of [`ui_screen_kinds`]; absent: `modal`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// The built-in screen it stands in for: one of [`ui_screen_slots`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replaces: Option<String>,
    /// A key that opens and closes it (`farm_runtime` key names, e.g. `b` or `tab`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hotkey: Option<String>,
    /// A gamepad button that opens and closes it: one of [`ui_gamepad_buttons`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub button: Option<String>,
    /// Where it sits on the screen: one of [`ui_anchors`]; absent: `center` (a modal) or
    /// `topLeft` (an overlay).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub anchor: Option<String>,
    /// Offset from the anchor, in UI pixels.
    #[serde(skip_serializing_if = "Option::is_none", with = "crate::units::screen::opt")]
    pub x: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none", with = "crate::units::screen::opt")]
    pub y: Option<f64>,
    /// Size in UI pixels; absent: 600 wide for a modal, as wide and as tall as its widgets need
    /// otherwise.
    #[serde(skip_serializing_if = "Option::is_none", with = "crate::units::screen::opt")]
    pub width: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none", with = "crate::units::screen::opt")]
    pub height: Option<f64>,
    /// What is drawn behind the widgets: a skin part ([`ui_skin_parts`]), an image asset drawn
    /// in nine parts, or `none`; absent: `panel` for a modal, `none` for an overlay.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frame: Option<String>,
    /// The header with the title and the close button; absent: shown on a modal with a frame.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub header: Option<bool>,
    /// Dim the game behind a modal; absent: yes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backdrop: Option<bool>,
    /// An overlay shows only while this expression holds (`farm_ui::game::bind`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub visible_when: Option<String>,
    /// The widget tree (`farm_runtime::screens` with bindings).
    #[serde(skip_serializing_if = "Value::is_null")]
    pub root: Value,
    /// A script screen (`api.screen(name, …)`) that draws it in place of `root`: its `draw`
    /// answers the widgets and its `action` hears what the player chose.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub script: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// The keys and buttons a game starts with (F# `UiControls`). The player can still rebind the
/// built-in actions in Settings.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UiControls {
    /// Keys by built-in action ([`ui_control_actions`]); the first is the one prompts show. An
    /// empty list leaves the action without a key.
    pub keyboard: IndexMap<String, Vec<String>>,
    /// The built-in action of each gamepad button ([`ui_gamepad_buttons`] → action).
    pub gamepad: IndexMap<String, String>,
    /// Inputs of the game's own.
    pub inputs: Vec<UiInputAction>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// An input of the game's own (F# `UiInputAction`): keys and a button that run a screen action
/// (open a screen, an engine command, a creator action) while the game is played.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct UiInputAction {
    pub id: String,
    /// What the controls hint and prompts call it.
    pub label: String,
    pub keys: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub button: Option<String>,
    /// The screen action it runs (`farm_runtime::screen_bind::ScreenAction`).
    #[serde(skip_serializing_if = "Value::is_null")]
    pub action: Value,
    /// Show it in the controls hint row.
    pub hint: bool,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// F# `UiScreenKinds`.
pub mod ui_screen_kinds {
    /// Over the game, holding the keys until it closes.
    pub const MODAL: &str = "modal";
    /// Drawn over the game while it is played, like the HUD.
    pub const OVERLAY: &str = "overlay";
    pub const ALL: &[&str] = &[MODAL, OVERLAY];
}

/// F# `UiScreenSlots`: the built-in screens a screen of the game's own can stand in for.
pub mod ui_screen_slots {
    pub const INVENTORY: &str = "inventory";
    pub const QUESTS: &str = "quests";
    pub const CRAFTING: &str = "crafting";
    pub const GOALS: &str = "goals";
    pub const MAIL: &str = "mail";
    pub const SHOP: &str = "shop";
    pub const STORAGE: &str = "storage";
    pub const DIALOGUE: &str = "dialogue";
    pub const HUD: &str = "hud";
    pub const PAUSE: &str = "pause";
    pub const TITLE: &str = "title";
    pub const ALL: &[&str] = &[INVENTORY, QUESTS, CRAFTING, GOALS, MAIL, SHOP, STORAGE, DIALOGUE, HUD, PAUSE, TITLE];
}

/// F# `UiAnchors`.
pub mod ui_anchors {
    pub const ALL: &[&str] =
        &["center", "top", "bottom", "left", "right", "topLeft", "topRight", "bottomLeft", "bottomRight", "fill"];
}

/// F# `UiGamepadButtons`.
pub mod ui_gamepad_buttons {
    pub const ALL: &[&str] = &[
        "south",
        "east",
        "west",
        "north",
        "leftShoulder",
        "rightShoulder",
        "leftTrigger",
        "rightTrigger",
        "select",
        "start",
        "leftStick",
        "rightStick",
        "dpadUp",
        "dpadDown",
        "dpadLeft",
        "dpadRight",
    ];
}

/// F# `UiControlActions`: the built-in actions a game gives keys and buttons.
pub mod ui_control_actions {
    pub const ALL: &[&str] = &[
        "moveUp",
        "moveDown",
        "moveLeft",
        "moveRight",
        "interact",
        "water",
        "till",
        "axe",
        "pickaxe",
        "scythe",
        "sleep",
        "inventory",
        "quests",
        "craft",
        "goals",
        "mail",
        "menu",
    ];
}
