//! The screens of a game's own interface (`UiScreen`, docs/CREATOR-GUIDE.md "Screens"): a
//! creator's widget tree, bound to the running game each frame
//! ([`farm_runtime::screen_bind`]) and drawn with the game's widgets ([`super::screen_view`]).
//!
//! A screen is a **modal** (a card over the game that holds the keys, like the inventory) or an
//! **overlay** (drawn over the game while it is played, like the HUD). It opens with its key or
//! button, from another screen's `open` action, or in place of the built-in screen it
//! `replaces` ([`replacement`]).
//!
//! [`draw_screen`] answers what the player chose as [`ScreenAction`]s; `set` actions are the
//! screen's own business and are applied to its variables here.

use super::screen_view::{anchored, draw_tooltip, Painter, ScreenArt};
use crate::icons::Icon;
use crate::layout::RectExt;
use crate::skin::{self, Part};
use crate::ui::{Ui, WidgetId};
use crate::widgets::ModalSpec;
use farm_render::{FontId, ImageStore, Rect, TextAlign};
use farm_runtime::screen_bind::{bind_screen, fill_text, holds, BindScope, Locals, ScreenAction};
use farm_runtime::screens::{Anchor, ScreenWidget};
use farm_sim::schema::{ui_screen_kinds, UiScreen};

/// Whether `screen` is drawn over the game while it is played.
pub fn is_overlay(screen: &UiScreen) -> bool {
    screen.kind.as_deref() == Some(ui_screen_kinds::OVERLAY)
}

/// The screen that stands in for the built-in screen `slot` (`ui_screen_slots`): the first
/// that names it.
pub fn replacement<'a>(screens: &'a [UiScreen], slot: &str) -> Option<&'a UiScreen> {
    screens.iter().find(|screen| screen.replaces.as_deref() == Some(slot))
}

/// The modal screen with `id`.
pub fn modal_screen<'a>(screens: &'a [UiScreen], id: &str) -> Option<&'a UiScreen> {
    screens.iter().find(|screen| screen.id == id && !is_overlay(screen))
}

/// A key or button of the game's own, for the controls hint row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputHint {
    pub key: Option<String>,
    pub button: Option<crate::input::GamepadButton>,
    pub label: String,
}

/// The hints of a game's interface: its modal screens that open with a key or button, and its
/// inputs marked `hint`.
pub fn input_hints(interface: &farm_sim::schema::UiInterface) -> Vec<InputHint> {
    let button = |name: &Option<String>| name.as_deref().and_then(crate::settings::gamepad_button);
    let screens = interface
        .screens
        .iter()
        .filter(|screen| !is_overlay(screen) && !screen.title.is_empty() && !screen.title.contains('{'))
        .filter(|screen| screen.hotkey.is_some() || screen.button.is_some())
        .map(|screen| InputHint {
            key: screen.hotkey.as_ref().map(|key| key.to_lowercase()),
            button: button(&screen.button),
            label: screen.title.clone(),
        });
    let inputs = interface
        .controls
        .iter()
        .flat_map(|controls| &controls.inputs)
        .filter(|input| input.hint && !input.label.is_empty())
        .map(|input| InputHint {
            key: input.keys.first().map(|key| key.to_lowercase()),
            button: button(&input.button),
            label: input.label.clone(),
        });
    screens.chain(inputs).collect()
}

/// What a drawn screen answered.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ScreenOutcome {
    /// What the player chose, in order (`set` actions are already applied).
    pub actions: Vec<ScreenAction>,
    /// What the player chose on a screen a script draws, for the script's `action`.
    pub script_actions: Vec<String>,
    /// The header's close button was chosen.
    pub close: bool,
    /// Actions that did not parse and a tree that did not bind: shown to the creator.
    pub errors: Vec<String>,
}

/// Logical pixels between a screen and the edge of the window.
const MARGIN: f32 = 12.0;
/// Padding inside a framed card without the standard header.
const CARD_PADDING: f32 = 16.0;

fn size(value: Option<f64>) -> Option<f32> {
    value.filter(|value| value.is_finite() && *value > 0.0).map(|value| value as f32)
}

fn offset(value: Option<f64>) -> f32 {
    value.filter(|value| value.is_finite()).map_or(0.0, |value| value as f32)
}

/// Draws the frame of a screen: a skin part, an image asset in nine parts, or nothing.
fn draw_frame(ui: &mut Ui, art: &ScreenArt<'_>, images: &mut ImageStore, frame: &str, rect: Rect) {
    let colors = ui.theme().colors;
    let radius = ui.theme().radius;
    match Part::from_key(frame) {
        Some(Part::Hud) => ui.skinned_panel(Part::Hud, rect, colors.hud, colors.hud_border, radius, false),
        Some(part) => ui.skinned_panel(part, rect, colors.panel, colors.panel_border, radius, true),
        None => match skin::asset_nine_slice(art.art.assets, frame, 8.0, 1.0, images, art.art.pixel_art) {
            Some(slice) => skin::draw_nine_slice(ui.list_mut(), &slice, rect),
            // Missing art: the panel look, so the screen is still readable.
            None => ui.panel(rect, colors.panel, colors.panel_border, radius, true),
        },
    }
}

fn error_text(ui: &mut Ui, area: Rect, top: f32, error: &str) -> f32 {
    let colors = ui.theme().colors;
    ui.paragraph(area.x, top, area.width, error, 13.0, FontId::Regular, colors.error, TextAlign::Left)
}

/// Draws `screen` and applies its `set` actions to `locals`. `modal` screens open a layer of
/// their own and take the focus; overlays sit under every modal and hear only the pointer.
///
/// `scripted` is the tree a script drew for a screen with `script`: it is shown as it is, and
/// what the player chooses on it comes back in [`ScreenOutcome::script_actions`].
#[allow(clippy::too_many_arguments)]
pub fn draw_screen(
    ui: &mut Ui,
    screen: &UiScreen,
    scope: &dyn BindScope,
    locals: &mut Locals,
    art: ScreenArt<'_>,
    images: &mut ImageStore,
    modal: bool,
    backdrop: bool,
    scripted: Option<&Result<ScreenWidget, String>>,
) -> ScreenOutcome {
    let mut outcome = ScreenOutcome::default();
    let tree: Result<ScreenWidget, String> = match scripted {
        Some(tree) => tree.clone(),
        None if screen.script.is_some() => {
            Err(format!("the script screen \"{}\" drew nothing", screen.script.as_deref().unwrap_or_default()))
        }
        None => bind_screen(&screen.root, scope, locals),
    };
    let id = WidgetId::new("screen").with(&screen.id);
    let anchor = screen.anchor.as_deref().and_then(Anchor::parse);
    let (dx, dy) = (offset(screen.x), offset(screen.y));
    let frame = screen.frame.as_deref().filter(|frame| !frame.is_empty());
    let safe = ui.safe_area();
    let area = Rect::new(safe.x + MARGIN, safe.y + MARGIN, safe.width - MARGIN * 2.0, safe.height - MARGIN * 2.0);
    let standard = modal && matches!(frame, None | Some("panel")) && screen.header != Some(false);

    let painted = if standard {
        let title = fill_text(&screen.title, scope, locals);
        let card = ui.begin_modal(ModalSpec {
            id,
            icon: Icon::Menu,
            title: &title,
            subtitle: None,
            width: size(screen.width).unwrap_or(600.0),
            max_height: size(screen.height).unwrap_or(640.0),
            footer: 0.0,
            backdrop,
        });
        outcome.close = card.close;
        let mut y = card.top;
        let mut painter = Painter::new(ui, art, images, id);
        match &tree {
            Ok(tree) => {
                let height = painter.height(tree, card.body.width);
                painter.draw(tree, Rect::new(card.body.x, y, card.body.width, height));
                y += height;
            }
            Err(error) => y += error_text(painter.ui, card.body, y, error),
        }
        let painted = painter.out;
        ui.end_modal(y);
        painted
    } else {
        let frame = frame.filter(|frame| *frame != "none");
        let padding = if frame.is_some() { CARD_PADDING } else { 0.0 };
        if modal {
            ui.push_layer();
            if backdrop {
                ui.backdrop();
            }
            let whole = ui.screen();
            ui.blocker(whole);
        }
        let mut painter = Painter::new(ui, art, images, id);
        painter.focusable = modal;
        let fill = anchor == Some(Anchor::Fill);
        // A modal without a width is as wide as the built-in cards; an overlay as wide as its
        // widgets need.
        let width = match (&tree, size(screen.width)) {
            _ if fill => area.width,
            (_, Some(width)) => width,
            (Ok(tree), None) if !modal => painter.natural_width(tree) + padding * 2.0,
            _ => 600.0,
        }
        .min(area.width);
        let inner_width = (width - padding * 2.0).max(0.0);
        let content = match &tree {
            Ok(tree) => painter.height(tree, inner_width),
            Err(error) => painter.ui.paragraph_height(error, 13.0, FontId::Regular, inner_width.max(1.0)),
        };
        let height = if fill { area.height } else { size(screen.height).unwrap_or(content + padding * 2.0) };
        let height = height.min(area.height);
        let default_anchor = if modal { Anchor::Center } else { Anchor::TopLeft };
        let card = anchored(area, anchor.unwrap_or(default_anchor), width, height, dx, dy);
        if let Some(frame) = frame {
            draw_frame(painter.ui, &painter.art, painter.images, frame, card);
        }
        if modal {
            painter.ui.blocker(card);
        }
        let body = card.inset(padding);
        // Taller than its card: the content scrolls.
        let scrolls = modal && content > body.height + 0.5;
        let top = if scrolls { painter.ui.begin_scroll(id.with("body"), body) } else { body.y };
        match &tree {
            // A screen with room to spare gives it to the widgets that grow.
            Ok(tree) => painter.draw(tree, Rect::new(body.x, top, body.width, content.max(body.height))),
            Err(error) => {
                error_text(painter.ui, body, top, error);
            }
        }
        if scrolls {
            painter.ui.end_scroll(top + content);
        }
        let painted = painter.out;
        if modal {
            ui.pop_layer();
        }
        painted
    };

    if let Some((rect, text)) = &painted.tooltip {
        draw_tooltip(ui, *rect, text);
    }
    if screen.script.is_some() {
        // A script's actions are its own words: its `action` handler hears them.
        outcome.script_actions = painted.actions;
        if let Err(error) = &tree {
            outcome.errors.push(format!("{}: {error}", screen.id));
        }
        return outcome;
    }
    // Moving the focus over a slot only sets the screen's own variables (a detail pane follows
    // it); it never acts on the game.
    for text in &painted.focus_actions {
        for action in ScreenAction::parse(text).unwrap_or_default() {
            if let ScreenAction::Set { name, value } = action {
                locals.insert(name, value);
            }
        }
    }
    for text in &painted.actions {
        match ScreenAction::parse(text) {
            Ok(actions) => {
                for action in actions {
                    match action {
                        ScreenAction::Set { name, value } => {
                            locals.insert(name, value);
                        }
                        other => outcome.actions.push(other),
                    }
                }
            }
            Err(error) => outcome.errors.push(error),
        }
    }
    if let Err(error) = &tree {
        outcome.errors.push(format!("{}: {error}", screen.id));
    }
    outcome
}

/// Whether an overlay shows now (its `visibleWhen`; absent: always).
pub fn overlay_visible(screen: &UiScreen, scope: &dyn BindScope, locals: &Locals) -> bool {
    screen
        .visible_when
        .as_deref()
        .filter(|expression| !expression.trim().is_empty())
        .is_none_or(|expression| holds(expression, scope, locals))
}
