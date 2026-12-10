//! `farm-ui`: the in-game interface of Tractr games, drawn onto `farm-render` draw
//! lists (docs/dev/ARCHITECTURE.md).
//!
//! - [`Ui`] is a small immediate-mode toolkit: stable [`WidgetId`]s, hit testing, focus
//!   navigation that works with keyboard, gamepad and mouse, layers for modals, clipping and
//!   scrolling. [`layout`] has the rectangle-cutting helpers, [`widgets`] the themed widgets,
//!   [`theme`] the colors (the farm look: parchment panels, wooden frames, harvest gold, Inter), [`i18n`] the string tables
//!   of the interface (English and Spanish).
//! - [`game`] draws the play screens: HUD, dialogue, shop, crafting, inventory, quests, creator
//!   panels, minigames and toasts, chests, the builder's placement map, goals and mail. Screens read the game and return [`game::GameAction`]s;
//!   every gameplay action is an engine command. Rules (visible options, stock left, what can
//!   be crafted) come from `farm_sim::overlay`, never from the UI.
//! - A game's own screens (`UiScreen`: [`game::screens`]) are widget trees bound to the running
//!   game ([`game::GameScope`]); they are drawn beside the built-in screens or in their place.
//! - [`shell`] draws the game shell of a standalone game: title screen, save slots, pause
//!   menu, settings, credits and confirmations. It returns [`shell::ShellAction`]s; the player
//!   (`farm-player`) runs the state machine.
//!
//! Nothing here touches the OS, a clock or the simulation state.
#![forbid(unsafe_code)]

pub mod crafted;
pub mod format;
pub mod game;
pub mod i18n;
pub mod icons;
pub mod input;
pub mod layout;
pub mod messages;
pub mod settings;
pub mod shell;
pub mod skin;
pub mod theme;
pub mod ui;
pub mod widgets;

pub use i18n::Lang;
pub use icons::Icon;
pub use input::{GamepadButton, InputDevice, NavAction, UiInput};
pub use layout::{Align, Flow, RectExt};
pub use settings::{BindAction, Bindings, KeyRoute, RendererChoice, Settings};
pub use skin::Skin;
pub use theme::Theme;
pub use ui::{HitKind, Interaction, Ui, WidgetId};
pub use widgets::{Button, ButtonKind, Modal, ModalSpec};
