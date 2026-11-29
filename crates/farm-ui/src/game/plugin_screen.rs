//! A plugin screen (#240, docs/PLUGINS.md "Screens"): the widget tree a plugin's `draw`
//! answered ([`farm_runtime::screens`]), laid out with the game's own widgets inside a modal
//! ([`super::screen_view`]). Text sizes, contrast and focus come from the game's theme and
//! accessibility settings like every other screen; choosing a button, list row, slot or tab
//! sends [`GameAction::PluginScreen`], which the host passes to the screen's `action`.

use super::screen_view::{draw_tooltip, Painter, ScreenArt};
use super::{GameAction, GameView};
use crate::icons::Icon;
use crate::ui::{Ui, WidgetId};
use crate::widgets::ModalSpec;
use farm_render::{FontId, ImageStore, Rect, TextAlign};
use farm_runtime::screens::ScreenWidget;

/// What the host hands the game UI for the open plugin screen.
#[derive(Debug, Clone, PartialEq)]
pub struct PluginScreenView {
    /// The screen's hook (`screen:packId:name`): actions name it.
    pub hook: String,
    pub title: String,
    /// The last tree its `draw` answered, or why there is none.
    pub content: Result<ScreenWidget, String>,
}

/// Draws the open plugin screen.
pub(crate) fn draw(
    ui: &mut Ui,
    view: &GameView<'_>,
    images: &mut ImageStore,
    screen: &PluginScreenView,
    actions: &mut Vec<GameAction>,
) {
    let id = WidgetId::new("plugin-screen");
    let modal = ui.begin_modal(ModalSpec {
        id,
        icon: Icon::Menu,
        title: &screen.title,
        subtitle: None,
        width: 600.0,
        max_height: 640.0,
        footer: 0.0,
        backdrop: true,
    });
    if modal.close {
        actions.push(GameAction::ClosePanel);
    }
    let area = modal.body;
    let mut y = modal.top;
    let mut tooltip = None;
    match &screen.content {
        Ok(tree) => {
            let art = ScreenArt { art: view.art, content: view.content };
            let mut painter = Painter::new(ui, art, images, id);
            let height = painter.height(tree, area.width);
            painter.draw(tree, Rect::new(area.x, y, area.width, height));
            y += height;
            tooltip = painter.out.tooltip.take();
            for action in painter.out.actions {
                actions.push(GameAction::PluginScreen { hook: screen.hook.clone(), action });
            }
        }
        Err(error) => {
            let colors = ui.theme().colors;
            let height = ui.paragraph_height(error, 13.0, FontId::Regular, area.width);
            ui.paragraph(area.x, y, area.width, error, 13.0, FontId::Regular, colors.error, TextAlign::Left);
            y += height;
        }
    }
    ui.end_modal(y);
    if let Some((rect, text)) = tooltip {
        draw_tooltip(ui, rect, &text);
    }
}
