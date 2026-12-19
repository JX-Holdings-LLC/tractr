//! Binding a screen of the game's own to the running game (docs/CREATOR-GUIDE.md "Screens").
//!
//! A creator's screen is a widget tree ([`crate::screens`]) whose texts, conditions, lists and
//! actions name the game: `"{player.name} has {money}"`, `"when": "quantity > 1"`,
//! `{ "type": "slots", "source": "inventory" }`. [`bind`] fills them in from a [`BindScope`]
//! (the game UI's view of the state) and answers a plain tree for [`crate::screens::parse_screen`].
//!
//! - **Texts** hold expressions in braces; `{{` is a brace. Any text field of any widget does.
//! - **Expressions** ([`eval`]) read names (`player.money`, `flag.met-mayor`, a row's
//!   `quantity`, `local.tab`), numbers, `'texts'`, `true` and `false`, with `!`, `* / %`,
//!   `+ -`, `< <= > >=`, `== !=`, `&&`, `||` and brackets. A minus needs spaces around it
//!   (`a - b`): ids such as `county-fair:ribbon` contain hyphens. Yes-or-no fields (`when`,
//!   `enabled`, `selected`, `primary`, `muted`, `bold`, `focus`, `fit`) and number fields
//!   (`value`, `quantity`, `frameIndex`, `opacity`, `columns`, sizes and offsets) take an expression
//!   as their text.
//! - **`when`** on any widget, list row, slot or tab leaves it out unless the expression holds.
//! - **`repeat`** (`source`, `template`, `layout?`, `filter?`, `limit?`, `empty?`) binds its
//!   template once per row of a source; the row's fields are names inside it, with `index`.
//! - **`slots`** and **`list`** take a `source` and one `slot` or `item` template in place of
//!   written-out slots and rows; `slots` also takes `count`, the number of slots to show, the
//!   rest drawn empty.
//! - **Actions** ([`ScreenAction`]) are a short text (`close`, `open:crafting`,
//!   `action:ring-bell`, `set:page=2`), an engine command as an object
//!   (`{ "type": "useItem", "itemId": "{id}" }`), or a list of them, run in order.

use crate::screens::{parse_screen, ScreenLimits, ScreenWidget};
use farm_sim::Command;
use indexmap::IndexMap;
use serde_json::{Map, Number, Value};

/// One row of a source: its fields by name.
pub type Row = Map<String, Value>;

/// What a screen's names and sources read. The game UI implements it over the running game.
pub trait BindScope {
    /// The value of a name (`player.money`), or `None` when there is no such name.
    fn value(&self, path: &str) -> Option<Value>;
    /// The rows of a source (`inventory`), or `None` when there is no such source.
    fn rows(&self, source: &str) -> Option<Vec<Row>>;
}

/// A screen's own variables (`local.tab`), kept while it is open.
pub type Locals = IndexMap<String, Value>;

// ── Values ─────────────────────────────────────────────────────────────────────────────────

/// JavaScript truthiness: `false`, `0`, `""` and nothing are false.
pub fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(n) => n.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
        Value::String(text) => !text.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

/// The number a value stands for (a numeric text counts).
pub fn as_number(value: &Value) -> Option<f64> {
    match value {
        Value::Number(n) => n.as_f64(),
        Value::Bool(flag) => Some(if *flag { 1.0 } else { 0.0 }),
        Value::String(text) => text.trim().parse::<f64>().ok().filter(|n| n.is_finite()),
        _ => None,
    }
}

/// A number as a JSON value: whole numbers as integers.
pub fn number_value(n: f64) -> Value {
    if !n.is_finite() {
        Value::Null
    } else if n.fract() == 0.0 && n.abs() < 9_007_199_254_740_992.0 {
        Value::Number(Number::from(n as i64))
    } else {
        Number::from_f64(n).map_or(Value::Null, Value::Number)
    }
}

/// A value as the text a screen shows: whole numbers without a fraction, others with at most
/// two decimals, nothing for a missing value.
pub fn display(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::Bool(flag) => flag.to_string(),
        Value::String(text) => text.clone(),
        Value::Number(n) => match n.as_f64() {
            Some(f) if f.fract() != 0.0 => {
                let text = format!("{f:.2}");
                text.trim_end_matches('0').trim_end_matches('.').to_owned()
            }
            _ => n.to_string(),
        },
        other => other.to_string(),
    }
}

// ── Expressions ────────────────────────────────────────────────────────────────────────────

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Number(f64),
    Text(String),
    Name(String),
    Op(&'static str),
    Open,
    Close,
}

const OPERATORS: &[&str] = &["&&", "||", "==", "!=", "<=", ">=", "<", ">", "+", "-", "*", "/", "%", "!"];

fn name_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == ':' || c == '.'
}

fn tokens(source: &str) -> Result<Vec<Token>, String> {
    let chars: Vec<char> = source.chars().collect();
    let mut out = Vec::new();
    let mut at = 0;
    while at < chars.len() {
        let c = chars[at];
        if c.is_whitespace() {
            at += 1;
        } else if c == '(' {
            out.push(Token::Open);
            at += 1;
        } else if c == ')' {
            out.push(Token::Close);
            at += 1;
        } else if c == '\'' || c == '"' {
            let end = chars[at + 1..]
                .iter()
                .position(|other| *other == c)
                .ok_or_else(|| format!("a text that starts with {c} has no end"))?;
            out.push(Token::Text(chars[at + 1..at + 1 + end].iter().collect()));
            at += end + 2;
        } else if c.is_ascii_digit() {
            let mut end = at;
            while end < chars.len() && (chars[end].is_ascii_digit() || chars[end] == '.') {
                end += 1;
            }
            // A digit can start an id too (`3-day-pass`): a name unless it reads as a number.
            let mut name_end = end;
            while name_end < chars.len()
                && (name_char(chars[name_end])
                    || (chars[name_end] == '-' && chars.get(name_end + 1).is_some_and(|next| name_char(*next))))
            {
                name_end += 1;
            }
            let text: String = chars[at..name_end].iter().collect();
            if name_end == end {
                out.push(Token::Number(text.parse::<f64>().map_err(|_| format!("\"{text}\" is not a number"))?));
            } else {
                out.push(Token::Name(text));
            }
            at = name_end;
        } else if name_char(c) && c != '.' && c != ':' {
            let mut end = at;
            // A hyphen inside a name belongs to it (`county-fair:ribbon`); with a space before
            // or after, it is a minus.
            while end < chars.len()
                && (name_char(chars[end])
                    || (chars[end] == '-' && chars.get(end + 1).is_some_and(|next| name_char(*next) && *next != '.')))
            {
                end += 1;
            }
            out.push(Token::Name(chars[at..end].iter().collect()));
            at = end;
        } else {
            let rest: String = chars[at..chars.len().min(at + 2)].iter().collect();
            let op = OPERATORS.iter().find(|op| rest.starts_with(**op)).ok_or_else(|| format!("unexpected \"{c}\""))?;
            out.push(Token::Op(op));
            at += op.len();
        }
    }
    Ok(out)
}

/// How deep brackets and prefix operators may nest in an expression: each level recurses, and
/// the expression comes from the game's content (F# `ScreenExpressions.MaxNesting`).
pub const MAX_NESTING: usize = 64;

struct Evaluator<'a> {
    tokens: Vec<Token>,
    at: usize,
    /// Brackets and prefix operators open around the token being read.
    depth: usize,
    lookup: &'a dyn Fn(&str) -> Option<Value>,
    /// Names the lookup did not know.
    unknown: Vec<String>,
}

impl Evaluator<'_> {
    fn peek_op(&self) -> Option<&'static str> {
        match self.tokens.get(self.at) {
            Some(Token::Op(op)) => Some(op),
            _ => None,
        }
    }

    fn take_op(&mut self, ops: &[&str]) -> Option<&'static str> {
        let op = self.peek_op().filter(|op| ops.contains(op))?;
        self.at += 1;
        Some(op)
    }

    fn or(&mut self) -> Result<Value, String> {
        let mut left = self.and()?;
        while self.take_op(&["||"]).is_some() {
            let right = self.and()?;
            left = if truthy(&left) { left } else { right };
        }
        Ok(left)
    }

    fn and(&mut self) -> Result<Value, String> {
        let mut left = self.compare()?;
        while self.take_op(&["&&"]).is_some() {
            let right = self.compare()?;
            left = if truthy(&left) { right } else { left };
        }
        Ok(left)
    }

    fn compare(&mut self) -> Result<Value, String> {
        let left = self.sum()?;
        let Some(op) = self.take_op(&["==", "!=", "<=", ">=", "<", ">"]) else { return Ok(left) };
        let right = self.sum()?;
        let ordering = match (as_number(&left), as_number(&right)) {
            (Some(a), Some(b)) => a.partial_cmp(&b),
            _ => Some(display(&left).cmp(&display(&right))),
        };
        let Some(ordering) = ordering else { return Ok(Value::Bool(false)) };
        Ok(Value::Bool(match op {
            "==" => ordering.is_eq(),
            "!=" => ordering.is_ne(),
            "<=" => ordering.is_le(),
            ">=" => ordering.is_ge(),
            "<" => ordering.is_lt(),
            _ => ordering.is_gt(),
        }))
    }

    fn sum(&mut self) -> Result<Value, String> {
        let mut left = self.product()?;
        while let Some(op) = self.take_op(&["+", "-"]) {
            let right = self.product()?;
            left = match (as_number(&left), as_number(&right)) {
                (Some(a), Some(b)) => number_value(if op == "+" { a + b } else { a - b }),
                // Adding to a text joins.
                _ if op == "+" => Value::String(display(&left) + &display(&right)),
                _ => Value::Null,
            };
        }
        Ok(left)
    }

    fn product(&mut self) -> Result<Value, String> {
        let mut left = self.unary()?;
        while let Some(op) = self.take_op(&["*", "/", "%"]) {
            let right = self.unary()?;
            left = match (as_number(&left), as_number(&right)) {
                (Some(a), Some(b)) => match op {
                    "*" => number_value(a * b),
                    // Nothing divides by zero: the answer is nothing.
                    _ if b == 0.0 => Value::Null,
                    "/" => number_value(a / b),
                    _ => number_value(a % b),
                },
                _ => Value::Null,
            };
        }
        Ok(left)
    }

    fn unary(&mut self) -> Result<Value, String> {
        if self.depth >= MAX_NESTING {
            return Err(format!("the expression is nested too deeply (at most {MAX_NESTING} levels)"));
        }
        self.depth += 1;
        let value = self.unary_within();
        self.depth -= 1;
        value
    }

    fn unary_within(&mut self) -> Result<Value, String> {
        if self.take_op(&["!"]).is_some() {
            return Ok(Value::Bool(!truthy(&self.unary()?)));
        }
        if self.take_op(&["-"]).is_some() {
            return Ok(as_number(&self.unary()?).map_or(Value::Null, |n| number_value(-n)));
        }
        let token = self.tokens.get(self.at).cloned().ok_or("the expression ends early")?;
        self.at += 1;
        match token {
            Token::Number(n) => Ok(number_value(n)),
            Token::Text(text) => Ok(Value::String(text)),
            Token::Name(name) => Ok(match name.as_str() {
                "true" => Value::Bool(true),
                "false" => Value::Bool(false),
                _ => (self.lookup)(&name).unwrap_or_else(|| {
                    self.unknown.push(name.clone());
                    Value::Null
                }),
            }),
            Token::Open => {
                let value = self.or()?;
                match self.tokens.get(self.at) {
                    Some(Token::Close) => {
                        self.at += 1;
                        Ok(value)
                    }
                    _ => Err("a bracket is not closed".to_owned()),
                }
            }
            Token::Close => Err("unexpected \")\"".to_owned()),
            Token::Op(op) => Err(format!("unexpected \"{op}\"")),
        }
    }
}

/// What an expression came to, and the names in it nothing answered.
#[derive(Debug, Clone, PartialEq)]
pub struct Evaluated {
    pub value: Value,
    pub unknown: Vec<String>,
}

/// The value of `expression`, with names read through `lookup`. An unknown name reads as
/// nothing and is listed; an expression that does not parse is an error.
pub fn eval(expression: &str, lookup: &dyn Fn(&str) -> Option<Value>) -> Result<Evaluated, String> {
    let tokens = tokens(expression).map_err(|error| format!("\"{expression}\": {error}"))?;
    if tokens.is_empty() {
        return Ok(Evaluated { value: Value::Null, unknown: Vec::new() });
    }
    let mut evaluator = Evaluator { tokens, at: 0, depth: 0, lookup, unknown: Vec::new() };
    let value = evaluator.or().map_err(|error| format!("\"{expression}\": {error}"))?;
    if evaluator.at < evaluator.tokens.len() {
        return Err(format!("\"{expression}\": more than one expression"));
    }
    Ok(Evaluated { value, unknown: evaluator.unknown })
}

/// The names an expression reads (for checks that never run it).
pub fn expression_names(expression: &str) -> Result<Vec<String>, String> {
    let known = |_: &str| Some(Value::Null);
    eval(expression, &known)?;
    Ok(tokens(expression)?
        .into_iter()
        .filter_map(|token| match token {
            Token::Name(name) if name != "true" && name != "false" => Some(name),
            _ => None,
        })
        .collect())
}

/// A piece of a text with expressions in braces.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TextPart {
    Plain(String),
    Expression(String),
}

/// Splits `"{count} of {max}"` into its plain pieces and expressions; `{{` is a brace.
pub fn text_parts(text: &str) -> Result<Vec<TextPart>, String> {
    let mut parts = Vec::new();
    let mut plain = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' if chars.peek() == Some(&'{') => {
                chars.next();
                plain.push('{');
            }
            '}' if chars.peek() == Some(&'}') => {
                chars.next();
                plain.push('}');
            }
            '{' => {
                let mut expression = String::new();
                loop {
                    match chars.next() {
                        Some('}') => break,
                        Some(inner) => expression.push(inner),
                        None => return Err(format!("\"{text}\": a {{ is not closed")),
                    }
                }
                if !plain.is_empty() {
                    parts.push(TextPart::Plain(std::mem::take(&mut plain)));
                }
                parts.push(TextPart::Expression(expression));
            }
            other => plain.push(other),
        }
    }
    if !plain.is_empty() {
        parts.push(TextPart::Plain(plain));
    }
    Ok(parts)
}

// ── Binding ────────────────────────────────────────────────────────────────────────────────

/// Fields read as yes or no: a text there is an expression.
const FLAG_KEYS: &[&str] = &["enabled", "selected", "primary", "muted", "bold", "focus", "fit"];
/// Fields read as numbers: a text there is an expression.
const NUMBER_KEYS: &[&str] = &[
    "value",
    "quantity",
    "frameIndex",
    "opacity",
    "columns",
    "width",
    "height",
    "grow",
    "x",
    "y",
    "gap",
    "padding",
    "edge",
    "scale",
    "radius",
];
/// Fields that hold an action.
const ACTION_KEYS: &[&str] = &["action", "focusAction"];
/// Fields of the binding itself, never passed on.
const BINDING_KEYS: &[&str] =
    &["when", "source", "template", "filter", "limit", "empty", "layout", "slot", "item", "count"];

/// A screen bound to the game.
#[derive(Debug, Clone, PartialEq)]
pub struct Bound {
    /// The plain tree (nothing when the root's `when` does not hold).
    pub tree: Option<Value>,
    /// What did not bind: unknown names and sources, expressions that do not parse.
    pub problems: Vec<String>,
}

struct Binder<'a> {
    scope: &'a dyn BindScope,
    locals: &'a Locals,
    /// The rows being repeated, innermost last.
    rows: Vec<Row>,
    problems: Vec<String>,
    /// Widgets and row entries made so far: a `repeat` inside a `repeat` multiplies them, so
    /// they are counted as they are made (the screen limits are checked only afterwards).
    made: usize,
}

impl<'a> Binder<'a> {
    fn new(scope: &'a dyn BindScope, locals: &'a Locals) -> Self {
        Self { scope, locals, rows: Vec::new(), problems: Vec::new(), made: 0 }
    }

    /// Counts one more widget or row entry; false once the screen has as many as a screen may
    /// hold, and the rest are left out.
    fn make_one(&mut self) -> bool {
        let max = ScreenLimits::authored().max_widgets;
        self.made = self.made.saturating_add(1);
        if self.made > max {
            self.problem(format!("the screen makes more than {max} widgets; the rest are left out"));
            return false;
        }
        true
    }
}

impl Binder<'_> {
    fn problem(&mut self, text: String) {
        if self.problems.len() < 32 && !self.problems.contains(&text) {
            self.problems.push(text);
        }
    }

    fn lookup(&self, path: &str) -> Option<Value> {
        for row in self.rows.iter().rev() {
            if let Some(value) = row.get(path) {
                return Some(value.clone());
            }
        }
        if let Some(name) = path.strip_prefix("local.") {
            // A variable not set yet reads as nothing.
            return Some(self.locals.get(name).cloned().unwrap_or(Value::Null));
        }
        self.scope.value(path)
    }

    fn eval(&mut self, expression: &str) -> Value {
        // `"{quantity > 1}"` and `"quantity > 1"` are the same expression.
        let trimmed = expression.trim();
        let inner = match trimmed.strip_prefix('{').and_then(|rest| rest.strip_suffix('}')) {
            Some(inner) if !inner.contains('{') && !inner.contains('}') => inner,
            _ => trimmed,
        };
        let lookup = |path: &str| self.lookup(path);
        match eval(inner, &lookup) {
            Ok(evaluated) => {
                for name in evaluated.unknown {
                    self.problem(format!("unknown name \"{name}\""));
                }
                evaluated.value
            }
            Err(error) => {
                self.problem(error);
                Value::Null
            }
        }
    }

    fn text(&mut self, text: &str) -> String {
        if !text.contains('{') && !text.contains('}') {
            return text.to_owned();
        }
        match text_parts(text) {
            Ok(parts) => parts
                .iter()
                .map(|part| match part {
                    TextPart::Plain(plain) => plain.clone(),
                    TextPart::Expression(expression) => display(&self.eval(expression)),
                })
                .collect(),
            Err(error) => {
                self.problem(error);
                text.to_owned()
            }
        }
    }

    /// A value with its texts filled in. A text that is one expression keeps the expression's
    /// type, so `"quantity": "{quantity}"` is a number in a command.
    fn fill(&mut self, value: &Value) -> Value {
        match value {
            Value::String(text) => match text_parts(text).as_deref() {
                Ok([TextPart::Expression(expression)]) => self.eval(expression),
                _ => Value::String(self.text(text)),
            },
            Value::Array(items) => Value::Array(items.iter().map(|item| self.fill(item)).collect()),
            Value::Object(map) => Value::Object(map.iter().map(|(key, item)| (key.clone(), self.fill(item))).collect()),
            other => other.clone(),
        }
    }

    /// An action as the text the widget reports: a short text as written, a command or a list
    /// as compact JSON.
    fn action(&mut self, value: &Value) -> Value {
        match value {
            Value::String(text) => Value::String(self.text(text)),
            Value::Null => Value::Null,
            other => Value::String(self.fill(other).to_string()),
        }
    }

    fn holds(&mut self, map: &Map<String, Value>) -> bool {
        match map.get("when") {
            None | Some(Value::Null) => true,
            Some(Value::String(expression)) => truthy(&self.eval(expression)),
            Some(other) => truthy(other),
        }
    }

    /// One field of a widget, list row, slot or tab.
    fn field(&mut self, key: &str, value: &Value) -> Value {
        match value {
            _ if ACTION_KEYS.contains(&key) => self.action(value),
            Value::String(text) if FLAG_KEYS.contains(&key) => Value::Bool(truthy(&self.eval(text))),
            Value::String(text) if NUMBER_KEYS.contains(&key) => {
                as_number(&self.eval(text)).map_or(Value::Null, number_value)
            }
            // A text size is a name or a number of pixels.
            Value::String(text) if key == "size" && !matches!(text.as_str(), "small" | "normal" | "large") => {
                as_number(&self.eval(text)).map_or(Value::Null, number_value)
            }
            Value::String(text) => Value::String(self.text(text)),
            other => other.clone(),
        }
    }

    /// The plain fields of `map` (everything but the binding's own and `skip`).
    fn fields(&mut self, map: &Map<String, Value>, skip: &[&str]) -> Map<String, Value> {
        let mut out = Map::new();
        for (key, value) in map {
            if BINDING_KEYS.contains(&key.as_str()) || skip.contains(&key.as_str()) {
                continue;
            }
            out.insert(key.clone(), self.field(key, value));
        }
        out
    }

    /// The rows of a widget's `source` that pass its `filter`, at most `limit`.
    fn source_rows(&mut self, map: &Map<String, Value>) -> Vec<Row> {
        let Some(source) = map.get("source").and_then(Value::as_str) else { return Vec::new() };
        let source = self.text(source);
        let Some(mut rows) = self.scope.rows(&source) else {
            self.problem(format!("unknown source \"{source}\""));
            return Vec::new();
        };
        for (index, row) in rows.iter_mut().enumerate() {
            row.insert("index".to_owned(), Value::from(index));
        }
        if let Some(Value::String(filter)) = map.get("filter") {
            let mut kept = Vec::new();
            for row in rows {
                self.rows.push(row);
                let keep = truthy(&self.eval(filter));
                let row = self.rows.pop().unwrap_or_default();
                if keep {
                    kept.push(row);
                }
            }
            rows = kept;
        }
        let limit = match map.get("limit") {
            Some(Value::String(expression)) => as_number(&self.eval(expression)),
            Some(other) => as_number(other),
            None => None,
        };
        if let Some(limit) = limit {
            rows.truncate(limit.max(0.0) as usize);
        }
        rows
    }

    /// The entries of a written-out `items`, `slots` or `tabs` list.
    fn entries(&mut self, entries: &Value) -> Value {
        let Some(entries) = entries.as_array() else { return entries.clone() };
        let mut out = Vec::new();
        for entry in entries {
            match entry.as_object() {
                Some(map) if self.holds(map) => out.push(Value::Object(self.fields(map, &[]))),
                Some(_) => {}
                None => out.push(entry.clone()),
            }
        }
        Value::Array(out)
    }

    /// One entry per row of the widget's source, from its `key` template.
    fn row_entries(&mut self, map: &Map<String, Value>, key: &str, default: &Value) -> Vec<Value> {
        let template = map.get(key).unwrap_or(default).clone();
        let mut out = Vec::new();
        for row in self.source_rows(map) {
            if !self.make_one() {
                break;
            }
            self.rows.push(row);
            if let Some(template) = template.as_object() {
                if self.holds(template) {
                    out.push(Value::Object(self.fields(template, &[])));
                }
            }
            self.rows.pop();
        }
        out
    }

    fn widget(&mut self, value: &Value) -> Option<Value> {
        let Some(map) = value.as_object() else { return Some(value.clone()) };
        if !self.holds(map) || !self.make_one() {
            return None;
        }
        let kind = map.get("type").and_then(Value::as_str).unwrap_or_default();
        match kind {
            "repeat" => {
                let rows = self.source_rows(map);
                if rows.is_empty() {
                    if let Some(empty) = map.get("empty") {
                        return self.widget(empty);
                    }
                }
                let template = map.get("template").cloned().unwrap_or(Value::Null);
                let mut children = Vec::new();
                for row in rows {
                    self.rows.push(row);
                    children.extend(self.widget(&template));
                    self.rows.pop();
                }
                let layout = map
                    .get("layout")
                    .and_then(Value::as_str)
                    .filter(|layout| matches!(*layout, "row" | "grid"))
                    .unwrap_or("column");
                let mut out = self.fields(map, &["type", "children"]);
                out.insert("type".to_owned(), Value::from(layout));
                out.insert("children".to_owned(), Value::Array(children));
                Some(Value::Object(out))
            }
            "slots" if map.contains_key("source") => {
                let default = serde_json::json!({ "itemId": "{id}", "quantity": "{quantity}" });
                let mut slots = self.row_entries(map, "slot", &default);
                // Empty slots up to the count the screen shows (a backpack's size).
                let count = match map.get("count") {
                    Some(Value::String(expression)) => as_number(&self.eval(expression)),
                    Some(other) => as_number(other),
                    None => None,
                };
                if let Some(count) = count {
                    let count = (count.max(0.0) as usize).min(1024);
                    while slots.len() < count {
                        slots.push(Value::Object(Map::new()));
                    }
                }
                let mut out = self.fields(map, &["slots"]);
                out.insert("slots".to_owned(), Value::Array(slots));
                Some(Value::Object(out))
            }
            "list" if map.contains_key("source") => {
                let default = serde_json::json!({ "text": "{name}" });
                let items = self.row_entries(map, "item", &default);
                if items.is_empty() {
                    if let Some(empty) = map.get("empty") {
                        return self.widget(empty);
                    }
                }
                let mut out = self.fields(map, &["items"]);
                out.insert("items".to_owned(), Value::Array(items));
                Some(Value::Object(out))
            }
            _ => {
                let mut out = Map::new();
                for (key, value) in map {
                    let key = key.as_str();
                    if BINDING_KEYS.contains(&key) {
                        continue;
                    }
                    let bound = match key {
                        "children" => match value.as_array() {
                            Some(children) => {
                                Value::Array(children.iter().filter_map(|child| self.widget(child)).collect())
                            }
                            None => value.clone(),
                        },
                        "items" | "slots" | "tabs" => self.entries(value),
                        // A tab strip's `selected` is the id of a tab, not a yes or no.
                        "selected" if kind == "tabs" => match value {
                            Value::String(text) => Value::String(self.text(text)),
                            other => other.clone(),
                        },
                        _ => self.field(key, value),
                    };
                    out.insert(key.to_owned(), bound);
                }
                Some(Value::Object(out))
            }
        }
    }
}

/// Binds an authored widget tree to `scope` and the screen's `locals`.
pub fn bind(template: &Value, scope: &dyn BindScope, locals: &Locals) -> Bound {
    let mut binder = Binder::new(scope, locals);
    let tree = binder.widget(template);
    Bound { tree, problems: binder.problems }
}

/// Binds and parses a screen: its widgets, or why it shows none.
pub fn bind_screen(template: &Value, scope: &dyn BindScope, locals: &Locals) -> Result<ScreenWidget, String> {
    let bound = bind(template, scope, locals);
    match bound.tree {
        Some(tree) => parse_screen(&tree, ScreenLimits::authored()),
        None => parse_screen(&serde_json::json!({ "type": "column", "children": [] }), ScreenLimits::authored()),
    }
}

/// Whether an expression holds in `scope` (a screen's `visibleWhen`); an expression that does
/// not parse does not hold.
pub fn holds(expression: &str, scope: &dyn BindScope, locals: &Locals) -> bool {
    let mut binder = Binder::new(scope, locals);
    truthy(&binder.eval(expression))
}

/// A text with its expressions filled in from `scope` (a screen's title).
pub fn fill_text(text: &str, scope: &dyn BindScope, locals: &Locals) -> String {
    let mut binder = Binder::new(scope, locals);
    binder.text(text)
}

// ── Actions ────────────────────────────────────────────────────────────────────────────────

/// What a screen of the game's own does when a widget is chosen.
#[derive(Debug, Clone, PartialEq)]
pub enum ScreenAction {
    /// Close this screen (for a screen in place of the shop, a chest or a conversation: leave
    /// it).
    Close,
    /// Open the pause menu.
    Menu,
    /// Open a screen: one of the game's own by id, or a built-in one by its slot name.
    Open(String),
    /// Open it, or close it when it is open.
    Toggle(String),
    /// Set one of the screen's own variables (`local.<name>`); choosing a tab of a `tabs` strip
    /// sets `local.tab` to its id.
    Set { name: String, value: Value },
    /// Run a creator action (`performAction`).
    Perform(String),
    /// Send `action` to a script screen's `action` handler.
    Script { screen: String, action: String },
    /// A game shell action (`newGame`, `continue`, `load`, `save`, `settings`, `credits`,
    /// `resume`, `title`, `quit`): title and pause screens.
    Shell(String),
    /// Hold a seed or fertilizer for planting, or put it away.
    Hold(String),
    /// Play a sound.
    Sound(String),
    /// An engine command.
    Command(Box<Command>),
}

/// The names of the actions that are not engine commands (F# `UiScreenActions`).
pub const SCREEN_ACTION_TYPES: &[&str] =
    &["close", "menu", "open", "toggle", "set", "tab", "action", "script", "shell", "hold", "sound"];

/// The engine commands a screen action can be, by their `type` (F# `UiCommands`; a plugin
/// mutation is not one: screens reach scripts with `script`).
pub const COMMAND_TYPES: &[&str] = &[
    "setMoveIntent",
    "move",
    "useTool",
    "interact",
    "interactWith",
    "chooseDialogueOption",
    "closeDialogue",
    "sleep",
    "openShop",
    "closeShop",
    "buyItem",
    "sellItem",
    "choosePerk",
    "upgradeTool",
    "collectToolUpgrade",
    "repairTool",
    "craft",
    "placeMachine",
    "machineLoad",
    "pickUpMachine",
    "giveGift",
    "descendMine",
    "exitMine",
    "performAction",
    "useItem",
    "startMinigame",
    "resolveMinigame",
    "cancelMinigame",
    "advanceCutscene",
    "chooseCutsceneOption",
    "skipCutscene",
    "wearItem",
    "takeOff",
    "setPlayerLook",
    "storeItem",
    "takeStoredItem",
    "closeStorage",
    "orderBuilding",
    "upgradeBuilding",
    "buyAnimal",
    "chooseFarmLayout",
    "donateItem",
    "handInBundle",
    "readMail",
];

impl ScreenAction {
    /// The actions of a widget's action text, in order.
    pub fn parse(text: &str) -> Result<Vec<ScreenAction>, String> {
        let trimmed = text.trim();
        if trimmed.starts_with('{') || trimmed.starts_with('[') {
            let value: Value = serde_json::from_str(trimmed).map_err(|error| format!("action: {error}"))?;
            return Self::from_value(&value);
        }
        Ok(vec![Self::short(trimmed)?])
    }

    /// The actions of an authored action: a short text, a command object, or a list.
    pub fn from_value(value: &Value) -> Result<Vec<ScreenAction>, String> {
        match value {
            Value::String(text) => Ok(vec![Self::short(text.trim())?]),
            Value::Array(items) => {
                let mut out = Vec::new();
                for item in items {
                    out.extend(Self::from_value(item)?);
                }
                Ok(out)
            }
            Value::Object(map) => Ok(vec![Self::object(map)?]),
            _ => Err("action: expected a text, an object or a list".to_owned()),
        }
    }

    fn short(text: &str) -> Result<ScreenAction, String> {
        let (name, rest) = text.split_once(':').unwrap_or((text, ""));
        let needs = |what: &str| -> Result<String, String> {
            if rest.is_empty() {
                Err(format!("action \"{text}\": {what} is missing"))
            } else {
                Ok(rest.to_owned())
            }
        };
        Ok(match name {
            "close" => Self::Close,
            "menu" => Self::Menu,
            "open" => Self::Open(needs("the screen")?),
            "toggle" => Self::Toggle(needs("the screen")?),
            "action" => Self::Perform(needs("the action")?),
            "shell" => Self::Shell(needs("the shell action")?),
            "hold" => Self::Hold(needs("the item")?),
            "sound" => Self::Sound(needs("the sound")?),
            // What a tab strip sends: the screen's `local.tab` follows it.
            "tab" => Self::Set { name: "tab".to_owned(), value: Value::from(needs("the tab")?) },
            "set" => {
                let (name, value) =
                    rest.split_once('=').ok_or_else(|| format!("action \"{text}\": expected set:name=value"))?;
                // A number stays a number, so `local.page + 1` adds.
                let value = value.trim();
                let value = match value.parse::<f64>() {
                    Ok(n) if n.is_finite() => number_value(n),
                    _ => match value {
                        "true" => Value::Bool(true),
                        "false" => Value::Bool(false),
                        other => Value::from(other),
                    },
                };
                Self::Set { name: name.trim().to_owned(), value }
            }
            "script" => {
                let (screen, action) =
                    rest.split_once(':').ok_or_else(|| format!("action \"{text}\": expected script:screen:action"))?;
                Self::Script { screen: screen.to_owned(), action: action.to_owned() }
            }
            _ => return Err(format!("unknown action \"{text}\"")),
        })
    }

    fn object(map: &Map<String, Value>) -> Result<ScreenAction, String> {
        let kind = map.get("type").and_then(Value::as_str).ok_or("action: an object needs a type")?;
        let text = |key: &str| -> Result<String, String> {
            match map.get(key) {
                Some(Value::String(text)) if !text.is_empty() => Ok(text.clone()),
                Some(Value::Number(n)) => Ok(n.to_string()),
                _ => Err(format!("action \"{kind}\": {key} is missing")),
            }
        };
        Ok(match kind {
            "close" => Self::Close,
            "menu" => Self::Menu,
            "open" => Self::Open(text("screen")?),
            "toggle" => Self::Toggle(text("screen")?),
            "set" => Self::Set { name: text("name")?, value: map.get("value").cloned().unwrap_or(Value::Null) },
            "action" => Self::Perform(text("id")?),
            "script" => Self::Script { screen: text("screen")?, action: text("action")? },
            "shell" => Self::Shell(text("action")?),
            "hold" => Self::Hold(text("itemId")?),
            "sound" => Self::Sound(text("id")?),
            _ => {
                let command: Command = serde_json::from_value(Value::Object(map.clone()))
                    .map_err(|error| format!("action \"{kind}\": not a screen action or a command ({error})"))?;
                Self::Command(Box::new(command))
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    struct Game;

    impl BindScope for Game {
        fn value(&self, path: &str) -> Option<Value> {
            Some(match path {
                "player.money" => json!(250),
                "player.name" => json!("Ada"),
                "money" => json!("250g"),
                "flag.county-fair:open" => json!(true),
                "inventory.size" => json!(4),
                "half" => json!(0.5),
                _ => return None,
            })
        }

        fn rows(&self, source: &str) -> Option<Vec<Row>> {
            let row = |id: &str, name: &str, quantity: u32| {
                json!({ "id": id, "name": name, "quantity": quantity }).as_object().cloned().unwrap_or_default()
            };
            match source {
                "inventory" => {
                    Some(vec![row("turnip", "Turnip", 3), row("hoe", "Hoe", 1), row("3-day-pass", "Pass", 2)])
                }
                "empty" => Some(Vec::new()),
                _ => None,
            }
        }
    }

    fn value(expression: &str) -> Value {
        let lookup = |path: &str| Game.value(path);
        eval(expression, &lookup).unwrap().value
    }

    #[test]
    fn expressions_read_names_numbers_and_texts() {
        assert_eq!(value("player.money"), json!(250));
        assert_eq!(value("player.money >= 100 && player.name == 'Ada'"), json!(true));
        assert_eq!(value("player.money - 50"), json!(200));
        assert_eq!(value("(1 + 2) * 3 % 5"), json!(4));
        assert_eq!(value("half * 3"), json!(1.5));
        assert_eq!(value("!flag.county-fair:open || false"), json!(false));
        assert_eq!(value("'x' + 2"), json!("x2"));
        assert_eq!(value("1 / 0"), Value::Null);
        assert_eq!(value("-player.money < 0"), json!(true));
        // `||` and `&&` answer the side that decided, so a missing text falls back.
        assert_eq!(value("'' || 'nobody'"), json!("nobody"));
        assert_eq!(value(""), Value::Null);
    }

    #[test]
    fn expressions_say_what_they_cannot_read() {
        let lookup = |path: &str| Game.value(path);
        assert_eq!(eval("player.mony + 1", &lookup).unwrap().unknown, ["player.mony"]);
        assert!(eval("1 +", &lookup).unwrap_err().contains("ends early"));
        assert!(eval("(1", &lookup).unwrap_err().contains("bracket"));
        assert!(eval("1 2", &lookup).unwrap_err().contains("more than one"));
        assert!(eval("'open", &lookup).unwrap_err().contains("no end"));
        assert!(eval("a ? b", &lookup).unwrap_err().contains("unexpected"));
        assert_eq!(expression_names("quantity > 1 && local.tab == 'tools'").unwrap(), ["quantity", "local.tab"]);
    }

    #[test]
    fn expressions_from_content_cannot_nest_deep_enough_to_overflow_the_stack() {
        let lookup = |path: &str| Game.value(path);
        let deep = format!("{}1{}", "(".repeat(100_000), ")".repeat(100_000));
        assert!(eval(&deep, &lookup).unwrap_err().contains("nested too deeply"));
        assert!(eval(&format!("{}1", "!".repeat(100_000)), &lookup).unwrap_err().contains("nested too deeply"));
        // Up to the limit reads as before; the F# check (ScreenExpressions.MaxNesting) agrees.
        let ok = format!("{}1{}", "(".repeat(MAX_NESTING - 1), ")".repeat(MAX_NESTING - 1));
        assert_eq!(eval(&ok, &lookup).unwrap().value, json!(1));
        let over = format!("{}1{}", "(".repeat(MAX_NESTING), ")".repeat(MAX_NESTING));
        assert!(eval(&over, &lookup).is_err());
    }

    #[test]
    fn texts_fill_in_their_braces() {
        assert_eq!(
            text_parts("{a} of {{b}} {c}").unwrap(),
            [TextPart::Expression("a".into()), TextPart::Plain(" of {b} ".into()), TextPart::Expression("c".into())]
        );
        assert!(text_parts("{open").is_err());
        assert_eq!(fill_text("{player.name}: {money} ({half})", &Game, &Locals::new()), "Ada: 250g (0.5)");
    }

    #[test]
    fn repeats_inside_repeats_stop_at_the_screen_widget_limit() {
        // 3^12 (over half a million) texts if bound in full, every frame.
        let mut template = json!({ "type": "text", "text": "{name}" });
        for _ in 0..12 {
            template = json!({ "type": "repeat", "source": "inventory", "template": template });
        }
        let bound = bind(&template, &Game, &Locals::new());
        let max = ScreenLimits::authored().max_widgets;
        assert!(bound.problems.iter().any(|problem| problem.contains(&format!("more than {max} widgets"))));
        fn count(value: &Value) -> usize {
            1 + value["children"].as_array().map_or(0, |children| children.iter().map(count).sum())
        }
        assert!(count(bound.tree.as_ref().unwrap()) <= max);
        assert!(bind_screen(&template, &Game, &Locals::new()).is_ok());
    }

    #[test]
    fn binds_conditions_repeats_slots_and_lists() {
        let mut locals = Locals::new();
        locals.insert("picked".to_owned(), json!(1));
        let template = json!({ "type": "column", "children": [
            { "type": "text", "text": "Hello {player.name}", "bold": "player.money > 100" },
            { "type": "text", "text": "Closed", "when": "!flag.county-fair:open" },
            { "type": "repeat", "source": "inventory", "layout": "grid", "columns": 2, "filter": "quantity > 1",
              "template": { "type": "button", "label": "{index}: {name}",
                            "action": { "type": "useItem", "itemId": "{id}" }, "enabled": "quantity > 2" } },
            { "type": "slots", "source": "inventory", "count": "inventory.size",
              "slot": { "itemId": "{id}", "quantity": "{quantity}", "selected": "index == local.picked",
                        "action": "set:picked={index}", "tooltip": "{name}" } },
            { "type": "list", "source": "inventory", "limit": 1, "item": { "text": "{name}", "detail": "x{quantity}" } },
            { "type": "list", "source": "empty", "empty": { "type": "text", "text": "Nothing" } },
            { "type": "progress", "value": "player.money / 500" },
            { "type": "tabs", "tabs": [{ "id": "a", "label": "{player.name}" }, { "id": "b", "label": "B", "when": "false" }],
              "selected": "{local.tab || 'a'}" },
            { "type": "box", "frame": "slot", "children": [{ "type": "image", "asset": "art", "frameIndex": "local.picked + 1" }] }
        ] });
        let bound = bind(&template, &Game, &locals);
        assert_eq!(bound.problems, Vec::<String>::new());
        let tree = bound.tree.unwrap();
        let children = tree["children"].as_array().unwrap();
        assert_eq!(children.len(), 8, "the closed sign is left out");
        // A tab strip's `selected` is a tab's id, and a box's `frame` a name: neither is evaluated.
        assert_eq!(children[6]["selected"], "a");
        assert_eq!(children[6]["tabs"], json!([{ "id": "a", "label": "Ada" }]));
        assert_eq!(children[7]["frame"], "slot");
        assert_eq!(children[7]["children"][0]["frameIndex"], 2);
        assert_eq!(children[0], json!({ "type": "text", "text": "Hello Ada", "bold": true }));
        assert_eq!(children[1]["type"], "grid");
        assert_eq!(children[1]["children"].as_array().unwrap().len(), 2);
        assert_eq!(children[1]["children"][0]["label"], "0: Turnip");
        assert_eq!(children[1]["children"][0]["action"], r#"{"type":"useItem","itemId":"turnip"}"#);
        assert_eq!(children[1]["children"][1]["enabled"], false);
        let slots = children[2]["slots"].as_array().unwrap();
        assert_eq!(slots.len(), 4, "padded to the backpack's size");
        assert_eq!(
            slots[1],
            json!({ "itemId": "hoe", "quantity": 1, "selected": true, "action": "set:picked=1", "tooltip": "Hoe" })
        );
        assert_eq!(slots[3], json!({}));
        assert_eq!(children[3]["items"], json!([{ "text": "Turnip", "detail": "x3" }]));
        assert_eq!(children[4], json!({ "type": "text", "text": "Nothing" }));
        assert_eq!(children[5]["value"], json!(0.5));
        // The bound tree is one the parser takes.
        let parsed = bind_screen(&template, &Game, &locals).unwrap();
        assert_eq!(parsed.texts()[0], "Hello Ada");
    }

    #[test]
    fn binding_reports_what_it_did_not_know() {
        let template = json!({ "type": "column", "children": [
            { "type": "text", "text": "{player.gold}" },
            { "type": "repeat", "source": "pockets", "template": { "type": "divider" } },
            { "type": "text", "text": "{1 +}" }
        ] });
        let bound = bind(&template, &Game, &Locals::new());
        assert_eq!(bound.problems.len(), 3);
        assert!(bound.problems[0].contains("player.gold"));
        assert!(bound.problems[1].contains("pockets"));
        assert!(bound.problems[2].contains("ends early"));
        // A root that does not hold shows an empty screen.
        let hidden = json!({ "type": "text", "text": "x", "when": "false" });
        assert_eq!(bind(&hidden, &Game, &Locals::new()).tree, None);
        assert!(bind_screen(&hidden, &Game, &Locals::new()).unwrap().children().is_empty());
        assert!(holds("flag.county-fair:open", &Game, &Locals::new()));
        assert!(!holds("1 +", &Game, &Locals::new()));
    }

    #[test]
    fn actions_are_short_texts_commands_or_lists() {
        assert_eq!(ScreenAction::parse("close").unwrap(), [ScreenAction::Close]);
        assert_eq!(ScreenAction::parse("open:crafting").unwrap(), [ScreenAction::Open("crafting".into())]);
        assert_eq!(
            ScreenAction::parse("set:page=2").unwrap(),
            [ScreenAction::Set { name: "page".into(), value: json!(2) }]
        );
        assert_eq!(
            ScreenAction::parse("script:ledger:tip").unwrap(),
            [ScreenAction::Script { screen: "ledger".into(), action: "tip".into() }]
        );
        assert_eq!(ScreenAction::parse("action:ring-bell").unwrap(), [ScreenAction::Perform("ring-bell".into())]);
        // A tab strip's own action sets the screen's `local.tab`.
        assert_eq!(
            ScreenAction::parse("tab:sell").unwrap(),
            [ScreenAction::Set { name: "tab".into(), value: json!("sell") }]
        );
        let list = ScreenAction::parse(r#"[{"type":"useItem","itemId":"turnip"},"close"]"#).unwrap();
        assert_eq!(
            list,
            [ScreenAction::Command(Box::new(Command::UseItem { item_id: "turnip".into() })), ScreenAction::Close]
        );
        assert_eq!(
            ScreenAction::from_value(&json!({ "type": "set", "name": "tab", "value": "tools" })).unwrap(),
            [ScreenAction::Set { name: "tab".into(), value: json!("tools") }]
        );
        assert!(ScreenAction::parse("open").unwrap_err().contains("missing"));
        assert!(ScreenAction::parse("dance").unwrap_err().contains("unknown action"));
        assert!(ScreenAction::parse(r#"{"type":"teleportHome"}"#).unwrap_err().contains("not a screen action"));
    }
}
