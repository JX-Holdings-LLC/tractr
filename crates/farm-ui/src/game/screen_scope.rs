//! What a screen of the game's own can name (docs/CREATOR-GUIDE.md "Screens"): the values and
//! the sources of the running game, read from the same [`GameView`] the built-in screens draw
//! from, so a creator's screen shows what the built-in one would (rules come from
//! `farm_sim::overlay`, never from the UI).
//!
//! [`VALUES`] and [`SOURCES`] list the vocabulary; the editor's checks and pickers mirror them
//! (F# `UiBindings`), and a test holds the lists to what [`GameScope`] answers.

use super::{category, held, GameView};
use crate::format::num;
use crate::i18n::Lang;
use crate::input::InputDevice;
use crate::settings::BindAction;
use farm_runtime::screen_bind::{number_value, BindScope, Row};
use farm_sim::schema::{quest_statuses, InventorySlot, Quest};
use farm_sim::units;
use serde_json::{json, Value};

/// What a screen can say about the game itself, also before a game is loaded (the title
/// screen).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GameInfoView {
    pub title: String,
    pub version: String,
    pub author: String,
    /// A save to continue from exists.
    pub has_save: bool,
    /// The game can quit to the desktop (not in a browser or the editor).
    pub can_quit: bool,
    /// Save slots, loading and the title screen exist (not in the editor's Play Mode).
    pub standalone: bool,
}

/// The names a screen can read anywhere, with what they are (F# `UiBindings.Values`). A name
/// ending in `.*` takes an id after the dot (`flag.met-mayor`, `count.turnip`).
pub const VALUES: &[(&str, &str)] = &[
    ("game.title", "The game's title"),
    ("game.version", "The game's version"),
    ("game.author", "The game's author"),
    ("game.hasSave", "Whether a save to continue from exists"),
    ("game.canQuit", "Whether the game can quit to the desktop"),
    ("game.standalone", "Whether save slots and the title screen exist (not in Play Mode)"),
    ("money", "The player's money in the game's words (120g)"),
    ("player.name", "The player's name"),
    ("player.money", "The player's money as a number"),
    ("player.energy", "Energy points left"),
    ("player.maxEnergy", "The most energy the player can have"),
    ("player.energyRatio", "Energy from 0 to 1, for a progress bar"),
    ("player.health", "Health points left (games with combat)"),
    ("player.maxHealth", "The most health the player can have"),
    ("player.healthRatio", "Health from 0 to 1, for a progress bar"),
    ("player.scene", "The name of the scene the player is in"),
    ("clock.time", "The time of day as the HUD shows it"),
    ("clock.hour", "The hour, 0 to 23"),
    ("clock.minute", "The minute, 0 to 59"),
    ("clock.day", "The day of the season"),
    ("clock.days", "Days played, counting from 1"),
    ("clock.seasonDays", "Days in the season"),
    ("clock.season", "The season's name"),
    ("clock.seasonId", "The season's id"),
    ("clock.weekday", "The weekday's name"),
    ("clock.year", "The year"),
    ("clock.weather", "The weather's name"),
    ("clock.weatherId", "The weather's id"),
    ("inventory.used", "Backpack slots in use"),
    ("inventory.size", "Backpack slots"),
    ("inventory.free", "Backpack slots left"),
    ("inventory.value", "What the backpack is worth, in the game's words"),
    ("held.seed", "The seed held for planting (an item id)"),
    ("held.fertilizer", "The fertilizer held for planting (an item id)"),
    ("mail.unread", "Letters not read yet"),
    ("shop.open", "Whether a shop is open"),
    ("shop.id", "The open shop's id"),
    ("shop.name", "The open shop's name"),
    ("shop.buys", "Whether the open shop buys items"),
    ("storage.open", "Whether a chest or shipping bin is open"),
    ("storage.name", "The open chest's name"),
    ("storage.used", "Slots the open chest uses"),
    ("storage.slots", "Slots the open chest has"),
    ("storage.shipping", "Whether the open chest is a shipping bin"),
    ("dialogue.open", "Whether a conversation is open"),
    ("dialogue.npc", "The id of who is speaking"),
    ("dialogue.speaker", "The name of who is speaking"),
    ("dialogue.text", "What they say"),
    ("dialogue.expression", "The portrait expression of the line"),
    ("facing.machine", "The name of the machine the player faces"),
    ("flag.*", "A story flag or variable"),
    ("count.*", "How many of an item the player holds"),
    ("property.*", "The value of one of the game's properties"),
    ("key.*", "The key or button of a control (key.interact)"),
    ("tr.*", "A word of the built-in interface in the player's language (tr.common.close)"),
    ("local.*", "A variable of this screen, set with a set action"),
];

/// The sources a `repeat`, `slots` or `list` can read, with the fields of their rows (F#
/// `UiBindings.Sources`). Every row also has `index`.
pub const SOURCES: &[(&str, &[&str])] = &[
    (
        "inventory",
        &[
            "id",
            "name",
            "description",
            "quantity",
            "quality",
            "stars",
            "kind",
            "value",
            "price",
            "stackable",
            "durability",
            "maxDurability",
            "canUse",
            "canHold",
            "held",
            "canWear",
            "canGift",
        ],
    ),
    ("worn", &["slot", "id", "name"]),
    (
        "recipes",
        &["id", "name", "category", "ingredients", "output", "outputName", "quantity", "machine", "craftable", "reason"],
    ),
    ("quests", &["id", "name", "description", "status", "active", "completed", "objectives", "rewards"]),
    (
        "shopStock",
        &["id", "name", "description", "cost", "price", "stock", "limited", "affordable", "canBuy"],
    ),
    ("shopSell", &["id", "name", "description", "quantity", "quality", "stars", "cost", "price"]),
    ("storage", &["slot", "id", "name", "description", "quantity", "quality", "stars", "value", "price"]),
    ("dialogueOptions", &["text", "number"]),
    ("skills", &["id", "name", "level", "xp", "next", "ratio"]),
    ("properties", &["id", "name", "value", "min", "max", "ratio", "unit", "text"]),
    ("mail", &["slot", "id", "subject", "from", "text", "read", "day"]),
    ("relationships", &["id", "name", "hearts", "points"]),
    ("tools", &["id", "name", "description", "key"]),
];

/// A [`BindScope`] over the game info alone: the title screen, before a game is loaded.
#[derive(Debug, Clone, Copy)]
pub struct ShellScope<'a> {
    pub info: &'a GameInfoView,
    pub lang: Lang,
}

fn info_value(info: &GameInfoView, path: &str) -> Option<Value> {
    Some(match path {
        "game.title" => json!(info.title),
        "game.version" => json!(info.version),
        "game.author" => json!(info.author),
        "game.hasSave" => json!(info.has_save),
        "game.canQuit" => json!(info.can_quit),
        "game.standalone" => json!(info.standalone),
        _ => return None,
    })
}

fn translated(lang: Lang, path: &str) -> Option<Value> {
    let key = path.strip_prefix("tr.")?;
    Some(json!(lang.get(key).unwrap_or(key)))
}

impl BindScope for ShellScope<'_> {
    fn value(&self, path: &str) -> Option<Value> {
        info_value(self.info, path).or_else(|| translated(self.lang, path))
    }

    fn rows(&self, _source: &str) -> Option<Vec<Row>> {
        None
    }
}

/// A [`BindScope`] over the running game.
#[derive(Debug, Clone, Copy)]
pub struct GameScope<'a> {
    pub view: &'a GameView<'a>,
    pub lang: Lang,
    pub device: InputDevice,
}

fn row(value: Value) -> Row {
    match value {
        Value::Object(map) => map,
        _ => Row::new(),
    }
}

/// The control of a name (`interact`, `moveUp`: F# `UiControlActions`).
pub fn bind_action(name: &str) -> Option<BindAction> {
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

impl GameScope<'_> {
    fn stars(&self, quality: Option<&str>) -> u32 {
        quality
            .and_then(|quality| {
                farm_sim::vocabulary::crop_qualities(self.view.content).iter().find(|tier| tier.id == quality)
            })
            .map_or(0, |tier| tier.stars.min(10))
    }

    fn max_energy(&self) -> i32 {
        let (state, content) = (self.view.state, self.view.content);
        let max = if state.player.max_energy > 0 { state.player.max_energy } else { content.settings.max_energy };
        max.saturating_add(
            farm_sim::skills::stat_bonus_for(content, state, "maxEnergy").saturating_mul(units::ENERGY_POINT),
        )
        .max(1)
    }

    fn max_health(&self) -> Option<i32> {
        let (state, content) = (self.view.state, self.view.content);
        farm_sim::combat::max_health(&content.settings).map(|base| {
            state
                .player
                .max_health
                .unwrap_or(base)
                .saturating_add(farm_sim::skills::stat_bonus_for(content, state, "maxHealth"))
                .max(1)
        })
    }

    /// The fields every item slot has.
    fn slot_row(&self, slot: &InventorySlot) -> Row {
        let view = self.view;
        let item = &slot.item;
        let value = farm_sim::economy::quality_value(view.content, item, slot.quality.as_deref());
        row(json!({
            "id": item.id,
            "name": super::slot_name(view.content, &item.name, slot.quality.as_deref()),
            "description": item.description,
            "quantity": slot.quantity,
            "quality": slot.quality.clone().unwrap_or_default(),
            "stars": self.stars(slot.quality.as_deref()),
            "value": value,
            "price": view.money(self.lang, value),
        }))
    }

    fn inventory(&self) -> Vec<Row> {
        let view = self.view;
        view.state
            .player
            .inventory
            .iter()
            .map(|slot| {
                let item = &slot.item;
                let kind = category(view.content, item);
                let has_action = item.use_action_id.as_deref().is_some_and(|id| !id.is_empty());
                let mut out = self.slot_row(slot);
                out.insert("kind".into(), json!(item.r#type));
                out.insert("stackable".into(), json!(item.stackable));
                out.insert("durability".into(), item.durability.map_or(Value::Null, |n| json!(n)));
                out.insert("maxDurability".into(), item.max_durability.map_or(Value::Null, |n| json!(n)));
                out.insert("canUse".into(), json!(has_action || kind.is_some_and(|kind| kind.edible)));
                out.insert("canHold".into(), json!(kind.is_some_and(|kind| kind.plantable || kind.fertilizer)));
                out.insert("held".into(), json!(view.planting.holds(&item.id)));
                out.insert("canWear".into(), json!(item.wear.is_some()));
                out.insert("canGift".into(), json!(kind.is_none_or(|kind| kind.giftable)));
                out
            })
            .collect()
    }

    fn recipes(&self) -> Vec<Row> {
        let view = self.view;
        let facing = view.overlay.facing_tile(view.state).and_then(|tile| tile.machine.as_ref());
        view.content
            .recipes
            .iter()
            // Hand recipes, and those of the machine the player faces.
            .filter(|recipe| match recipe.machine_type_id.as_deref() {
                None => true,
                Some(kind) => facing.is_some_and(|machine| machine.type_id == kind),
            })
            .map(|recipe| {
                let machine = recipe.machine_type_id.is_some();
                let status = view.overlay.status(&recipe.id);
                let craftable = if machine { view.overlay.ingredients(&recipe.id) } else { status.craftable };
                let ingredients = recipe
                    .requirements()
                    .map(|requirement| {
                        let label = farm_sim::crafting::requirement_label(view.ctx, requirement);
                        format!("{}x {}", num(requirement.quantity), self.lang.message(&label))
                    })
                    .collect::<Vec<_>>()
                    .join(", ");
                let output = recipe.outputs.first();
                let reason = status
                    .missing
                    .as_ref()
                    .or(status.message.as_ref())
                    .map(|message| self.lang.message(message))
                    .unwrap_or_default();
                row(json!({
                    "id": recipe.id,
                    "name": recipe.name,
                    "category": recipe.category,
                    "ingredients": ingredients,
                    "output": output.map(|output| output.item_id.clone()).unwrap_or_default(),
                    "outputName": output.map(|output| super::item_name(view.content, &output.item_id)).unwrap_or_default(),
                    "quantity": output.map_or(0, |output| output.quantity),
                    "machine": machine,
                    "craftable": craftable,
                    "reason": if craftable { String::new() } else { reason },
                }))
            })
            .collect()
    }

    fn quest_row(&self, quest: &Quest, status: &str) -> Row {
        let view = self.view;
        let fill = |text: &str| farm_sim::substitution::fill(view.content, view.state, text).into_owned();
        let progress = view.state.quests.get(&quest.id);
        let completed = status == quest_statuses::COMPLETED;
        let objectives = quest
            .objectives
            .iter()
            .map(|objective| {
                let entry = progress.and_then(|p| p.objectives.as_ref()).and_then(|map| map.get(&objective.id));
                let done = completed || entry.is_some_and(|entry| entry.completed);
                format!("{} {}", if done { "\u{2713}" } else { "\u{2022}" }, fill(&objective.description))
            })
            .collect::<Vec<_>>()
            .join("\n");
        let mut rewards = Vec::new();
        if let Some(amount) = quest.rewards.money.filter(|amount| *amount > 0) {
            rewards.push(view.money(self.lang, amount));
        }
        for reward in quest.rewards.items.iter().flatten() {
            rewards.push(format!("{}\u{00d7} {}", num(reward.quantity), super::item_name(view.content, &reward.item_id)));
        }
        row(json!({
            "id": quest.id,
            "name": fill(&quest.name),
            "description": fill(&quest.description),
            "status": status,
            "active": status == quest_statuses::ACTIVE,
            "completed": completed,
            "objectives": objectives,
            "rewards": rewards.join(" \u{00b7} "),
        }))
    }

    /// Active quests, then completed ones (a rolled board request shows as it was rolled).
    fn quests(&self) -> Vec<Row> {
        let view = self.view;
        let mut rows = Vec::new();
        for wanted in [quest_statuses::ACTIVE, quest_statuses::COMPLETED] {
            for (id, progress) in view.state.quests.iter().filter(|(_, progress)| progress.status == wanted) {
                let quest =
                    progress.request.as_deref().or_else(|| view.content.quests.iter().find(|quest| quest.id == *id));
                if let Some(quest) = quest {
                    rows.push(self.quest_row(quest, wanted));
                }
            }
        }
        rows
    }

    fn shop_stock(&self) -> Vec<Row> {
        let view = self.view;
        let Some(shop) = view.overlay.shop.as_deref() else { return Vec::new() };
        let season = &view.state.clock.season;
        shop.stock
            .iter()
            .filter_map(|entry| Some((entry, view.content.items.iter().find(|item| item.id == entry.item_id)?)))
            .filter(|(entry, _)| match &entry.seasons {
                Some(seasons) if !seasons.is_empty() => seasons.contains(season),
                _ => true,
            })
            .map(|(entry, item)| {
                let cost = farm_sim::commerce::price(
                    view.ctx,
                    view.state,
                    shop,
                    &item.id,
                    entry.price.unwrap_or(item.value),
                    false,
                );
                let remaining = view.overlay.remaining(&entry.item_id);
                let limited = entry.daily_limit.is_some();
                let affordable = view.state.player.money >= cost;
                let in_stock = !limited || remaining.is_some_and(|left| left > 0);
                row(json!({
                    "id": item.id,
                    "name": item.name,
                    "description": item.description,
                    "cost": cost,
                    "price": view.money(self.lang, cost),
                    "stock": if limited { remaining.map_or(Value::Null, |left| json!(left)) } else { Value::Null },
                    "limited": limited,
                    "affordable": affordable,
                    "canBuy": affordable && in_stock,
                }))
            })
            .collect()
    }

    /// What the open shop buys from the backpack: one row per item and quality.
    fn shop_sell(&self) -> Vec<Row> {
        let view = self.view;
        let Some(shop) = view.overlay.shop.as_deref().filter(|shop| shop.buys_items) else { return Vec::new() };
        let mut stacks: Vec<(&InventorySlot, u32)> = Vec::new();
        for slot in view
            .state
            .player
            .inventory
            .iter()
            .filter(|slot| category(view.content, &slot.item).is_none_or(|kind| kind.sellable))
        {
            match stacks.iter_mut().find(|(first, _)| first.item.id == slot.item.id && first.quality == slot.quality) {
                Some((_, total)) => *total = total.saturating_add(slot.quantity),
                None => stacks.push((slot, slot.quantity)),
            }
        }
        // The row's own quality (the plain one included), never another quality's units.
        let plain = farm_sim::vocabulary::crop_qualities(view.content).first().map(|tier| tier.id.clone());
        stacks
            .into_iter()
            .map(|(slot, quantity)| {
                let base = farm_sim::economy::sell_unit_price_with_quality(
                    view.content,
                    &slot.item,
                    slot.quality.as_deref(),
                    shop,
                );
                let cost = farm_sim::commerce::price(view.ctx, view.state, shop, &slot.item.id, base, true);
                let mut out = self.slot_row(slot);
                out.insert("quantity".into(), json!(quantity));
                out.insert(
                    "quality".into(),
                    json!(slot.quality.clone().or_else(|| plain.clone()).unwrap_or_else(|| "normal".to_owned())),
                );
                out.insert("cost".into(), json!(cost));
                out.insert("price".into(), json!(view.money(self.lang, cost)));
                out.remove("value");
                out
            })
            .collect()
    }

    fn storage(&self) -> Vec<Row> {
        let Some(storage) = self.view.overlay.storage.as_ref() else { return Vec::new() };
        storage
            .contents
            .iter()
            .enumerate()
            .map(|(index, slot)| {
                let mut out = self.slot_row(slot);
                out.insert("slot".into(), json!(index));
                out
            })
            .collect()
    }

    fn skills(&self) -> Vec<Row> {
        let view = self.view;
        view.content
            .settings
            .skill_definitions()
            .iter()
            .map(|definition| {
                let learned = view.state.player.skills.get(&definition.id);
                let level = learned.map_or(0, |skill| skill.level);
                let xp = learned.map_or(0, |skill| skill.xp);
                let next = view.content.settings.skill_level_curve.get(level as usize + 1).copied();
                let ratio = next.filter(|next| *next > 0).map_or(1.0, |next| (f64::from(xp) / f64::from(next)).min(1.0));
                row(json!({
                    "id": definition.id,
                    "name": definition.name,
                    "level": level,
                    "xp": xp,
                    "next": next.map_or(Value::Null, |next| json!(next)),
                    "ratio": number_value(ratio),
                }))
            })
            .collect()
    }

    /// The game's properties that have a value where the player is.
    fn properties(&self) -> Vec<Row> {
        let view = self.view;
        let milli = i64::from(units::MILLI_ONE);
        view.content
            .properties
            .iter()
            .filter_map(|definition| {
                let value = farm_sim::properties::value_in_view(view.state, definition)?;
                let span = (definition.max - definition.min).max(1);
                let unit = definition.unit.clone().unwrap_or_default();
                let shown = match unit.as_str() {
                    "" => num(value.div_euclid(milli)),
                    // "72%", but "72 kPa".
                    unit if unit.chars().all(|c| !c.is_alphanumeric()) => format!("{}{unit}", num(value.div_euclid(milli))),
                    unit => format!("{} {unit}", num(value.div_euclid(milli))),
                };
                Some(row(json!({
                    "id": definition.id,
                    "name": definition.name,
                    "value": number_value(value as f64 / milli as f64),
                    "min": number_value(definition.min as f64 / milli as f64),
                    "max": number_value(definition.max as f64 / milli as f64),
                    "ratio": number_value(((value - definition.min) as f64 / span as f64).clamp(0.0, 1.0)),
                    "unit": unit,
                    "text": shown,
                })))
            })
            .collect()
    }

    fn mail(&self) -> Vec<Row> {
        let view = self.view;
        view.state
            .mailbox
            .iter()
            .enumerate()
            .filter_map(|(index, letter)| {
                let definition = view.content.mail.iter().find(|mail| mail.id == letter.mail_id)?;
                let from = view
                    .content
                    .npcs
                    .iter()
                    .find(|npc| npc.id == definition.from)
                    .map_or(definition.from.as_str(), |npc| npc.name.as_str());
                Some(row(json!({
                    "slot": index,
                    "id": definition.id,
                    "subject": farm_sim::substitution::fill(view.content, view.state, &definition.subject),
                    "from": from,
                    "text": farm_sim::substitution::fill(view.content, view.state, &definition.text),
                    "read": letter.read,
                    "day": letter.day,
                })))
            })
            .collect()
    }

    /// The people the player has met.
    fn relationships(&self) -> Vec<Row> {
        let view = self.view;
        view.content
            .npcs
            .iter()
            .filter_map(|npc| {
                let social = view.state.social.get(&npc.id)?;
                Some(row(json!({
                    "id": npc.id,
                    "name": npc.name,
                    "hearts": farm_sim::social::hearts(social.friendship),
                    "points": social.friendship,
                })))
            })
            .collect()
    }
}

impl BindScope for GameScope<'_> {
    fn value(&self, path: &str) -> Option<Value> {
        let view = self.view;
        let (state, content) = (view.state, view.content);
        if let Some(value) = info_value(view.info, path).or_else(|| translated(self.lang, path)) {
            return Some(value);
        }
        if let Some(name) = path.strip_prefix("flag.") {
            return Some(state.flags.get(name).cloned().unwrap_or(Value::Null));
        }
        if let Some(item) = path.strip_prefix("count.") {
            return Some(json!(held(state, item)));
        }
        if let Some(id) = path.strip_prefix("property.") {
            let definition = content.properties.iter().find(|definition| definition.id == id)?;
            let milli = f64::from(units::MILLI_ONE);
            return Some(
                farm_sim::properties::value_in_view(state, definition)
                    .map_or(Value::Null, |value| number_value(value as f64 / milli)),
            );
        }
        if let Some(name) = path.strip_prefix("key.") {
            let action = bind_action(name)?;
            return Some(json!(super::hud::prompt(view, self.device, action, self.lang)));
        }
        let clock = &state.clock;
        let minute = units::whole_minute(clock.time_minutes);
        let storage = view.overlay.storage.as_ref();
        let dialogue = state.dialogue.as_ref();
        Some(match path {
            "money" => json!(view.money(self.lang, state.player.money)),
            "player.name" => json!(state.player.name),
            "player.money" => json!(state.player.money),
            "player.energy" => json!(state.player.energy.div_euclid(units::ENERGY_POINT)),
            "player.maxEnergy" => json!(self.max_energy().div_euclid(units::ENERGY_POINT)),
            "player.energyRatio" => {
                number_value((f64::from(state.player.energy) / f64::from(self.max_energy())).clamp(0.0, 1.0))
            }
            "player.health" => state.player.health.map_or(Value::Null, |health| json!(health.max(0))),
            "player.maxHealth" => self.max_health().map_or(Value::Null, |max| json!(max)),
            "player.healthRatio" => match (state.player.health, self.max_health()) {
                (Some(health), Some(max)) => {
                    number_value((f64::from(health.max(0)) / f64::from(max.max(1))).clamp(0.0, 1.0))
                }
                _ => Value::Null,
            },
            "player.scene" => json!(state
                .world
                .scenes
                .iter()
                .find(|scene| scene.id == state.player.scene_id)
                .map_or(state.player.scene_id.as_str(), |scene| scene.name.as_str())),
            "clock.time" => json!(view.calendar.time_text),
            "clock.hour" => json!((minute / 60) % 24),
            "clock.minute" => json!(minute % 60),
            "clock.day" => json!(view.calendar.day_of_season),
            "clock.days" => json!(clock.day),
            "clock.seasonDays" => json!(view.calendar.season_days),
            "clock.season" => json!(view
                .calendar
                .season_name
                .clone()
                .unwrap_or_else(|| crate::format::season_name(&clock.season, self.lang))),
            "clock.seasonId" => json!(clock.season),
            "clock.weekday" => json!(view.calendar.weekday_name.clone().unwrap_or_default()),
            "clock.year" => json!(clock.year),
            "clock.weather" => json!(content
                .weather
                .types
                .iter()
                .find(|weather| weather.id == clock.weather_id)
                .map_or_else(|| self.lang.tr("hud.sunny").to_owned(), |weather| weather.name.clone())),
            "clock.weatherId" => json!(clock.weather_id),
            "inventory.used" => json!(state.player.inventory.len()),
            "inventory.size" => json!(state.player.max_inventory_size),
            "inventory.free" => {
                json!(i64::from(state.player.max_inventory_size) - state.player.inventory.len() as i64)
            }
            "inventory.value" => {
                let total: i64 = state
                    .player
                    .inventory
                    .iter()
                    .map(|slot| {
                        farm_sim::economy::quality_value(content, &slot.item, slot.quality.as_deref())
                            .saturating_mul(i64::from(slot.quantity))
                    })
                    .sum();
                json!(view.money(self.lang, total))
            }
            "held.seed" => json!(view.planting.seed.clone().unwrap_or_default()),
            "held.fertilizer" => json!(view.planting.fertilizer.clone().unwrap_or_default()),
            "mail.unread" => json!(view.overlay.unread_mail),
            "shop.open" => json!(state.shop.is_some()),
            "shop.id" => json!(view.overlay.shop.as_deref().map(|shop| shop.id.clone()).unwrap_or_default()),
            "shop.name" => json!(view.overlay.shop.as_deref().map(|shop| shop.name.clone()).unwrap_or_default()),
            "shop.buys" => json!(view.overlay.shop.as_deref().is_some_and(|shop| shop.buys_items)),
            "storage.open" => json!(storage.is_some()),
            "storage.name" => json!(storage.map(|storage| storage.name.clone()).unwrap_or_default()),
            "storage.used" => json!(storage.map_or(0, |storage| storage.contents.len())),
            "storage.slots" => json!(storage.map_or(0, |storage| storage.slots)),
            "storage.shipping" => json!(storage.is_some_and(|storage| storage.shipping)),
            "dialogue.open" => json!(dialogue.is_some()),
            "dialogue.npc" => json!(dialogue.map(|active| active.npc_id.clone()).unwrap_or_default()),
            "dialogue.speaker" => json!(dialogue
                .map(|active| {
                    content
                        .npcs
                        .iter()
                        .find(|npc| npc.id == active.npc_id)
                        .map_or(active.npc_id.clone(), |npc| npc.name.clone())
                })
                .unwrap_or_default()),
            "dialogue.text" => json!(view.overlay.dialogue_text.clone().unwrap_or_default()),
            "dialogue.expression" => json!(view.overlay.dialogue_expression.clone().unwrap_or_default()),
            "facing.machine" => json!(view
                .overlay
                .facing_tile(state)
                .and_then(|tile| tile.machine.as_ref())
                .and_then(|machine| content.machine_types.iter().find(|kind| kind.id == machine.type_id))
                .map(|kind| kind.name.clone())
                .unwrap_or_default()),
            _ => return None,
        })
    }

    fn rows(&self, source: &str) -> Option<Vec<Row>> {
        let view = self.view;
        Some(match source {
            "inventory" => self.inventory(),
            "worn" => view
                .state
                .player
                .worn
                .iter()
                .filter_map(|worn| {
                    let slot = worn.item.wear.as_ref()?.slot.clone();
                    Some(row(json!({ "slot": slot, "id": worn.item.id, "name": worn.item.name })))
                })
                .collect(),
            "recipes" => self.recipes(),
            "quests" => self.quests(),
            "shopStock" => self.shop_stock(),
            "shopSell" => self.shop_sell(),
            "storage" => self.storage(),
            "dialogueOptions" => view
                .overlay
                .visible_dialogue_options
                .iter()
                .enumerate()
                .map(|(index, option)| row(json!({ "text": option.text, "number": index + 1 })))
                .collect(),
            "skills" => self.skills(),
            "properties" => self.properties(),
            "mail" => self.mail(),
            "relationships" => self.relationships(),
            "tools" => farm_sim::vocabulary::tools(view.content)
                .iter()
                .map(|tool| {
                    row(json!({
                        "id": tool.id,
                        "name": tool.name,
                        "description": tool.description,
                        "key": tool.key.clone().unwrap_or_default(),
                    }))
                })
                .collect(),
            _ => return None,
        })
    }
}
