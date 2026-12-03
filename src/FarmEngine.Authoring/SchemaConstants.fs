namespace FarmEngine.Schemas

open System
open FarmEngine.Authoring

// The schema's enums (string constants, as zod string enums stay open strings in JSON) and the
// constants and small helpers of packages/engine-schemas that are not records.

/// TS `TileTypeSchema`.
[<RequireQualifiedAccess>]
module TileTypes =
    [<Literal>]
    let Grass = "grass"

    [<Literal>]
    let Soil = "soil"

    [<Literal>]
    let Water = "water"

    [<Literal>]
    let Path = "path"

    [<Literal>]
    let Wall = "wall"

    [<Literal>]
    let Door = "door"

    [<Literal>]
    let Floor = "floor"

    let All: string list = [ Grass; Soil; Water; Path; Wall; Door; Floor ]

/// The tile layers a terrain is painted on (`TerrainDefinition.Layer`).
[<RequireQualifiedAccess>]
module TileLayers =
    [<Literal>]
    let Background = "background"

    [<Literal>]
    let Overlay = "overlay"

    [<Literal>]
    let Object = "object"

    let All: string list = [ Background; Overlay; Object ]

/// What a tool does (`ToolDefinition.Action`).
[<RequireQualifiedAccess>]
module ToolActions =
    [<Literal>]
    let Water = "water"

    [<Literal>]
    let Till = "till"

    [<Literal>]
    let Harvest = "harvest"

    [<Literal>]
    let Fish = "fish"

    [<Literal>]
    let Break = "break"

    [<Literal>]
    let Transform = "transform"

    [<Literal>]
    let Place = "place"

    [<Literal>]
    let Plant = "plant"

    /// Hits the monsters ahead (a weapon, M7): the item's `ToolPower` is the damage.
    [<Literal>]
    let Attack = "attack"

    let All: string list =
        [ Water; Till; Harvest; Fish; Break; Transform; Place; Plant; Attack ]

    /// The actions a terrain transform can name.
    let Transforming: string list = [ Till; Transform; Break ]

/// The light a crop needs (`GrowthRequirements.Light`).
[<RequireQualifiedAccess>]
module LightNeeds =
    [<Literal>]
    let Light = "light"

    [<Literal>]
    let Dark = "dark"

    let All: string list = [ Light; Dark ]

/// What a neighbour requirement counts (`NeighborRequirement.Kind`).
[<RequireQualifiedAccess>]
module NeighborKinds =
    [<Literal>]
    let Crop = "crop"

    [<Literal>]
    let Terrain = "terrain"

    [<Literal>]
    let Water = "water"

    let All: string list = [ Crop; Terrain; Water ]

/// How a weather overlay draws (`WeatherOverlayDefinition.Style`).
[<RequireQualifiedAccess>]
module OverlayStyles =
    [<Literal>]
    let Rain = "rain"

    [<Literal>]
    let Snow = "snow"

    [<Literal>]
    let Dust = "dust"

    [<Literal>]
    let None = "none"

    let All: string list = [ Rain; Snow; Dust; None ]

/// What a cutscene step does (`CutsceneStep.Type`, M2).
[<RequireQualifiedAccess>]
module CutsceneStepTypes =
    [<Literal>]
    let Say = "say"

    [<Literal>]
    let Choice = "choice"

    [<Literal>]
    let Jump = "jump"

    [<Literal>]
    let Move = "move"

    [<Literal>]
    let Face = "face"

    [<Literal>]
    let Emote = "emote"

    [<Literal>]
    let Wait = "wait"

    [<Literal>]
    let Camera = "camera"

    [<Literal>]
    let Fade = "fade"

    [<Literal>]
    let Music = "music"

    [<Literal>]
    let Sound = "sound"

    [<Literal>]
    let Outcomes = "outcomes"

    [<Literal>]
    let End = "end"

    /// Plays a named clip of the actor's art (#235).
    [<Literal>]
    let Animate = "animate"

    /// Cuts to another scene: the player stands on a tile of `sceneId`.
    [<Literal>]
    let Scene = "scene"

    /// Puts an actor on a tile at once, an NPC from wherever it is.
    [<Literal>]
    let Place = "place"

    let All: string list =
        [
            Say
            Choice
            Jump
            Move
            Face
            Emote
            Wait
            Camera
            Fade
            Music
            Sound
            Outcomes
            End
            Animate
            Scene
            Place
        ]

/// Drawing effects of an action clip (#235, `AnimationClip.Effect`).
[<RequireQualifiedAccess>]
module ClipEffects =
    [<Literal>]
    let Flash = "flash"

    [<Literal>]
    let Shake = "shake"

    [<Literal>]
    let Squash = "squash"

    let All: string list = [ Flash; Shake; Squash ]

/// The emotes a cutscene can show over a character (`CutsceneStep.Emote`).
[<RequireQualifiedAccess>]
module Emotes =
    let All: string list =
        [ "exclaim"; "question"; "heart"; "music"; "anger"; "sweat"; "sleep"; "idea" ]

/// TS `DirectionSchema`.
[<RequireQualifiedAccess>]
module Directions =
    [<Literal>]
    let Up = "up"

    [<Literal>]
    let Down = "down"

    [<Literal>]
    let Left = "left"

    [<Literal>]
    let Right = "right"

    let All: string list = [ Up; Down; Left; Right ]

/// TS `ItemTypeSchema`.
[<RequireQualifiedAccess>]
module ItemTypes =
    [<Literal>]
    let Seed = "seed"

    [<Literal>]
    let Tool = "tool"

    [<Literal>]
    let Crop = "crop"

    [<Literal>]
    let Gift = "gift"

    [<Literal>]
    let Quest = "quest"

    [<Literal>]
    let Fertilizer = "fertilizer"

    [<Literal>]
    let Material = "material"

    [<Literal>]
    let Fish = "fish"

    /// Cooked food: eaten for the item's own `energy`.
    [<Literal>]
    let Food = "food"

    let All: string list =
        [ Seed; Tool; Crop; Gift; Quest; Fertilizer; Material; Fish; Food ]

/// TS `ToolTypeSchema`.
[<RequireQualifiedAccess>]
module ToolTypes =
    [<Literal>]
    let WateringCan = "watering-can"

    [<Literal>]
    let Hoe = "hoe"

    [<Literal>]
    let Axe = "axe"

    [<Literal>]
    let Pickaxe = "pickaxe"

    [<Literal>]
    let Scythe = "scythe"

    [<Literal>]
    let FishingRod = "fishing-rod"

    let All: string list = [ WateringCan; Hoe; Axe; Pickaxe; Scythe; FishingRod ]

/// TS `EditorModeSchema`.
[<RequireQualifiedAccess>]
module EditorModes =
    [<Literal>]
    let Tiles = "tiles"

    [<Literal>]
    let Npcs = "npcs"

    [<Literal>]
    let Items = "items"

    [<Literal>]
    let Events = "events"

    [<Literal>]
    let Play = "play"

    [<Literal>]
    let Quests = "quests"

    let All: string list = [ Tiles; Npcs; Items; Events; Play; Quests ]

/// TS `QuestStatusSchema`.
[<RequireQualifiedAccess>]
module QuestStatuses =
    [<Literal>]
    let NotStarted = "not-started"

    [<Literal>]
    let Active = "active"

    [<Literal>]
    let Completed = "completed"

    [<Literal>]
    let Failed = "failed"

    let All: string list = [ NotStarted; Active; Completed; Failed ]

/// TS `QuestObjectiveTypeSchema`.
[<RequireQualifiedAccess>]
module QuestObjectiveTypes =
    [<Literal>]
    let Collect = "collect"

    [<Literal>]
    let Harvest = "harvest"

    [<Literal>]
    let Talk = "talk"

    [<Literal>]
    let Visit = "visit"

    [<Literal>]
    let Craft = "craft"

    [<Literal>]
    let Gift = "gift"

    [<Literal>]
    let Ship = "ship"

    [<Literal>]
    let Slay = "slay"

    [<Literal>]
    let Catch = "catch"

    [<Literal>]
    let Hearts = "hearts"

    [<Literal>]
    let Bundle = "bundle"

    [<Literal>]
    let MineFloor = "mineFloor"

    let All: string list =
        [
            Collect
            Harvest
            Talk
            Visit
            Craft
            Gift
            Ship
            Slay
            Catch
            Hearts
            Bundle
            MineFloor
        ]

/// TS `SoilStateSchema`.
[<RequireQualifiedAccess>]
module SoilStates =
    [<Literal>]
    let Dry = "dry"

    [<Literal>]
    let Watered = "watered"

    [<Literal>]
    let Fertilized = "fertilized"

    [<Literal>]
    let Tilled = "tilled"

    let All: string list = [ Dry; Watered; Fertilized; Tilled ]

/// TS `CropQualitySchema`.
[<RequireQualifiedAccess>]
module CropQualities =
    [<Literal>]
    let Normal = "normal"

    [<Literal>]
    let Silver = "silver"

    [<Literal>]
    let Gold = "gold"

    [<Literal>]
    let Iridium = "iridium"

    let All: string list = [ Normal; Silver; Gold; Iridium ]

/// TS `CropMutationSchema`: one of these or `null` (so C# fields holding it are `string?` written as `null`).
[<RequireQualifiedAccess>]
module CropMutations =
    [<Literal>]
    let Giant = "giant"

    [<Literal>]
    let Golden = "golden"

    [<Literal>]
    let Ancient = "ancient"

    let All: string list = [ Giant; Golden; Ancient ]

/// TS `NPCSchema.movePattern` enum.
[<RequireQualifiedAccess>]
module NpcMovePatterns =
    [<Literal>]
    let Stationary = "stationary"

    [<Literal>]
    let Wander = "wander"

    [<Literal>]
    let Patrol = "patrol"

    let All: string list = [ Stationary; Wander; Patrol ]

/// TS `CustomAssetSchema.type` enum.
[<RequireQualifiedAccess>]
module CustomAssetTypes =
    [<Literal>]
    let Tile = "tile"

    [<Literal>]
    let Npc = "npc"

    [<Literal>]
    let Item = "item"

    [<Literal>]
    let Player = "player"

    [<Literal>]
    let Art = "art"

    /// A sound effect (OGG or WAV) that `playSound` plays (M2).
    [<Literal>]
    let Sound = "sound"

    /// Music (OGG or WAV) that scenes, seasons, weather, festivals and events pick (M2).
    [<Literal>]
    let Music = "music"

    /// A TrueType or OpenType font (`font/ttf`, `font/otf`) the interface skin draws text with.
    [<Literal>]
    let Font = "font"

    let All: string list = [ Tile; Npc; Item; Player; Art; Sound; Music; Font ]

/// TS `EventOutcomeSchema.type` enum.
[<RequireQualifiedAccess>]
module EventOutcomeTypes =
    [<Literal>]
    let Message = "message"

    [<Literal>]
    let ModifyFriendship = "modifyFriendship"

    [<Literal>]
    let ModifyEnergy = "modifyEnergy"

    [<Literal>]
    let WaterArea = "waterArea"

    [<Literal>]
    let GiveItem = "giveItem"

    [<Literal>]
    let TakeItem = "takeItem"

    [<Literal>]
    let GiveMoney = "giveMoney"

    [<Literal>]
    let TakeMoney = "takeMoney"

    [<Literal>]
    let SetFlag = "setFlag"

    [<Literal>]
    let ClearFlag = "clearFlag"

    [<Literal>]
    let StartQuest = "startQuest"

    [<Literal>]
    let CompleteQuest = "completeQuest"

    [<Literal>]
    let SpawnNpc = "spawnNPC"

    [<Literal>]
    let RemoveNpc = "removeNPC"

    [<Literal>]
    let ChangeTile = "changeTile"

    [<Literal>]
    let WarpPlayer = "warpPlayer"

    [<Literal>]
    let StartDialogue = "startDialogue"

    [<Literal>]
    let LockTransition = "lockTransition"

    [<Literal>]
    let UnlockTransition = "unlockTransition"

    [<Literal>]
    let PlaySound = "playSound"

    /// Run a creator-defined action (extensibility layer).
    [<Literal>]
    let PerformAction = "performAction"

    /// Open a declared minigame; its score resolves via the command log.
    [<Literal>]
    let StartMinigame = "startMinigame"

    /// Play a music asset until the scene changes (`soundId`; empty: back to the game's music).
    [<Literal>]
    let PlayMusic = "playMusic"

    /// Play a cutscene (`cutsceneId`, M2).
    [<Literal>]
    let StartCutscene = "startCutscene"

    /// Set a variable to a number (`amount`) or a text (`text`, M3).
    [<Literal>]
    let SetVariable = "setVariable"

    /// Add `amount` to a number variable (M3).
    [<Literal>]
    let AddVariable = "addVariable"

    /// Put an NPC on a tile (M3).
    [<Literal>]
    let MoveNpc = "moveNpc"

    /// Change today's weather (M3).
    [<Literal>]
    let SetWeather = "setWeather"

    /// Give `amount` experience in a skill (M3).
    [<Literal>]
    let GiveExperience = "giveExperience"

    /// Add an item to a shop (M3): `amount` is its price (absent: the item's), `itemQuantity` a daily limit.
    [<Literal>]
    let AddShopStock = "addShopStock"

    /// Stop a shop selling an item (M3).
    [<Literal>]
    let RemoveShopStock = "removeShopStock"

    /// Put a gathering node on a tile (M3).
    [<Literal>]
    let PlaceNode = "placeNode"

    /// Clear the node on a tile (M3).
    [<Literal>]
    let RemoveNode = "removeNode"

    /// Put a machine on a tile (M3).
    [<Literal>]
    let PlaceMachine = "placeMachine"

    /// Clear the machine on a tile (M3).
    [<Literal>]
    let RemoveMachine = "removeMachine"

    /// Change the player's relationship with an NPC (`status`, M4).
    [<Literal>]
    let SetRelationship = "setRelationship"

    /// Send a letter (`mailId`, M6): it arrives the next morning.
    [<Literal>]
    let SendMail = "sendMail"

    /// Restore (or, negative, take) `amount` health (M7).
    [<Literal>]
    let SetInventorySize = "setInventorySize"

    [<Literal>]
    let AddInventorySize = "addInventorySize"

    [<Literal>]
    let AddMaxEnergy = "addMaxEnergy"

    [<Literal>]
    let AddMaxHealth = "addMaxHealth"

    [<Literal>]
    let ApplyBuff = "applyBuff"

    [<Literal>]
    let ModifyHealth = "modifyHealth"

    /// A plugin outcome (#239): `pluginOutcome` (`packId:name`) and `args` in the outcome's extra keys.
    [<Literal>]
    let Plugin = "plugin"

    let All: string list =
        [
            Message
            ModifyFriendship
            ModifyEnergy
            WaterArea
            GiveItem
            TakeItem
            GiveMoney
            TakeMoney
            SetFlag
            ClearFlag
            StartQuest
            CompleteQuest
            SpawnNpc
            RemoveNpc
            ChangeTile
            WarpPlayer
            StartDialogue
            LockTransition
            UnlockTransition
            PlaySound
            PerformAction
            StartMinigame
            PlayMusic
            StartCutscene
            SetVariable
            AddVariable
            MoveNpc
            SetWeather
            GiveExperience
            AddShopStock
            RemoveShopStock
            PlaceNode
            RemoveNode
            PlaceMachine
            RemoveMachine
            SetRelationship
            SendMail
            SetInventorySize
            AddInventorySize
            AddMaxEnergy
            AddMaxHealth
            ApplyBuff
            ModifyHealth
            Plugin
        ]

/// TS `EventTriggerSchema`.
[<RequireQualifiedAccess>]
module EventTriggers =
    [<Literal>]
    let Enter = "enter"

    [<Literal>]
    let Interact = "interact"

    [<Literal>]
    let Tick = "tick"

    /// Each morning, after the night (M3).
    [<Literal>]
    let DayStart = "dayStart"

    /// When the clock reaches the event's `Minute` (M3).
    [<Literal>]
    let Time = "time"

    /// A crop was harvested (subject: the crop type or the item, M3).
    [<Literal>]
    let Harvest = "harvest"

    /// An item was sold (subject: the item, M3).
    [<Literal>]
    let Sell = "sell"

    /// A recipe was crafted (subject: the recipe or an item it made, M3).
    [<Literal>]
    let Craft = "craft"

    /// A fish was caught (subject: the item, M3).
    [<Literal>]
    let Catch = "catch"

    /// An item was picked up from the ground (subject: the item, M3).
    [<Literal>]
    let PickUp = "pickUp"

    /// Friendship with an NPC changed (subject: the NPC, M3).
    [<Literal>]
    let Friendship = "friendship"

    /// A quest started or was completed (subject: the quest, M3).
    [<Literal>]
    let Quest = "quest"

    /// A building was finished or upgraded (subject: the building kind, M5).
    [<Literal>]
    let Build = "build"

    /// A bundle was completed (subject: the bundle, M6).
    [<Literal>]
    let Bundle = "bundle"

    /// An achievement was unlocked (subject: the achievement, M6).
    [<Literal>]
    let Achievement = "achievement"

    /// A monster was slain (subject: the monster kind, M7).
    [<Literal>]
    let Slay = "slay"

    let All: string list =
        [
            Enter
            Interact
            Tick
            DayStart
            Time
            Harvest
            Sell
            Craft
            Catch
            PickUp
            Friendship
            Quest
            Build
            Bundle
            Achievement
            Slay
        ]

    /// The triggers whose events may name a `Subject` (M3, M5–M7).
    let WithSubject: string list =
        [
            Harvest
            Sell
            Craft
            Catch
            PickUp
            Friendship
            Quest
            Build
            Bundle
            Achievement
            Slay
        ]

/// How a `variable` condition compares (M3).
[<RequireQualifiedAccess>]
module VariableComparisons =
    [<Literal>]
    let Eq = "eq"

    [<Literal>]
    let Ne = "ne"

    [<Literal>]
    let Lt = "lt"

    [<Literal>]
    let Le = "le"

    [<Literal>]
    let Gt = "gt"

    [<Literal>]
    let Ge = "ge"

    let All: string list = [ Eq; Ne; Lt; Le; Gt; Ge ]

/// A relationship's stage (M4).
[<RequireQualifiedAccess>]
module RelationshipStatuses =
    [<Literal>]
    let Single = "single"

    [<Literal>]
    let Dating = "dating"

    [<Literal>]
    let Engaged = "engaged"

    [<Literal>]
    let Married = "married"

    let All: string list = [ Single; Dating; Engaged; Married ]

/// What a placed object does to the tiles around it (M5).
[<RequireQualifiedAccess>]
module AreaEffects =
    /// Each morning the soil in the area is watered (a sprinkler).
    [<Literal>]
    let Water = "water"

    /// Overnight, crops in the area escape storm damage and pests (a scarecrow).
    [<Literal>]
    let Protect = "protect"

    let All: string list = [ Water; Protect ]

/// How an item joins a collection (M6).
[<RequireQualifiedAccess>]
module CollectionKinds =
    /// The first time the player holds it.
    [<Literal>]
    let Found = "found"

    /// The first time a shipping bin sells it.
    [<Literal>]
    let Shipped = "shipped"

    /// When the player hands one in (`donateItem`; it is taken).
    [<Literal>]
    let Donated = "donated"

    let All: string list = [ Found; Shipped; Donated ]

/// How a monster moves (M7).
[<RequireQualifiedAccess>]
module MonsterMovements =
    /// Ambles about.
    [<Literal>]
    let Wander = "wander"

    /// Wanders until the player comes within `sight`, then comes at them.
    [<Literal>]
    let Chase = "chase"

    /// Stays where it is (a turret, a slime that waits).
    [<Literal>]
    let Still = "still"

    let All: string list = [ Wander; Chase; Still ]

/// The places clothing is worn (M4).
[<RequireQualifiedAccess>]
module WearSlots =
    [<Literal>]
    let Hat = "hat"

    [<Literal>]
    let Shirt = "shirt"

    [<Literal>]
    let Pants = "pants"

    let All: string list = [ Hat; Shirt; Pants ]

/// TS `GiftReaction` (`keyof typeof GIFT_FRIENDSHIP_DELTAS`).
[<RequireQualifiedAccess>]
module GiftReactions =
    [<Literal>]
    let Loved = "loved"

    [<Literal>]
    let Liked = "liked"

    [<Literal>]
    let Neutral = "neutral"

    [<Literal>]
    let Disliked = "disliked"

    [<Literal>]
    let Hated = "hated"

    let All: string list = [ Loved; Liked; Neutral; Disliked; Hated ]

/// TS `GamePanelSchema.entries[].kind` enum.
[<RequireQualifiedAccess>]
module GamePanelEntryKinds =
    [<Literal>]
    let Text = "text"

    [<Literal>]
    let Money = "money"

    [<Literal>]
    let Energy = "energy"

    [<Literal>]
    let Day = "day"

    [<Literal>]
    let Item = "item"

    [<Literal>]
    let Flag = "flag"

    [<Literal>]
    let Action = "action"

    let All: string list = [ Text; Money; Energy; Day; Item; Flag; Action ]


/// `primitives.ts` lists.
[<RequireQualifiedAccess>]
module PrimitivesSchema =
    /// Seasons are open strings (creator-defined calendars, M9) so custom season ids validate the
    /// same way custom crops do. `CLASSIC_SEASONS` enumerates the four seasons the built-in
    /// calendar ships with, for defaults/editors.
    let ClassicSeasons: string list = [ "spring"; "summer"; "fall"; "winter" ]

    /// Crop identifiers are open strings so that custom/modded crops share the same pipeline as
    /// built-in ones. `BUILTIN_CROP_IDS` enumerates the crops shipped with the default content pack.
    let BuiltinCropIds: string list =
        [
            "wheat"
            "corn"
            "tomato"
            "carrot"
            "potato"
            "strawberry"
            "pumpkin"
            "cauliflower"
            "blueberry"
        ]

[<RequireQualifiedAccess>]
module SettingsSchema =
    let ClassicCalendarSeasons () : CalendarSeason list =
        PrimitivesSchema.ClassicSeasons
        |> List.map (fun id ->
            {
                Id = id
                Name = id.Substring(0, 1).ToUpperInvariant() + id.Substring 1
                Days = 28.0
                Temperature = None
                Music = None
            })

    let ClassicCalendarWeekdays () : CalendarWeekday list =
        [
            "monday", "Monday"
            "tuesday", "Tuesday"
            "wednesday", "Wednesday"
            "thursday", "Thursday"
            "friday", "Friday"
            "saturday", "Saturday"
            "sunday", "Sunday"
        ]
        |> List.map (fun (id, name) ->
            { CalendarWeekday.Default with
                Id = id
                Name = name
            })

    let weekdayName (calendar: CalendarConfig) (day: float) (locale: string) : string option =
        match calendar.Weekdays |> Option.defaultValue [] with
        | [] -> None
        | days ->
            let offset = calendar.WeekdayOffset |> Option.defaultValue 0.0
            let index = int ((max 0.0 (day - 1.0) + max 0.0 offset) % float days.Length)
            let weekday = days[index]

            Some(
                weekday.Words
                |> Option.defaultValue []
                |> List.tryFind (fun (language, _) -> language = locale)
                |> Option.map snd
                |> Option.defaultValue weekday.Name
            )

    let DefaultProjectSettings: ProjectSettings = ProjectSettings.Default

    /// The shortest day a project may configure (`dayEndMinute - dayStartMinute`).
    let MinDayWindowMinutes = 60.0
    /// The latest `dayEndMinute` the engine's clock can reach (71:34; Rust `MAX_DAY_END_MINUTE`).
    let MaxDayEndMinute = 4294.0
    /// The fastest clock a project may configure (a whole day per real second).
    let MaxMinutesPerRealSecond = 1440.0

    let private isWhole (value: float) =
        not (Double.IsNaN value || Double.IsInfinity value)
        && Math.Truncate value = value

    /// Rust `game_time::is_valid_time_config`: a day the clock can run through. A start at or
    /// after the end collapsed the player on every tick; an end past 71:34 never came.
    let validTime (time: TimeConfig) : bool =
        isWhole time.DayStartMinute
        && isWhole time.DayEndMinute
        && time.DayStartMinute >= 0.0
        && time.DayEndMinute - time.DayStartMinute >= MinDayWindowMinutes
        && time.DayEndMinute <= MaxDayEndMinute
        && time.MinutesPerRealSecond > 0.0
        && time.MinutesPerRealSecond <= MaxMinutesPerRealSecond

    /// Rust `game_time::calendar_seasons`: the positive-length seasons, a repeated id once (at
    /// its first place), or the classic calendar when none is left.
    let calendarSeasons (calendar: CalendarConfig) : CalendarSeason list =
        match
            calendar.Seasons
            |> List.filter (fun season -> season.Days > 0.0)
            |> List.distinctBy (fun season -> season.Id)
        with
        | [] -> ClassicCalendarSeasons()
        | seasons -> seasons

    /// Rust `game_time::natural_date`: the season and day of season an absolute (1-based) day
    /// falls on in a game that started on day 1 of the first season.
    let naturalDate (calendar: CalendarConfig) (absoluteDay: float) : CalendarSeason * float =
        let seasons = calendarSeasons calendar
        let yearLength = seasons |> List.sumBy (fun season -> season.Days)
        let dayInYear = ((absoluteDay - 1.0) % yearLength + yearLength) % yearLength

        let rec find (remaining: float) (rest: CalendarSeason list) =
            match rest with
            | [ last ] when remaining >= last.Days -> last, last.Days
            | season :: tail when remaining >= season.Days -> find (remaining - season.Days) tail
            | season :: _ -> season, remaining + 1.0
            | [] -> List.last seasons, (List.last seasons).Days

        find dayInYear seasons

    /// Rust `game_time::clock_date`'s day: `dayOfSeason` (or, when absent, where the absolute day
    /// falls in its season), clamped to the length of `season` (an unknown season counts as the
    /// first).
    let clockDayOfSeason (calendar: CalendarConfig) (season: string) (absoluteDay: float) (dayOfSeason: float option) : float =
        let seasons = calendarSeasons calendar

        let current =
            seasons
            |> List.tryFind (fun s -> s.Id = season)
            |> Option.defaultValue seasons.Head

        let day =
            match dayOfSeason with
            | Some day when day <> 0.0 -> day
            | _ -> snd (naturalDate calendar absoluteDay)

        max 1.0 (min current.Days day)

/// Limits of M5's placed objects and buildings (Rust `schema::farm`).
[<RequireQualifiedAccess>]
module FarmSchema =
    /// The largest building side the engine places, in tiles (`MAX_BUILDING_SIZE`).
    [<Literal>]
    let MaxBuildingSize = 16.0

    /// The largest area effect radius the engine applies (`MAX_AREA_RADIUS`).
    [<Literal>]
    let MaxAreaRadius = 32.0

    /// The slots a shipping bin holds when its type sets no `storage` (`DEFAULT_SHIPPING_SLOTS`).
    [<Literal>]
    let DefaultShippingSlots = 24.0

    /// The largest storage an object has (`MAX_STORAGE_SLOTS`).
    [<Literal>]
    let MaxStorageSlots = 256.0

    /// The most jobs a machine holds waiting in its queue (`MAX_MACHINE_QUEUE`).
    [<Literal>]
    let MaxMachineQueue = 99.0

/// How a recipe's outputs take their crop quality from the inputs it used
/// (`RecipeDefinition.outputQuality`, Rust `output_qualities`); any other value names a quality tier.
[<RequireQualifiedAccess>]
module OutputQualities =
    /// The lowest quality among the input units used.
    [<Literal>]
    let Lowest = "lowest"

    /// The highest quality among the input units used.
    [<Literal>]
    let Highest = "highest"

    /// The mean rank of the input units used, rounded down.
    [<Literal>]
    let Average = "average"

    let All: string list = [ Lowest; Highest; Average ]

[<RequireQualifiedAccess>]
module ProjectSchema =
    /// Highest supported project version. Additive version-3 features load alongside classic v2.
    [<Literal>]
    let CurrentProjectSchemaVersion = 3.0

    /// Classic projects retain their version until version-3 features are authored.
    [<Literal>]
    let ClassicProjectSchemaVersion = 2.0

[<RequireQualifiedAccess>]
module GameContentSchema =
    [<Literal>]
    let CurrentContentVersion = 1.0

[<RequireQualifiedAccess>]
module SaveSchema =
    /// TS `SKILL_NAMES`.
    let SkillNames: string list =
        [ "farming"; "foraging"; "fishing"; "mining"; "social"; "combat" ]

    /// Tile index → tile center; already-fractional coordinates pass through.
    let CenterCoordinate (value: float) : float =
        if value = System.Math.Floor value then
            value + 0.5
        else
            value

[<RequireQualifiedAccess>]
module SocialSchema =
    [<Literal>]
    let FriendshipPerHeart = 125.0

    [<Literal>]
    let MaxFriendship = 1250.0

    let GiftFriendshipDeltas: (string * float) list =
        [
            GiftReactions.Loved, 80.0
            GiftReactions.Liked, 45.0
            GiftReactions.Neutral, 20.0
            GiftReactions.Disliked, -20.0
            GiftReactions.Hated, -40.0
        ]

[<RequireQualifiedAccess>]
module EventsSchema =
    /// Flag used to record that a non-repeatable event has fired.
    let EventFiredFlag (eventId: string) : string = "event:" + eventId + ":fired"

[<RequireQualifiedAccess>]
module ExtensibilitySchema =
    [<Literal>]
    let FishingMinigameId = "fishing"

[<RequireQualifiedAccess>]
module MigrationsSchema =
    let private entry (weatherId: string) (weight: float) : WeatherTableEntry =
        {
            WeatherId = weatherId
            Weight = weight
        }

    let private weather (id: string) (name: string) (waters: bool) (damage: float) (inside: bool) (overlay: string option) : WeatherTypeDefinition =
        {
            Id = id
            Name = name
            WatersOutdoorSoil = waters
            CropDamageChance = damage
            NpcsStayInside = inside
            Overlay = overlay
            Music = None
            Extra = []
        }

    /// Default weather set every pre-v6 project receives (tunable afterwards).
    let DefaultWeatherConfig () : WeatherConfig =
        {
            Types =
                [
                    weather "sun" "Sunny" false 0.0 false None
                    weather "rain" "Rain" true 0.0 false (Some "rain")
                    weather "storm" "Storm" true 0.03 true (Some "rain")
                    weather "snow" "Snow" false 0.0 false (Some "snow")
                ]
            Table =
                [
                    "spring", [ entry "sun" 6.0; entry "rain" 3.0; entry "storm" 1.0 ]
                    "summer", [ entry "sun" 7.0; entry "rain" 1.0; entry "storm" 2.0 ]
                    "fall", [ entry "sun" 6.0; entry "rain" 3.0; entry "storm" 1.0 ]
                    "winter", [ entry "sun" 5.0; entry "snow" 5.0 ]
                ]
            Overlays = None
            Extra = []
        }

/// What a file was imported from (`ImportSource.Kind`).
[<RequireQualifiedAccess>]
module ImportKinds =
    /// An Aseprite sprite sheet: a sheet image with its JSON, or a `.aseprite` file.
    [<Literal>]
    let Aseprite = "aseprite"

    /// A Tiled map (`.tmx`, `.tmj`).
    [<Literal>]
    let Tiled = "tiled"

    /// An LDtk level (`.ldtk`).
    [<Literal>]
    let Ldtk = "ldtk"

    let All: string list = [ Aseprite; Tiled; Ldtk ]

/// The colour roles an interface skin sets (`UiSkin.Colors`), the in-game theme's palette.
[<RequireQualifiedAccess>]
module UiPaletteRoles =
    let All: string list =
        [
            "backdrop"
            "background"
            "panel"
            "panelBorder"
            "panelHeader"
            "hud"
            "hudBorder"
            "row"
            "rowBorder"
            "text"
            "muted"
            "faint"
            "accent"
            "onAccent"
            "accentText"
            "primary"
            "secondary"
            "warning"
            "error"
            "successTint"
            "errorTint"
            "button"
            "buttonHover"
            "buttonPressed"
            "buttonBorder"
            "focus"
            "track"
            "shadow"
        ]

/// The parts an interface skin draws with 9-slice art (`UiSkin.Panels`).
[<RequireQualifiedAccess>]
module UiSkinParts =
    let All: string list =
        [
            "panel"
            "hud"
            "button"
            "buttonHover"
            "buttonPressed"
            "buttonDisabled"
            "slot"
            "tooltip"
            "dialogue"
            "portraitFrame"
        ]

/// The icons an interface skin replaces (`UiSkin.Icons`): the HUD's values and the toolbar's
/// buttons.
[<RequireQualifiedAccess>]
module UiSkinIcons =
    let All: string list =
        [
            "money"
            "energy"
            "health"
            "season"
            "day"
            "weather"
            "time"
            "inventory"
            "quests"
            "craft"
            "goals"
            "mail"
            "sleep"
            "menu"
        ]

/// How a game sleeps (`GameRules.Sleep`, #243).
[<RequireQualifiedAccess>]
module SleepPolicies =
    /// The day ends in bed or in a collapse (the classic farming day).
    [<Literal>]
    let Required = "required"

    /// The player may sleep; a day nobody slept through still ends and the next begins.
    [<Literal>]
    let Optional = "optional"

    /// Nobody sleeps: the clock runs round the whole day and the date rolls over at midnight.
    [<Literal>]
    let None = "none"

    let All: string list = [ Required; Optional; None ]

/// What the clock reaching the day's end does (`GameRules.DayEnd`, #243).
[<RequireQualifiedAccess>]
module DayEndRules =
    [<Literal>]
    let Collapse = "collapse"

    [<Literal>]
    let Rollover = "rollover"

    let All: string list = [ Collapse; Rollover ]

/// What running out of energy does (`GameRules.Exhaustion`, #243).
[<RequireQualifiedAccess>]
module ExhaustionRules =
    [<Literal>]
    let Collapse = "collapse"

    /// Nothing that costs energy works until some returns.
    [<Literal>]
    let Rest = "rest"

    let All: string list = [ Collapse; Rest ]

/// Whose a property is (`PropertyDefinition.Scope`, #244).
[<RequireQualifiedAccess>]
module PropertyScopes =
    /// One value: the player's.
    [<Literal>]
    let Player = "player"

    /// One value per scene.
    [<Literal>]
    let Scene = "scene"

    /// One value per placed machine.
    [<Literal>]
    let Object = "object"

    let All: string list = [ Player; Scene; Object ]

/// How the HUD shows a property (`PropertyDefinition.Hud`, #244).
[<RequireQualifiedAccess>]
module PropertyHudStyles =
    /// A bar from the least to the most it can be.
    [<Literal>]
    let Meter = "meter"

    /// The number with its unit.
    [<Literal>]
    let Number = "number"

    let All: string list = [ Meter; Number ]

/// How a property threshold compares (`PropertyThreshold.Compare`, #244).
[<RequireQualifiedAccess>]
module PropertyComparisons =
    /// At most.
    [<Literal>]
    let Le = "le"

    /// Below.
    [<Literal>]
    let Lt = "lt"

    /// At least.
    [<Literal>]
    let Ge = "ge"

    /// Above.
    [<Literal>]
    let Gt = "gt"

    let All: string list = [ Le; Lt; Ge; Gt ]

/// Where the HUD sits (`UiLayout.HudPosition`).
[<RequireQualifiedAccess>]
module UiHudPositions =
    [<Literal>]
    let Top = "top"

    [<Literal>]
    let Bottom = "bottom"

    let All: string list = [ Top; Bottom ]

/// How the HUD shows the time (`UiLayout.ClockStyle`).
[<RequireQualifiedAccess>]
module UiClockStyles =
    /// 6:30 AM.
    [<Literal>]
    let TwelveHour = "12h"

    /// 06:30.
    [<Literal>]
    let TwentyFourHour = "24h"

    /// No clock.
    [<Literal>]
    let Hidden = "hidden"

    let All: string list = [ TwelveHour; TwentyFourHour; Hidden ]

/// Where the dialogue box sits (`UiLayout.DialoguePosition`).
[<RequireQualifiedAccess>]
module UiDialoguePositions =
    [<Literal>]
    let Bottom = "bottom"

    [<Literal>]
    let Top = "top"

    let All: string list = [ Bottom; Top ]

/// Where the title screen's menu sits (`UiTitleScreen.MenuPosition`).
[<RequireQualifiedAccess>]
module UiMenuPositions =
    [<Literal>]
    let Center = "center"

    [<Literal>]
    let Left = "left"

    [<Literal>]
    let Right = "right"

    [<Literal>]
    let Bottom = "bottom"

    let All: string list = [ Center; Left; Right; Bottom ]

/// What a screen of the game's own is (`UiScreen.Kind`): a `modal` over the game that holds the
/// keys, or an `overlay` drawn over the game while it is played.
[<RequireQualifiedAccess>]
module UiScreenKinds =
    [<Literal>]
    let Modal = "modal"

    [<Literal>]
    let Overlay = "overlay"

    let All: string list = [ Modal; Overlay ]

/// The built-in screens a screen of the game's own can stand in for (`UiScreen.Replaces`).
[<RequireQualifiedAccess>]
module UiScreenSlots =
    [<Literal>]
    let Inventory = "inventory"

    [<Literal>]
    let Quests = "quests"

    [<Literal>]
    let Crafting = "crafting"

    [<Literal>]
    let Goals = "goals"

    [<Literal>]
    let Mail = "mail"

    [<Literal>]
    let Shop = "shop"

    [<Literal>]
    let Storage = "storage"

    [<Literal>]
    let Dialogue = "dialogue"

    [<Literal>]
    let Hud = "hud"

    [<Literal>]
    let Pause = "pause"

    [<Literal>]
    let Title = "title"

    let All: string list =
        [
            Inventory
            Quests
            Crafting
            Goals
            Mail
            Shop
            Storage
            Dialogue
            Hud
            Pause
            Title
        ]

/// Where a screen, or a widget in a `layer`, is pinned (`UiScreen.Anchor`).
[<RequireQualifiedAccess>]
module UiAnchors =
    let All: string list =
        [
            "center"
            "top"
            "bottom"
            "left"
            "right"
            "topLeft"
            "topRight"
            "bottomLeft"
            "bottomRight"
            "fill"
        ]

/// Gamepad buttons by the names an interface uses (`UiScreen.Button`, `UiControls.Gamepad`).
[<RequireQualifiedAccess>]
module UiGamepadButtons =
    let All: string list =
        [
            "south"
            "east"
            "west"
            "north"
            "leftShoulder"
            "rightShoulder"
            "leftTrigger"
            "rightTrigger"
            "select"
            "start"
            "leftStick"
            "rightStick"
            "dpadUp"
            "dpadDown"
            "dpadLeft"
            "dpadRight"
        ]

/// The built-in actions a game gives keys and buttons (`UiControls`), also the names after `key.`
/// in a screen's texts.
[<RequireQualifiedAccess>]
module UiControlActions =
    let All: string list =
        [
            "moveUp"
            "moveDown"
            "moveLeft"
            "moveRight"
            "interact"
            "water"
            "till"
            "axe"
            "pickaxe"
            "scythe"
            "sleep"
            "inventory"
            "quests"
            "craft"
            "goals"
            "mail"
            "menu"
        ]

/// The widgets a screen is built from (`UiScreen.Root`), and the two that only an authored screen
/// has: `repeat` binds its template once per row of a source.
[<RequireQualifiedAccess>]
module UiWidgetTypes =
    let All: string list =
        [
            "text"
            "heading"
            "column"
            "row"
            "grid"
            "box"
            "layer"
            "spacer"
            "divider"
            "image"
            "icon"
            "list"
            "slots"
            "tabs"
            "button"
            "item"
            "portrait"
            "progress"
        ]

    /// `repeat`: bound away before the game draws the tree.
    [<Literal>]
    let Repeat = "repeat"

    /// Widgets that hold other widgets in `children`.
    let Containers: string list = [ "column"; "row"; "grid"; "box"; "layer" ]

/// The built-in icons an `icon` widget or a button can name (a skin icon of `UiSkinIcons` comes
/// first).
[<RequireQualifiedAccess>]
module UiIcons =
    let All: string list =
        [
            "close"
            "check"
            "star"
            "package"
            "hammer"
            "moon"
            "menu"
            "store"
            "info"
            "alert"
            "person"
            "coin"
            "gear"
            "save"
            "folder"
            "play"
            "exit"
            "heart"
            "gamepad"
            "keyboard"
            "speaker"
            "monitor"
            "eye"
            "sun"
            "clock"
            "book"
            "mail"
        ]

/// What a screen action can be besides an engine command: `close`, `open:<screen>`,
/// `action:<creator action>`, `set:<name>=<value>`, …
[<RequireQualifiedAccess>]
module UiScreenActions =
    let All: string list =
        [
            "close"
            "menu"
            "open"
            "toggle"
            "set"
            "tab"
            "action"
            "script"
            "shell"
            "hold"
            "sound"
        ]

/// The game shell actions a screen can ask for (`shell:save`).
[<RequireQualifiedAccess>]
module UiShellActions =
    let All: string list =
        [
            "newGame"
            "continue"
            "load"
            "save"
            "settings"
            "credits"
            "resume"
            "title"
            "quit"
            "goals"
            "mail"
        ]

/// The engine commands a screen action can be (`{ "type": "useItem", "itemId": "{id}" }`): what
/// the player's own keys and the built-in screens send.
[<RequireQualifiedAccess>]
module UiCommands =
    let All: string list =
        [
            "setMoveIntent"
            "move"
            "useTool"
            "interact"
            "interactWith"
            "chooseDialogueOption"
            "closeDialogue"
            "sleep"
            "openShop"
            "closeShop"
            "buyItem"
            "sellItem"
            "choosePerk"
            "upgradeTool"
            "collectToolUpgrade"
            "repairTool"
            "craft"
            "placeMachine"
            "machineLoad"
            "pickUpMachine"
            "giveGift"
            "descendMine"
            "exitMine"
            "performAction"
            "useItem"
            "startMinigame"
            "resolveMinigame"
            "cancelMinigame"
            "advanceCutscene"
            "chooseCutsceneOption"
            "skipCutscene"
            "wearItem"
            "takeOff"
            "setPlayerLook"
            "storeItem"
            "takeStoredItem"
            "closeStorage"
            "orderBuilding"
            "upgradeBuilding"
            "buyAnimal"
            "chooseFarmLayout"
            "donateItem"
            "handInBundle"
            "readMail"
        ]

/// What a screen's texts and conditions can name, and the sources its lists read
/// (`farm_ui::game::screen_scope` answers them; `fixtures/parity/interface-vocabulary.json` holds
/// the two to each other).
[<RequireQualifiedAccess>]
module UiBindings =
    /// Names by what they are. A name ending in `.*` takes an id after the dot (`flag.met-mayor`).
    let Values: (string * string) list =
        [
            "game.title", "The game's title"
            "game.version", "The game's version"
            "game.author", "The game's author"
            "game.hasSave", "Whether a save to continue from exists"
            "game.canQuit", "Whether the game can quit to the desktop"
            "game.standalone", "Whether save slots and the title screen exist (not in Play Mode)"
            "game.hasGoals", "Whether the game has goals (collections, bundles, achievements, shipping)"
            "game.hasMail", "Whether the game sends letters"
            "money", "The player's money in the game's words (120g)"
            "player.name", "The player's name"
            "player.money", "The player's money as a number"
            "player.energy", "Energy points left"
            "player.maxEnergy", "The most energy the player can have"
            "player.energyRatio", "Energy from 0 to 1, for a progress bar"
            "player.health", "Health points left (games with combat)"
            "player.maxHealth", "The most health the player can have"
            "player.healthRatio", "Health from 0 to 1, for a progress bar"
            "player.scene", "The name of the scene the player is in"
            "clock.time", "The time of day as the HUD shows it"
            "clock.hour", "The hour, 0 to 23"
            "clock.minute", "The minute, 0 to 59"
            "clock.day", "The day of the season"
            "clock.days", "Days played, counting from 1"
            "clock.seasonDays", "Days in the season"
            "clock.season", "The season's name"
            "clock.seasonId", "The season's id"
            "clock.weekday", "The weekday's name"
            "clock.year", "The year"
            "clock.weather", "The weather's name"
            "clock.weatherId", "The weather's id"
            "inventory.used", "Backpack slots in use"
            "inventory.size", "Backpack slots"
            "inventory.free", "Backpack slots left"
            "inventory.value", "What the backpack is worth, in the game's words"
            "held.seed", "The seed held for planting (an item id)"
            "held.fertilizer", "The fertilizer held for planting (an item id)"
            "mail.unread", "Letters not read yet"
            "shop.open", "Whether a shop is open"
            "shop.id", "The open shop's id"
            "shop.name", "The open shop's name"
            "shop.buys", "Whether the open shop buys items"
            "storage.open", "Whether a chest or shipping bin is open"
            "storage.name", "The open chest's name"
            "storage.used", "Slots the open chest uses"
            "storage.slots", "Slots the open chest has"
            "storage.shipping", "Whether the open chest is a shipping bin"
            "dialogue.open", "Whether a conversation is open"
            "dialogue.npc", "The id of who is speaking"
            "dialogue.speaker", "The name of who is speaking"
            "dialogue.text", "What they say"
            "dialogue.expression", "The portrait expression of the line"
            "facing.machine", "The name of the machine the player faces"
            "flag.*", "A story flag or variable"
            "count.*", "How many of an item the player holds"
            "property.*", "The value of one of the game's properties"
            "key.*", "The key or button of a control (key.interact)"
            "tr.*", "A word of the built-in interface in the player's language (tr.common.close)"
            "local.*", "A variable of this screen, set with a set action"
        ]

    /// Sources by the fields of their rows. Every row also has `index`.
    let Sources: (string * string list) list =
        [
            "inventory",
            [
                "id"
                "name"
                "description"
                "quantity"
                "quality"
                "stars"
                "kind"
                "value"
                "price"
                "stackable"
                "durability"
                "maxDurability"
                "canUse"
                "canHold"
                "held"
                "canWear"
                "canGift"
            ]
            "worn", [ "slot"; "id"; "name" ]
            "recipes",
            [
                "id"
                "name"
                "category"
                "ingredients"
                "output"
                "outputName"
                "quantity"
                "machine"
                "craftable"
                "reason"
            ]
            "quests",
            [
                "id"
                "name"
                "description"
                "status"
                "active"
                "completed"
                "objectives"
                "rewards"
            ]
            "shopStock",
            [
                "id"
                "name"
                "description"
                "cost"
                "price"
                "stock"
                "limited"
                "affordable"
                "canBuy"
            ]
            "shopSell", [ "id"; "name"; "description"; "quantity"; "quality"; "stars"; "cost"; "price" ]
            "storage",
            [
                "slot"
                "id"
                "name"
                "description"
                "quantity"
                "quality"
                "stars"
                "value"
                "price"
            ]
            "dialogueOptions", [ "text"; "number" ]
            "skills", [ "id"; "name"; "level"; "xp"; "next"; "ratio" ]
            "properties", [ "id"; "name"; "value"; "min"; "max"; "ratio"; "unit"; "text" ]
            "mail", [ "slot"; "id"; "subject"; "from"; "text"; "read"; "day" ]
            "relationships", [ "id"; "name"; "hearts"; "points" ]
            "tools", [ "id"; "name"; "description"; "key" ]
        ]

    /// The names that read the game itself: all a title screen or a pause menu can name, besides
    /// `tr.*` and its own `local.*`.
    let ShellValues: string list =
        Values |> List.map fst |> List.filter (fun name -> name.StartsWith "game.")

    /// Whether `name` is one a screen can read: a listed name, an id after a listed prefix, or a
    /// field of a row (`fields`).
    let isKnown (fields: string list) (name: string) : bool =
        List.contains name fields
        || name = "index"
        || Values
           |> List.exists (fun (known, _) ->
               if known.EndsWith ".*" then
                   name.StartsWith(known.Substring(0, known.Length - 1))
                   && name.Length > known.Length - 1
               else
                   known = name)
