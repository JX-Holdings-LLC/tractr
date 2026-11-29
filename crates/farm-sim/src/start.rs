//! What a cartridge carries instead of the editable project (docs/dev/EXPORT-INTERNALS.md: the player never
//! reads project JSON).
//!
//! A project mixes three things: the authored content (compiled into `GameContent`), the state a
//! new game starts from, and what only the presentation reads (art bindings, creator panels).
//! [`StartState`] is exactly the input of [`crate::state::create_game_state`], and
//! [`Presentation`] is what the renderer and the game panels read. The F# cartridge compiler
//! writes both; [`StartState::from_project`] builds the same values from a project, so an editor
//! session and an exported game start from identical states.

use crate::packs;
use crate::schema::{
    AnimalState, BuildingState, CustomAsset, CustomCropDefinition, GameContent, GamePanel, GameProject,
    GraphicsSettings, InventorySlot, KeptState, NpcSocialState, Player, ProjectSettings, RngState, SavePackRef, Scene,
    VisualRef,
};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

/// A quest's starting progress (`Quest.status` and its objectives).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct StartQuest {
    pub id: String,
    pub status: String,
    pub objectives: Vec<StartObjective>,
    #[serde(skip_serializing_if = "Option::is_none", with = "crate::units::count::opt")]
    pub deadline_days: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none", with = "crate::units::count::opt")]
    pub deadline_day: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct StartObjective {
    pub id: String,
    #[serde(with = "crate::units::count")]
    pub progress: u32,
    pub completed: bool,
}

/// Where an NPC stands when the game starts.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct StartNpc {
    pub id: String,
    #[serde(with = "crate::units::position")]
    pub x: i32,
    #[serde(with = "crate::units::position")]
    pub y: i32,
    pub scene_id: String,
}

/// Everything [`crate::state::create_game_state`] reads, in project terms.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct StartState {
    /// The project id; with `game_start_time` it forms the default engine seed.
    pub id: String,
    #[serde(with = "crate::units::exact")]
    pub game_start_time: f64,
    pub settings: ProjectSettings,
    pub player: Player,
    pub quests: Vec<StartQuest>,
    pub npcs: Vec<StartNpc>,
    /// Values are `boolean | number | string`.
    pub event_flags: IndexMap<String, serde_json::Value>,
    #[serde(with = "crate::units::micro_minutes")]
    pub current_time_minutes: u32,
    #[serde(with = "crate::units::count")]
    pub current_day: u32,
    pub current_season: String,
    #[serde(skip_serializing_if = "Option::is_none", with = "crate::units::count::opt")]
    pub current_day_of_season: Option<u32>,
    #[serde(with = "crate::units::count")]
    pub current_year: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_weather_id: Option<String>,
    pub scenes: Vec<Scene>,
    /// The enabled content packs in load order (`meta.packs` of the new state).
    pub packs: Vec<SavePackRef>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub social_state: Option<IndexMap<String, NpcSocialState>>,
    pub animals: Vec<AnimalState>,
    #[serde(skip_serializing_if = "Option::is_none", with = "crate::units::count::opt")]
    pub mine_deepest_floor: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quarantined_items: Option<Vec<InventorySlot>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rng_state: Option<RngState>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kept_state: Option<KeptState>,
    /// Buildings on the map (M5).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub buildings: Vec<BuildingState>,
}

impl StartState {
    /// The start of a new game in `project` (what the F# compiler writes to `start_json`).
    pub fn from_project(project: &GameProject) -> Self {
        Self {
            id: project.id.clone(),
            game_start_time: project.game_start_time,
            settings: project.settings.clone(),
            player: project.player.clone(),
            quests: project
                .quests
                .iter()
                .map(|quest| StartQuest {
                    id: quest.id.clone(),
                    status: quest.status.clone(),
                    deadline_days: quest.deadline_days,
                    deadline_day: quest.deadline_day,
                    objectives: quest
                        .objectives
                        .iter()
                        .map(|objective| StartObjective {
                            id: objective.id.clone(),
                            progress: objective.progress,
                            completed: objective.completed,
                        })
                        .collect(),
                })
                .collect(),
            npcs: project
                .npcs
                .iter()
                .map(|npc| StartNpc { id: npc.id.clone(), x: npc.x, y: npc.y, scene_id: npc.scene_id.clone() })
                .collect(),
            event_flags: project.event_flags.clone(),
            current_time_minutes: project.current_time_minutes,
            current_day: project.current_day,
            current_season: project.current_season.clone(),
            current_day_of_season: project.current_day_of_season,
            current_year: project.current_year,
            current_weather_id: project.current_weather_id.clone(),
            scenes: project.scenes.clone(),
            packs: packs::stamp_packs(&project.content_packs),
            social_state: project.social_state.clone(),
            animals: project.animals.clone(),
            mine_deepest_floor: project.mine_deepest_floor,
            quarantined_items: project.quarantined_items.clone(),
            rng_state: project.rng_state.clone(),
            kept_state: project.kept_state.clone(),
            buildings: project.buildings.clone().unwrap_or_default(),
        }
    }
}

/// What the renderer and the in-game UI read besides content and state (the web
/// `GraphicsSource` plus the creator panels and credits).
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Presentation {
    /// The project name (window title fallback, save slot names).
    pub name: String,
    pub custom_assets: Vec<CustomAsset>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_crops: Option<Vec<CustomCropDefinition>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub player_visual: Option<VisualRef>,
    /// The player's layer sheets (#234).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub player_layers: Option<Vec<crate::schema::CharacterLayer>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub graphics: Option<GraphicsSettings>,
    pub game_panels: Vec<GamePanel>,
    /// Show "Made with Tractr" (project setting `showMadeWithCredit`).
    pub show_made_with_credit: bool,
    /// The look of the game's interface (`farm-ui` reads it).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ui_skin: Option<crate::schema::UiSkin>,
    /// The game's own screens and controls (`farm-ui` and the player read them).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub interface: Option<crate::schema::UiInterface>,
    /// The game's own text in other languages (#228): by locale, the translated text of each key
    /// ([`packs::localize_content`]). The player shows the one chosen in Settings.
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub content_strings: IndexMap<String, IndexMap<String, String>>,
}

impl Presentation {
    /// The start of `project`: its name, assets, crops, player look and starting state.
    pub fn from_project(project: &GameProject) -> Self {
        Self {
            name: project.name.clone(),
            custom_assets: project.custom_assets.clone(),
            custom_crops: project.custom_crops.clone(),
            player_visual: project.player_visual.clone(),
            player_layers: project.player_layers.clone(),
            graphics: project.graphics.clone(),
            // The game's own panels, then those its packs add (M9).
            game_panels: project
                .game_panels
                .iter()
                .flatten()
                .cloned()
                .chain(crate::packs::pack_game_panels(&project.content_packs))
                .collect(),
            show_made_with_credit: project.settings.show_made_with_credit,
            ui_skin: project.ui_skin.clone(),
            interface: project.interface.clone(),
            content_strings: content_strings(project),
        }
    }

    /// The content in `locale`: its translated texts where the game has a table for it.
    pub fn localized(&self, content: &GameContent, locale: Option<&str>) -> GameContent {
        match locale.and_then(|locale| self.content_strings.get(locale)) {
            Some(table) => packs::localize_content(content.clone(), table),
            None => content.clone(),
        }
    }

    /// The locale of the game's text for a player's choice (`preference`, empty for automatic)
    /// and the system's locale: the first the game has a table for, matched whole (`pt-BR`) or
    /// by language (`pt`); None for the game's own language.
    pub fn content_locale(&self, preference: &str, system: Option<&str>) -> Option<String> {
        let matches = |tag: &str| -> Option<String> {
            let tag = tag.trim();
            if tag.is_empty() {
                return None;
            }
            let cleaned: String = tag.split('.').next().unwrap_or(tag).replace('_', "-");
            if let Some((locale, _)) =
                self.content_strings.iter().find(|(locale, _)| locale.eq_ignore_ascii_case(&cleaned))
            {
                return Some(locale.clone());
            }
            let language = cleaned.split('-').next().unwrap_or("");
            self.content_strings.keys().find(|locale| locale.eq_ignore_ascii_case(language)).cloned()
        };
        if !preference.is_empty() {
            // A chosen language the game is not translated into shows the game's own text.
            return matches(preference);
        }
        system.and_then(matches)
    }
}

/// The translation tables of a project (`translations`, kept by Rust as an unknown key), as
/// [`Presentation::content_strings`]: the game's own locale and empty texts left out.
fn content_strings(project: &GameProject) -> IndexMap<String, IndexMap<String, String>> {
    let mut tables = IndexMap::new();
    let Some(serde_json::Value::Array(list)) = project.extra.get("translations") else { return tables };
    for table in list {
        let locale = table.get("locale").and_then(serde_json::Value::as_str).unwrap_or("");
        if locale.is_empty() || locale == project.settings.locale {
            continue;
        }
        let mut strings = IndexMap::new();
        if let Some(serde_json::Value::Object(entries)) = table.get("strings") {
            for (key, entry) in entries {
                if let Some(text) =
                    entry.get("text").and_then(serde_json::Value::as_str).filter(|text| !text.is_empty())
                {
                    strings.insert(key.clone(), text.to_owned());
                }
            }
        }
        if !strings.is_empty() {
            tables.insert(locale.to_owned(), strings);
        }
    }
    tables
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_state_round_trips_through_json() {
        let fixture: serde_json::Value =
            serde_json::from_str(include_str!("../../../fixtures/golden/content/starter-farm.json")).unwrap();
        let project: GameProject = serde_json::from_value(fixture["project"].clone()).unwrap();
        let start = StartState::from_project(&project);
        let json = serde_json::to_string(&start).unwrap();
        let back: StartState = serde_json::from_str(&json).unwrap();
        assert_eq!(back, start);
        assert_eq!(
            crate::hash_state(&crate::state::create_game_state_from_start(&back, Some("s"))),
            crate::hash_state(&crate::state::create_game_state(&project, Some("s")))
        );
    }
}
