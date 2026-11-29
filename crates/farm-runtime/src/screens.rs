//! What a game screen shows: a small, validated tree of the game interface's own widgets, not
//! raw draw commands, so a screen looks like the rest of the game and inherits its accessibility
//! settings (text size, contrast, reduced motion, focus and keyboard navigation), which the game
//! UI (`farm-ui`) applies when it lays the tree out.
//!
//! Two kinds of screen use the same tree:
//!
//! - a **script screen** (docs/PLUGINS.md "Screens", #240): its `draw(state)` answers one widget
//!   each frame;
//! - a **screen of the game's own** (`UiScreen` in the project): its authored tree is bound to
//!   the running game first ([`crate::screen_bind`]), which fills in texts, repeats rows and
//!   resolves conditions, and answers a tree like a script's.
//!
//! [`parse_screen`] turns the JSON into [`ScreenWidget`]s or says why it can't. The widgets:
//!
//! | Widget | Fields |
//! |---|---|
//! | `text` | `text`, `muted?`, `bold?`, `size?` (`small`, `normal`, `large` or pixels), `color?`, `align?` (`left`, `center`, `right`). A wrapped paragraph. |
//! | `heading` | `text`. A section heading. |
//! | `column` / `row` | `children`, `gap?`, `padding?`. Children stacked down, or side by side. |
//! | `grid` | `children`, `columns`, `gap?`. Children in cells of equal width. |
//! | `box` | `children`, `padding?`, `gap?`, `frame?` (a skin part, an image asset or `none`), `edge?`, `scale?`, `background?`, `border?`, `radius?`. A panel around a column. |
//! | `layer` | `children`. Children placed freely by their `anchor`, `x` and `y`. |
//! | `spacer` | `size?`. Empty room (or the leftover room, with `grow`). |
//! | `divider` | A thin line. |
//! | `image` | `asset`, `frameIndex?`, `tint?`, `opacity?`, `action?`. A picture of the game's art. |
//! | `icon` | `name`, `color?`. A skin icon or a built-in one. |
//! | `list` | `items: [{ text, detail?, icon?, action?, tooltip? }]`. A list of rows; a row with `action` is a button. |
//! | `slots` | `slots: [{ itemId?, quantity?, action?, tooltip?, selected?, focusAction? }]`, `columns?`, `size?`. A grid of item slots. |
//! | `tabs` | `tabs: [{ id, label }]`, `selected`. A tab strip; choosing a tab sends `tab:<id>`. |
//! | `button` | `label`, `action`, `primary?`, `enabled?`, `icon?`, `image?`, `keycap?`. A button; `image` is art for its face. |
//! | `item` | `itemId`, `quantity?`. An item's icon with its name. |
//! | `portrait` | `npcId`, `expression?`. A character's portrait with their name. |
//! | `progress` | `value` (0 to 1), `label?`, `color?`. A bar. |
//!
//! Every widget also takes `width`, `height`, `grow`, `fit`, `align`, `tooltip`, `focus` and, in
//! a `layer`, `anchor`, `x` and `y` ([`WidgetProps`]).
//!
//! Choosing a button, a list row, a slot, a tab or an image with an action reports the action's
//! text: a script screen's `action(action, state)` gets it, and a screen of the game's own runs
//! it as a screen action ([`crate::screen_bind::ScreenAction`]). Every limit ([`ScreenLimits`])
//! is checked; a tree that breaks one is refused as a whole.

use serde::Serialize;
use serde_json::{Map, Value};

/// Bounds on one screen's widget tree.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenLimits {
    /// Widgets, list rows, slots and tabs together.
    pub max_widgets: usize,
    /// Containers inside containers.
    pub max_depth: usize,
    /// Characters of one text.
    pub max_text_chars: usize,
}

impl Default for ScreenLimits {
    fn default() -> Self {
        Self { max_widgets: 512, max_depth: 8, max_text_chars: 2000 }
    }
}

impl ScreenLimits {
    /// The bounds of a screen of the game's own: a creator's tree, bound to the game, may show
    /// a whole inventory or recipe book.
    pub fn authored() -> Self {
        Self { max_widgets: 4000, max_depth: 16, max_text_chars: 4000 }
    }
}

/// A text's size: one of the theme's three, or logical pixels (8 to 96).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum TextSize {
    Small,
    #[default]
    Normal,
    Large,
    Pixels(f32),
}

/// Where something sits along one axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum Alignment {
    #[default]
    Start,
    Center,
    End,
}

/// Where a `layer`'s child (or a whole screen) is pinned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum Anchor {
    #[default]
    TopLeft,
    Top,
    TopRight,
    Left,
    Center,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
    /// The whole area.
    Fill,
}

impl Anchor {
    /// The anchor of a name (`topLeft`, `center`, `fill`…).
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "topLeft" => Self::TopLeft,
            "top" => Self::Top,
            "topRight" => Self::TopRight,
            "left" => Self::Left,
            "center" => Self::Center,
            "right" => Self::Right,
            "bottomLeft" => Self::BottomLeft,
            "bottom" => Self::Bottom,
            "bottomRight" => Self::BottomRight,
            "fill" => Self::Fill,
            _ => return None,
        })
    }

    /// The horizontal and vertical alignment of the anchor (`Fill` is top left).
    pub fn axes(self) -> (Alignment, Alignment) {
        use Alignment::{Center, End, Start};
        match self {
            Self::TopLeft | Self::Fill => (Start, Start),
            Self::Top => (Center, Start),
            Self::TopRight => (End, Start),
            Self::Left => (Start, Center),
            Self::Center => (Center, Center),
            Self::Right => (End, Center),
            Self::BottomLeft => (Start, End),
            Self::Bottom => (Center, End),
            Self::BottomRight => (End, End),
        }
    }
}

/// What every widget takes besides its own fields.
#[derive(Debug, Clone, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct WidgetProps {
    /// A fixed width in logical pixels.
    pub width: Option<f32>,
    /// A fixed height in logical pixels.
    pub height: Option<f32>,
    /// Its share of the room a row or column has left (absent: a row's children share the row
    /// equally, a column's take the height they need).
    pub grow: Option<f32>,
    /// In a row: as wide as its content needs, instead of a share of the row.
    pub fit: bool,
    /// Across its container: at the start, centred or at the end; absent: stretched.
    pub align: Option<Alignment>,
    /// Shown while the pointer is over it or it has the focus.
    pub tooltip: Option<String>,
    /// Takes the focus when the screen opens.
    pub focus: bool,
    /// In a `layer`: where it is pinned.
    pub anchor: Anchor,
    /// In a `layer`: the offset from the anchor.
    pub x: f32,
    pub y: f32,
}

/// A row of a `list`.
#[derive(Debug, Clone, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ListRow {
    pub text: String,
    pub detail: Option<String>,
    /// An item id whose art is shown.
    pub icon: Option<String>,
    pub action: Option<String>,
    pub tooltip: Option<String>,
}

/// A slot of a `slots` grid.
#[derive(Debug, Clone, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Slot {
    pub item_id: Option<String>,
    pub quantity: u32,
    pub action: Option<String>,
    pub tooltip: Option<String>,
    /// Drawn as the chosen one.
    pub selected: bool,
    /// Reported when the slot gets the focus or the pointer (a detail pane follows it).
    pub focus_action: Option<String>,
}

/// A tab of a `tabs` strip.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Tab {
    pub id: String,
    pub label: String,
}

/// One widget of a screen: what it is and the fields every widget takes.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ScreenWidget {
    #[serde(flatten)]
    pub kind: WidgetKind,
    #[serde(flatten)]
    pub props: WidgetProps,
}

impl From<WidgetKind> for ScreenWidget {
    fn from(kind: WidgetKind) -> Self {
        Self { kind, props: WidgetProps::default() }
    }
}

/// What a widget is.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum WidgetKind {
    Text {
        text: String,
        muted: bool,
        bold: bool,
        size: TextSize,
        /// A colour (`#rrggbb`) or a palette role (`accent`).
        color: Option<String>,
        align: Alignment,
    },
    Heading {
        text: String,
    },
    Column {
        children: Vec<ScreenWidget>,
        gap: f32,
        padding: f32,
    },
    Row {
        children: Vec<ScreenWidget>,
        gap: f32,
        padding: f32,
    },
    Grid {
        children: Vec<ScreenWidget>,
        columns: u32,
        gap: f32,
    },
    Box {
        children: Vec<ScreenWidget>,
        padding: f32,
        gap: f32,
        /// A skin part (`panel`, `slot`…), an image asset drawn in nine parts, or `none`.
        frame: Option<String>,
        /// Source pixels of an asset frame's edges that do not stretch.
        edge: f32,
        /// UI pixels per source pixel of an asset frame's edges.
        scale: f32,
        background: Option<String>,
        border: Option<String>,
        radius: f32,
    },
    Layer {
        children: Vec<ScreenWidget>,
    },
    Spacer {
        size: f32,
    },
    Divider,
    Image {
        /// An image asset of the game.
        asset: String,
        /// The frame of a sheet (0: the first; `frameIndex` in JSON, beside a box's `frame`).
        #[serde(rename = "frameIndex")]
        frame: u32,
        tint: Option<String>,
        opacity: f32,
        action: Option<String>,
    },
    Icon {
        /// A skin icon (`money`), else a built-in one (`star`).
        name: String,
        color: Option<String>,
    },
    List {
        items: Vec<ListRow>,
    },
    Slots {
        slots: Vec<Slot>,
        columns: u32,
        /// The side of a slot in logical pixels.
        size: f32,
    },
    Tabs {
        tabs: Vec<Tab>,
        selected: String,
    },
    Button {
        label: String,
        action: String,
        primary: bool,
        enabled: bool,
        /// A skin or built-in icon before the label.
        icon: Option<String>,
        /// An image asset drawn as the button's face, in place of the themed one.
        image: Option<String>,
        /// A key name shown on a keycap after the label.
        keycap: Option<String>,
    },
    Item {
        item_id: String,
        quantity: u32,
    },
    Portrait {
        npc_id: String,
        expression: Option<String>,
    },
    Progress {
        value: f32,
        label: Option<String>,
        color: Option<String>,
    },
}

impl ScreenWidget {
    /// The widgets inside this one, in order.
    pub fn children(&self) -> &[ScreenWidget] {
        match &self.kind {
            WidgetKind::Column { children, .. }
            | WidgetKind::Row { children, .. }
            | WidgetKind::Grid { children, .. }
            | WidgetKind::Box { children, .. }
            | WidgetKind::Layer { children } => children,
            _ => &[],
        }
    }

    /// Every action the tree can send, in drawing order (for tests and tools).
    pub fn actions(&self) -> Vec<String> {
        let mut out = Vec::new();
        self.collect_actions(&mut out);
        out
    }

    fn collect_actions(&self, out: &mut Vec<String>) {
        match &self.kind {
            WidgetKind::List { items } => out.extend(items.iter().filter_map(|row| row.action.clone())),
            WidgetKind::Slots { slots, .. } => out.extend(slots.iter().filter_map(|slot| slot.action.clone())),
            WidgetKind::Tabs { tabs, .. } => out.extend(tabs.iter().map(|tab| format!("tab:{}", tab.id))),
            WidgetKind::Button { action, enabled: true, .. } => out.push(action.clone()),
            WidgetKind::Image { action: Some(action), .. } => out.push(action.clone()),
            _ => self.children().iter().for_each(|child| child.collect_actions(out)),
        }
    }

    /// Every text the tree shows, in drawing order (for tests and tools).
    pub fn texts(&self) -> Vec<String> {
        let mut out = Vec::new();
        self.collect_texts(&mut out);
        out
    }

    fn collect_texts(&self, out: &mut Vec<String>) {
        match &self.kind {
            WidgetKind::Text { text, .. } | WidgetKind::Heading { text } => out.push(text.clone()),
            WidgetKind::Button { label, .. } => out.push(label.clone()),
            WidgetKind::List { items } => {
                for row in items {
                    out.push(row.text.clone());
                    out.extend(row.detail.clone());
                }
            }
            WidgetKind::Tabs { tabs, .. } => out.extend(tabs.iter().map(|tab| tab.label.clone())),
            WidgetKind::Progress { label, .. } => out.extend(label.clone()),
            _ => self.children().iter().for_each(|child| child.collect_texts(out)),
        }
    }
}

/// The widget types [`parse_screen`] knows (F# `UiWidgetTypes`).
pub const WIDGET_TYPES: &[&str] = &[
    "text", "heading", "column", "row", "grid", "box", "layer", "spacer", "divider", "image", "icon", "list", "slots",
    "tabs", "button", "item", "portrait", "progress",
];

struct Parser {
    limits: ScreenLimits,
    widgets: usize,
}

fn object<'v>(value: &'v Value, at: &str) -> Result<&'v Map<String, Value>, String> {
    value.as_object().ok_or_else(|| format!("{at}: expected an object"))
}

/// A finite number of `key`, within `min..=max`.
fn number(map: &Map<String, Value>, key: &str, min: f32, max: f32) -> Option<f32> {
    map.get(key).and_then(Value::as_f64).filter(|n| n.is_finite()).map(|n| (n as f32).clamp(min, max))
}

fn alignment(map: &Map<String, Value>, key: &str, at: &str) -> Result<Option<Alignment>, String> {
    Ok(Some(match map.get(key).and_then(Value::as_str) {
        None => return Ok(None),
        Some("start" | "left" | "top") => Alignment::Start,
        Some("center") => Alignment::Center,
        Some("end" | "right" | "bottom") => Alignment::End,
        Some(other) => return Err(format!("{at}.{key}: unknown alignment \"{other}\"")),
    }))
}

impl Parser {
    fn count(&mut self, at: &str) -> Result<(), String> {
        self.widgets += 1;
        if self.widgets > self.limits.max_widgets {
            return Err(format!("{at}: more than {} widgets", self.limits.max_widgets));
        }
        Ok(())
    }

    fn text(&self, map: &Map<String, Value>, key: &str, at: &str) -> Result<String, String> {
        match map.get(key) {
            Some(Value::String(text)) if text.chars().count() <= self.limits.max_text_chars => Ok(text.clone()),
            Some(Value::String(_)) => Err(format!("{at}.{key}: at most {} characters", self.limits.max_text_chars)),
            Some(Value::Number(n)) => Ok(n.to_string()),
            _ => Err(format!("{at}.{key}: expected a string")),
        }
    }

    fn optional_text(&self, map: &Map<String, Value>, key: &str, at: &str) -> Result<Option<String>, String> {
        match map.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(_) => self.text(map, key, at).map(Some),
        }
    }

    /// As [`Self::optional_text`], with an empty text read as none (a bound text that came out
    /// empty names nothing).
    fn optional_name(&self, map: &Map<String, Value>, key: &str, at: &str) -> Result<Option<String>, String> {
        Ok(self.optional_text(map, key, at)?.filter(|text| !text.is_empty()))
    }

    fn flag(map: &Map<String, Value>, key: &str, default: bool) -> bool {
        map.get(key).and_then(Value::as_bool).unwrap_or(default)
    }

    fn count_of(map: &Map<String, Value>, key: &str) -> u32 {
        map.get(key).and_then(Value::as_f64).filter(|n| n.is_finite() && *n >= 0.0).map_or(0, |n| n.min(1e6) as u32)
    }

    fn list<'v>(map: &'v Map<String, Value>, key: &str, at: &str) -> Result<&'v Vec<Value>, String> {
        map.get(key).and_then(Value::as_array).ok_or_else(|| format!("{at}.{key}: expected a list"))
    }

    fn children(&mut self, map: &Map<String, Value>, at: &str, depth: usize) -> Result<Vec<ScreenWidget>, String> {
        if depth >= self.limits.max_depth {
            return Err(format!("{at}: nested deeper than {}", self.limits.max_depth));
        }
        let mut children = Vec::new();
        for (index, child) in Self::list(map, "children", at)?.iter().enumerate() {
            children.push(self.widget(child, &format!("{at}.children[{index}]"), depth + 1)?);
        }
        Ok(children)
    }

    fn props(&self, map: &Map<String, Value>, at: &str) -> Result<WidgetProps, String> {
        let anchor = match map.get("anchor").and_then(Value::as_str) {
            None => Anchor::default(),
            Some(name) => Anchor::parse(name).ok_or_else(|| format!("{at}.anchor: unknown anchor \"{name}\""))?,
        };
        Ok(WidgetProps {
            width: number(map, "width", 0.0, 8192.0),
            height: number(map, "height", 0.0, 8192.0),
            grow: number(map, "grow", 0.0, 1000.0),
            fit: Self::flag(map, "fit", false),
            align: alignment(map, "align", at)?,
            tooltip: self.optional_name(map, "tooltip", at)?,
            focus: Self::flag(map, "focus", false),
            anchor,
            x: number(map, "x", -8192.0, 8192.0).unwrap_or(0.0),
            y: number(map, "y", -8192.0, 8192.0).unwrap_or(0.0),
        })
    }

    fn widget(&mut self, value: &Value, at: &str, depth: usize) -> Result<ScreenWidget, String> {
        self.count(at)?;
        let map = object(value, at)?;
        let kind = map.get("type").and_then(Value::as_str).ok_or_else(|| format!("{at}.type: expected a string"))?;
        let gap = |default: f32| number(map, "gap", 0.0, 256.0).unwrap_or(default);
        let padding = |default: f32| number(map, "padding", 0.0, 256.0).unwrap_or(default);
        let kind = match kind {
            "text" => WidgetKind::Text {
                text: self.text(map, "text", at)?,
                muted: Self::flag(map, "muted", false),
                bold: Self::flag(map, "bold", false),
                size: match map.get("size") {
                    None | Some(Value::Null) => TextSize::Normal,
                    Some(Value::String(name)) => match name.as_str() {
                        "normal" => TextSize::Normal,
                        "small" => TextSize::Small,
                        "large" => TextSize::Large,
                        other => return Err(format!("{at}.size: unknown size \"{other}\"")),
                    },
                    Some(_) => TextSize::Pixels(number(map, "size", 8.0, 96.0).unwrap_or(14.0)),
                },
                color: self.optional_name(map, "color", at)?,
                // A text's `align` is where its lines sit, not where the widget does.
                align: alignment(map, "align", at)?.unwrap_or_default(),
            },
            "heading" => WidgetKind::Heading { text: self.text(map, "text", at)? },
            "column" => {
                WidgetKind::Column { children: self.children(map, at, depth)?, gap: gap(0.0), padding: padding(0.0) }
            }
            "row" => {
                WidgetKind::Row { children: self.children(map, at, depth)?, gap: gap(10.0), padding: padding(0.0) }
            }
            "grid" => WidgetKind::Grid {
                children: self.children(map, at, depth)?,
                columns: Self::count_of(map, "columns").clamp(1, 24),
                gap: gap(8.0),
            },
            "box" => WidgetKind::Box {
                children: self.children(map, at, depth)?,
                padding: padding(12.0),
                gap: gap(0.0),
                frame: self.optional_name(map, "frame", at)?,
                edge: number(map, "edge", 0.0, 512.0).unwrap_or(4.0),
                scale: number(map, "scale", 1.0, 8.0).unwrap_or(1.0),
                background: self.optional_name(map, "background", at)?,
                border: self.optional_name(map, "border", at)?,
                radius: number(map, "radius", 0.0, 64.0).unwrap_or(8.0),
            },
            "layer" => WidgetKind::Layer { children: self.children(map, at, depth)? },
            "spacer" => WidgetKind::Spacer { size: number(map, "size", 0.0, 2048.0).unwrap_or(8.0) },
            "divider" => WidgetKind::Divider,
            "image" => WidgetKind::Image {
                asset: self.text(map, "asset", at)?,
                frame: Self::count_of(map, "frameIndex"),
                tint: self.optional_name(map, "tint", at)?,
                opacity: number(map, "opacity", 0.0, 1.0).unwrap_or(1.0),
                action: self.optional_name(map, "action", at)?,
            },
            "icon" => {
                WidgetKind::Icon { name: self.text(map, "name", at)?, color: self.optional_name(map, "color", at)? }
            }
            "list" => {
                let mut items = Vec::new();
                for (index, row) in Self::list(map, "items", at)?.iter().enumerate() {
                    let at = format!("{at}.items[{index}]");
                    self.count(&at)?;
                    let row = object(row, &at)?;
                    items.push(ListRow {
                        text: self.text(row, "text", &at)?,
                        detail: self.optional_name(row, "detail", &at)?,
                        icon: self.optional_name(row, "icon", &at)?,
                        action: self.optional_name(row, "action", &at)?,
                        tooltip: self.optional_name(row, "tooltip", &at)?,
                    });
                }
                WidgetKind::List { items }
            }
            "slots" => {
                let mut slots = Vec::new();
                for (index, slot) in Self::list(map, "slots", at)?.iter().enumerate() {
                    let at = format!("{at}.slots[{index}]");
                    self.count(&at)?;
                    let slot = object(slot, &at)?;
                    slots.push(Slot {
                        item_id: self.optional_name(slot, "itemId", &at)?,
                        quantity: Self::count_of(slot, "quantity"),
                        action: self.optional_name(slot, "action", &at)?,
                        tooltip: self.optional_name(slot, "tooltip", &at)?,
                        selected: Self::flag(slot, "selected", false),
                        focus_action: self.optional_name(slot, "focusAction", &at)?,
                    });
                }
                let columns = Self::count_of(map, "columns");
                WidgetKind::Slots {
                    slots,
                    columns: if columns == 0 { 6 } else { columns.min(24) },
                    size: number(map, "size", 16.0, 256.0).unwrap_or(48.0),
                }
            }
            "tabs" => {
                let mut tabs = Vec::new();
                for (index, tab) in Self::list(map, "tabs", at)?.iter().enumerate() {
                    let at = format!("{at}.tabs[{index}]");
                    self.count(&at)?;
                    let tab = object(tab, &at)?;
                    tabs.push(Tab { id: self.text(tab, "id", &at)?, label: self.text(tab, "label", &at)? });
                }
                let selected = self.optional_text(map, "selected", at)?.unwrap_or_default();
                WidgetKind::Tabs { tabs, selected }
            }
            "button" => WidgetKind::Button {
                label: self.optional_text(map, "label", at)?.unwrap_or_default(),
                action: self.text(map, "action", at)?,
                primary: Self::flag(map, "primary", false),
                enabled: Self::flag(map, "enabled", true),
                icon: self.optional_name(map, "icon", at)?,
                image: self.optional_name(map, "image", at)?,
                keycap: self.optional_name(map, "keycap", at)?,
            },
            "item" => {
                WidgetKind::Item { item_id: self.text(map, "itemId", at)?, quantity: Self::count_of(map, "quantity") }
            }
            "portrait" => WidgetKind::Portrait {
                npc_id: self.text(map, "npcId", at)?,
                expression: self.optional_name(map, "expression", at)?,
            },
            "progress" => WidgetKind::Progress {
                value: number(map, "value", 0.0, 1.0).unwrap_or(0.0),
                label: self.optional_name(map, "label", at)?,
                color: self.optional_name(map, "color", at)?,
            },
            other => return Err(format!("{at}.type: unknown widget \"{other}\"")),
        };
        let mut props = self.props(map, at)?;
        // A text's `align` belongs to its lines.
        if matches!(kind, WidgetKind::Text { .. }) {
            props.align = None;
        }
        Ok(ScreenWidget { kind, props })
    }
}

/// The widget tree of `value`, or why it is not one.
pub fn parse_screen(value: &Value, limits: ScreenLimits) -> Result<ScreenWidget, String> {
    Parser { limits, widgets: 0 }.widget(value, "screen", 0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parses_widgets_and_lists_their_actions() {
        let tree = parse_screen(
            &json!({ "type": "column", "children": [
                { "type": "heading", "text": "Fair" },
                { "type": "tabs", "tabs": [{ "id": "a", "label": "A" }], "selected": "a" },
                { "type": "list", "items": [{ "text": "Ribbon", "action": "buy" }, { "text": "Sold out" }] },
                { "type": "slots", "slots": [{ "itemId": "seed", "quantity": 3, "action": "pick:0" }] },
                { "type": "button", "label": "Off", "action": "never", "enabled": false },
                { "type": "progress", "value": 2 }
            ] }),
            ScreenLimits::default(),
        )
        .unwrap();
        assert_eq!(tree.actions(), ["tab:a", "buy", "pick:0"]);
        assert_eq!(tree.texts(), ["Fair", "A", "Ribbon", "Sold out", "Off"]);
    }

    #[test]
    fn refuses_what_breaks_a_limit() {
        let limits = ScreenLimits { max_widgets: 3, max_depth: 1, max_text_chars: 5 };
        let deep = json!({ "type": "column", "children": [{ "type": "row", "children": [] }] });
        assert!(parse_screen(&deep, limits).unwrap_err().contains("nested"));
        let long = json!({ "type": "text", "text": "toolong" });
        assert!(parse_screen(&long, limits).unwrap_err().contains("at most 5"));
        let many = json!({ "type": "list", "items": [{ "text": "a" }, { "text": "b" }, { "text": "c" }] });
        assert!(parse_screen(&many, limits).unwrap_err().contains("more than 3"));
        assert!(parse_screen(&json!({ "type": "canvas" }), limits).unwrap_err().contains("unknown widget"));
    }

    #[test]
    fn layout_fields_belong_to_every_widget() {
        let tree = parse_screen(
            &json!({ "type": "layer", "children": [
                { "type": "image", "asset": "frame-art", "anchor": "bottomRight", "x": -8, "y": -8, "width": 64, "height": 64 },
                { "type": "box", "frame": "slot", "padding": 4, "tooltip": "Cargo", "children": [
                    { "type": "text", "text": "Hold", "align": "center", "size": 20, "color": "accent" },
                    { "type": "button", "label": "", "image": "go-button", "action": "go", "fit": true, "focus": true }
                ] },
                { "type": "grid", "columns": 3, "children": [{ "type": "spacer", "grow": 1 }, { "type": "divider" }] }
            ] }),
            ScreenLimits::default(),
        )
        .unwrap();
        let children = tree.children();
        assert_eq!(children[0].props.anchor, Anchor::BottomRight);
        assert_eq!((children[0].props.x, children[0].props.width), (-8.0, Some(64.0)));
        assert_eq!(children[1].props.tooltip.as_deref(), Some("Cargo"));
        let WidgetKind::Text { size, align, color, .. } = &children[1].children()[0].kind else { panic!() };
        assert_eq!((*size, *align, color.as_deref()), (TextSize::Pixels(20.0), Alignment::Center, Some("accent")));
        // The text's own alignment is not the widget's.
        assert_eq!(children[1].children()[0].props.align, None);
        assert!(children[1].children()[1].props.focus && children[1].children()[1].props.fit);
        assert_eq!(tree.actions(), ["go"]);
        assert!(parse_screen(&json!({ "type": "divider", "anchor": "middle" }), ScreenLimits::default())
            .unwrap_err()
            .contains("unknown anchor"));
    }

    #[test]
    fn every_listed_type_parses() {
        for kind in WIDGET_TYPES {
            let value = json!({
                "type": kind, "text": "t", "children": [], "items": [], "slots": [], "tabs": [], "asset": "a",
                "name": "star", "label": "l", "action": "a", "itemId": "i", "npcId": "n", "columns": 2
            });
            assert!(parse_screen(&value, ScreenLimits::default()).is_ok(), "{kind}");
        }
    }
}
