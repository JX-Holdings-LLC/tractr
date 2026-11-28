//! Port of `Crafting.cs` (packages/engine-schemas/src/crafting.ts).
//! Crafting & machines (M4a) — the "central system".

use super::content::InventorySlot;
use super::farm::AreaEffect;
use super::graphics::VisualRef;
use super::is_false;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RecipeIngredient {
    pub item_id: String,
    /// int, positive.
    #[serde(with = "crate::units::count")]
    pub quantity: u32,
    /// A recipe input, fuel or catalyst: any item carrying this tag (`Item.tags`) also counts.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tag: Option<String>,
    /// A recipe input, fuel or catalyst: any of these items also counts, after `item_id`.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub any_of: Vec<String>,
    /// A recipe input, fuel or catalyst: the lowest crop quality accepted (one of the game's
    /// tiers); absent: any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_quality: Option<String>,
    /// An output, or finished goods in a machine: the crop quality of these units; absent: normal,
    /// or for an output the recipe's `output_quality`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quality: Option<String>,
}

impl RecipeIngredient {
    /// `quantity` of the exact item `item_id`, at normal quality.
    pub fn of(item_id: impl Into<String>, quantity: u32) -> Self {
        Self { item_id: item_id.into(), quantity, ..Self::default() }
    }

    /// Whether more than one item can satisfy it (a tag or alternatives).
    pub fn is_flexible(&self) -> bool {
        self.tag.as_deref().is_some_and(|tag| !tag.is_empty()) || !self.any_of.is_empty()
    }
}

/// How a recipe's outputs take their quality from the inputs it used (`RecipeDefinition.output_quality`).
pub mod output_qualities {
    /// The lowest quality among the input units used.
    pub const LOWEST: &str = "lowest";
    /// The highest quality among the input units used.
    pub const HIGHEST: &str = "highest";
    /// The mean rank of the input units used, rounded down.
    pub const AVERAGE: &str = "average";
    /// Every rule; any other value names a quality tier the outputs always get.
    pub const ALL: [&str; 3] = [LOWEST, HIGHEST, AVERAGE];
}

/// TS `RecipeUnlockSchema.skill` (inline object).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RecipeSkillRequirement {
    pub skill: String,
    /// int.
    #[serde(with = "crate::units::count")]
    pub level: u32,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RecipeUnlock {
    /// Requires a skill at a minimum level.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skill: Option<RecipeSkillRequirement>,
    /// Requires a completed quest.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quest_id: Option<String>,
    /// Only craftable in these seasons.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seasons: Option<Vec<String>>,
    /// Conditions that must all hold (the events' condition vocabulary: flags, variables,
    /// properties, hearts, time…).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub conditions: Vec<super::EventCondition>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct RecipeDefinition {
    pub id: String,
    pub name: String,
    pub inputs: Vec<RecipeIngredient>,
    pub outputs: Vec<RecipeIngredient>,
    /// In-game minutes a machine needs; 0 = instant hand-craft. nonnegative.
    #[serde(with = "crate::units::count")]
    pub processing_minutes: u32,
    /// Machine type required; absent = craftable by hand.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub machine_type_id: Option<String>,
    /// Freeform crafting discipline for UI grouping ('cooking', 'magic', 'carpentry', …).
    pub category: String,
    /// Hand-craftable only while near a machine providing this station category.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub requires_station_category: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unlock: Option<RecipeUnlock>,
    /// Items the player must hold that are not used up: tools, moulds, catalysts.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub catalysts: Vec<RecipeIngredient>,
    /// Items used up besides the inputs, which give the outputs no quality: coal, charges.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub fuel: Vec<RecipeIngredient>,
    /// How the outputs' quality follows the inputs used: one of [`output_qualities`], or a
    /// quality tier id. Absent: outputs are normal quality (or their own `quality`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output_quality: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl RecipeDefinition {
    /// Every input, fuel and catalyst, in that order.
    pub fn requirements(&self) -> impl Iterator<Item = &RecipeIngredient> {
        self.inputs.iter().chain(&self.fuel).chain(&self.catalysts)
    }
}

impl Default for RecipeDefinition {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            inputs: Vec::new(),
            outputs: Vec::new(),
            processing_minutes: 0,
            machine_type_id: None,
            category: "crafting".to_owned(),
            requires_station_category: None,
            unlock: None,
            catalysts: Vec::new(),
            fuel: Vec::new(),
            output_quality: None,
            extra: Map::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MachineTypeDefinition {
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub visual: Option<VisualRef>,
    pub description: String,
    /// Renderer hint.
    pub color: String,
    /// Item consumed to place this machine (crafted or bought).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_id: Option<String>,
    pub blocks_movement: bool,
    /// Station categories a placed machine of this type provides to nearby hand-crafting (e.g. a
    /// Kitchen provides 'cooking').
    pub station_categories: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fish_production: Option<super::FishProduction>,
    /// Slots of storage: a chest (M5). Absent: none (a shipping bin has
    /// [`super::DEFAULT_SHIPPING_SLOTS`]).
    #[serde(skip_serializing_if = "Option::is_none", with = "crate::units::count::opt")]
    pub storage: Option<u32>,
    /// A shipping bin (M6): what it holds is sold overnight.
    #[serde(skip_serializing_if = "is_false")]
    pub shipping: bool,
    /// A gate (M5): interacting opens and closes it, and an open gate never blocks.
    #[serde(skip_serializing_if = "is_false")]
    pub gate: bool,
    /// What it does to the tiles around it (M5): sprinklers, scarecrows.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub area_effects: Vec<AreaEffect>,
    /// The light it gives at night (M8: a lamp, a brazier, a furnace).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub light: Option<super::world::LightSource>,
    /// Jobs it holds waiting behind the running one (a production queue). Absent or 0: one job
    /// at a time, and its goods are collected before the next is loaded.
    #[serde(skip_serializing_if = "Option::is_none", with = "crate::units::count::opt")]
    pub queue: Option<u32>,
    /// Units of finished goods it holds before it pauses; a job whose goods would not fit waits,
    /// finished, until they are collected. Absent: no limit.
    #[serde(skip_serializing_if = "Option::is_none", with = "crate::units::count::opt")]
    pub output_capacity: Option<u32>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl MachineTypeDefinition {
    /// The jobs it holds waiting, cut down to [`MAX_MACHINE_QUEUE`].
    pub fn queue_slots(&self) -> u32 {
        self.queue.unwrap_or(0).min(MAX_MACHINE_QUEUE)
    }

    /// Whether it runs a production queue: loading while it works, goods piling up.
    pub fn queues(&self) -> bool {
        self.queue_slots() > 0
    }

    /// The slots it stores (0: no storage), cut down to [`super::MAX_STORAGE_SLOTS`].
    pub fn storage_slots(&self) -> u32 {
        let slots = match self.storage {
            Some(slots) => slots,
            None if self.shipping => super::DEFAULT_SHIPPING_SLOTS,
            None => 0,
        };
        slots.min(super::MAX_STORAGE_SLOTS)
    }
}

impl Default for MachineTypeDefinition {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            visual: None,
            description: String::new(),
            color: "#9a7b4f".to_owned(),
            item_id: None,
            blocks_movement: true,
            station_categories: Vec::new(),
            fish_production: None,
            storage: None,
            shipping: false,
            gate: false,
            area_effects: Vec::new(),
            light: None,
            queue: None,
            output_capacity: None,
            extra: Map::new(),
        }
    }
}

/// TS `TileMachineSchema.processing` (inline object): an in-flight machine job.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct MachineProcessing {
    pub recipe_id: String,
    #[serde(with = "crate::units::absolute_micro_minutes")]
    pub completes_at_minute: i64,
    /// The quality its outputs get, decided from the inputs when it was loaded.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quality: Option<String>,
}

/// The most jobs a machine holds waiting ([`MachineTypeDefinition::queue`]).
pub const MAX_MACHINE_QUEUE: u32 = 99;

/// A job waiting in a machine's queue: its inputs are already used.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct QueuedJob {
    pub recipe_id: String,
    /// How long it runs once started (the player's crafting speed when it was loaded).
    #[serde(with = "crate::units::absolute_micro_minutes")]
    pub minutes: i64,
    /// The quality its outputs get.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quality: Option<String>,
}

/// Live machine instance on a tile.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TileMachine {
    pub type_id: String,
    /// In-flight job: recipe + absolute game-minute it completes.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub processing: Option<MachineProcessing>,
    /// Finished output awaiting collection.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub output: Option<Vec<RecipeIngredient>>,
    /// Jobs waiting behind `processing`, in order.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub queue: Vec<QueuedJob>,
    /// What a chest or shipping bin holds (M5).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub contents: Vec<InventorySlot>,
    /// A gate stands open (M5).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub open: Option<bool>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}
