//! Port of `Packs.cs` (schemas; packages/engine-schemas/src/packs.ts).
//!
//! Content packs (M5) — the modding unit. A pack is a JSON document (zip and folder loaders can
//! wrap this later) with a manifest and declared content. Everything a mod can add is validated
//! by these schemas; malformed packs produce actionable errors, never crashes or silent partial
//! loads.

use super::actors::{Dialogue, Npc};
use super::animals::AnimalSpeciesDefinition;
use super::combat::MonsterDefinition;
use super::content::{CropDefinition, Item};
use super::crafting::{MachineTypeDefinition, RecipeDefinition};
use super::cutscenes::Cutscene;
use super::economy::ShopDefinition;
use super::events::GameEvent;
use super::extensibility::{ActionDef, MinigameDef};
use super::farm::BuildingDefinition;
use super::fishing::FishTable;
use super::goals::{AchievementDefinition, BundleDefinition, CollectionDefinition, MailDefinition};
use super::interface::GamePanel;
use super::nodes::NodeTypeDefinition;
use super::quests::Quest;
use super::relationships::HeartEvent;
use super::vocabulary::{
    CropMutationDefinition, CropQualityDefinition, ItemCategoryDefinition, TerrainDefinition, ToolDefinition,
};
use super::weather::WeatherTypeDefinition;
use super::world::Scene;
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PackPermissions {
    /// Hook names the pack's plugins may subscribe to (user-approved at install).
    pub hooks: Vec<String>,
    /// May contribute content definitions, a player start and string tables (the normal case).
    /// When off, none of the pack's content loads and the Problems panel warns if it has some;
    /// its plugins still run.
    pub content_inject: bool,
    /// May add game panels (`content.gamePanels`, M9): shown after the game's own, whatever
    /// `contentInject` says.
    pub ui_panels: bool,
    /// Mutation capabilities the pack's plugins may use: `message`, `giveItem` (own items),
    /// `giveItem:any`, `*`, … (`farm_plugins::MutationGrants`). `None`: the defaults, and the
    /// plugins' answers to `onEffect` / `onCommand` are dropped.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mutations: Option<Vec<String>>,
    /// Minigame kinds the pack's plugins may define (user-approved at install), by their local
    /// names (`lantern-catch`); a minigame def plays one as `packId:name`. `None` (absent) and
    /// empty both allow none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub minigames: Option<Vec<String>>,
    /// What the pack's plugins may read of the game (#237): `player`, `world`, `people`,
    /// `content`, and `any` for other packs' and the game's flags (`farm_plugins::ReadGrants`).
    /// `None` and empty both allow no reads.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub read: Option<Vec<String>>,
    /// Entity types the pack's plugins may define (#238), by local name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entities: Option<Vec<String>>,
    /// Item-use handlers the pack's plugins may define (#238), by local name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_uses: Option<Vec<String>>,
    /// Game screens the pack's plugins may add (#240), by local name.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub screens: Option<Vec<String>>,
    /// Decisions the pack's plugins may answer (#247): `weather`, `growth`, `price`, `depletion`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decisions: Option<Vec<String>>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Default for PackPermissions {
    fn default() -> Self {
        Self {
            hooks: Vec::new(),
            content_inject: true,
            ui_panels: false,
            mutations: None,
            minigames: None,
            read: None,
            entities: None,
            item_uses: None,
            screens: None,
            decisions: None,
            extra: Map::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PackDependency {
    pub pack_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

/// A sandboxed plugin: `source` is the body of `function (api) { ... }` and registers handlers
/// with `api.on(hookName, fn)`. Handlers return an array of mutations (validated as
/// [`PluginMutation`]) — never raw state access.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PackPlugin {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// Hooks this plugin wants; effective set = intersection with manifest permissions.hooks.
    pub hooks: Vec<String>,
    /// Minigame kinds this plugin defines (`api.minigame(name, …)`), by local name; effective
    /// set = intersection with manifest permissions.minigames.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub minigames: Option<Vec<String>>,
    pub source: String,
    /// Conditions this plugin defines (`api.condition(name, …)`, #239), with the argument
    /// forms the editor shows.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub conditions: Option<Vec<PluginFunction>>,
    /// Outcomes this plugin defines (`api.outcome(name, …)`, #239).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outcomes: Option<Vec<PluginFunction>>,
    /// Entity types this plugin defines (`api.entity(name, …)`, #238), by local name;
    /// effective set = intersection with manifest permissions.entities.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub entities: Option<Vec<String>>,
    /// Item-use handlers this plugin defines (`api.itemUse(name, …)`, #238); effective set =
    /// intersection with manifest permissions.itemUses.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_uses: Option<Vec<String>>,
    /// Game screens this plugin adds (`api.screen(name, …)`, #240); effective set =
    /// intersection with manifest permissions.screens.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub screens: Option<Vec<PluginScreen>>,
    /// Decisions this plugin answers (`api.decide(name, …)`, #247); effective set =
    /// intersection with manifest permissions.decisions.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decisions: Option<Vec<String>>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// A condition or outcome a plugin defines (#239): its local name, how the editor shows it,
/// and its arguments.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PluginFunction {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub args: Vec<PluginArgument>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// One argument of a plugin condition or outcome (#239).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PluginArgument {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    /// `text`, `number`, `integer`, `bool` or `id`.
    pub r#type: String,
    /// For an `id`: the content it names (`item`, `npc`, `quest`, …).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    /// May be left out.
    #[serde(skip_serializing_if = "super::is_false")]
    pub optional: bool,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// A game screen a plugin adds (#240): its local name, the title and menu entry the game
/// shows, and an optional hotkey.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PluginScreen {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// A key that opens it (`farm_runtime` key names, e.g. `j`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hotkey: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PackManifest {
    /// Must match `^[a-z0-9][a-z0-9-]*$` (see [`PACK_ID_PATTERN`]).
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub author: Option<String>,
    /// Semver range: '*', exact '1.2.3', '^1.2.3' or '>=1.2.3'.
    pub engine_compatibility: String,
    /// Base packs (content-default) keep their plain IDs; all other packs get their definitions
    /// namespaced to `packId:localId` at load time.
    pub base: bool,
    pub dependencies: Vec<PackDependency>,
    /// Fully-qualified IDs this pack intentionally replaces. Redefining an existing ID without
    /// declaring it here is a conflict surfaced in the Problems panel (the earlier definition
    /// wins).
    pub overrides: Vec<String>,
    pub permissions: PackPermissions,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl Default for PackManifest {
    fn default() -> Self {
        Self {
            id: String::new(),
            name: String::new(),
            version: String::new(),
            description: None,
            author: None,
            engine_compatibility: "*".to_owned(),
            base: false,
            dependencies: Vec::new(),
            overrides: Vec::new(),
            permissions: PackPermissions::default(),
            extra: Map::new(),
        }
    }
}

/// TS `PackPlayerStartSchema.inventory` item (inline object).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PackStartItem {
    pub item_id: String,
    /// int, min 1.
    #[serde(with = "crate::units::count")]
    pub quantity: u32,
}

/// Optional player-start block so a base pack can express the whole starter game.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PackPlayerStart {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scene_id: Option<String>,
    /// int.
    #[serde(skip_serializing_if = "Option::is_none", with = "crate::units::position::opt")]
    pub x: Option<i32>,
    /// int.
    #[serde(skip_serializing_if = "Option::is_none", with = "crate::units::position::opt")]
    pub y: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none", with = "crate::units::money::opt")]
    pub money: Option<i64>,
    pub inventory: Vec<PackStartItem>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PackContent {
    pub crops: Vec<CropDefinition>,
    pub items: Vec<Item>,
    pub recipes: Vec<RecipeDefinition>,
    pub machine_types: Vec<MachineTypeDefinition>,
    pub node_types: Vec<NodeTypeDefinition>,
    pub animal_species: Vec<AnimalSpeciesDefinition>,
    pub fish_tables: Vec<FishTable>,
    pub weather_types: Vec<WeatherTypeDefinition>,
    pub npcs: Vec<Npc>,
    pub dialogues: Vec<Dialogue>,
    pub scenes: Vec<Scene>,
    pub events: Vec<GameEvent>,
    pub quests: Vec<Quest>,
    pub shops: Vec<ShopDefinition>,
    pub actions: Vec<ActionDef>,
    pub minigames: Vec<MinigameDef>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub player_start: Option<PackPlayerStart>,
    /// Terrains the pack adds or replaces (M11).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub terrains: Option<Vec<TerrainDefinition>>,
    /// Tools the pack adds or replaces (M11).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tools: Option<Vec<ToolDefinition>>,
    /// Item categories the pack adds or replaces (M11).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_categories: Option<Vec<ItemCategoryDefinition>>,
    /// Crop quality tiers the pack adds or replaces (M11).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub crop_qualities: Option<Vec<CropQualityDefinition>>,
    /// Crop mutations the pack adds or replaces (M11).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub crop_mutations: Option<Vec<CropMutationDefinition>>,
    /// Cutscenes the pack adds or replaces (M11).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cutscenes: Option<Vec<Cutscene>>,
    /// Heart events the pack adds or replaces (M4).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub heart_events: Option<Vec<HeartEvent>>,
    /// Building types the pack adds or replaces (M9: the M5 content).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub building_types: Option<Vec<BuildingDefinition>>,
    /// Collections the pack adds or replaces (M9: the M6 content).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub collections: Option<Vec<CollectionDefinition>>,
    /// Bundles the pack adds or replaces (M9).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bundles: Option<Vec<BundleDefinition>>,
    /// Achievements the pack adds or replaces (M9).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub achievements: Option<Vec<AchievementDefinition>>,
    /// Letters the pack adds or replaces (M9).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mail: Option<Vec<MailDefinition>>,
    /// Monsters the pack adds or replaces (M9: the M7 content).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub monsters: Option<Vec<MonsterDefinition>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skills: Option<Vec<super::SkillDefinition>>,
    /// Game panels the pack adds (M9), shown only with `permissions.uiPanels`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub game_panels: Option<Vec<GamePanel>>,
    /// Per-locale string tables for game text (M7 i18n). Keys address content fields:
    /// `item:{id}:name`, `item:{id}:description`, `dialogue:{id}:text`, `quest:{id}:name`,
    /// `quest:{id}:description`. The authored text is the fallback locale.
    pub strings: IndexMap<String, IndexMap<String, String>>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ContentPack {
    pub manifest: PackManifest,
    pub content: PackContent,
    pub plugins: Vec<PackPlugin>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// How a project stores an installed pack. Array order = load order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PackInstallation {
    pub pack: ContentPack,
    pub enabled: bool,
}

impl Default for PackInstallation {
    fn default() -> Self {
        Self { pack: ContentPack::default(), enabled: true }
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PackValidationResult {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pack: Option<ContentPack>,
    pub errors: Vec<String>,
}

/// TS `PluginMutationSchema` — the only things a plugin hook may do: declared, validated
/// mutations that flow through the command pipeline (so replays stay deterministic). Reference
/// targets that don't exist fail soft with an error message — never a crash.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all_fields = "camelCase")]
pub enum PluginMutation {
    #[serde(rename = "giveItem")]
    GiveItem {
        item_id: String,
        /// int, 1..999.
        #[serde(with = "crate::units::count")]
        quantity: u32,
    },
    #[serde(rename = "takeItem")]
    TakeItem {
        item_id: String,
        /// int, 1..999.
        #[serde(with = "crate::units::count")]
        quantity: u32,
    },
    #[serde(rename = "giveMoney")]
    GiveMoney {
        /// int, 1..1_000_000.
        #[serde(with = "crate::units::money")]
        amount: i64,
    },
    #[serde(rename = "takeMoney")]
    TakeMoney {
        /// int, 1..1_000_000.
        #[serde(with = "crate::units::money")]
        amount: i64,
    },
    #[serde(rename = "setFlag")]
    SetFlag {
        flag: String,
        /// `boolean | number | string`.
        value: Value,
    },
    #[serde(rename = "message")]
    Message {
        /// max length 500.
        text: String,
    },
    #[serde(rename = "setWeather")]
    SetWeather { weather_id: String },
    #[serde(rename = "modifyFriendship")]
    ModifyFriendship {
        npc_id: String,
        /// int, -1000..1000.
        #[serde(with = "crate::units::int")]
        delta: i32,
    },
    #[serde(rename = "grantXp")]
    GrantXp {
        skill: String,
        /// int, 1..10_000.
        #[serde(with = "crate::units::count")]
        amount: u32,
    },
    #[serde(rename = "modifyEnergy")]
    ModifyEnergy {
        /// int, -1000..1000.
        #[serde(with = "crate::units::energy")]
        delta: i32,
    },
    #[serde(rename = "startQuest")]
    StartQuest { quest_id: String },
    #[serde(rename = "warpPlayer")]
    WarpPlayer {
        scene_id: String,
        /// int, min 0.
        #[serde(with = "crate::units::int")]
        x: i32,
        /// int, min 0.
        #[serde(with = "crate::units::int")]
        y: i32,
    },
    #[serde(rename = "startDialogue")]
    StartDialogue {
        npc_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        dialogue_id: Option<String>,
    },
    #[serde(rename = "playSound")]
    PlaySound { sound_id: String },
    #[serde(rename = "performAction")]
    PerformAction { action_id: String },
    #[serde(rename = "startMinigame")]
    StartMinigame { minigame_id: String },
    // The M3, M4, M6 and M7 outcomes (M9), with the outcome's meaning.
    /// Put an NPC on a tile (`sceneId` absent: the scene it is in).
    #[serde(rename = "moveNpc")]
    MoveNpc {
        npc_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        scene_id: Option<String>,
        #[serde(with = "crate::units::int")]
        x: i32,
        #[serde(with = "crate::units::int")]
        y: i32,
    },
    #[serde(rename = "startCutscene")]
    StartCutscene { cutscene_id: String },
    /// Set a variable to a number or a text (`boolean` is refused: that is `setFlag`).
    #[serde(rename = "setVariable")]
    SetVariable { variable: String, value: Value },
    #[serde(rename = "addVariable")]
    AddVariable {
        variable: String,
        /// int, -1_000_000..1_000_000.
        #[serde(with = "crate::units::int")]
        amount: i32,
    },
    #[serde(rename = "addShopStock")]
    AddShopStock {
        shop_id: String,
        item_id: String,
        /// Whole gold; absent: the item's price.
        #[serde(default, skip_serializing_if = "Option::is_none", with = "crate::units::money::opt")]
        price: Option<i64>,
        /// Units a day; absent: no limit.
        #[serde(default, skip_serializing_if = "Option::is_none", with = "crate::units::count::opt")]
        daily_limit: Option<u32>,
    },
    #[serde(rename = "removeShopStock")]
    RemoveShopStock { shop_id: String, item_id: String },
    /// Place a node of `nodeTypeId` on tile (x, y) of `sceneId` (absent: the player's scene).
    #[serde(rename = "placeNode")]
    PlaceNode {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        scene_id: Option<String>,
        #[serde(with = "crate::units::int")]
        x: i32,
        #[serde(with = "crate::units::int")]
        y: i32,
        node_type_id: String,
    },
    #[serde(rename = "removeNode")]
    RemoveNode {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        scene_id: Option<String>,
        #[serde(with = "crate::units::int")]
        x: i32,
        #[serde(with = "crate::units::int")]
        y: i32,
    },
    #[serde(rename = "placeMachine")]
    PlaceMachine {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        scene_id: Option<String>,
        #[serde(with = "crate::units::int")]
        x: i32,
        #[serde(with = "crate::units::int")]
        y: i32,
        machine_type_id: String,
    },
    #[serde(rename = "removeMachine")]
    RemoveMachine {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        scene_id: Option<String>,
        #[serde(with = "crate::units::int")]
        x: i32,
        #[serde(with = "crate::units::int")]
        y: i32,
    },
    /// One of [`super::relationship_statuses`].
    #[serde(rename = "setRelationship")]
    SetRelationship { npc_id: String, status: String },
    #[serde(rename = "sendMail")]
    SendMail { mail_id: String },
    #[serde(rename = "setInventorySize")]
    SetInventorySize {
        #[serde(with = "crate::units::int")]
        amount: i32,
    },
    #[serde(rename = "addInventorySize")]
    AddInventorySize {
        #[serde(with = "crate::units::int")]
        amount: i32,
    },
    #[serde(rename = "addMaxEnergy")]
    AddMaxEnergy {
        #[serde(with = "crate::units::int")]
        amount: i32,
    },
    #[serde(rename = "addMaxHealth")]
    AddMaxHealth {
        #[serde(with = "crate::units::int")]
        amount: i32,
    },
    #[serde(rename = "applyBuff")]
    ApplyBuff { buff: super::BuffDefinition },
    #[serde(rename = "modifyHealth")]
    ModifyHealth {
        /// int, -1000..1000.
        #[serde(with = "crate::units::int")]
        delta: i32,
    },
    /// Keep the plugin's own data in the save: any JSON, at most 16 KiB as text. The plugin
    /// hears it again in `onLoad` (M9).
    #[serde(rename = "saveData")]
    SaveData { data: Value },
    /// Put a plugin entity of type `entity_type` (`packId:name`) on a tile (#238).
    #[serde(rename = "spawnEntity")]
    SpawnEntity {
        entity_type: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        scene_id: Option<String>,
        #[serde(with = "crate::units::int")]
        x: i32,
        #[serde(with = "crate::units::int")]
        y: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        art: Option<String>,
        #[serde(default, skip_serializing_if = "Value::is_null")]
        state: Value,
    },
    /// Change a plugin entity: move it, change its art or replace its state (#238).
    #[serde(rename = "updateEntity")]
    UpdateEntity {
        entity_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        scene_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none", with = "crate::units::int::opt")]
        x: Option<i32>,
        #[serde(default, skip_serializing_if = "Option::is_none", with = "crate::units::int::opt")]
        y: Option<i32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        art: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        state: Option<Value>,
    },
    /// Take a plugin entity out of the world (#238).
    #[serde(rename = "removeEntity")]
    RemoveEntity { entity_id: String },
    /// Run the plugin's `timer` handler after `minutes` game minutes plus `days` days, with
    /// `data` (#238). A timer of the same name restarts.
    #[serde(rename = "startTimer")]
    StartTimer {
        timer: String,
        #[serde(default, skip_serializing_if = "super::is_zero", with = "crate::units::count")]
        minutes: u32,
        #[serde(default, skip_serializing_if = "super::is_zero", with = "crate::units::count")]
        days: u32,
        #[serde(default, skip_serializing_if = "Value::is_null")]
        data: Value,
    },
    /// Stop one of the plugin's timers (#238).
    #[serde(rename = "cancelTimer")]
    CancelTimer { timer: String },
}

impl PluginMutation {
    /// The discriminator literal (TS `mutation.type`).
    pub fn type_name(&self) -> &'static str {
        match self {
            Self::GiveItem { .. } => "giveItem",
            Self::TakeItem { .. } => "takeItem",
            Self::GiveMoney { .. } => "giveMoney",
            Self::TakeMoney { .. } => "takeMoney",
            Self::SetFlag { .. } => "setFlag",
            Self::Message { .. } => "message",
            Self::SetWeather { .. } => "setWeather",
            Self::ModifyFriendship { .. } => "modifyFriendship",
            Self::GrantXp { .. } => "grantXp",
            Self::ModifyEnergy { .. } => "modifyEnergy",
            Self::StartQuest { .. } => "startQuest",
            Self::WarpPlayer { .. } => "warpPlayer",
            Self::StartDialogue { .. } => "startDialogue",
            Self::PlaySound { .. } => "playSound",
            Self::PerformAction { .. } => "performAction",
            Self::StartMinigame { .. } => "startMinigame",
            Self::MoveNpc { .. } => "moveNpc",
            Self::StartCutscene { .. } => "startCutscene",
            Self::SetVariable { .. } => "setVariable",
            Self::AddVariable { .. } => "addVariable",
            Self::AddShopStock { .. } => "addShopStock",
            Self::RemoveShopStock { .. } => "removeShopStock",
            Self::PlaceNode { .. } => "placeNode",
            Self::RemoveNode { .. } => "removeNode",
            Self::PlaceMachine { .. } => "placeMachine",
            Self::RemoveMachine { .. } => "removeMachine",
            Self::SetRelationship { .. } => "setRelationship",
            Self::SendMail { .. } => "sendMail",
            Self::SetInventorySize { .. } => "setInventorySize",
            Self::AddInventorySize { .. } => "addInventorySize",
            Self::AddMaxEnergy { .. } => "addMaxEnergy",
            Self::AddMaxHealth { .. } => "addMaxHealth",
            Self::ApplyBuff { .. } => "applyBuff",
            Self::ModifyHealth { .. } => "modifyHealth",
            Self::SaveData { .. } => "saveData",
            Self::SpawnEntity { .. } => "spawnEntity",
            Self::UpdateEntity { .. } => "updateEntity",
            Self::RemoveEntity { .. } => "removeEntity",
            Self::StartTimer { .. } => "startTimer",
            Self::CancelTimer { .. } => "cancelTimer",
        }
    }
}

/// Engine feature-set version packs declare compatibility against.
pub const ENGINE_VERSION: &str = "0.5.0";

/// TS `PackManifestSchema.id` regex.
pub const PACK_ID_PATTERN: &str = "^[a-z0-9][a-z0-9-]*$";

/// Whether a pack id satisfies the manifest id rule (`^[a-z0-9][a-z0-9-]*$`, JS semantics: `$`
/// does not match before a trailing newline).
pub fn is_valid_pack_id(id: &str) -> bool {
    let mut bytes = id.bytes();
    match bytes.next() {
        Some(first) if first.is_ascii_lowercase() || first.is_ascii_digit() => {}
        _ => return false,
    }
    bytes.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}

/// Validate raw pack JSON. Never fails hard; errors are actionable paths. Approximates zod's
/// `safeParse` the way the C# port does: serde reports the first structural error only (not
/// every issue), and the manifest id rule is checked explicitly.
pub fn validate_content_pack(raw: &Value) -> PackValidationResult {
    let Some(object) = raw.as_object() else {
        return PackValidationResult {
            ok: false,
            pack: None,
            errors: vec!["Pack data is not an object — expected { manifest, content }".to_owned()],
        };
    };
    let mut errors = Vec::new();
    match object.get("manifest").and_then(Value::as_object) {
        None => errors.push("manifest: Required".to_owned()),
        Some(manifest) => {
            for key in ["id", "name", "version"] {
                if !manifest.get(key).is_some_and(Value::is_string) {
                    errors.push(format!("manifest.{key}: Required"));
                }
            }
            if let Some(id) = manifest.get("id").and_then(Value::as_str) {
                if !is_valid_pack_id(id) {
                    errors.push("manifest.id: pack ids must be lowercase letters, digits and dashes".to_owned());
                }
            }
        }
    }
    if !errors.is_empty() {
        return PackValidationResult { ok: false, pack: None, errors };
    }
    match serde_json::from_value::<ContentPack>(raw.clone()) {
        Ok(pack) => PackValidationResult { ok: true, pack: Some(pack), errors: Vec::new() },
        Err(error) => PackValidationResult { ok: false, pack: None, errors: vec![format!("(root): {error}")] },
    }
}

/// `^([0-9]+)\.([0-9]+)\.([0-9]+)` on the trimmed text (JS `\d` is ASCII-only).
fn parse_version(text: &str) -> Option<[f64; 3]> {
    let trimmed = text.trim();
    let mut parts = [0.0; 3];
    let mut rest = trimmed;
    for (index, part) in parts.iter_mut().enumerate() {
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        if digits == 0 {
            return None;
        }
        // Digits only, so the slice is valid UTF-8 and parses as a number (as JS Number would).
        *part = rest[..digits].parse::<f64>().ok()?;
        rest = &rest[digits..];
        if index < 2 {
            rest = rest.strip_prefix('.')?;
        }
    }
    Some(parts)
}

/// Minimal semver-range check ('*', exact, '^x.y.z', '>=x.y.z') — enough for pack compatibility
/// warnings without a dependency.
pub fn is_engine_compatible(range: Option<&str>, version: &str) -> bool {
    let trimmed = range.unwrap_or("*").trim();
    if trimmed.is_empty() || trimmed == "*" {
        return true;
    }
    let Some([a, b, c]) = parse_version(version) else {
        return true;
    };
    if let Some(rest) = trimmed.strip_prefix(">=") {
        let Some([x, y, z]) = parse_version(rest) else {
            return false;
        };
        return if a != x {
            a > x
        } else if b != y {
            b > y
        } else {
            c >= z
        };
    }
    if let Some(rest) = trimmed.strip_prefix('^') {
        let Some([x, y, z]) = parse_version(rest) else {
            return false;
        };
        if a != x {
            return false;
        }
        return if b != y { b > y } else { c >= z };
    }
    let Some([x, y, z]) = parse_version(trimmed) else {
        return false;
    };
    x == a && y == b && z == c
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_pack_ids() {
        assert!(is_valid_pack_id("demo-glow-farm"));
        assert!(is_valid_pack_id("a1"));
        assert!(!is_valid_pack_id("Demo"));
        assert!(!is_valid_pack_id("-lead"));
        assert!(!is_valid_pack_id(""));
        assert!(!is_valid_pack_id("demo\n"));
    }

    #[test]
    fn checks_engine_compatibility_ranges() {
        assert!(is_engine_compatible(None, ENGINE_VERSION));
        assert!(is_engine_compatible(Some("*"), ENGINE_VERSION));
        assert!(is_engine_compatible(Some(" "), ENGINE_VERSION));
        assert!(is_engine_compatible(Some(">=0.4.0"), ENGINE_VERSION));
        assert!(is_engine_compatible(Some(">=0.5.0"), ENGINE_VERSION));
        assert!(!is_engine_compatible(Some(">=0.6.0"), ENGINE_VERSION));
        assert!(is_engine_compatible(Some("^0.5.0"), ENGINE_VERSION));
        assert!(!is_engine_compatible(Some("^9.0.0"), ENGINE_VERSION));
        assert!(is_engine_compatible(Some("0.5.0"), ENGINE_VERSION));
        assert!(!is_engine_compatible(Some("0.5.1"), ENGINE_VERSION));
        assert!(!is_engine_compatible(Some("nonsense"), ENGINE_VERSION));
        assert!(is_engine_compatible(Some("1.2.3"), "1.2.3-beta"));
    }

    #[test]
    fn validate_content_pack_reports_actionable_errors() {
        let result = validate_content_pack(&serde_json::json!([]));
        assert!(!result.ok);
        assert_eq!(result.errors, ["Pack data is not an object — expected { manifest, content }"]);

        let result = validate_content_pack(&serde_json::json!({ "manifest": { "id": "Bad Id" } }));
        assert!(!result.ok);
        assert_eq!(
            result.errors,
            [
                "manifest.name: Required",
                "manifest.version: Required",
                "manifest.id: pack ids must be lowercase letters, digits and dashes"
            ]
        );

        let result =
            validate_content_pack(&serde_json::json!({ "manifest": { "id": "ok", "name": "Ok", "version": "1.0.0" } }));
        assert!(result.ok);
        assert_eq!(result.pack.map(|pack| pack.manifest.id), Some("ok".to_owned()));
    }
}
