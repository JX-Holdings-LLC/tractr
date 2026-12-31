//! The HUD over the world (C# `PlayModeView` HUD bar, toolbar, game panels and controls help):
//! money, season, day, year, weather, time, energy and (with combat, M7) health; toolbar buttons
//! (Goals and Mail, M6, only in games that have them, the mail with its unread count); creator
//! game panels; the controls hint row; the "Made with" credit.

use super::{GameAction, GameView, Panel};
use crate::format::{num, season_name};
use crate::i18n::Lang;
use crate::icons::Icon;
use crate::input::{GamepadButton, InputDevice};
use crate::layout::{Align, Flow, RectExt};
use crate::settings::BindAction;
use crate::skin::Part;
use crate::theme::fade;
use crate::ui::{Ui, WidgetId};
use crate::widgets::Button;
use farm_render::{Color, FontId, ImageStore, Rect};
use farm_sim::Command;

/// Height of one HUD row.
const ROW: f32 = 30.0;
/// Space between two stats.
const STAT_GAP: f32 = 16.0;
/// Width of the energy and health bars.
const ENERGY_BAR: f32 = 96.0;
/// The health bar's red.
const HEALTH: Color = Color::rgb(0xe0, 0x4f, 0x4f);

enum StatValue {
    Chip(String),
    Primary(String),
    Secondary(String),
    Plain(String),
    Buff {
        icon: Option<String>,
        text: String,
    },
    Energy {
        ratio: f32,
        text: String,
    },
    /// Health (M7): a bar like energy's, in the health colour.
    Health {
        ratio: f32,
        text: String,
    },
    /// A property of the game (#244): a bar like energy's, in the property's colour.
    Meter {
        ratio: f32,
        text: String,
        color: Option<Color>,
    },
}

struct Stat {
    label: String,
    value: StatValue,
    /// The skin icon (`UiSkinIcons`) that stands in for the label.
    icon: Option<&'static str>,
}

/// Side of a skin icon in the HUD.
const STAT_ICON: f32 = 20.0;

fn stat_icon(ui: &Ui, stat: &Stat) -> bool {
    stat.icon.is_some_and(|name| ui.skin().icon(name).is_some())
}

fn stat_width(ui: &Ui, stat: &Stat) -> f32 {
    let label = if stat_icon(ui, stat) {
        STAT_ICON + 6.0
    } else if stat.label.is_empty() {
        0.0
    } else {
        ui.measure(&stat.label, 13.0, FontId::Regular) + 6.0
    };
    let value = match &stat.value {
        StatValue::Chip(text) => ui.measure(text, 15.0, FontId::Bold) + 14.0,
        StatValue::Primary(text) | StatValue::Secondary(text) | StatValue::Plain(text) => {
            ui.measure(text, 13.0, FontId::Bold)
        }
        StatValue::Energy { text, .. } | StatValue::Health { text, .. } | StatValue::Meter { text, .. } => {
            ENERGY_BAR + if text.is_empty() { 0.0 } else { 8.0 + ui.measure(text, 12.0, FontId::Regular) }
        }
        StatValue::Buff { icon, text } => {
            ui.measure(text, 13.0, FontId::Bold) + if icon.is_some() { 26.0 } else { 0.0 }
        }
    };
    (label + value).ceil()
}

fn draw_stat(ui: &mut Ui, view: &GameView<'_>, images: &mut ImageStore, rect: Rect, stat: &Stat) {
    let colors = ui.theme().colors;
    let mut area = rect;
    if stat_icon(ui, stat) {
        let slot = area.cut_left(STAT_ICON + 6.0);
        let square = Rect::new(slot.x, rect.y + (rect.height - STAT_ICON) / 2.0, STAT_ICON, STAT_ICON);
        ui.skin_icon(stat.icon.unwrap_or_default(), square);
    } else if !stat.label.is_empty() {
        let label_width = ui.measure(&stat.label, 13.0, FontId::Regular);
        let label = area.cut_left(label_width + 6.0);
        ui.label(label, &stat.label, 13.0, FontId::Regular, colors.muted, Align::Start);
    }
    let (cy, x) = (rect.y + rect.height / 2.0, area.x);
    match &stat.value {
        StatValue::Chip(text) => {
            ui.chip(x, cy, text, 15.0, colors.accent, colors.on_accent);
        }
        StatValue::Primary(text) => {
            ui.label(area, text, 13.0, FontId::Bold, colors.primary, Align::Start);
        }
        StatValue::Secondary(text) => {
            ui.label(area, text, 13.0, FontId::Bold, colors.secondary, Align::Start);
        }
        StatValue::Plain(text) => {
            ui.label(area, text, 13.0, FontId::Bold, colors.text, Align::Start);
        }
        StatValue::Buff { icon, text } => {
            if let Some(icon) = icon {
                let slot = area.cut_left(26.0).centered(20.0, 20.0);
                let visual = farm_sim::schema::VisualRef { asset_id: icon.clone(), ..Default::default() };
                let sprite = farm_render::resolve_visual(view.art.assets, Some(&visual), 0.0, "down", true);
                if !sprite
                    .as_ref()
                    .is_some_and(|sprite| super::draw_sprite(ui, images, sprite, slot, view.art.pixel_art))
                {
                    if let Some(item) = view.content.items.iter().find(|item| item.id == *icon) {
                        super::draw_item_art(ui, images, &view.art, view.content, item, slot);
                    } else {
                        ui.label(slot, icon, 16.0, FontId::Regular, colors.accent_text, Align::Center);
                    }
                }
            }
            ui.label(area, text, 13.0, FontId::Bold, colors.text, Align::Start);
        }
        StatValue::Energy { ratio, text }
        | StatValue::Health { ratio, text }
        | StatValue::Meter { ratio, text, .. } => {
            let bar = Rect::new(x, cy - 5.0, ENERGY_BAR, 10.0);
            let color = match &stat.value {
                StatValue::Health { .. } => HEALTH,
                StatValue::Meter { color: Some(color), .. } => *color,
                _ if *ratio <= 0.2 => colors.error,
                _ => colors.primary,
            };
            ui.progress(bar, *ratio, color);
            let rest = Rect::new(bar.right() + 8.0, rect.y, area.right() - bar.right() - 8.0, rect.height);
            ui.label(rest, text, 12.0, FontId::Regular, colors.muted, Align::Start);
        }
    }
}

/// The prompt for an action on the current device (keycap names in `lang`).
pub(crate) fn prompt(view: &GameView<'_>, device: InputDevice, action: BindAction, lang: Lang) -> String {
    match device {
        InputDevice::Gamepad => match action {
            BindAction::MoveUp | BindAction::MoveDown | BindAction::MoveLeft | BindAction::MoveRight => "LS".to_owned(),
            BindAction::Menu => view.bindings.button_for(action).unwrap_or(GamepadButton::Start).label().to_owned(),
            _ => view.bindings.button_for(action).map_or_else(|| "—".to_owned(), |button| button.label().to_owned()),
        },
        _ => match action {
            BindAction::MoveUp | BindAction::MoveDown | BindAction::MoveLeft | BindAction::MoveRight => {
                let keys: Vec<String> =
                    [BindAction::MoveUp, BindAction::MoveLeft, BindAction::MoveDown, BindAction::MoveRight]
                        .iter()
                        .map(|action| view.bindings.key_label_in(*action, lang))
                        .collect();
                if keys.iter().all(|key| key.chars().count() == 1) {
                    keys.concat()
                } else {
                    keys.join(" ")
                }
            }
            other => view.bindings.key_label_in(other, lang),
        },
    }
}

/// How much the top bar spells out, from most to least: the first that fits on one row is used.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Density {
    /// Stat labels, energy numbers, and toolbar buttons with their keys.
    Full,
    /// No "Money:", no energy numbers, no keys on the toolbar (the hint row has them).
    Compact,
    /// As compact, and the toolbar buttons are their icons: a game with Goals and Mail (M6)
    /// keeps its stats and its whole toolbar on one row at 1280×800.
    Icons,
}

/// A toolbar button: its id (widget ids), icon and label.
struct Tool {
    key: &'static str,
    icon: Icon,
    label: String,
}

/// The toolbar buttons, left to right: Inventory, Quests, Craft, then Goals and Mail when the
/// game has them (M6), Sleep where the game has sleep (#243) and Menu.
fn toolbar(view: &GameView<'_>, device: InputDevice, density: Density, lang: Lang, shown: bool) -> Vec<Tool> {
    let player = &view.state.player;
    let inventory = if density == Density::Icons {
        // The count is what the label is for; the icon says the rest.
        format!("{}/{}", player.inventory.len(), num(player.max_inventory_size))
    } else {
        lang.format("toolbar.inventory", &[&player.inventory.len(), &num(player.max_inventory_size)])
    };
    let with_key = |key: &'static str, action: BindAction| {
        if density == Density::Icons {
            String::new()
        // Touch screens have no keys to name.
        } else if density == Density::Compact || device == InputDevice::Touch {
            lang.tr(key).to_owned()
        } else {
            lang.format("toolbar.withKey", &[&lang.tr(key), &prompt(view, device, action, lang)])
        }
    };
    if !shown {
        return Vec::new();
    }
    let tool = |key, icon, label| Tool { key, icon, label };
    let mut tools = vec![
        tool("inventory", Icon::Package, inventory),
        tool("quests", Icon::Star, with_key("toolbar.quests", BindAction::Quests)),
        tool("craft", Icon::Hammer, with_key("toolbar.craft", BindAction::Craft)),
    ];
    if super::has_goals(view.content) {
        tools.push(tool("goals", Icon::Book, with_key("toolbar.goals", BindAction::Goals)));
    }
    if super::has_mail(view.content) {
        tools.push(tool("mail", Icon::Mail, with_key("toolbar.mail", BindAction::Mail)));
    }
    // A game without sleep (#243) has no Sleep button.
    if farm_sim::schema::Rules::of(&view.content.settings).can_sleep {
        tools.push(tool("sleep", Icon::Moon, with_key("toolbar.sleep", BindAction::Sleep)));
    }
    tools.push(tool("menu", Icon::Menu, with_key("toolbar.menu", BindAction::Menu)));
    tools
}

/// The energy label: the game's word for energy (M1), else the language's.
fn energy_label(view: &GameView<'_>, lang: Lang) -> String {
    match view.words(lang).energy.filter(|word| !word.is_empty()) {
        Some(word) => format!("{word}:"),
        None => lang.tr("hud.energy").to_owned(),
    }
}

/// The time as the skin's clock style shows it; `None` hides the clock.
fn time_text(view: &GameView<'_>, clock: crate::skin::ClockStyle) -> Option<String> {
    match clock {
        crate::skin::ClockStyle::Hidden => None,
        crate::skin::ClockStyle::TwentyFourHour
            if view.content.settings.time.minutes_per_day() == farm_sim::units::MINUTES_PER_DAY =>
        {
            let total = farm_sim::units::whole_minute(view.state.clock.time_minutes) % farm_sim::units::MINUTES_PER_DAY;
            Some(format!("{:0>2}:{:0>2}", total / 60, total % 60))
        }
        _ => Some(view.calendar.time_text.clone()),
    }
}

fn stats(view: &GameView<'_>, compact: bool, lang: Lang, clock_style: crate::skin::ClockStyle) -> Vec<Stat> {
    let state = view.state;
    let content = view.content;
    let clock = &state.clock;
    let calendar = view.calendar;
    let mut stats = vec![
        Stat {
            label: if compact { String::new() } else { lang.tr("hud.money").to_owned() },
            value: StatValue::Chip(view.money(lang, state.player.money)),
            icon: Some("money"),
        },
        Stat {
            label: lang.tr("hud.season").to_owned(),
            value: StatValue::Primary(calendar.season_name.clone().unwrap_or_else(|| season_name(&clock.season, lang))),
            icon: Some("season"),
        },
        Stat {
            label: lang.tr("hud.day").to_owned(),
            value: StatValue::Secondary(format!(
                "{}{} / {}",
                calendar.weekday_name.as_ref().map(|name| format!("{name} ")).unwrap_or_default(),
                num(calendar.day_of_season),
                num(calendar.season_days)
            )),
            icon: Some("day"),
        },
        Stat { label: lang.tr("hud.year").to_owned(), value: StatValue::Secondary(num(clock.year)), icon: None },
        Stat {
            label: lang.tr("hud.weather").to_owned(),
            value: StatValue::Plain(
                content
                    .weather
                    .types
                    .iter()
                    .find(|weather| weather.id == clock.weather_id)
                    .map_or_else(|| lang.tr("hud.sunny").to_owned(), |weather| weather.name.clone()),
            ),
            icon: Some("weather"),
        },
    ];
    if let Some(time) = time_text(view, clock_style) {
        stats.push(Stat { label: lang.tr("hud.time").to_owned(), value: StatValue::Plain(time), icon: Some("time") });
    }
    if content.settings.energy_enabled {
        let max = if state.player.max_energy > 0 { state.player.max_energy } else { content.settings.max_energy };
        let max = max
            .saturating_add(
                farm_sim::skills::stat_bonus_for(content, state, "maxEnergy")
                    .saturating_mul(farm_sim::units::ENERGY_POINT),
            )
            .max(1);
        let ratio = if max > 0 { (f64::from(state.player.energy) / f64::from(max)) as f32 } else { 0.0 };
        // Whole points, rounded down like the web HUD.
        let point = farm_sim::units::ENERGY_POINT;
        let text = if compact {
            String::new()
        } else {
            format!("{} / {}", num(state.player.energy.div_euclid(point)), crate::format::energy(max))
        };
        stats.push(Stat {
            label: energy_label(view, lang),
            value: StatValue::Energy { ratio, text },
            icon: Some("energy"),
        });
    }
    // Health beside energy (M7, with combat on).
    if let (Some(health), Some(max)) = (
        state.player.health,
        farm_sim::combat::max_health(&content.settings).map(|base| {
            state
                .player
                .max_health
                .unwrap_or(base)
                .saturating_add(farm_sim::skills::stat_bonus_for(content, state, "maxHealth"))
                .max(1)
        }),
    ) {
        let ratio = (f64::from(health.max(0)) / f64::from(max.max(1))).min(1.0) as f32;
        let text = if compact { String::new() } else { format!("{} / {}", num(health.max(0)), num(max)) };
        stats.push(Stat {
            label: lang.tr("hud.health").to_owned(),
            value: StatValue::Health { ratio, text },
            icon: Some("health"),
        });
    }
    // The game's own properties (#244): the player's, and those of the scene the player is in.
    for definition in &content.properties {
        let Some(style) = definition.hud.as_deref() else { continue };
        let Some(value) = farm_sim::properties::value_in_view(state, definition) else { continue };
        let milli = i64::from(farm_sim::units::MILLI_ONE);
        let unit = match definition.unit.as_deref().filter(|unit| !unit.is_empty()) {
            // "72%", but "72 kPa".
            Some(unit) if unit.chars().all(|c| !c.is_alphanumeric()) => unit.to_owned(),
            Some(unit) => format!(" {unit}"),
            None => String::new(),
        };
        let whole = |value: i64| num(value.div_euclid(milli));
        let label = format!("{}:", definition.name);
        let value = if style == farm_sim::schema::property_hud_styles::NUMBER {
            StatValue::Plain(format!("{}{unit}", whole(value)))
        } else {
            let span = (definition.max - definition.min).max(1);
            let ratio = ((value - definition.min) as f64 / span as f64).clamp(0.0, 1.0) as f32;
            let text = if compact { String::new() } else { format!("{}{unit}", whole(value)) };
            let color = definition.color.as_deref().and_then(Color::parse);
            StatValue::Meter { ratio, text, color }
        };
        stats.push(Stat { label, value, icon: None });
    }
    let now = farm_sim::crafting::absolute_minute_in(content.settings.time.minutes_per_day(), state);
    for buff in state.player.buffs.iter().filter(|buff| buff.expires_at_minute > now) {
        let minutes = (buff.expires_at_minute - now + i64::from(farm_sim::units::MINUTE) - 1)
            / i64::from(farm_sim::units::MINUTE);
        stats.push(Stat {
            label: buff.definition.id.clone(),
            value: StatValue::Buff {
                icon: buff.definition.icon.clone().filter(|icon| !icon.is_empty()),
                text: lang.format("hud.buffMinutes", &[&minutes]),
            },
            icon: None,
        });
    }
    stats
}

/// Draws the HUD; returns the band of the screen its bars leave clear, top and bottom: the
/// bottom of the top bar (0 for a bottom HUD), and the top of what sits at the bottom of the
/// screen (the controls hint row, the creator's panels, a bottom HUD).
pub(crate) fn draw(
    ui: &mut Ui,
    view: &GameView<'_>,
    images: &mut ImageStore,
    actions: &mut Vec<GameAction>,
) -> (f32, f32) {
    let colors = ui.theme().colors;
    let screen = ui.screen();
    let device = ui.device();
    let lang = ui.lang();

    // ── Stats and toolbar ──
    // Full labels when everything fits on one row; else compact labels (no "Money:", no energy
    // numbers, no key hints on the toolbar: the hint row has them); else icon buttons; else two
    // rows of the compact labels (larger text on a small screen).
    let bar_outer = Rect::new(12.0, 10.0, screen.width - 24.0, 0.0);
    let inner_width = bar_outer.width - 24.0;
    let button_height = ui.button_height(13.0).min(ROW);
    let mut layout = None;
    // The last entry is the fallback when nothing fits on one row: compact labels on two rows.
    // A player who asked for larger text keeps the words (and gets the two rows) rather than
    // bare icons.
    let icons = ui.text_scale() <= 1.0;
    for (density, last) in
        [(Density::Full, false), (Density::Compact, false), (Density::Icons, false), (Density::Compact, true)]
    {
        if density == Density::Icons && !icons {
            continue;
        }
        let stats = stats(view, density != Density::Full, lang, ui.skin().layout.clock);
        let stat_sizes: Vec<(f32, f32)> = stats.iter().map(|stat| (stat_width(ui, stat), ROW)).collect();
        let labels = toolbar(view, device, density, lang, ui.skin().layout.toolbar);
        let widths: Vec<f32> =
            labels.iter().map(|tool| ui.button_width(&Button::new(&tool.label).icon(tool.icon))).collect();
        let toolbar_width = widths.iter().sum::<f32>() + 6.0 * widths.len().saturating_sub(1) as f32;
        let stats_width: f32 =
            stat_sizes.iter().map(|(w, _)| w).sum::<f32>() + STAT_GAP * stat_sizes.len().saturating_sub(1) as f32;
        let one_row = stats_width + 24.0 + toolbar_width <= inner_width;
        if one_row || last {
            layout = Some((stats, stat_sizes, labels, widths, toolbar_width, one_row));
            break;
        }
    }
    let Some((stats, stat_sizes, labels, widths, toolbar_width, one_row)) = layout else {
        return (0.0, screen.height);
    };
    let stats_area_width = if one_row { inner_width - toolbar_width - 24.0 } else { inner_width };
    let flow = Flow::layout(
        Rect::new(bar_outer.x + 12.0, bar_outer.y + 8.0, stats_area_width, 0.0),
        &stat_sizes,
        STAT_GAP,
        2.0,
        Align::Start,
    );
    let sizes: Vec<(f32, f32)> = widths.iter().map(|w| (*w, button_height)).collect();
    // Two rows: stats first, the toolbar under them.
    let wrapped_toolbar = Flow::layout(Rect::new(0.0, 0.0, inner_width, 0.0), &sizes, 6.0, 4.0, Align::End);
    let content_height = if one_row { flow.height.max(ROW) } else { flow.height + 6.0 + wrapped_toolbar.height };
    // The skin can put the HUD at the bottom, above the host's on-screen controls.
    let hud_bottom = ui.skin().layout.hud_bottom;
    let bar_y =
        if hud_bottom { (ui.safe_area().bottom() - 10.0 - content_height - 16.0).max(10.0) } else { bar_outer.y };
    let shift = bar_y - bar_outer.y;
    let bar = Rect::new(bar_outer.x, bar_y, bar_outer.width, content_height + 16.0);
    ui.skinned_panel(Part::Hud, bar, colors.hud, colors.hud_border, 10.0, true);
    for (stat, rect) in stats.iter().zip(&flow.items) {
        draw_stat(ui, view, images, rect.offset(0.0, shift), stat);
    }
    let toolbar_origin = if one_row {
        Rect::new(
            bar.right() - 12.0 - toolbar_width,
            bar.y + 8.0 + (content_height - button_height) / 2.0,
            toolbar_width,
            0.0,
        )
    } else {
        Rect::new(bar.x + 12.0, bar.y + 8.0 + flow.height + 6.0, inner_width, 0.0)
    };
    let toolbar = Flow::layout(toolbar_origin, &sizes, 6.0, 4.0, Align::End);
    for (tool, rect) in labels.iter().zip(&toolbar.items) {
        let button = Button::new(&tool.label).icon(tool.icon).skin_icon(tool.key).focusable(false);
        if ui.button(WidgetId::new("hud").with(tool.key), *rect, button) {
            actions.push(match tool.key {
                "inventory" => GameAction::TogglePanel(Panel::Inventory),
                "quests" => GameAction::TogglePanel(Panel::Quests),
                "craft" => GameAction::TogglePanel(Panel::Crafting),
                "goals" => GameAction::TogglePanel(Panel::Goals),
                "mail" => GameAction::TogglePanel(Panel::Mail),
                "sleep" => GameAction::Command(Command::Sleep),
                _ => GameAction::OpenMenu,
            });
        }
        // The envelope's badge: letters not read yet.
        if tool.key == "mail" && view.overlay.unread_mail > 0 {
            let count = num(view.overlay.unread_mail);
            let radius = (ui.measure(&count, 10.5, FontId::Bold) / 2.0 + 4.0).max(8.0);
            let (cx, cy) = (rect.right() - 3.0, rect.y + 3.0);
            let badge = Rect::new(cx - radius, cy - 8.0, radius * 2.0, 16.0);
            ui.list_mut().fill_round_rect(badge, 8.0, colors.error);
            ui.label(badge, &count, 10.5, FontId::Bold, Color::rgb(0xff, 0xff, 0xff), Align::Center);
        }
    }

    // Everything below sits above the host's on-screen controls (and above a bottom HUD).
    let safe = ui.safe_area();
    let floor = if hud_bottom { bar.y - 8.0 } else { safe.bottom() - 10.0 };
    // ── Controls hint row ── (not on touch screens: their controls are on screen)
    let mut above_hints = floor;
    if device != InputDevice::Touch {
        above_hints = hint_row(ui, view, device, lang, safe, floor);
    }

    // ── Creator game panels ──
    // Their texts may carry placeholders (M4: `{player}`, `{var:name}`…).
    let fill = |text: &str| farm_sim::substitution::fill(view.content, view.state, text).into_owned();
    let filled: Vec<_> = view
        .panels
        .iter()
        .filter(|panel| !panel.hidden)
        .map(|panel| {
            let mut panel = panel.clone();
            panel.title = fill(&panel.title);
            for entry in &mut panel.entries {
                entry.text = fill(&entry.text);
            }
            panel
        })
        .collect();
    let visible: Vec<_> = filled.iter().collect();
    if !visible.is_empty() {
        let mut cards = Vec::new();
        for panel in &visible {
            let mut width = ui.measure(&panel.title, 13.5, FontId::Bold) + 20.0;
            let mut entries = Vec::new();
            for entry in &panel.entries {
                let entry_width = if entry.action_id.is_some() {
                    ui.button_width(&Button::new(&entry.text).size(12.0))
                } else {
                    ui.measure(&entry.text, 13.0, FontId::Regular)
                };
                entries.push(entry_width);
                width += 12.0 + entry_width;
            }
            cards.push((width, entries));
        }
        let sizes: Vec<(f32, f32)> = cards.iter().map(|(width, _)| (width.min(screen.width - 48.0), 38.0)).collect();
        let flow = Flow::layout(Rect::new(24.0, 0.0, screen.width - 48.0, 0.0), &sizes, 8.0, 8.0, Align::Center);
        let top = above_hints - flow.height;
        for ((panel, (_, entries)), rect) in visible.iter().zip(&cards).zip(&flow.items) {
            let rect = rect.offset(0.0, top);
            ui.skinned_panel(Part::Panel, rect, colors.panel, colors.panel_border, 8.0, false);
            let mut inner = rect.inset_xy(10.0, 0.0);
            let title_width = ui.measure(&panel.title, 13.5, FontId::Bold);
            let title = inner.cut_left(title_width);
            ui.label(title, &panel.title, 13.5, FontId::Bold, colors.text, Align::Start);
            for (index, (entry, width)) in panel.entries.iter().zip(entries).enumerate() {
                inner.cut_left(12.0);
                let slot = inner.cut_left(*width);
                match &entry.action_id {
                    Some(action_id) => {
                        let height = ui.button_height(12.0).min(slot.height - 8.0);
                        let button_rect = slot.centered(slot.width, height);
                        let id = WidgetId::new("panel").with(&panel.id).with(index);
                        let button = Button::new(&entry.text).size(12.0).enabled(entry.enabled).focusable(false);
                        if ui.button(id, button_rect, button) {
                            actions.push(GameAction::Command(Command::PerformAction { action_id: action_id.clone() }));
                        }
                    }
                    None => {
                        ui.label(slot, &entry.text, 13.0, FontId::Regular, colors.text, Align::Start);
                    }
                }
            }
        }
        above_hints = top - 8.0;
    }
    // A bottom HUD leaves the top of the screen to the toasts.
    let top_edge = if hud_bottom { 0.0 } else { bar.bottom() };

    // ── "Made with" credit ──
    if view.show_made_with {
        let text = lang.tr("hud.madeWith");
        let width = ui.measure(text, 11.0, FontId::Regular) + 16.0;
        let rect = Rect::new(screen.right() - 12.0 - width, above_hints - 18.0, width, 18.0);
        ui.list_mut().fill_round_rect(rect, 5.0, fade(colors.hud, 0.75));
        ui.label(rect, text, 11.0, FontId::Regular, colors.muted, Align::Center);
    }
    (top_edge, above_hints)
}

/// The controls hint row with its bottom at `floor`; returns the y just above it.
fn hint_row(ui: &mut Ui, view: &GameView<'_>, device: InputDevice, lang: Lang, safe: Rect, floor: f32) -> f32 {
    let colors = ui.theme().colors;
    let rules = farm_sim::schema::Rules::of(&view.content.settings);
    let mut hints: Vec<(String, String)> = [
        BindAction::MoveUp,
        BindAction::Interact,
        BindAction::Water,
        BindAction::Till,
        BindAction::Axe,
        BindAction::Pickaxe,
        BindAction::Scythe,
        BindAction::Craft,
        BindAction::Sleep,
        BindAction::Inventory,
        BindAction::Quests,
        BindAction::Menu,
    ]
    .iter()
    // A game without sleep or farming (#243) does not hint at their keys.
    .filter(|action| match action {
        BindAction::Sleep => rules.can_sleep,
        BindAction::Water | BindAction::Till => rules.farming,
        _ => true,
    })
    .map(|action| (prompt(view, device, *action, lang), action.hint(lang).to_owned()))
    .collect();
    // The game's own screens and inputs, with the key or button of the device in use.
    for hint in view.hints {
        let key = match device {
            InputDevice::Gamepad => hint.button.map(|button| button.label().to_owned()),
            InputDevice::Touch => None,
            _ => hint.key.as_deref().map(|key| crate::settings::key_label_in(key, lang)),
        };
        if let Some(key) = key {
            hints.push((key, hint.label.clone()));
        }
    }
    let hint_sizes: Vec<(f32, f32)> = hints
        .iter()
        .map(|(key, label)| (ui.keycap_width(key) + 5.0 + ui.measure(label, 12.0, FontId::Regular), 22.0))
        .collect();
    let max_hint_width = (safe.width - 48.0).min(1100.0);
    let hint_flow =
        Flow::layout(Rect::new(0.0, 0.0, max_hint_width - 24.0, 0.0), &hint_sizes, 14.0, 4.0, Align::Center);
    let pill = Rect::new(
        (safe.width - hint_flow.width - 24.0) / 2.0,
        floor - hint_flow.height - 12.0,
        hint_flow.width + 24.0,
        hint_flow.height + 12.0,
    );
    if !ui.skin_part(Part::Hud, pill) {
        ui.panel(pill, fade(colors.hud, 0.9), colors.hud_border, 8.0, false);
    }
    let origin_x = pill.x + 12.0 - (max_hint_width - 24.0 - hint_flow.width) / 2.0;
    for ((key, label), item) in hints.iter().zip(&hint_flow.items) {
        let item = item.offset(origin_x, pill.y + 6.0);
        let key_width = ui.keycap(item.x, item.y + item.height / 2.0, key, true);
        let text = Rect::new(item.x + key_width + 5.0, item.y, item.width - key_width - 5.0, item.height);
        ui.label(text, label, 12.0, FontId::Regular, colors.muted, Align::Start);
    }
    pill.y - 8.0
}
