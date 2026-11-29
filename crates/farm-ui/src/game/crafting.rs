//! Crafting (web CraftingDialog, C# `PlayOverlays.Crafting`): load recipes into the machine the
//! player faces (or pick it back up), hand recipes by category with the engine's availability
//! and blocked reasons, and machine placement on the faced tile.

use super::{item_name, right_aligned, row, slot_name, GameAction, GameView};
use crate::format::num;
use crate::icons::Icon;
use crate::layout::{Align, RectExt};
use crate::ui::{Ui, WidgetId};
use crate::widgets::{Button, ModalSpec};
use farm_render::{css_color, FontId, Rect, TextAlign};
use farm_sim::crafting::{self, craft_block_reasons};
use farm_sim::schema::{RecipeDefinition, RecipeIngredient};
use farm_sim::Command;

const ROW_GAP: f32 = 8.0;

/// Units the inventory holds that can stand for `requirement` (any matching item and quality).
fn held_for(view: &GameView<'_>, requirement: &RecipeIngredient) -> u64 {
    view.state
        .player
        .inventory
        .iter()
        .filter(|slot| crafting::slot_matches(view.ctx, requirement, slot))
        .map(|slot| u64::from(slot.quantity))
        .sum()
}

fn requirement_text(ui: &Ui, view: &GameView<'_>, requirement: &RecipeIngredient) -> String {
    format!(
        "{}x {} ({})",
        num(requirement.quantity),
        ui.lang().message(&crafting::requirement_label(view.ctx, requirement)),
        num(held_for(view, requirement))
    )
}

/// The inputs, then the fuel and the items kept, each with how many the player holds.
fn ingredient_line(ui: &Ui, view: &GameView<'_>, recipe: &RecipeDefinition) -> String {
    let lang = ui.lang();
    let list = |requirements: &[RecipeIngredient]| {
        requirements.iter().map(|requirement| requirement_text(ui, view, requirement)).collect::<Vec<_>>().join(", ")
    };
    let mut parts = vec![list(&recipe.inputs)];
    if !recipe.fuel.is_empty() {
        parts.push(lang.format("crafting.fuel", &[&list(&recipe.fuel)]));
    }
    if !recipe.catalysts.is_empty() {
        parts.push(lang.format("crafting.tools", &[&list(&recipe.catalysts)]));
    }
    parts.retain(|part| !part.is_empty());
    parts.join(" \u{00b7} ")
}

/// A machine's finished goods, named with their quality.
fn finished_line(view: &GameView<'_>, goods: &[RecipeIngredient]) -> String {
    goods
        .iter()
        .map(|goods| {
            let name = item_name(view.content, &goods.item_id);
            format!("{}x {}", num(goods.quantity), slot_name(view.content, name, goods.quality.as_deref()))
        })
        .collect::<Vec<_>>()
        .join(", ")
}

pub(crate) fn draw(ui: &mut Ui, view: &GameView<'_>, actions: &mut Vec<GameAction>) {
    let colors = ui.theme().colors;
    let lang = ui.lang();
    let content = view.content;
    let state = view.state;
    let facing_machine = view.overlay.facing_tile(state).and_then(|tile| tile.machine.as_ref());
    let facing_type =
        facing_machine.and_then(|machine| content.machine_types.iter().find(|kind| kind.id == machine.type_id));
    let subtitle = match facing_type {
        Some(kind) => lang.format("crafting.facing", &[&kind.name]),
        None => lang.tr("crafting.subtitle").to_owned(),
    };
    let modal = ui.begin_modal(ModalSpec {
        id: WidgetId::new("crafting"),
        icon: Icon::Hammer,
        title: lang.tr("crafting.title"),
        subtitle: Some(&subtitle),
        width: 560.0,
        max_height: 620.0,
        footer: 0.0,
        backdrop: true,
    });
    if modal.close {
        actions.push(GameAction::ClosePanel);
    }
    let area = modal.body;
    let mut y = modal.top;
    let small = ui.button_height(12.5);
    let line = |ui: &Ui, size: f32| ui.line_height(size);

    // ── Load into the faced machine ──
    if let Some(machine) = facing_machine {
        let name = facing_type.map_or(lang.tr("crafting.machine"), |kind| kind.name.as_str());
        y += ui.section(area, y, &lang.format("crafting.loadInto", &[&name]), None);
        let recipes: Vec<_> = content
            .recipes
            .iter()
            .filter(|recipe| recipe.machine_type_id.as_deref() == Some(machine.type_id.as_str()))
            .collect();
        let queue_slots = facing_type.map_or(0, |kind| kind.queue_slots());
        if let Some(goods) = machine.output.as_deref().filter(|goods| !goods.is_empty() && queue_slots > 0) {
            let text = lang.format("crafting.finished", &[&finished_line(view, goods)]);
            let height = ui.paragraph_height(&text, 12.5, FontId::Regular, area.width);
            ui.paragraph(area.x, y, area.width, &text, 12.5, FontId::Regular, colors.muted, TextAlign::Left);
            y += height + ROW_GAP;
        }
        if machine.processing.is_some() && queue_slots > 0 {
            let text = lang.format("crafting.queue", &[&num(machine.queue.len()), &num(queue_slots)]);
            let rect = Rect::new(area.x, y, area.width, line(ui, 12.5));
            ui.label(rect, &text, 12.5, FontId::Regular, colors.muted, Align::Start);
            y += rect.height + ROW_GAP;
        }
        let room = if machine.processing.is_none() {
            queue_slots as usize + 1
        } else {
            (queue_slots as usize).saturating_sub(machine.queue.len())
        };
        if machine.processing.is_some() && queue_slots == 0 {
            let rect = Rect::new(area.x, y, area.width, line(ui, 12.5));
            ui.label(rect, lang.tr("crafting.working"), 12.5, FontId::Regular, colors.muted, Align::Start);
            y += rect.height + ROW_GAP;
        } else if recipes.is_empty() {
            let rect = Rect::new(area.x, y, area.width, line(ui, 12.5));
            ui.label(rect, lang.tr("crafting.noMachineRecipes"), 12.5, FontId::Regular, colors.muted, Align::Start);
            y += rect.height + ROW_GAP;
        } else {
            for recipe in recipes {
                let can_load = view.overlay.ingredients(&recipe.id) && room > 0;
                let button = Button::new(lang.tr("crafting.load")).primary().size(12.5).enabled(can_load);
                let fill =
                    (queue_slots > 0).then(|| Button::new(lang.tr("crafting.fill")).size(12.5).enabled(can_load));
                let width = ui.button_width(&button);
                let fill_width = fill.as_ref().map_or(0.0, |fill| ui.button_width(fill));
                let buttons_width = if fill.is_some() { width + 6.0 + fill_width } else { width };
                let detail = lang
                    .format("crafting.minutes", &[&ingredient_line(ui, view, recipe), &num(recipe.processing_minutes)]);
                let detail = match view.overlay.status(&recipe.id).missing {
                    Some(missing) if !view.overlay.ingredients(&recipe.id) => {
                        format!("{detail} \u{00b7} {}", lang.message(&missing))
                    }
                    _ => detail,
                };
                let width = buttons_width;
                let text_width = area.width - 20.0 - width - 10.0;
                let detail_height = ui.paragraph_height(&detail, 12.5, FontId::Regular, text_width);
                let height = (line(ui, 14.0) + detail_height + 16.0).max(small + 16.0);
                let (content_rect, buttons) = row(ui, area, y, height, width);
                ui.label(
                    Rect::new(content_rect.x, content_rect.y, content_rect.width, line(ui, 14.0)),
                    &recipe.name,
                    14.0,
                    FontId::Bold,
                    colors.text,
                    Align::Start,
                );
                ui.paragraph(
                    content_rect.x,
                    content_rect.y + line(ui, 14.0),
                    content_rect.width,
                    &detail,
                    12.5,
                    FontId::Regular,
                    colors.muted,
                    TextAlign::Left,
                );
                match fill {
                    Some(fill) => {
                        let load_width = ui.button_width(&button);
                        let rects = right_aligned(buttons, &[fill_width, load_width], small, 6.0);
                        if ui.button(WidgetId::new("craft-fill").with(&recipe.id), rects[0], fill) {
                            actions.push(GameAction::Command(Command::MachineLoad {
                                recipe_id: recipe.id.clone(),
                                count: Some(u32::try_from(room).unwrap_or(u32::MAX)),
                                prefer: Vec::new(),
                            }));
                        }
                        if ui.button(WidgetId::new("craft-load").with(&recipe.id), rects[1], button) {
                            actions.push(GameAction::Command(Command::MachineLoad {
                                recipe_id: recipe.id.clone(),
                                count: None,
                                prefer: Vec::new(),
                            }));
                        }
                    }
                    None => {
                        let rect = right_aligned(buttons, &[width], small, 6.0)[0];
                        if ui.button(WidgetId::new("craft-load").with(&recipe.id), rect, button) {
                            actions.push(GameAction::Command(Command::MachineLoad {
                                recipe_id: recipe.id.clone(),
                                count: None,
                                prefer: Vec::new(),
                            }));
                        }
                    }
                }
                y += height + ROW_GAP;
            }
        }
        // An idle machine can be taken back into the inventory.
        if machine.processing.is_none() && machine.output.as_ref().is_none_or(|output| output.is_empty()) {
            let button = Button::new(lang.tr("crafting.pickUp")).size(12.5);
            let width = ui.button_width(&button);
            let hint = lang.tr("crafting.pickUpHint");
            let text_width = area.width - 20.0 - width - 10.0;
            let height = (ui.paragraph_height(hint, 12.5, FontId::Regular, text_width) + 16.0).max(small + 16.0);
            let (content_rect, buttons) = row(ui, area, y, height, width);
            ui.paragraph(
                content_rect.x,
                content_rect.y,
                content_rect.width,
                hint,
                12.5,
                FontId::Regular,
                colors.muted,
                TextAlign::Left,
            );
            let rect = right_aligned(buttons, &[width], small, 6.0)[0];
            if ui.button(WidgetId::new("craft-pick-up"), rect, button) {
                actions.push(GameAction::Command(Command::PickUpMachine));
            }
            y += height + ROW_GAP;
        }
        y += 6.0;
    }

    // ── Hand crafting by category ──
    y += ui.section(area, y, lang.tr("crafting.hand"), None);
    let hand: Vec<_> =
        content.recipes.iter().filter(|recipe| recipe.machine_type_id.as_deref().is_none_or(str::is_empty)).collect();
    if hand.is_empty() {
        let rect = Rect::new(area.x, y, area.width, line(ui, 12.5));
        ui.label(rect, lang.tr("crafting.noHandRecipes"), 12.5, FontId::Regular, colors.muted, Align::Start);
        y += rect.height + ROW_GAP;
    }
    let mut categories: Vec<&str> = hand.iter().map(|recipe| recipe.category.as_str()).collect();
    categories.sort();
    categories.dedup();
    for category in categories {
        y += ui.section(area, y + 2.0, category, Some(colors.primary)) + 2.0;
        for recipe in hand.iter().filter(|recipe| recipe.category == category) {
            let status = view.overlay.status(&recipe.id);
            let button = Button::new(lang.tr("crafting.craft")).primary().size(12.5).enabled(status.craftable);
            let width = ui.button_width(&button);
            let text_width = area.width - 20.0 - width - 10.0;
            let ingredients = ingredient_line(ui, view, recipe);
            let ingredients_height = ui.paragraph_height(&ingredients, 12.5, FontId::Regular, text_width);
            let blocked = (!status.craftable)
                .then_some(status.missing.as_ref().or(status.message.as_ref()))
                .flatten()
                .map(|message| lang.message(message));
            let blocked_height =
                blocked.as_ref().map_or(0.0, |message| ui.paragraph_height(message, 12.5, FontId::Regular, text_width));
            let height = (line(ui, 14.0) + ingredients_height + blocked_height + 16.0).max(small + 16.0);
            let (content_rect, buttons) = row(ui, area, y, height, width);
            let mut text_y = content_rect.y;
            ui.label(
                Rect::new(content_rect.x, text_y, content_rect.width, line(ui, 14.0)),
                &recipe.name,
                14.0,
                FontId::Bold,
                colors.text,
                Align::Start,
            );
            text_y += line(ui, 14.0);
            text_y += ui.paragraph(
                content_rect.x,
                text_y,
                content_rect.width,
                &ingredients,
                12.5,
                FontId::Regular,
                colors.muted,
                TextAlign::Left,
            );
            if let Some(message) = &blocked {
                let color = if status.reason.as_deref() == Some(craft_block_reasons::STATION) {
                    colors.error
                } else {
                    colors.muted
                };
                ui.paragraph(
                    content_rect.x,
                    text_y,
                    content_rect.width,
                    message,
                    12.5,
                    FontId::Regular,
                    color,
                    TextAlign::Left,
                );
            }
            let rect = right_aligned(buttons, &[width], small, 6.0)[0];
            if ui.button(WidgetId::new("craft").with(&recipe.id), rect, button) {
                actions.push(GameAction::Command(Command::Craft {
                    recipe_id: recipe.id.clone(),
                    count: None,
                    prefer: Vec::new(),
                }));
            }
            y += height + ROW_GAP;
        }
    }

    // ── Machine placement ──
    let placeable: Vec<_> = content
        .machine_types
        .iter()
        .filter(|kind| {
            kind.item_id.as_deref().is_some_and(|item_id| {
                !item_id.is_empty() && state.player.inventory.iter().any(|slot| slot.item.id == item_id)
            })
        })
        .collect();
    if !placeable.is_empty() {
        y += 6.0 + ui.section(area, y + 6.0, lang.tr("crafting.placeMachine"), None);
        for kind in placeable {
            let button = Button::new(lang.tr("crafting.place")).primary().size(12.5);
            let width = ui.button_width(&button);
            let height = (line(ui, 14.0) + line(ui, 12.5) + 16.0).max(small + 16.0);
            let (mut content_rect, buttons) = row(ui, area, y, height, width);
            let swatch = content_rect.cut_left(18.0).centered(18.0, 18.0);
            ui.list_mut().fill_round_rect(swatch, 4.0, css_color::parse(Some(&kind.color)));
            ui.list_mut().stroke_round_rect(swatch.inset(0.5), 4.0, colors.muted, 1.0);
            content_rect.cut_left(10.0);
            let top = content_rect.y + (content_rect.height - line(ui, 14.0) - line(ui, 12.5)) / 2.0;
            ui.label(
                Rect::new(content_rect.x, top, content_rect.width, line(ui, 14.0)),
                &kind.name,
                14.0,
                FontId::Bold,
                colors.text,
                Align::Start,
            );
            ui.label(
                Rect::new(content_rect.x, top + line(ui, 14.0), content_rect.width, line(ui, 12.5)),
                &kind.description,
                12.5,
                FontId::Regular,
                colors.muted,
                Align::Start,
            );
            let rect = right_aligned(buttons, &[width], small, 6.0)[0];
            if ui.button(WidgetId::new("craft-place").with(&kind.id), rect, button) {
                actions.push(GameAction::Command(Command::PlaceMachine { machine_type_id: kind.id.clone() }));
            }
            y += height + ROW_GAP;
        }
    }
    ui.end_modal(y);
}
