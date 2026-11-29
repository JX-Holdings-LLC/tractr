//! Lays out and draws a screen's widget tree ([`farm_runtime::screens`]) with the game's own
//! widgets: script screens (#240) and the screens of a game's own interface (`UiScreen`) share
//! it. Text sizes, contrast and focus come from the game's theme and accessibility settings
//! like every other screen.
//!
//! Layout is two steps. [`Painter::height`] says how tall a widget is at a width, and
//! [`Painter::draw`] draws it into the rectangle it was given:
//!
//! - a **column** stacks its children at the height they need; a child with `grow` takes the
//!   room left over when the column is taller than its content;
//! - a **row** gives a child its `width`, its natural width with `fit`, or a share of what is
//!   left (weighted by `grow`); children sit centred in the row's height unless `align` says
//!   otherwise, and containers stretch to it;
//! - a **grid** has cells of equal width, each row as tall as its tallest cell;
//! - a **layer** pins each child by `anchor`, `x` and `y`.
//!
//! What the player chose comes back as action texts ([`Painted`]); the tooltip of the widget
//! under the pointer or the focus is drawn by the caller, above everything else
//! ([`draw_tooltip`]).

use super::{draw_item_art, draw_sprite, ItemArt};
use crate::icons::{self, Icon};
use crate::layout::{Align, RectExt};
use crate::skin::{self, Part, SkinImage};
use crate::theme::{fade, mix};
use crate::ui::{HitKind, Interaction, Ui, WidgetId};
use crate::widgets::Button;
use farm_render::{resolve_visual, Color, DrawCmd, FontId, ImageStore, Rect, Sampling, TextAlign};
use farm_runtime::screens::{Alignment, Anchor, ScreenWidget, TextSize, WidgetKind};
use farm_sim::schema::{GameContent, VisualRef};

/// The art and content a screen draws from.
#[derive(Debug, Clone, Copy)]
pub struct ScreenArt<'a> {
    pub art: ItemArt<'a>,
    pub content: &'a GameContent,
}

/// What happened on a screen this frame.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Painted {
    /// The actions of the widgets the player chose, in order.
    pub actions: Vec<String>,
    /// The `focusAction` of the slot under the focus or the pointer.
    pub focus_actions: Vec<String>,
    /// The tooltip to show, with the rectangle of its widget.
    pub tooltip: Option<(Rect, String)>,
}

pub(crate) struct Painter<'u, 'a, 'i> {
    pub ui: &'u mut Ui,
    pub art: ScreenArt<'a>,
    pub images: &'i mut ImageStore,
    /// The widget ids of the screen start from this one.
    pub base: WidgetId,
    /// Whether widgets take the keyboard and gamepad focus (not on an overlay).
    pub focusable: bool,
    pub out: Painted,
    next_id: usize,
}

const TEXT: f32 = 14.0;
const SMALL: f32 = 12.5;
const LARGE: f32 = 17.0;
const BUTTON: f32 = 13.0;
const SLOT_GAP: f32 = 6.0;
const LIST_GAP: f32 = 4.0;
const ICON: f32 = 20.0;

fn text_size(size: TextSize) -> f32 {
    match size {
        TextSize::Small => SMALL,
        TextSize::Normal => TEXT,
        TextSize::Large => LARGE,
        TextSize::Pixels(px) => px,
    }
}

/// Containers stretch across a row; everything else sits centred in it.
fn is_container(kind: &WidgetKind) -> bool {
    matches!(
        kind,
        WidgetKind::Column { .. }
            | WidgetKind::Row { .. }
            | WidgetKind::Grid { .. }
            | WidgetKind::Box { .. }
            | WidgetKind::Layer { .. }
            | WidgetKind::List { .. }
    )
}

/// Where a rectangle of `width` × `height` pinned by `anchor` sits in `area`.
pub(crate) fn anchored(area: Rect, anchor: Anchor, width: f32, height: f32, x: f32, y: f32) -> Rect {
    if anchor == Anchor::Fill {
        return Rect::new(area.x + x, area.y + y, area.width, area.height);
    }
    let (horizontal, vertical) = anchor.axes();
    let left = match horizontal {
        Alignment::Start => area.x,
        Alignment::Center => area.x + (area.width - width) / 2.0,
        Alignment::End => area.right() - width,
    };
    let top = match vertical {
        Alignment::Start => area.y,
        Alignment::Center => area.y + (area.height - height) / 2.0,
        Alignment::End => area.bottom() - height,
    };
    Rect::new(left + x, top + y, width, height)
}

impl<'u, 'a, 'i> Painter<'u, 'a, 'i> {
    pub fn new(ui: &'u mut Ui, art: ScreenArt<'a>, images: &'i mut ImageStore, base: WidgetId) -> Self {
        Self { ui, art, images, base, focusable: true, out: Painted::default(), next_id: 0 }
    }

    fn id(&mut self) -> WidgetId {
        self.next_id += 1;
        self.base.with(self.next_id)
    }

    fn color(&self, name: Option<&str>, fallback: Color) -> Color {
        name.and_then(|name| skin::widget_color(self.ui.theme(), name)).unwrap_or(fallback)
    }

    /// The image piece of an asset (its first frame, or frame `frame` of a sheet).
    fn image(&mut self, asset: &str, frame: u32) -> Option<SkinImage> {
        let visual = VisualRef { asset_id: asset.to_owned(), ..Default::default() };
        let mut sprite = resolve_visual(self.art.art.assets, Some(&visual), 0.0, "down", true)?;
        if frame > 0 {
            sprite.frame = f64::from(frame);
            sprite.source_x = None;
        }
        let image = self.images.get_shared(&sprite.image_url)?;
        let (width, height) = self.images.size(image)?;
        let (width, height) = (f64::from(width), f64::from(height));
        let sw = if sprite.frame_width > 0.0 { sprite.frame_width } else { width };
        let sh = if sprite.frame_height > 0.0 { sprite.frame_height } else { height };
        let sx = sprite.source_x.unwrap_or(sprite.frame * sw);
        let sy = sprite.source_y.unwrap_or(sprite.row * sh);
        if sw <= 0.0 || sh <= 0.0 || sx < 0.0 || sy < 0.0 || sx + sw > width || sy + sh > height {
            return None;
        }
        Some(SkinImage {
            image,
            src: Rect::new(sx as f32, sy as f32, sw as f32, sh as f32),
            sampling: if self.art.art.pixel_art { Sampling::Nearest } else { Sampling::Smooth },
        })
    }

    /// The size an image widget takes: its `width` and `height`, the other side keeping the
    /// picture's shape, else the picture's own pixels.
    fn image_size(&mut self, asset: &str, frame: u32, width: Option<f32>, height: Option<f32>) -> (f32, f32) {
        let (sw, sh) = self.image(asset, frame).map_or((32.0, 32.0), |image| (image.src.width, image.src.height));
        match (width, height) {
            (Some(w), Some(h)) => (w, h),
            (Some(w), None) => (w, w * sh / sw),
            (None, Some(h)) => (h * sw / sh, h),
            (None, None) => (sw, sh),
        }
    }

    fn draw_image(&mut self, image: &SkinImage, rect: Rect, stretch: bool, opacity: f32, tint: Option<Color>) {
        let dst = if stretch {
            rect
        } else {
            let scale = (rect.width / image.src.width).min(rect.height / image.src.height);
            rect.centered(image.src.width * scale, image.src.height * scale)
        };
        self.ui.list_mut().push(DrawCmd::Image {
            image: image.image,
            src: image.src,
            dst,
            opacity,
            sampling: image.sampling,
            tint,
        });
    }

    fn button_of<'b>(
        label: &'b str,
        primary: bool,
        enabled: bool,
        icon: Option<&'b str>,
        keycap: Option<&'b str>,
    ) -> Button<'b> {
        let mut button = Button::new(label).enabled(enabled).size(BUTTON);
        if primary {
            button = button.primary();
        }
        if let Some(name) = icon {
            // The skin's icon of that name where it has one, else the built-in one.
            button = button.icon(Icon::from_name(name).unwrap_or(Icon::Star)).skin_icon(name);
        }
        if let Some(key) = keycap {
            button = button.keycap(key);
        }
        button
    }

    // ── Measuring ──────────────────────────────────────────────────────

    /// The width a widget takes when nothing gives it one.
    pub fn natural_width(&mut self, widget: &ScreenWidget) -> f32 {
        if let Some(width) = widget.props.width {
            return width;
        }
        match &widget.kind {
            WidgetKind::Text { text, bold, size, .. } => {
                let font = if *bold { FontId::Bold } else { FontId::Regular };
                text.split('\n').map(|line| self.ui.measure(line, text_size(*size), font)).fold(0.0, f32::max).ceil()
            }
            WidgetKind::Heading { text } => self.ui.measure(&text.to_uppercase(), 11.5, FontId::Bold).ceil(),
            WidgetKind::Column { children, padding, .. } | WidgetKind::Box { children, padding, .. } => {
                children.iter().map(|child| self.natural_width(child)).fold(0.0, f32::max) + padding * 2.0
            }
            WidgetKind::Row { children, gap, padding } => {
                let widths: f32 = children.iter().map(|child| self.natural_width(child)).sum();
                widths + gap * children.len().saturating_sub(1) as f32 + padding * 2.0
            }
            WidgetKind::Grid { children, columns, gap } => {
                let cell = children.iter().map(|child| self.natural_width(child)).fold(0.0, f32::max);
                let columns = *columns as f32;
                cell * columns + gap * (columns - 1.0)
            }
            WidgetKind::Layer { children } => {
                children.iter().map(|child| self.natural_width(child) + child.props.x.abs()).fold(0.0, f32::max)
            }
            WidgetKind::Spacer { size } => *size,
            WidgetKind::Divider => 24.0,
            WidgetKind::Image { asset, frame, .. } => self.image_size(asset, *frame, None, widget.props.height).0,
            WidgetKind::Icon { .. } => widget.props.height.unwrap_or(ICON),
            WidgetKind::List { .. } => 260.0,
            WidgetKind::Slots { slots, columns, size } => {
                let columns = (*columns as usize).min(slots.len().max(1)) as f32;
                columns * (size + SLOT_GAP) - SLOT_GAP
            }
            WidgetKind::Tabs { tabs, .. } => {
                let widths: f32 =
                    tabs.iter().map(|tab| self.ui.button_width(&Button::new(&tab.label).size(BUTTON))).sum();
                widths + 6.0 * tabs.len().saturating_sub(1) as f32
            }
            WidgetKind::Button { label, primary, enabled, icon, image, keycap, .. } => match image {
                Some(asset) => self.image_size(asset, 0, None, widget.props.height).0,
                None => {
                    let button = Self::button_of(label, *primary, *enabled, icon.as_deref(), keycap.as_deref());
                    self.ui.button_width(&button)
                }
            },
            WidgetKind::Item { item_id, quantity } => {
                let name = super::item_name(self.art.content, item_id);
                let extra =
                    if *quantity > 1 { format!(" \u{00d7}{}", crate::format::num(*quantity)) } else { String::new() };
                44.0 + self.ui.measure(&format!("{name}{extra}"), TEXT, FontId::Regular).ceil()
            }
            WidgetKind::Portrait { npc_id, .. } => {
                let name = self.npc_name(npc_id);
                62.0 + self.ui.measure(&name, 15.0, FontId::Bold).ceil()
            }
            WidgetKind::Progress { .. } => 120.0,
        }
    }

    fn npc_name(&self, npc_id: &str) -> String {
        self.art
            .content
            .npcs
            .iter()
            .find(|npc| npc.id == npc_id)
            .map_or_else(|| npc_id.to_owned(), |npc| npc.name.clone())
    }

    /// The widths of a row's children in `inner` (the row without its padding).
    fn row_widths(&mut self, children: &[ScreenWidget], inner: f32, gap: f32) -> Vec<f32> {
        let room = inner - gap * children.len().saturating_sub(1) as f32;
        let mut widths = vec![0.0f32; children.len()];
        let mut weights = vec![0.0f32; children.len()];
        let mut fixed = 0.0;
        for (index, child) in children.iter().enumerate() {
            let grow = child.props.grow;
            let spacer = matches!(child.kind, WidgetKind::Spacer { .. });
            if child.props.width.is_some() || child.props.fit || grow == Some(0.0) || (spacer && grow.is_none()) {
                widths[index] = self.natural_width(child).min(room.max(0.0));
                fixed += widths[index];
            } else {
                weights[index] = grow.unwrap_or(1.0);
            }
        }
        let total: f32 = weights.iter().sum();
        let left = (room - fixed).max(0.0);
        if total > 0.0 {
            for (width, weight) in widths.iter_mut().zip(&weights) {
                if *weight > 0.0 {
                    *width = left * weight / total;
                }
            }
        }
        widths
    }

    /// The width a column gives a child.
    fn column_child_width(&mut self, child: &ScreenWidget, inner: f32) -> f32 {
        if child.props.width.is_some() || child.props.fit || child.props.align.is_some() {
            self.natural_width(child).min(inner)
        } else {
            inner
        }
    }

    /// The height of children stacked in a column `inner` wide.
    fn column_height(&mut self, children: &[ScreenWidget], inner: f32, gap: f32) -> f32 {
        let mut total = 0.0;
        for child in children {
            let width = self.column_child_width(child, inner);
            total += self.height(child, width);
        }
        total + gap * children.len().saturating_sub(1) as f32
    }

    /// The height a widget takes at `width`.
    pub fn height(&mut self, widget: &ScreenWidget, width: f32) -> f32 {
        if let Some(height) = widget.props.height {
            return height;
        }
        match &widget.kind {
            WidgetKind::Text { text, bold, size, .. } => {
                let font = if *bold { FontId::Bold } else { FontId::Regular };
                // An empty text still holds its line, so a row does not jump when it fills in.
                text.split('\n')
                    .map(|line| {
                        self.ui
                            .paragraph_height(line, text_size(*size), font, width)
                            .max(self.ui.line_height(text_size(*size)))
                    })
                    .sum()
            }
            WidgetKind::Heading { .. } => self.ui.line_height(11.5) + 6.0,
            WidgetKind::Column { children, gap, padding } | WidgetKind::Box { children, gap, padding, .. } => {
                self.column_height(children, width - padding * 2.0, *gap) + padding * 2.0
            }
            WidgetKind::Row { children, gap, padding } => {
                let widths = self.row_widths(children, width - padding * 2.0, *gap);
                let mut tallest: f32 = 0.0;
                for (child, child_width) in children.iter().zip(widths) {
                    tallest = tallest.max(self.height(child, child_width));
                }
                tallest + padding * 2.0
            }
            WidgetKind::Grid { children, columns, gap } => {
                let columns = (*columns as usize).max(1);
                let cell = (width - gap * (columns as f32 - 1.0)) / columns as f32;
                let mut total = 0.0;
                for line in children.chunks(columns) {
                    let mut tallest: f32 = 0.0;
                    for child in line {
                        tallest = tallest.max(self.height(child, cell));
                    }
                    total += tallest;
                }
                total + gap * children.len().div_ceil(columns).saturating_sub(1) as f32
            }
            WidgetKind::Layer { children } => {
                let mut tallest: f32 = 0.0;
                for child in children {
                    let child_width =
                        if child.props.anchor == Anchor::Fill { width } else { self.natural_width(child).min(width) };
                    tallest = tallest.max(self.height(child, child_width) + child.props.y.abs());
                }
                tallest
            }
            WidgetKind::Spacer { size } => *size,
            WidgetKind::Divider => 9.0,
            WidgetKind::Image { asset, frame, .. } => {
                let (natural, _) = self.image_size(asset, *frame, None, None);
                self.image_size(asset, *frame, Some(width.min(widget.props.width.unwrap_or(natural))), None).1
            }
            WidgetKind::Icon { .. } => widget.props.width.unwrap_or(ICON),
            WidgetKind::List { items } => {
                let title = self.ui.line_height(TEXT);
                let detail = self.ui.line_height(SMALL);
                let rows: f32 =
                    items.iter().map(|row| title + if row.detail.is_some() { detail } else { 0.0 } + 16.0).sum();
                rows + LIST_GAP * items.len().saturating_sub(1) as f32
            }
            WidgetKind::Slots { slots, columns, size } => {
                let rows = slots.len().div_ceil((*columns as usize).max(1));
                (rows as f32 * (size + SLOT_GAP) - SLOT_GAP).max(0.0)
            }
            WidgetKind::Tabs { .. } => self.ui.button_height(BUTTON),
            WidgetKind::Button { image, .. } => match image {
                Some(asset) => self.image_size(asset, 0, widget.props.width, None).1,
                None => self.ui.button_height(BUTTON),
            },
            WidgetKind::Item { .. } => 40.0,
            WidgetKind::Portrait { .. } => 56.0,
            WidgetKind::Progress { label, .. } => {
                10.0 + if label.is_some() { self.ui.line_height(SMALL) + 2.0 } else { 0.0 }
            }
        }
    }

    // ── Drawing ────────────────────────────────────────────────────────

    fn interact(&mut self, rect: Rect, enabled: bool, default_focus: bool) -> Interaction {
        let id = self.id();
        if !enabled {
            return Interaction::default();
        }
        if default_focus && self.focusable {
            self.ui.interact_default(id, rect, HitKind::Button)
        } else {
            self.ui.interact(id, rect, HitKind::Button, self.focusable)
        }
    }

    /// Remembers `tooltip` when its widget is under the pointer or holds the shown focus.
    fn offer_tooltip(&mut self, tooltip: Option<&str>, rect: Rect, state: &Interaction) {
        if let Some(text) = tooltip.filter(|_| state.hovered || state.focus_visible) {
            self.out.tooltip = Some((rect, text.to_owned()));
        }
    }

    fn act(&mut self, action: &str) {
        self.out.actions.push(action.to_owned());
    }

    fn children_column(&mut self, children: &[ScreenWidget], area: Rect, gap: f32) {
        let mut heights = Vec::with_capacity(children.len());
        let mut widths = Vec::with_capacity(children.len());
        for child in children {
            let width = self.column_child_width(child, area.width);
            heights.push(self.height(child, width));
            widths.push(width);
        }
        // Room left over goes to the children that grow.
        let used: f32 = heights.iter().sum::<f32>() + gap * children.len().saturating_sub(1) as f32;
        let weights: f32 = children.iter().filter_map(|child| child.props.grow).sum();
        if weights > 0.0 && area.height > used {
            for (child, height) in children.iter().zip(heights.iter_mut()) {
                *height += (area.height - used) * child.props.grow.unwrap_or(0.0) / weights;
            }
        }
        let mut y = area.y;
        for ((child, width), height) in children.iter().zip(widths).zip(heights) {
            let x = match child.props.align {
                Some(Alignment::Center) => area.x + (area.width - width) / 2.0,
                Some(Alignment::End) => area.right() - width,
                _ => area.x,
            };
            self.draw(child, Rect::new(x, y, width, height));
            y += height + gap;
        }
    }

    /// Draws the frame of a box: a skin part, an image asset in nine parts, or its colours.
    #[allow(clippy::too_many_arguments)]
    fn frame(
        &mut self,
        rect: Rect,
        frame: Option<&str>,
        edge: f32,
        scale: f32,
        background: Option<&str>,
        border: Option<&str>,
        radius: f32,
    ) {
        let colors = self.ui.theme().colors;
        let fill = background.and_then(|name| skin::widget_color(self.ui.theme(), name));
        let line = border.and_then(|name| skin::widget_color(self.ui.theme(), name));
        match frame {
            Some("none") => {}
            Some(name) => {
                if let Some(part) = Part::from_key(name) {
                    if !self.ui.skin_part(part, rect) {
                        // The built-in look of that part.
                        let (themed_fill, themed_border) = match part {
                            Part::Panel | Part::Dialogue | Part::Tooltip => (colors.panel, colors.panel_border),
                            Part::Hud => (colors.hud, colors.hud_border),
                            Part::Slot | Part::PortraitFrame => (colors.row, colors.row_border),
                            _ => (colors.button, colors.button_border),
                        };
                        self.ui.bordered(rect, radius, fill.unwrap_or(themed_fill), line.unwrap_or(themed_border));
                    }
                    return;
                }
                let assets = self.art.art.assets;
                match skin::asset_nine_slice(assets, name, edge, scale, self.images, self.art.art.pixel_art) {
                    Some(slice) => {
                        skin::draw_nine_slice(self.ui.list_mut(), &slice, rect);
                        return;
                    }
                    // Missing art: the colours, else the panel look, so the box is still there.
                    None if fill.is_none() && line.is_none() => {
                        self.ui.bordered(rect, radius, colors.panel, colors.panel_border);
                        return;
                    }
                    None => {}
                }
            }
            None => {}
        }
        if let Some(fill) = fill {
            self.ui.list_mut().fill_round_rect(rect, radius, fill);
        }
        if let Some(line) = line {
            self.ui.list_mut().stroke_round_rect(rect.inset(0.5), radius, line, 1.0);
        }
    }

    /// Draws `widget` into `rect`.
    pub fn draw(&mut self, widget: &ScreenWidget, rect: Rect) {
        let colors = self.ui.theme().colors;
        let tooltip = widget.props.tooltip.as_deref();
        let interactive = matches!(
            widget.kind,
            WidgetKind::Button { .. } | WidgetKind::Slots { .. } | WidgetKind::List { .. } | WidgetKind::Tabs { .. }
        ) || matches!(&widget.kind, WidgetKind::Image { action: Some(_), .. });
        // A widget that takes no input still hears the pointer for its tooltip. Registered
        // before its children, so theirs come first.
        if tooltip.is_some() && !interactive {
            let id = self.id();
            let state = self.ui.interact(id, rect, HitKind::Button, false);
            self.offer_tooltip(tooltip, rect, &state);
        }
        match &widget.kind {
            WidgetKind::Text { text, muted, bold, size, color, align } => {
                let font = if *bold { FontId::Bold } else { FontId::Regular };
                let fallback = if *muted { colors.muted } else { colors.text };
                let color = self.color(color.as_deref(), fallback);
                let align = match align {
                    Alignment::Start => TextAlign::Left,
                    Alignment::Center => TextAlign::Center,
                    Alignment::End => TextAlign::Right,
                };
                let size = text_size(*size);
                // Centred in a taller rectangle (a row's height, a fixed height).
                let mut needed = 0.0;
                for line in text.split('\n') {
                    needed += self.ui.paragraph_height(line, size, font, rect.width).max(self.ui.line_height(size));
                }
                let mut y = rect.y + ((rect.height - needed) / 2.0).max(0.0);
                for line in text.split('\n') {
                    let height = self.ui.paragraph(rect.x, y, rect.width, line, size, font, color, align);
                    y += height.max(self.ui.line_height(size));
                }
            }
            WidgetKind::Heading { text } => {
                self.ui.section(rect, rect.y, text, None);
            }
            WidgetKind::Column { children, gap, padding } => {
                self.children_column(children, rect.inset(*padding), *gap);
            }
            WidgetKind::Box { children, padding, gap, frame, edge, scale, background, border, radius } => {
                self.frame(rect, frame.as_deref(), *edge, *scale, background.as_deref(), border.as_deref(), *radius);
                self.children_column(children, rect.inset(*padding), *gap);
            }
            WidgetKind::Row { children, gap, padding } => {
                let area = rect.inset(*padding);
                let widths = self.row_widths(children, area.width, *gap);
                let mut x = area.x;
                for (child, width) in children.iter().zip(widths) {
                    let height = self.height(child, width).min(area.height.max(0.0));
                    let align =
                        child.props.align.or(if is_container(&child.kind) { None } else { Some(Alignment::Center) });
                    let child_rect = match align {
                        None => Rect::new(x, area.y, width, area.height),
                        Some(Alignment::Start) => Rect::new(x, area.y, width, height),
                        Some(Alignment::Center) => Rect::new(x, area.y + (area.height - height) / 2.0, width, height),
                        Some(Alignment::End) => Rect::new(x, area.bottom() - height, width, height),
                    };
                    self.draw(child, child_rect);
                    x += width + gap;
                }
            }
            WidgetKind::Grid { children, columns, gap } => {
                let columns = (*columns as usize).max(1);
                let cell = (rect.width - gap * (columns as f32 - 1.0)) / columns as f32;
                let mut y = rect.y;
                for line in children.chunks(columns) {
                    let mut tallest: f32 = 0.0;
                    for child in line {
                        tallest = tallest.max(self.height(child, cell));
                    }
                    for (column, child) in line.iter().enumerate() {
                        self.draw(child, Rect::new(rect.x + column as f32 * (cell + gap), y, cell, tallest));
                    }
                    y += tallest + gap;
                }
            }
            WidgetKind::Layer { children } => {
                for child in children {
                    let props = &child.props;
                    let child_rect = if props.anchor == Anchor::Fill {
                        anchored(rect, Anchor::Fill, rect.width, rect.height, props.x, props.y)
                    } else {
                        let width = self.natural_width(child).min(rect.width);
                        let height = self.height(child, width);
                        anchored(rect, props.anchor, width, height, props.x, props.y)
                    };
                    self.draw(child, child_rect);
                }
            }
            WidgetKind::Spacer { .. } => {}
            WidgetKind::Divider => {
                let y = rect.y + rect.height / 2.0;
                self.ui.list_mut().line((rect.x, y), (rect.right(), y), colors.panel_border, 1.0);
            }
            WidgetKind::Image { asset, frame, tint, opacity, action } => {
                let state = match action {
                    Some(_) => self.interact(rect, true, widget.props.focus),
                    None => Interaction::default(),
                };
                let tint = tint.as_deref().and_then(|name| skin::widget_color(self.ui.theme(), name));
                let stretch = widget.props.width.is_some() && widget.props.height.is_some();
                match self.image(asset, *frame) {
                    Some(image) => self.draw_image(&image, rect, stretch, *opacity, tint),
                    // Missing art shows where it would be.
                    None => self.ui.list_mut().stroke_round_rect(rect.inset(0.5), 4.0, colors.row_border, 1.0),
                }
                if let Some(action) = action {
                    if state.focus_visible {
                        self.ui.focus_ring(rect, 4.0);
                    }
                    if state.clicked {
                        self.act(action);
                    }
                    self.offer_tooltip(tooltip, rect, &state);
                }
            }
            WidgetKind::Icon { name, color } => {
                let square = rect.centered(rect.width.min(rect.height), rect.width.min(rect.height));
                if !self.ui.skin_icon(name, square) {
                    let color = self.color(color.as_deref(), colors.text);
                    match Icon::from_name(name) {
                        Some(icon) => icons::draw(self.ui.list_mut(), icon, square, color, colors.panel),
                        // An item's art by its id.
                        None => {
                            if let Some(item) = self.art.content.items.iter().find(|item| item.id == *name) {
                                draw_item_art(self.ui, self.images, &self.art.art, self.art.content, item, square);
                            }
                        }
                    }
                }
            }
            WidgetKind::List { items } => {
                let title = self.ui.line_height(TEXT);
                let detail = self.ui.line_height(SMALL);
                let mut y = rect.y;
                for row in items {
                    let height = title + if row.detail.is_some() { detail } else { 0.0 } + 16.0;
                    let row_rect = Rect::new(rect.x, y, rect.width, height);
                    let clickable = row.action.is_some();
                    let state = self.interact(row_rect, clickable, false);
                    let fill = if clickable && (state.hovered || state.focus_visible) {
                        colors.button_hover
                    } else {
                        colors.row
                    };
                    if !self.ui.skin_part(Part::Slot, row_rect) {
                        self.ui.list_mut().fill_round_rect(row_rect, 8.0, fill);
                        self.ui.list_mut().stroke_round_rect(row_rect.inset(0.5), 8.0, colors.row_border, 1.0);
                    } else if clickable && (state.hovered || state.focus_visible) {
                        self.ui.list_mut().fill_round_rect(row_rect, 8.0, fade(colors.button_hover, 0.35));
                    }
                    if state.focus_visible {
                        self.ui.focus_ring(row_rect, 8.0);
                    }
                    let mut inner = row_rect.inset_xy(12.0, 8.0);
                    if let Some(icon) = &row.icon {
                        let tile = inner.cut_left(28.0).centered(28.0, 28.0);
                        if let Some(item) = self.art.content.items.iter().find(|item| item.id == *icon) {
                            draw_item_art(self.ui, self.images, &self.art.art, self.art.content, item, tile);
                        }
                        inner.cut_left(8.0);
                    }
                    let title_rect = Rect::new(inner.x, inner.y, inner.width, title);
                    self.ui.label(title_rect, &row.text, TEXT, FontId::Regular, colors.text, Align::Start);
                    if let Some(text) = &row.detail {
                        let detail_rect = Rect::new(inner.x, inner.y + title, inner.width, detail);
                        self.ui.label(detail_rect, text, SMALL, FontId::Regular, colors.muted, Align::Start);
                    }
                    if state.clicked {
                        if let Some(action) = &row.action {
                            self.act(action);
                        }
                    }
                    self.offer_tooltip(row.tooltip.as_deref().or(tooltip), row_rect, &state);
                    y += height + LIST_GAP;
                }
            }
            WidgetKind::Slots { slots, columns, size } => {
                let columns = (*columns as usize).max(1);
                let size = *size;
                for (index, slot) in slots.iter().enumerate() {
                    let (column, line) = (index % columns, index / columns);
                    let slot_rect = Rect::new(
                        rect.x + column as f32 * (size + SLOT_GAP),
                        rect.y + line as f32 * (size + SLOT_GAP),
                        size,
                        size,
                    );
                    let active = slot.action.is_some() || slot.focus_action.is_some();
                    let state = self.interact(slot_rect, active, widget.props.focus && index == 0);
                    let hot = state.hovered || state.focus_visible;
                    if !self.ui.skin_part(Part::Slot, slot_rect) {
                        let fill = if hot { colors.button_hover } else { colors.row };
                        self.ui.list_mut().fill_round_rect(slot_rect, 6.0, fill);
                        self.ui.list_mut().stroke_round_rect(slot_rect.inset(0.5), 6.0, colors.row_border, 1.0);
                    } else if hot {
                        self.ui.list_mut().fill_round_rect(slot_rect, 6.0, fade(colors.button_hover, 0.35));
                    }
                    if slot.selected {
                        self.ui.list_mut().stroke_round_rect(slot_rect.inset(1.0), 6.0, colors.accent, 2.0);
                    }
                    if state.focus_visible {
                        self.ui.focus_ring(slot_rect, 6.0);
                    }
                    if let Some(item_id) = &slot.item_id {
                        if let Some(item) = self.art.content.items.iter().find(|item| item.id == *item_id) {
                            let art = slot_rect.inset((size * 0.125).round());
                            draw_item_art(self.ui, self.images, &self.art.art, self.art.content, item, art);
                        }
                        if slot.quantity > 1 {
                            let text = crate::format::num(slot.quantity);
                            let line = self.ui.line_height(11.0);
                            let label = Rect::new(slot_rect.x + 3.0, slot_rect.bottom() - line - 1.0, size - 6.0, line);
                            self.ui.label(label, &text, 11.0, FontId::Bold, colors.text, Align::End);
                        }
                    }
                    if state.clicked {
                        if let Some(action) = &slot.action {
                            self.act(action);
                        }
                    }
                    if hot {
                        if let Some(action) = &slot.focus_action {
                            self.out.focus_actions.push(action.clone());
                        }
                    }
                    self.offer_tooltip(slot.tooltip.as_deref(), slot_rect, &state);
                }
            }
            WidgetKind::Tabs { tabs, selected } => {
                let mut x = rect.x;
                for tab in tabs {
                    let mut button = Button::new(&tab.label).size(BUTTON).focusable(self.focusable);
                    if tab.id == *selected {
                        button = button.primary();
                    }
                    let width = self.ui.button_width(&button);
                    let id = self.id();
                    if self.ui.button(id, Rect::new(x, rect.y, width, rect.height), button) {
                        let action = format!("tab:{}", tab.id);
                        self.act(&action);
                    }
                    x += width + 6.0;
                }
            }
            WidgetKind::Button { label, action, primary, enabled, icon, image, keycap } => {
                let state = match image {
                    Some(asset) => {
                        let state = self.interact(rect, *enabled, widget.props.focus);
                        let hot = state.hovered || state.focus_visible;
                        match self.image(asset, 0) {
                            Some(face) => {
                                // The art is the button: brighter under the pointer, darker
                                // while held, faded when it does nothing.
                                let tint =
                                    if state.active { Some(mix(Color::WHITE, Color::BLACK, 0.25)) } else { None };
                                let opacity = if *enabled { 1.0 } else { 0.45 };
                                self.draw_image(&face, rect, true, opacity, tint);
                                if hot && !state.active {
                                    self.ui.list_mut().fill_round_rect(rect, 4.0, fade(Color::WHITE, 0.12));
                                }
                            }
                            None => self.ui.bordered(rect, 6.0, colors.button, colors.button_border),
                        }
                        if state.focus_visible {
                            self.ui.focus_ring(rect, 4.0);
                        }
                        let color = if *enabled { colors.text } else { fade(colors.muted, 0.75) };
                        self.ui.label(rect.inset_xy(6.0, 0.0), label, BUTTON, FontId::Bold, color, Align::Center);
                        state
                    }
                    None => {
                        let mut button = Self::button_of(label, *primary, *enabled, icon.as_deref(), keycap.as_deref())
                            .focusable(self.focusable);
                        if widget.props.focus && self.focusable {
                            button = button.default_focus();
                        }
                        let id = self.id();
                        let clicked = self.ui.button(id, rect, button);
                        let hovered = self.ui.hovered() == Some(id);
                        let focused = self.ui.focused() == Some(id) && self.ui.focus_visible();
                        Interaction { clicked, hovered, focus_visible: focused, ..Interaction::default() }
                    }
                };
                if state.clicked && *enabled {
                    self.act(action);
                }
                self.offer_tooltip(tooltip, rect, &state);
            }
            WidgetKind::Item { item_id, quantity } => {
                let mut inner = rect;
                let tile = inner.cut_left(36.0).centered(32.0, 32.0);
                if let Some(item) = self.art.content.items.iter().find(|item| item.id == *item_id) {
                    draw_item_art(self.ui, self.images, &self.art.art, self.art.content, item, tile);
                }
                inner.cut_left(8.0);
                let name = super::item_name(self.art.content, item_id).to_owned();
                let text =
                    if *quantity > 1 { format!("{name} \u{00d7}{}", crate::format::num(*quantity)) } else { name };
                self.ui.label(inner, &text, TEXT, FontId::Regular, colors.text, Align::Start);
            }
            WidgetKind::Portrait { npc_id, expression } => {
                let npc = self.art.content.npcs.iter().find(|npc| npc.id == *npc_id);
                let name = self.npc_name(npc_id);
                let mut inner = rect;
                let side = rect.height.min(160.0) - 8.0;
                let frame = inner.cut_left(side + 4.0).centered(side, side);
                let framed = self.ui.skin_part(Part::PortraitFrame, frame);
                if !framed {
                    self.ui.list_mut().fill_round_rect(frame, side / 2.0, colors.row);
                    self.ui.list_mut().stroke_round_rect(frame.inset(0.5), side / 2.0, colors.row_border, 1.0);
                }
                let sprite =
                    npc.and_then(|npc| super::dialogue::portrait_sprite_of(&self.art.art, npc, expression.as_deref()));
                let pixel_art = self.art.art.pixel_art;
                let drawn = sprite
                    .is_some_and(|sprite| draw_sprite(self.ui, self.images, &sprite, frame.inset(2.0), pixel_art));
                if !drawn {
                    let initial: String = name.chars().take(1).collect();
                    self.ui.label(frame, &initial, side * 0.42, FontId::Bold, colors.text, Align::Center);
                }
                inner.cut_left(10.0);
                self.ui.label(inner, &name, 15.0, FontId::Bold, colors.text, Align::Start);
            }
            WidgetKind::Progress { value, label, color } => {
                let mut y = rect.y;
                if let Some(label) = label {
                    let height = self.ui.line_height(SMALL);
                    let line = Rect::new(rect.x, y, rect.width, height);
                    self.ui.label(line, label, SMALL, FontId::Regular, colors.muted, Align::Start);
                    y += height + 2.0;
                }
                let color = self.color(color.as_deref(), colors.accent);
                let bar = (rect.bottom() - y).clamp(4.0, 32.0);
                self.ui.progress(Rect::new(rect.x, y, rect.width, bar), *value, color);
            }
        }
    }
}

/// Draws a tooltip beside the widget at `anchor`: under it, or above it when there is no room.
pub(crate) fn draw_tooltip(ui: &mut Ui, anchor: Rect, text: &str) {
    let colors = ui.theme().colors;
    let screen = ui.screen();
    let width = text
        .split('\n')
        .map(|line| ui.measure(line, SMALL, FontId::Regular))
        .fold(0.0, f32::max)
        .ceil()
        .clamp(40.0, 320.0_f32.min(screen.width - 32.0));
    let mut height = 0.0;
    for line in text.split('\n') {
        height += ui.paragraph_height(line, SMALL, FontId::Regular, width).max(ui.line_height(SMALL));
    }
    let (card_width, card_height) = (width + 20.0, height + 14.0);
    let x = (anchor.x + (anchor.width - card_width) / 2.0).clamp(8.0, (screen.width - card_width - 8.0).max(8.0));
    let below = anchor.bottom() + 8.0;
    let y = if below + card_height <= screen.height - 8.0 { below } else { (anchor.y - 8.0 - card_height).max(8.0) };
    let card = Rect::new(x, y, card_width, card_height);
    ui.skinned_panel(Part::Tooltip, card, colors.panel, colors.panel_border, 8.0, true);
    let mut line_y = card.y + 7.0;
    for line in text.split('\n') {
        let drawn =
            ui.paragraph(card.x + 10.0, line_y, width, line, SMALL, FontId::Regular, colors.text, TextAlign::Left);
        line_y += drawn.max(ui.line_height(SMALL));
    }
}
