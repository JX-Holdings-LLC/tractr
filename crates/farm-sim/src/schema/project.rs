//! Port of `Project.cs` (packages/engine-schemas/src/project.ts).

use super::actors::{Dialogue, Npc, Player};
use super::animals::{AnimalSpeciesDefinition, AnimalState};
use super::combat::MonsterDefinition;
use super::content::{CustomAsset, CustomCropDefinition, InventorySlot, Item};
use super::crafting::{MachineTypeDefinition, RecipeDefinition};
use super::cutscenes::Cutscene;
use super::economy::ShopDefinition;
use super::events::GameEvent;
use super::extensibility::{ActionDef, MinigameDef};
use super::farm::{BuildingDefinition, BuildingState};
use super::fishing::FishTable;
use super::goals::{AchievementDefinition, BundleDefinition, CollectionDefinition, MailDefinition};
use super::graphics::{GraphicsSettings, VisualRef};
use super::interface::{GamePanel, UiInterface, UiSkin};
use super::mining::MineConfig;
use super::nodes::NodeTypeDefinition;
use super::packs::PackInstallation;
use super::quests::Quest;
use super::relationships::HeartEvent;
use super::save::{KeptState, RngState};
use super::settings::ProjectSettings;
use super::social::NpcSocialState;
use super::vocabulary::{
    CropMutationDefinition, CropQualityDefinition, ItemCategoryDefinition, TerrainDefinition, ToolDefinition,
};
use super::weather::WeatherConfig;
use super::world::Scene;
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GameProject {
    /// int.
    #[serde(with = "crate::units::count")]
    pub schema_version: u32,
    pub id: String,
    pub name: String,
    pub version: String,
    pub scenes: Vec<Scene>,
    pub npcs: Vec<Npc>,
    pub items: Vec<Item>,
    pub events: Vec<GameEvent>,
    pub dialogues: Vec<Dialogue>,
    pub quests: Vec<Quest>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub request_boards: Option<Vec<super::RequestBoard>>,
    pub player: Player,
    /// Flags a new game starts with. Values are `boolean | number | string` like
    /// [`super::GameState::flags`] (plugins store numbers and strings, and Keep changes writes
    /// them back as they are).
    pub event_flags: IndexMap<String, Value>,
    pub start_scene_id: String,
    /// One of [`super::editor_modes`].
    pub mode: String,
    /// A terrain id (the built-in ones are [`super::tile_types`]).
    pub selected_tile_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub selected_tile_visual: Option<VisualRef>,
    /// Present-as-null.
    #[serde(rename = "selectedNPCId")]
    pub selected_npc_id: Option<String>,
    /// Present-as-null.
    pub selected_item_id: Option<String>,
    pub custom_assets: Vec<CustomAsset>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_crops: Option<Vec<CustomCropDefinition>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub player_visual: Option<VisualRef>,
    /// The player as a stack of layer sheets (#234), replacing `playerVisual` when not empty.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub player_layers: Option<Vec<super::CharacterLayer>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub graphics: Option<GraphicsSettings>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub game_panels: Option<Vec<GamePanel>>,
    /// The look of the game's interface; absent: the built-in look.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ui_skin: Option<UiSkin>,
    /// The game's own screens and controls; absent: the built-in ones.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub interface: Option<UiInterface>,
    pub current_season: String,
    #[serde(with = "crate::units::count")]
    pub current_day: u32,
    /// 1-based day within `currentSeason` (mirrors GameState.clock.dayOfSeason). Absent when
    /// `currentDay` already lands on that day of that season in a calendar that starts on day 1
    /// of the first season (see [`crate::game_time::clock_date`]). int, positive.
    #[serde(skip_serializing_if = "Option::is_none", with = "crate::units::count::opt")]
    pub current_day_of_season: Option<u32>,
    /// Minute-of-day of the game clock (v4+).
    #[serde(with = "crate::units::micro_minutes")]
    pub current_time_minutes: u32,
    /// int.
    #[serde(with = "crate::units::count")]
    pub current_year: u32,
    #[serde(with = "crate::units::exact")]
    pub game_start_time: f64,
    pub shops: Vec<ShopDefinition>,
    pub node_types: Vec<NodeTypeDefinition>,
    pub settings: ProjectSettings,
    pub recipes: Vec<RecipeDefinition>,
    pub machine_types: Vec<MachineTypeDefinition>,
    pub weather: WeatherConfig,
    pub animal_species: Vec<AnimalSpeciesDefinition>,
    pub animals: Vec<AnimalState>,
    pub fish_tables: Vec<FishTable>,
    pub mine: MineConfig,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mines: Option<Vec<super::MineDefinition>>,
    pub actions: Vec<ActionDef>,
    pub minigames: Vec<MinigameDef>,
    /// Installed content packs (M5). Array order = load order.
    pub content_packs: Vec<PackInstallation>,
    /// The creator's own scripts (#241): trusted plugins of the game itself, which use the
    /// game's ids as written.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scripts: Option<Vec<super::ProjectScript>>,
    /// The project's terrains (M1), beside and over the built-in ones.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub terrains: Option<Vec<TerrainDefinition>>,
    /// The project's tools (M1), beside and over the built-in ones.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tools: Option<Vec<ToolDefinition>>,
    /// The project's item categories (M1), beside and over the built-in ones.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item_categories: Option<Vec<ItemCategoryDefinition>>,
    /// The project's crop qualities (M1), beside and over the built-in tiers.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub crop_qualities: Option<Vec<CropQualityDefinition>>,
    /// The project's crop mutations (M1), beside and over the built-in ones.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub crop_mutations: Option<Vec<CropMutationDefinition>>,
    /// Cutscenes (M2).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cutscenes: Option<Vec<Cutscene>>,
    /// Heart events (M4).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub heart_events: Option<Vec<HeartEvent>>,
    /// Buildings a builder puts up (M5).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub building_types: Option<Vec<BuildingDefinition>>,
    /// Buildings on the map when a game starts (M5: the house; Keep changes adds built ones).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub buildings: Option<Vec<BuildingState>>,
    /// Collections (M6).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub collections: Option<Vec<CollectionDefinition>>,
    /// Bundles (M6).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bundles: Option<Vec<BundleDefinition>>,
    /// Achievements (M6).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub achievements: Option<Vec<AchievementDefinition>>,
    /// Letters (M6).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mail: Option<Vec<MailDefinition>>,
    /// Monsters (M7).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub monsters: Option<Vec<MonsterDefinition>>,
    /// Rules for saves written before a game update (#242), compiled into the content.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub save_migrations: Option<Vec<super::upkeep::SaveMigration>>,
    /// Creator-defined properties (#244), compiled into the content.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub properties: Option<Vec<super::PropertyDefinition>>,
    /// Named states a playtest can start from (#229); never part of the content.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub test_states: Option<Vec<super::upkeep::TestState>>,
    /// Serialized PRNG state so play sessions resume deterministically (additive, optional).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rng_state: Option<RngState>,
    // Runtime state mirrored by applyStateToProject. These used to ride the .passthrough()
    // escape hatch and reach the simulation unvalidated.
    /// Today's weather id (mirrors GameState.clock.weatherId).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_weather_id: Option<String>,
    /// Friendship & gifting state per NPC (mirrors GameState.social).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub social_state: Option<IndexMap<String, NpcSocialState>>,
    /// Deepest mine floor reached (mirrors GameState.mine.deepestFloor). int, nonnegative.
    #[serde(skip_serializing_if = "Option::is_none", with = "crate::units::count::opt")]
    pub mine_deepest_floor: Option<u32>,
    /// Items whose owning pack is missing/disabled (mirrors GameState.quarantinedItems).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quarantined_items: Option<Vec<InventorySlot>>,
    /// The rest of a kept playtest's state: tick, open dialogue/shop/minigame, today's shop
    /// purchases, NPC walks and mine floor (see [`KeptState`]).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kept_state: Option<KeptState>,
    /// A playtest the editor kept beside the opening (F# `Playtest.keep`): editor data. The
    /// engine never starts a game from it; it is carried so project JSON round-trips.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kept_playtest: Option<Value>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// Highest supported project schema; additive version 3 preserves version-2 games.
pub const CURRENT_PROJECT_SCHEMA_VERSION: u32 = 3;
