namespace FarmEngine.Authoring

open System.Collections.Generic
open FarmEngine.Schemas

/// Editor-level checks on the world: player start, scenes and doors, NPC placement and
/// schedules, the dialogue graph, the mine and the calendar. These are the checks the web
/// components make inline (TransitionEditor bounds, ProjectSettingsEditor season rules) or that
/// the architecture plan asks for (unreachable dialogue nodes, dead ends).
module internal ChecksWorld =
    let private sceneTarget (context: Context) (sceneId: string) (x: float) (y: float) =
        if context.Scenes.ContainsKey sceneId then
            Some(NavigationTarget.Scene(sceneId, int x, int y))
        else
            None

    /// The largest scene side the game accepts (the editor's size limit); larger scenes are cut
    /// down when a game loads.
    let maxSceneSize = 512.0

    /// The smallest mine floor side: a wall ring around the entry tile.
    let minMineFloorSize = 3.0

    /// Above this many tiles a second the player is hard to control.
    let maxPlayerSpeed = 15.0

    /// The tile at (x, y) of a scene (positions floored), when its grid has it.
    let tileAt (scene: Scene) (x: float) (y: float) : Tile option =
        if x < 0.0 || y < 0.0 || x >= scene.Width || y >= scene.Height then
            None
        else
            match List.tryItem (int (floor y)) scene.Tiles with
            | Some row -> List.tryItem (int (floor x)) row
            | None -> None

    /// Whether a tile stops the player (the engine's collision): a wall, a placed machine whose
    /// type blocks (unknown types do), or a standing gathering node whose type blocks.
    let tileBlocks (project: GameProject) (tile: Tile) : bool =
        let machine =
            match tile.Machine with
            | Some machine ->
                project.MachineTypes
                |> List.tryFind (fun t -> t.Id = machine.TypeId)
                |> Option.forall (fun t -> t.BlocksMovement)
            | None -> false

        let node =
            match tile.Node with
            | Some node when node.RemainingHealth > 0.0 ->
                EditScenes.placeableNodeTypes project
                |> List.tryFindBack (fun t -> t.Id = node.TypeId)
                |> Option.forall (fun t -> t.BlocksMovement)
            | _ -> false

        tile.Collision || machine || node

    let private player (context: Context) (sink: Sink) =
        let p = context.Project.Player

        if not (context.Scenes.ContainsKey p.SceneId) then
            sink.Error("player.sceneMissing", "player.sceneId", sprintf "The player starts in missing scene \"%s\"" p.SceneId, None)
        elif not (Context.tileInScene context p.SceneId p.X p.Y) then
            let scene = context.Scenes.[p.SceneId]

            sink.Error(
                "player.startOutOfBounds",
                "player.x",
                sprintf "The player starts at (%g,%g), outside \"%s\" (%g×%g)" p.X p.Y scene.Name scene.Width scene.Height,
                sceneTarget context p.SceneId 0.0 0.0
            )
        else
            match tileAt context.Scenes.[p.SceneId] p.X p.Y with
            | Some tile when tileBlocks context.Project tile ->
                sink.Warning(
                    "player.startBlocked",
                    "player.x",
                    sprintf
                        "The player starts on a blocked tile (%g,%g) in \"%s\" and may not be able to move"
                        (floor p.X)
                        (floor p.Y)
                        context.Scenes.[p.SceneId].Name,
                    sceneTarget context p.SceneId p.X p.Y
                )
            | _ -> ()

        let quests (field: string) (ids: string list) =
            ids
            |> List.iteri (fun k id ->
                if not (context.QuestIds.Contains id) then
                    sink.Warning(
                        "player.unknownQuest",
                        sprintf "player.%s[%d]" field k,
                        sprintf "The player starts with missing quest \"%s\"" id,
                        Some NavigationTarget.Settings
                    ))

        quests "activeQuests" p.ActiveQuests
        quests "completedQuests" p.CompletedQuests

    let private transitions (context: Context) (sink: Sink) =
        context.Project.Scenes
        |> Seq.iteri (fun s scene ->
            let seen = HashSet<float * float>()

            scene.Transitions
            |> Seq.iteri (fun t transition ->
                let path = sprintf "scenes[%d].transitions[%d]" s t

                if not (Context.tileInScene context scene.Id transition.FromX transition.FromY) then
                    sink.Error(
                        "transition.fromOutOfBounds",
                        path + ".fromX",
                        sprintf "Transition in \"%s\" starts at (%g,%g), outside the scene" scene.Name transition.FromX transition.FromY,
                        sceneTarget context scene.Id 0.0 0.0
                    )

                if not (seen.Add((transition.FromX, transition.FromY))) then
                    sink.Warning(
                        "transition.duplicateFrom",
                        path,
                        sprintf "\"%s\" has two transitions leaving (%g,%g); only the first one works" scene.Name transition.FromX transition.FromY,
                        sceneTarget context scene.Id transition.FromX transition.FromY
                    )

                if
                    transition.ToSceneId = scene.Id
                    && transition.ToX = transition.FromX
                    && transition.ToY = transition.FromY
                then
                    sink.Warning(
                        "transition.leadsToItself",
                        path,
                        sprintf "Transition in \"%s\" at (%g,%g) leads back to the same tile" scene.Name transition.FromX transition.FromY,
                        sceneTarget context scene.Id transition.FromX transition.FromY
                    )

                match context.Scenes.TryGetValue transition.ToSceneId with
                | true, target ->
                    match tileAt target transition.ToX transition.ToY with
                    | Some tile when tileBlocks context.Project tile ->
                        sink.Warning(
                            "transition.landsBlocked",
                            path + ".toX",
                            sprintf
                                "Transition in \"%s\" at (%g,%g) lands on a blocked tile (%g,%g) in \"%s\"; the game moves the player to the nearest open tile"
                                scene.Name
                                transition.FromX
                                transition.FromY
                                transition.ToX
                                transition.ToY
                                target.Name,
                            sceneTarget context target.Id transition.ToX transition.ToY
                        )
                    | _ -> ()
                | _ -> ()))

    /// Scene sizes and grids. The game fixes a grid that doesn't match its scene's size when it
    /// loads (cutting it, or padding it with grass) and cuts scenes larger than 512 tiles a side;
    /// the editor never makes either, so they come from a hand edit or an import. Packs' scenes
    /// are checked the same way.
    let private grids (context: Context) (sink: Sink) =
        let validSize (value: float) = value > 0.0 && value = floor value

        let check (path: string) (scene: Scene) (target: NavigationTarget option) =
            if scene.Width > maxSceneSize || scene.Height > maxSceneSize then
                sink.Error(
                    "scene.tooLarge",
                    path + ".width",
                    sprintf "Scene \"%s\" is %g×%g tiles; scenes can be at most %g×%g" scene.Name scene.Width scene.Height maxSceneSize maxSceneSize,
                    target
                )

            if validSize scene.Width && validSize scene.Height then
                if float scene.Tiles.Length <> scene.Height then
                    sink.Error(
                        "scene.gridRows",
                        path + ".tiles",
                        sprintf "Scene \"%s\" is %g tiles high but its map has %d rows" scene.Name scene.Height scene.Tiles.Length,
                        target
                    )

                match scene.Tiles |> List.tryFindIndex (fun row -> float row.Length <> scene.Width) with
                | Some y ->
                    sink.Error(
                        "scene.gridWidth",
                        sprintf "%s.tiles[%d]" path y,
                        sprintf "Scene \"%s\" is %g tiles wide but row %d of its map has %d tiles" scene.Name scene.Width y (List.item y scene.Tiles).Length,
                        target
                    )
                | None -> ()

        let seen = HashSet<string>()

        context.Project.Scenes
        |> List.iteri (fun s scene ->
            let path = sprintf "scenes[%d]" s
            let target = sceneTarget context scene.Id 0.0 0.0

            if scene.Id.Length > 0 && not (seen.Add scene.Id) then
                sink.Error("duplicate.scene", path + ".id", sprintf "Duplicate scene id \"%s\"" scene.Id, target)

            check path scene target)

        context.Project.ContentPacks
        |> List.iteri (fun i install ->
            if install.Enabled then
                install.Pack.Content.Scenes
                |> List.iteri (fun s scene ->
                    check (sprintf "contentPacks[%d].pack.content.scenes[%d]" i s) scene (Some(NavigationTarget.Pack install.Pack.Manifest.Id))))

    /// Movement settings the game accepts but players can't handle.
    let private movement (context: Context) (sink: Sink) =
        let speed = context.Project.Settings.Movement.PlayerSpeed

        if speed > maxPlayerSpeed then
            sink.Warning(
                "settings.playerSpeedFast",
                "settings.movement.playerSpeed",
                sprintf "The player walks %g tiles a second; above %g the game is hard to control" speed maxPlayerSpeed,
                Some NavigationTarget.Settings
            )

    let private npcs (context: Context) (sink: Sink) =
        context.Project.Npcs
        |> Seq.iteri (fun i npc ->
            let path = sprintf "npcs[%d]" i
            let target = Some(NavigationTarget.Npc npc.Id)

            if
                context.Scenes.ContainsKey npc.SceneId
                && not (Context.tileInScene context npc.SceneId npc.X npc.Y)
            then
                sink.Error("npc.outOfBounds", path + ".x", sprintf "NPC \"%s\" stands at (%g,%g), outside its scene" npc.Name npc.X npc.Y, target)

            let routes =
                ("schedule", defaultArg npc.Schedule [])
                :: (defaultArg npc.Schedules []
                    |> List.mapi (fun j v -> sprintf "schedules[%d].stops" j, v.Stops))

            for (route, stops) in routes do
                stops
                |> List.iteri (fun k entry ->
                    let stopPath = sprintf "%s.%s[%d]" path route k

                    if
                        context.Scenes.ContainsKey entry.SceneId
                        && not (Context.tileInScene context entry.SceneId entry.X entry.Y)
                    then
                        sink.Error("npc.scheduleOutOfBounds", stopPath + ".x", sprintf "NPC %s schedule stop is outside its scene" npc.Name, target)

                    match context.Scenes.TryGetValue entry.SceneId with
                    | true, scene ->
                        match tileAt scene entry.X entry.Y with
                        | Some tile when tileBlocks context.Project tile -> sink.Warning("npc.scheduleBlocked", stopPath, "Schedule stop is blocked", target)
                        | _ -> ()
                    | _ -> ()

                    if entry.Minute < 0.0 || entry.Minute > context.Project.Settings.Time.DayEndMinute then
                        sink.Warning("npc.scheduleMinuteOutOfRange", stopPath + ".minute", "Schedule stop falls outside the playable day", target))

            let ids = HashSet<string>()

            defaultArg npc.Schedules []
            |> List.iteri (fun j variant ->
                if variant.Id.Length = 0 || not (ids.Add variant.Id) then
                    sink.Error("npc.scheduleId", sprintf "%s.schedules[%d].id" path j, "Schedule ids must be non-empty and unique", target))

            match npc.PatrolPoints with
            | None -> ()
            | Some points ->
                points
                |> Seq.iteri (fun k point ->
                    if
                        context.Scenes.ContainsKey npc.SceneId
                        && not (Context.tileInScene context npc.SceneId point.X point.Y)
                    then
                        sink.Error(
                            "npc.patrolOutOfBounds",
                            sprintf "%s.patrolPoints[%d].x" path k,
                            sprintf "NPC \"%s\" waypoint %d is at (%g,%g), outside its scene" npc.Name (k + 1) point.X point.Y,
                            target
                        ))

            match npc.GiftTastes with
            | None -> ()
            | Some tastes ->
                let tasteLists =
                    [
                        "loved", tastes.Loved
                        "liked", tastes.Liked
                        "disliked", tastes.Disliked
                        "hated", tastes.Hated
                    ]

                for (field, ids) in tasteLists do
                    ids
                    |> List.iteri (fun k id ->
                        if not (context.ItemIds.Contains id) then
                            sink.Warning(
                                "npc.giftUnknownItem",
                                sprintf "%s.giftTastes.%s[%d]" path field k,
                                sprintf "NPC \"%s\" has a gift taste for missing item \"%s\"" npc.Name id,
                                target
                            ))

            let noWaypoints =
                (match npc.PatrolPoints with
                 | None -> true
                 | Some points -> points.IsEmpty)

            if npc.CanMove && npc.MovePattern = Some NpcMovePatterns.Patrol && noWaypoints then
                sink.Warning("npc.patrolWithoutWaypoints", path + ".patrolPoints", sprintf "NPC \"%s\" patrols but has no waypoints" npc.Name, target))

    /// The dialogue graph per NPC: conversations start at the first dialogue (or one an event
    /// starts by id), then follow `nextDialogueId`. Dialogues nobody can reach, dialogues with no
    /// options (the player cannot answer) and options with no text are reported.
    let private dialogues (context: Context) (sink: Sink) =
        let project = context.Project

        let startedByOutcome =
            let fromOutcomes (outcomes: seq<EventOutcome>) =
                outcomes
                |> Seq.filter (fun o -> o.Type = EventOutcomeTypes.StartDialogue)
                |> Seq.choose (fun o -> o.DialogueId)

            HashSet<string>(
                Seq.concat
                    [
                        project.Events |> Seq.collect (fun e -> fromOutcomes e.Outcomes)
                        project.Actions |> Seq.collect (fun a -> fromOutcomes a.Outcomes)
                        project.Minigames
                        |> Seq.collect (fun m -> m.ResultTiers |> Seq.collect (fun t -> fromOutcomes t.Outcomes))
                        defaultArg project.Mail [] |> Seq.collect (fun m -> fromOutcomes m.Outcomes)
                        defaultArg project.Cutscenes []
                        |> Seq.collect (fun c -> c.Steps |> Seq.collect (fun s -> fromOutcomes s.Outcomes))
                        // A festival's guests open the dialogue the festival gives them.
                        project.Settings.Calendar.Festivals
                        |> Seq.choose (fun f -> f.Program)
                        |> Seq.collect (fun p -> p.Attendance |> Seq.choose (fun guest -> guest.DialogueId))
                    ]
            )

        let checkOptions (path: string) (dialogue: Dialogue) (target: NavigationTarget option) =
            let dangling (known: HashSet<string>) (id: string option) =
                match id with
                | None -> false
                | Some id -> id.Length > 0 && not (known.Contains id)

            dialogue.Options
            |> Seq.iteri (fun k option ->
                let opath = sprintf "%s.options[%d]" path k

                if dangling context.ItemIds option.RequiresItem then
                    sink.Error(
                        "dialogue.optionUnknownItem",
                        opath + ".requiresItem",
                        sprintf "Dialogue \"%s\" requires missing item \"%s\"" dialogue.Id (defaultArg option.RequiresItem ""),
                        target
                    )
                // validate-extensibility.ts: a bound action must exist.
                if dangling context.ActionIds option.ActionId then
                    sink.Error(
                        "dialogue.optionUnknownAction",
                        opath + ".actionId",
                        sprintf "Dialogue \"%s\" performs missing action \"%s\"" dialogue.Id (defaultArg option.ActionId ""),
                        target
                    )
                // A reward (money or an item) with nothing stopping a repeat pays out every time
                // the player talks again. Once-only, a hidden-if flag or a price bound it.
                let pays =
                    option.GiveMoney |> Option.exists (fun money -> money > 0.0)
                    || Context.hasValue option.GiveItem

                let guarded =
                    option.Once = Some true
                    || Context.hasValue option.HiddenIfFlag
                    || option.TakeMoney |> Option.exists (fun money -> money > 0.0)

                if pays && not guarded then
                    sink.Warning(
                        "dialogue.repeatableReward",
                        opath + ".once",
                        sprintf
                            "Dialogue \"%s\" option \"%s\" gives its reward every time it is chosen; make it once-only or hide it behind a flag"
                            dialogue.Id
                            option.Text,
                        target
                    ))

        let checkText (path: string) (owner: string) (dialogue: Dialogue) (target: NavigationTarget option) =
            checkOptions path dialogue target

            if System.String.IsNullOrWhiteSpace dialogue.Text then
                sink.Warning("dialogue.emptyText", path + ".text", sprintf "Dialogue \"%s\" of %s says nothing" dialogue.Id owner, target)

            if dialogue.Options.IsEmpty then
                sink.Warning(
                    "dialogue.noOptions",
                    path + ".options",
                    sprintf "Dialogue \"%s\" of %s has no options, so the player cannot answer" dialogue.Id owner,
                    target
                )

            dialogue.Options
            |> Seq.iteri (fun k option ->
                if System.String.IsNullOrWhiteSpace option.Text then
                    sink.Warning(
                        "dialogue.optionEmptyText",
                        sprintf "%s.options[%d].text" path k,
                        sprintf "Dialogue \"%s\" of %s has an option with no text" dialogue.Id owner,
                        target
                    ))

        project.Npcs
        |> Seq.iteri (fun i npc ->
            let target = Some(NavigationTarget.Npc npc.Id)
            let byId = Dictionary<string, Dialogue>()

            for d in npc.Dialogue do
                if not (byId.ContainsKey d.Id) then
                    byId.[d.Id] <- d

            let reachable = HashSet<string>()
            let queue = Queue<string>()

            let start (id: string) =
                if byId.ContainsKey id && reachable.Add id then
                    queue.Enqueue id

            match Seq.tryHead npc.Dialogue with
            | Some first -> start first.Id
            | None -> ()

            for id in startedByOutcome do
                start id

            while queue.Count > 0 do
                let current = byId.[queue.Dequeue()]

                for option in current.Options do
                    match option.NextDialogueId with
                    | None -> ()
                    | Some next -> start next

            npc.Dialogue
            |> Seq.iteri (fun d dialogue ->
                let path = sprintf "npcs[%d].dialogue[%d]" i d

                if not (reachable.Contains dialogue.Id) then
                    sink.Warning(
                        "dialogue.unreachable",
                        path,
                        sprintf "Dialogue \"%s\" of %s can never be reached (no option or event leads to it)" dialogue.Id npc.Name,
                        target
                    )

                checkText path npc.Name dialogue target))
        // The flat list must mirror the NPC lists (NPCEditor keeps both).
        let npcCopies = Dictionary<string, Npc * Dialogue>()

        for npc in project.Npcs do
            for dialogue in npc.Dialogue do
                if not (npcCopies.ContainsKey dialogue.Id) then
                    npcCopies.[dialogue.Id] <- (npc, dialogue)

        let onNpcs = HashSet<string>(npcCopies.Keys)

        project.Dialogues
        |> Seq.iteri (fun d dialogue ->
            let path = sprintf "dialogues[%d]" d

            if not (context.NpcIds.Contains dialogue.NpcId) then
                sink.Error("dialogue.npcMissing", path + ".npcId", sprintf "Dialogue \"%s\" belongs to missing NPC \"%s\"" dialogue.Id dialogue.NpcId, None)
            elif not (onNpcs.Contains dialogue.Id) then
                sink.Warning(
                    "dialogue.notOnNpc",
                    path,
                    sprintf "Dialogue \"%s\" is in the project list but not on NPC \"%s\"" dialogue.Id dialogue.NpcId,
                    Some(NavigationTarget.Npc dialogue.NpcId)
                )

            match npcCopies.TryGetValue dialogue.Id with
            | true, (npc, copy) when copy <> dialogue ->
                // Loading a project reconciles the copies; one that differs came from an edit
                // outside the editor. The game plays the NPC's copy.
                sink.Warning(
                    "dialogue.copyMismatch",
                    path,
                    sprintf "Dialogue \"%s\" differs from the copy on %s, which is the one the game plays" dialogue.Id npc.Name,
                    Some(NavigationTarget.Npc npc.Id)
                )
            | _ -> ()
            // Dialogues on an NPC were checked above; the flat list only adds strays.
            if not (onNpcs.Contains dialogue.Id) then
                checkOptions path dialogue None)

        let inProject = HashSet<string>(project.Dialogues |> Seq.map (fun d -> d.Id))

        project.Npcs
        |> Seq.iteri (fun i npc ->
            npc.Dialogue
            |> Seq.iteri (fun d dialogue ->
                if not (inProject.Contains dialogue.Id) then
                    sink.Warning(
                        "dialogue.notInProject",
                        sprintf "npcs[%d].dialogue[%d]" i d,
                        sprintf "Dialogue \"%s\" of %s is missing from the project dialogue list" dialogue.Id npc.Name,
                        Some(NavigationTarget.Npc npc.Id)
                    )))

    /// Placed machines and the scene's own NPC and event lists.
    let private placed (context: Context) (sink: Sink) =
        let recipes = HashSet<string>(context.Project.Recipes |> Seq.map (fun r -> r.Id))
        let eventIds = HashSet<string>(context.Project.Events |> Seq.map (fun e -> e.Id))

        context.Project.Scenes
        |> Seq.iteri (fun s scene ->
            let target = Some(NavigationTarget.Scene(scene.Id, 0, 0))

            scene.Npcs
            |> Seq.iteri (fun k id ->
                if not (context.NpcIds.Contains id) then
                    sink.Warning("scene.unknownNpc", sprintf "scenes[%d].npcs[%d]" s k, sprintf "Scene \"%s\" lists missing NPC \"%s\"" scene.Name id, target))

            scene.Events
            |> Seq.iteri (fun k id ->
                if not (eventIds.Contains id) then
                    sink.Warning(
                        "scene.unknownEvent",
                        sprintf "scenes[%d].events[%d]" s k,
                        sprintf "Scene \"%s\" lists missing event \"%s\"" scene.Name id,
                        target
                    ))

            scene.Tiles
            |> Seq.iteri (fun y row ->
                row
                |> Seq.iteri (fun x tile ->
                    match tile.Machine with
                    | None -> ()
                    | Some machine ->
                        let path = sprintf "scenes[%d].tiles[%d][%d].machine" s y x
                        let at = Some(NavigationTarget.Scene(scene.Id, x, y))

                        if not (context.MachineTypeIds.Contains machine.TypeId) then
                            sink.Error(
                                "scene.machineUnknownType",
                                path + ".typeId",
                                sprintf "Scene \"%s\" has a placed machine of missing type \"%s\" at (%d,%d)" scene.Name machine.TypeId x y,
                                at
                            )

                        match machine.Processing with
                        | None -> ()
                        | Some job when not (recipes.Contains job.RecipeId) ->
                            sink.Warning(
                                "scene.machineUnknownRecipe",
                                path + ".processing.recipeId",
                                sprintf "The machine at (%d,%d) in \"%s\" is working on missing recipe \"%s\"" x y scene.Name job.RecipeId,
                                at
                            )
                        | _ -> ()

                        // Its queue (#246): jobs waiting for the running one.
                        defaultArg machine.Queue []
                        |> List.iteri (fun k job ->
                            if not (recipes.Contains job.RecipeId) then
                                sink.Warning(
                                    "scene.machineUnknownRecipe",
                                    sprintf "%s.queue[%d].recipeId" path k,
                                    sprintf "The machine at (%d,%d) in \"%s\" has missing recipe \"%s\" queued" x y scene.Name job.RecipeId,
                                    at
                                )))))

    let private mineConfig (context: Context) (sink: Sink) (prefix: string) (mine: MineConfig) =
        let settings = Some NavigationTarget.Settings

        if mine.Enabled then
            match mine.EntranceSceneId with
            | None -> sink.Warning("mine.noEntrance", (prefix + ".entranceSceneId"), "The mine is enabled but has no entrance scene", settings)
            | Some sceneId when not (context.Scenes.ContainsKey sceneId) ->
                sink.Error("mine.entranceSceneMissing", (prefix + ".entranceSceneId"), sprintf "The mine entrance is in missing scene \"%s\"" sceneId, settings)
            | Some sceneId ->
                let x = defaultArg mine.EntranceX 0.0
                let y = defaultArg mine.EntranceY 0.0

                if not (Context.tileInScene context sceneId x y) then
                    sink.Error(
                        "mine.entranceOutOfBounds",
                        (prefix + ".entranceX"),
                        sprintf "The mine entrance (%g,%g) is outside its scene" x y,
                        sceneTarget context sceneId 0.0 0.0
                    )

            if mine.Bands.IsEmpty then
                sink.Warning("mine.noBands", (prefix + ".bands"), "The mine is enabled but has no depth bands, so floors have no rocks", settings)
            // The game clamps the floor size into this range (a huge floor would exhaust memory).
            for field, value in [ "floorWidth", mine.FloorWidth; "floorHeight", mine.FloorHeight ] do
                if value < minMineFloorSize || value > maxSceneSize then
                    sink.Error(
                        "mine.floorSize",
                        prefix + "." + field,
                        sprintf "Mine floors must be %g to %g tiles a side; %s is %g" minMineFloorSize maxSceneSize field value,
                        settings
                    )

        mine.Bands
        |> Seq.iteri (fun b band ->
            let path = sprintf "%s.bands[%d]" prefix b

            if band.FromFloor > band.ToFloor then
                sink.Error(
                    "mine.bandRange",
                    path + ".fromFloor",
                    sprintf "Mine band %d starts below its end (%g > %g)" (b + 1) band.FromFloor band.ToFloor,
                    settings
                )

            band.Rocks
            |> Seq.iteri (fun r rock ->
                if not (context.NodeTypeIds.Contains rock.NodeTypeId) then
                    sink.Error(
                        "mine.bandUnknownNodeType",
                        sprintf "%s.rocks[%d].nodeTypeId" path r,
                        sprintf "Mine band %d spawns missing node type \"%s\"" (b + 1) rock.NodeTypeId,
                        settings
                    ))
            // Monsters, hazards and treasure (M7).
            let monsters = defaultArg band.Monsters []

            monsters
            |> List.iteri (fun m weight ->
                if not (context.MonsterIds.Contains weight.MonsterId) then
                    sink.Error(
                        "mine.bandUnknownMonster",
                        sprintf "%s.monsters[%d].monsterId" path m,
                        sprintf "Mine band %d spawns missing monster \"%s\"" (b + 1) weight.MonsterId,
                        settings
                    ))

            if defaultArg band.MonsterCount 0.0 > 0.0 && monsters.IsEmpty then
                sink.Warning(
                    "mine.bandNoMonsters",
                    path + ".monsterCount",
                    sprintf "Mine band %d wants %g monsters a floor but lists none" (b + 1) (defaultArg band.MonsterCount 0.0),
                    settings
                )

            defaultArg band.Hazards []
            |> List.iteri (fun h hazard ->
                let hp = sprintf "%s.hazards[%d]" path h

                if not (context.TerrainIds.Contains hazard.TerrainId) then
                    sink.Error(
                        "mine.bandUnknownHazard",
                        hp + ".terrainId",
                        sprintf "Mine band %d scatters missing terrain \"%s\"" (b + 1) hazard.TerrainId,
                        settings
                    )

                if hazard.Density < 0.0 || hazard.Density > 1.0 then
                    sink.Error(
                        "mine.hazardDensity",
                        hp + ".density",
                        sprintf "Mine band %d hazard %d covers %g of the floor; a share is 0 to 1" (b + 1) (h + 1) hazard.Density,
                        settings
                    ))

            let treasure = defaultArg band.Treasure []

            treasure
            |> List.iteri (fun t entry ->
                if not (context.ItemIds.Contains entry.ItemId) then
                    sink.Error(
                        "mine.bandUnknownTreasure",
                        sprintf "%s.treasure[%d].itemId" path t,
                        sprintf "Mine band %d leaves missing item \"%s\"" (b + 1) entry.ItemId,
                        settings
                    ))

            if defaultArg band.TreasureCount 0.0 > 0.0 && treasure.IsEmpty then
                sink.Warning(
                    "mine.bandNoTreasure",
                    path + ".treasureCount",
                    sprintf "Mine band %d wants %g treasures a floor but lists none" (b + 1) (defaultArg band.TreasureCount 0.0),
                    settings
                ))

    let private mine (context: Context) (sink: Sink) =
        mineConfig context sink "mine" context.Project.Mine
        let seen = HashSet<string>()
        seen.Add "mine" |> ignore

        defaultArg context.Project.Mines []
        |> List.iteri (fun i mine ->
            let path = $"mines[{i}]"

            if not (seen.Add mine.Id) then
                sink.Error(
                    "mine.duplicateId",
                    path + ".id",
                    "Mine ids must be unique; 'mine' is reserved for the original mine",
                    Some NavigationTarget.Settings
                )

            mineConfig context sink (path + ".config") mine.Config)

        let boardIds = HashSet<string>()

        defaultArg context.Project.RequestBoards []
        |> List.iteri (fun i board ->
            let path = $"requestBoards[{i}]"
            let target = sceneTarget context board.SceneId board.X board.Y

            if not (boardIds.Add board.Id) then
                sink.Error("requestBoard.duplicateId", path + ".id", "Request board ids must be unique", target)

            if not (Context.tileInScene context board.SceneId board.X board.Y) then
                sink.Error("requestBoard.location", path, "Request board must be on a tile in an existing scene", target)

            if board.Entries.IsEmpty then
                sink.Warning("requestBoard.empty", path + ".entries", "Request board has no quest templates", target)

            board.Entries
            |> List.iteri (fun j entry ->
                let ep = $"{path}.entries[{j}]"

                if not (context.QuestIds.Contains entry.QuestId) then
                    sink.Error("requestBoard.quest", ep + ".questId", "Request board references a missing quest", target)

                for id in defaultArg entry.ItemIds [] do
                    if not (context.ItemIds.Contains id) then
                        sink.Error("requestBoard.item", ep + ".itemIds", "Request board references a missing item", target)))

    /// Building types (M5): footprint sizes the engine places, scenes that exist, doors inside
    /// their footprint and interior, upgrades of types that exist and never in a circle.
    let private buildingTypes (context: Context) (sink: Sink) =
        let types = defaultArg context.Project.BuildingTypes []
        let byId = Dictionary<string, BuildingDefinition>()

        for building in types do
            if not (byId.ContainsKey building.Id) then
                byId.[building.Id] <- building

        types
        |> List.iteri (fun i building ->
            let path = sprintf "buildingTypes[%d]" i
            let label = sprintf "Building \"%s\"" building.Name
            let target = Some(NavigationTarget.Building building.Id)

            for field, value in [ "width", building.Width; "height", building.Height ] do
                if value < 1.0 || value > FarmSchema.MaxBuildingSize || value <> floor value then
                    sink.Error(
                        "building.size",
                        path + "." + field,
                        sprintf
                            "%s is %g tiles %s; a side is a whole 1 to %g"
                            label
                            value
                            (if field = "width" then "wide" else "tall")
                            FarmSchema.MaxBuildingSize,
                        target
                    )

            match building.Door with
            | Some door when
                door.X < 0.0
                || door.Y < 0.0
                || door.X >= building.Width
                || door.Y >= building.Height
                ->
                sink.Warning(
                    "building.doorOutside",
                    path + ".door",
                    sprintf "%s has its door at (%g,%g), outside its footprint; the game moves it inside" label door.X door.Y,
                    target
                )
            | _ -> ()

            match building.InteriorSceneId with
            | Some scene when scene.Length > 0 && not (context.Scenes.ContainsKey scene) ->
                sink.Error("building.unknownInterior", path + ".interiorSceneId", sprintf "%s has missing interior scene \"%s\"" label scene, target)
            | Some scene when scene.Length > 0 ->
                match building.InteriorDoor with
                | Some door when not (Context.tileInScene context scene door.X door.Y) ->
                    sink.Error(
                        "building.interiorDoorOutside",
                        path + ".interiorDoor",
                        sprintf "%s has its way out at (%g,%g), outside \"%s\"" label door.X door.Y context.Scenes.[scene].Name,
                        target
                    )
                | _ -> ()
            | _ -> ()

            building.Scenes
            |> List.iteri (fun k id ->
                if not (context.Scenes.ContainsKey id) then
                    sink.Error("building.unknownScene", sprintf "%s.scenes[%d]" path k, sprintf "%s may be built in missing scene \"%s\"" label id, target))

            building.Materials
            |> List.iteri (fun k material ->
                if not (context.ItemIds.Contains material.ItemId) then
                    sink.Error(
                        "building.unknownMaterial",
                        sprintf "%s.materials[%d].itemId" path k,
                        sprintf "%s needs missing item \"%s\"" label material.ItemId,
                        target
                    ))

            if building.Cost < 0.0 then
                sink.Error("building.cost", path + ".cost", sprintf "%s costs %g; a cost cannot be negative" label building.Cost, target)

            match building.UpgradeOf with
            | Some id when id.Length > 0 && not (byId.ContainsKey id) ->
                sink.Error("building.unknownUpgrade", path + ".upgradeOf", sprintf "%s upgrades missing building \"%s\"" label id, target)
            | Some id when id.Length > 0 ->
                // Follow the chain down: coming back to this building is a circle.
                let rec circles (seen: Set<string>) (current: string) =
                    if current = building.Id then
                        true
                    elif seen.Contains current then
                        false
                    else
                        match byId.TryGetValue current with
                        | true, next ->
                            match next.UpgradeOf with
                            | Some down when down.Length > 0 -> circles (seen.Add current) down
                            | _ -> false
                        | _ -> false

                if circles Set.empty id then
                    sink.Error(
                        "building.upgradeCycle",
                        path + ".upgradeOf",
                        sprintf "%s is an upgrade of itself through its upgrades, so none of them can be built" label,
                        target
                    )
            | _ -> ())

    /// The buildings on the start map (M5): their type and scene exist and the footprint fits
    /// inside the scene; two buildings do not stand on the same tiles.
    let private placedBuildings (context: Context) (sink: Sink) =
        let types =
            defaultArg context.Project.BuildingTypes []
            |> List.map (fun b -> b.Id, b)
            |> dict

        let footprints = ResizeArray<string * string * float * float * float * float>()

        defaultArg context.Project.Buildings []
        |> List.iteri (fun i building ->
            let path = sprintf "buildings[%d]" i
            let label = sprintf "The building \"%s\"" building.Id
            let target = Some(NavigationTarget.PlacedBuilding building.Id)

            match building.UpgradeTo with
            | Some id when id.Length > 0 && not (types.ContainsKey id) ->
                sink.Error("placedBuilding.unknownUpgrade", path + ".upgradeTo", sprintf "%s is being upgraded into missing building \"%s\"" label id, target)
            | _ -> ()

            if
                building.InteriorSceneId.Length > 0
                && not (context.Scenes.ContainsKey building.InteriorSceneId)
            then
                sink.Error(
                    "placedBuilding.unknownInterior",
                    path + ".interiorSceneId",
                    sprintf "%s opens into missing scene \"%s\"" label building.InteriorSceneId,
                    target
                )

            match types.TryGetValue building.BuildingId with
            | false, _ ->
                sink.Error(
                    "placedBuilding.unknownType",
                    path + ".buildingId",
                    sprintf "%s is of missing building type \"%s\"" label building.BuildingId,
                    target
                )
            | true, kind ->
                if not (context.Scenes.ContainsKey building.SceneId) then
                    sink.Error("placedBuilding.unknownScene", path + ".sceneId", sprintf "%s stands in missing scene \"%s\"" label building.SceneId, target)
                else
                    let width = max 1.0 (min FarmSchema.MaxBuildingSize kind.Width)
                    let height = max 1.0 (min FarmSchema.MaxBuildingSize kind.Height)
                    let scene = context.Scenes.[building.SceneId]

                    let at =
                        Some(NavigationTarget.Scene(building.SceneId, int building.X, int building.Y))

                    if
                        building.X < 0.0
                        || building.Y < 0.0
                        || building.X + width > scene.Width
                        || building.Y + height > scene.Height
                    then
                        sink.Error(
                            "placedBuilding.outOfBounds",
                            path + ".x",
                            sprintf "%s (%g×%g at %g,%g) does not fit inside \"%s\"" label width height building.X building.Y scene.Name,
                            at
                        )

                    for other, sceneId, x, y, w, h in footprints do
                        if
                            sceneId = building.SceneId
                            && building.X < x + w
                            && x < building.X + width
                            && building.Y < y + h
                            && y < building.Y + height
                        then
                            sink.Warning("placedBuilding.overlap", path + ".x", sprintf "%s stands on the tiles of \"%s\"" label other, at)

                    footprints.Add((building.Id, building.SceneId, building.X, building.Y, width, height)))

    /// The farm settings (M5): the farm scene and the layouts' scenes exist, layout ids are
    /// unique, and the pest chance is a chance.
    let private farm (context: Context) (sink: Sink) =
        match context.Project.Settings.Farm with
        | None -> ()
        | Some farm ->
            let settings = Some NavigationTarget.Settings

            if farm.SceneId.Length > 0 && not (context.Scenes.ContainsKey farm.SceneId) then
                sink.Error("farm.unknownScene", "settings.farm.sceneId", sprintf "The farm is missing scene \"%s\"" farm.SceneId, settings)

            if farm.PestChance < 0.0 || farm.PestChance > 1.0 then
                sink.Error("farm.pestChance", "settings.farm.pestChance", sprintf "The pest chance is %g; a chance is 0 to 1" farm.PestChance, settings)

            let seen = HashSet<string>()

            farm.Layouts
            |> List.iteri (fun i layout ->
                let path = sprintf "settings.farm.layouts[%d]" i

                if not (seen.Add layout.Id) then
                    sink.Error("farm.duplicateLayout", path + ".id", sprintf "Duplicate farm layout id \"%s\"" layout.Id, settings)

                if not (context.Scenes.ContainsKey layout.SceneId) then
                    sink.Error(
                        "farm.layoutUnknownScene",
                        path + ".sceneId",
                        sprintf "Farm layout \"%s\" is missing scene \"%s\"" layout.Name layout.SceneId,
                        settings
                    ))

            if farm.Layouts.Length = 1 then
                sink.Info(
                    "farm.singleLayout",
                    "settings.farm.layouts",
                    "There is one farm layout; a new game asks for one only when there are two or more",
                    settings
                )

            if not farm.Layouts.IsEmpty && farm.SceneId.Length = 0 then
                sink.Warning("farm.layoutsWithoutScene", "settings.farm.sceneId", "There are farm layouts but no farm scene for them to replace", settings)

    /// Combat (M7): the faint spot exists, health is positive, and monsters only come with combat on.
    let private combat (context: Context) (sink: Sink) =
        let project = context.Project
        let settings = Some NavigationTarget.Settings

        match project.Settings.Combat with
        | Some combat ->
            if combat.MaxHealth < 1.0 then
                sink.Error("combat.maxHealth", "settings.combat.maxHealth", sprintf "The player's health is %g; it needs at least 1" combat.MaxHealth, settings)

            if combat.FaintMoneyPenalty < 0.0 then
                sink.Error(
                    "combat.faintPenalty",
                    "settings.combat.faintMoneyPenalty",
                    sprintf "Fainting costs %g; a penalty cannot be negative" combat.FaintMoneyPenalty,
                    settings
                )

            if combat.HurtTicks < 0.0 then
                sink.Error(
                    "combat.hurtTicks",
                    "settings.combat.hurtTicks",
                    sprintf "The time after a hit is %g ticks; it cannot be negative" combat.HurtTicks,
                    settings
                )

            match combat.FaintSceneId with
            | Some scene when scene.Length > 0 && not (context.Scenes.ContainsKey scene) ->
                sink.Error(
                    "combat.unknownFaintScene",
                    "settings.combat.faintSceneId",
                    sprintf "The player wakes after fainting in missing scene \"%s\"" scene,
                    settings
                )
            | Some scene when scene.Length > 0 ->
                let x = defaultArg combat.FaintX 0.0
                let y = defaultArg combat.FaintY 0.0

                if not (Context.tileInScene context scene x y) then
                    sink.Error(
                        "combat.faintOutOfBounds",
                        "settings.combat.faintX",
                        sprintf "The player wakes after fainting at (%g,%g), outside \"%s\"" x y context.Scenes.[scene].Name,
                        sceneTarget context scene 0.0 0.0
                    )
            | _ -> ()
        | None -> ()

        let combatOn = project.Settings.Combat |> Option.exists (fun c -> c.Enabled)

        let spawned =
            project.Scenes |> List.exists (fun s -> not (defaultArg s.Monsters []).IsEmpty)
            || project.Mine.Bands
               |> List.exists (fun b -> not (defaultArg b.Monsters []).IsEmpty)

        if spawned && not combatOn then
            sink.Info("combat.off", "settings.combat", "Scenes or the mine spawn monsters, but combat is off, so none appear", settings)

    /// The monsters a scene has each morning (M7): monsters that exist, in an area inside the scene.
    let private sceneMonsters (context: Context) (sink: Sink) =
        context.Project.Scenes
        |> List.iteri (fun s scene ->
            defaultArg scene.Monsters []
            |> List.iteri (fun k spawn ->
                let path = sprintf "scenes[%d].monsters[%d]" s k

                let target =
                    Some(NavigationTarget.Scene(scene.Id, int (defaultArg spawn.X 0.0), int (defaultArg spawn.Y 0.0)))

                if not (context.MonsterIds.Contains spawn.MonsterId) then
                    sink.Error(
                        "scene.unknownMonster",
                        path + ".monsterId",
                        sprintf "Scene \"%s\" spawns missing monster \"%s\"" scene.Name spawn.MonsterId,
                        target
                    )

                if spawn.Count < 1.0 then
                    sink.Warning(
                        "scene.monsterCount",
                        path + ".count",
                        sprintf "Scene \"%s\" spawns %g of \"%s\"" scene.Name spawn.Count spawn.MonsterId,
                        target
                    )

                let outside (value: float option) (size: float) =
                    value |> Option.exists (fun v -> v < 0.0 || v >= size)

                if
                    outside spawn.X scene.Width
                    || outside spawn.X2 scene.Width
                    || outside spawn.Y scene.Height
                    || outside spawn.Y2 scene.Height
                then
                    sink.Error(
                        "scene.monsterAreaOutOfBounds",
                        path + ".x",
                        sprintf "Scene \"%s\" spawns \"%s\" in an area outside the scene" scene.Name spawn.MonsterId,
                        target
                    )))

    let private calendar (context: Context) (sink: Sink) =
        let project = context.Project
        let calendar = project.Settings.Calendar
        let settings = Some NavigationTarget.Settings
        let seen = HashSet<string>()

        calendar.Seasons
        |> Seq.iteri (fun i season ->
            if not (seen.Add season.Id) then
                sink.Error("calendar.duplicateSeason", sprintf "settings.calendar.seasons[%d].id" i, sprintf "Duplicate season id \"%s\"" season.Id, settings))

        let weekdayIds = HashSet<string>()

        calendar.Weekdays
        |> Option.defaultValue []
        |> List.iteri (fun i day ->
            if not (weekdayIds.Add day.Id) then
                sink.Error("calendar.duplicateWeekday", sprintf "settings.calendar.weekdays[%d].id" i, sprintf "Duplicate weekday id %s" day.Id, settings))

        let festivalIds = HashSet<string>()

        calendar.Festivals
        |> Seq.iteri (fun i festival ->
            let path = sprintf "settings.calendar.festivals[%d]" i

            if not (festivalIds.Add festival.Id) then
                sink.Error("calendar.duplicateFestival", path + ".id", sprintf "Duplicate festival id \"%s\"" festival.Id, settings)

            match calendar.Seasons |> Seq.tryFind (fun s -> s.Id = festival.SeasonId) with
            | None ->
                sink.Error(
                    "calendar.festivalSeasonUnknown",
                    path + ".seasonId",
                    sprintf "Festival \"%s\" is in missing season \"%s\"" festival.Name festival.SeasonId,
                    settings
                )
            | Some season ->
                if festival.Day < 1.0 || festival.Day > season.Days then
                    sink.Error(
                        "calendar.festivalDayOutOfRange",
                        path + ".day",
                        sprintf "Festival \"%s\" is on day %g but %s has %g days" festival.Name festival.Day season.Name season.Days,
                        settings
                    ))

        if
            context.SeasonIds.Count > 0
            && not (context.SeasonIds.Contains project.CurrentSeason)
        then
            sink.Warning(
                "project.currentSeasonUnknown",
                "currentSeason",
                sprintf "The starting season \"%s\" is not in the calendar" project.CurrentSeason,
                settings
            )
        else
            // The clock keeps its own day of season (#23): say which day a start that does not
            // line up with the calendar becomes.
            match calendar.Seasons |> List.tryFind (fun s -> s.Id = project.CurrentSeason) with
            | Some season when season.Days > 0.0 ->
                let natural, naturalDay = SettingsSchema.naturalDate calendar project.CurrentDay

                match project.CurrentDayOfSeason with
                | Some day when day > season.Days ->
                    sink.Warning(
                        "project.currentDayOfSeasonOutOfRange",
                        "currentDayOfSeason",
                        sprintf "The game starts on day %g of %s, which has %g days; it starts on day %g" day season.Name season.Days season.Days,
                        settings
                    )
                | None when natural.Id <> season.Id ->
                    let day = SettingsSchema.clockDayOfSeason calendar season.Id project.CurrentDay None

                    sink.Warning(
                        "project.currentDayOutsideSeason",
                        "currentDay",
                        sprintf
                            "Day %g of the calendar is day %g of %s, not in the starting season %s; the game starts on day %g of %s"
                            project.CurrentDay
                            naturalDay
                            natural.Name
                            season.Name
                            day
                            season.Name,
                        settings
                    )
                | _ -> ()
            | _ -> ()

        let weatherSeen = HashSet<string>()

        project.Weather.Types
        |> Seq.iteri (fun i weather ->
            if not (weatherSeen.Add weather.Id) then
                sink.Error("weather.duplicateType", sprintf "weather.types[%d].id" i, sprintf "Duplicate weather id \"%s\"" weather.Id, settings))

        for season, entries in project.Weather.Table do
            if not (context.SeasonIds.Contains season) then
                sink.Warning(
                    "weather.tableUnknownSeason",
                    ProblemPath.memberPath "weather.table" season,
                    sprintf "The weather table has a row for unknown season \"%s\"" season,
                    settings
                )

            entries
            |> Seq.iteri (fun k entry ->
                if not (context.WeatherIds.Contains entry.WeatherId) then
                    sink.Error(
                        "weather.tableUnknownType",
                        sprintf "%s[%d].weatherId" (ProblemPath.memberPath "weather.table" season) k,
                        sprintf "The %s weather table rolls missing weather \"%s\"" season entry.WeatherId,
                        settings
                    ))
        // A season's sky look (M1) outlives a season removed outside the editor; it never shows.
        match project.Settings.Atmosphere with
        | Some atmosphere ->
            for season, _ in atmosphere.Seasons do
                if not (context.SeasonIds.Contains season) then
                    sink.Warning(
                        "atmosphere.unknownSeason",
                        ProblemPath.memberPath "settings.atmosphere.seasons" season,
                        sprintf "The sky has a look for unknown season \"%s\"" season,
                        settings
                    )
        | None -> ()

    let run (context: Context) (sink: Sink) =
        player context sink
        grids context sink
        transitions context sink
        movement context sink
        npcs context sink
        dialogues context sink
        placed context sink
        mine context sink
        calendar context sink
        buildingTypes context sink
        placedBuildings context sink
        farm context sink
        combat context sink
        sceneMonsters context sink
