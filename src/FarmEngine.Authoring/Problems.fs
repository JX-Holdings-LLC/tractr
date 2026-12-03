namespace FarmEngine.Authoring

open System
open FarmEngine.Schemas

/// The Problems pipeline (ProblemsPanel.tsx): the schema checks (`SchemaChecks`) and the content
/// lints (`ContentLints`) mapped to `Problem`s with JSON paths and navigation targets, plus the editor-level checks in
/// `ChecksWorld` and `ChecksContent`.
[<CompilationRepresentation(CompilationRepresentationFlags.ModuleSuffix)>]
module Problems =
    let private isIndex (segment: string) =
        segment.Length > 0 && segment |> Seq.forall Char.IsDigit

    /// zod's dotted issue path (`scenes.0.tiles.1.2.background`) as a JSON path (`scenes[0].tiles[1][2].background`).
    let jsonPath (zodPath: string) : string =
        let builder = System.Text.StringBuilder()

        for segment in zodPath.Split('.') do
            if isIndex segment then
                builder.Append('[').Append(segment).Append(']') |> ignore
            elif builder.Length = 0 then
                builder.Append segment |> ignore
            else
                builder.Append('.').Append(segment) |> ignore

        builder.ToString()

    let private idAt (list: 'T list) (idOf: 'T -> string) (index: int) : string option =
        List.tryItem index list |> Option.map idOf

    let private tryIndex (segments: string list) (position: int) : int option =
        match List.tryItem position segments with
        | Some s when isIndex s -> Some(int s)
        | _ -> None

    /// Where a schema error points, from its path segments.
    let private schemaTarget (project: GameProject) (segments: string list) : NavigationTarget option =
        let item (list: 'T list) (idOf: 'T -> string) (make: string -> NavigationTarget) =
            tryIndex segments 1 |> Option.bind (idAt list idOf) |> Option.map make

        match segments with
        | "scenes" :: _ ->
            match tryIndex segments 1 with
            | Some s when s < project.Scenes.Length ->
                let scene = project.Scenes.[s]

                match List.tryItem 2 segments, tryIndex segments 3, tryIndex segments 4 with
                | Some "tiles", Some y, Some x -> Some(NavigationTarget.Scene(scene.Id, x, y))
                | Some "transitions", Some t, _ when t < scene.Transitions.Length ->
                    Some(NavigationTarget.Scene(scene.Id, int scene.Transitions.[t].FromX, int scene.Transitions.[t].FromY))
                | _ -> Some(NavigationTarget.Scene(scene.Id, 0, 0))
            | _ -> None
        | "npcs" :: _ -> item project.Npcs (fun n -> n.Id) NavigationTarget.Npc
        | "items" :: _ -> item project.Items (fun i -> i.Id) NavigationTarget.Item
        | "quests" :: _ -> item project.Quests (fun q -> q.Id) NavigationTarget.Quest
        | "events" :: _ -> item project.Events (fun e -> e.Id) NavigationTarget.Event
        | "shops" :: _ -> item project.Shops (fun s -> s.Id) NavigationTarget.Shop
        | "recipes" :: _ -> item project.Recipes (fun r -> r.Id) NavigationTarget.Recipe
        | "nodeTypes" :: _ -> item project.NodeTypes (fun n -> n.Id) NavigationTarget.NodeType
        | "machineTypes" :: _ -> item project.MachineTypes (fun m -> m.Id) NavigationTarget.MachineType
        | "animalSpecies" :: _ -> item project.AnimalSpecies (fun s -> s.Id) NavigationTarget.AnimalSpecies
        | "animals" :: _ -> item project.Animals (fun a -> a.SpeciesId) NavigationTarget.AnimalSpecies
        | "fishTables" :: _ -> item project.FishTables (fun f -> f.Id) NavigationTarget.FishTable
        | "actions" :: _ -> item project.Actions (fun a -> a.Id) NavigationTarget.Action
        | "minigames" :: _ -> item project.Minigames (fun m -> m.Id) NavigationTarget.Minigame
        | "contentPacks" :: _ -> item project.ContentPacks (fun p -> p.Pack.Manifest.Id) NavigationTarget.Pack
        | "customAssets" :: _ -> item project.CustomAssets (fun a -> a.Id) NavigationTarget.Asset
        | "buildingTypes" :: _ -> item (defaultArg project.BuildingTypes []) (fun b -> b.Id) NavigationTarget.Building
        | "buildings" :: _ -> item (defaultArg project.Buildings []) (fun b -> b.Id) NavigationTarget.PlacedBuilding
        | "monsters" :: _ -> item (defaultArg project.Monsters []) (fun m -> m.Id) NavigationTarget.Monster
        | "collections" :: _ -> item (defaultArg project.Collections []) (fun c -> c.Id) NavigationTarget.Collection
        | "bundles" :: _ -> item (defaultArg project.Bundles []) (fun b -> b.Id) NavigationTarget.Bundle
        | "achievements" :: _ -> item (defaultArg project.Achievements []) (fun a -> a.Id) NavigationTarget.Achievement
        | "mail" :: _ -> item (defaultArg project.Mail []) (fun m -> m.Id) NavigationTarget.Mail
        | "customCrops" :: _ ->
            match project.CustomCrops with
            | None -> None
            | Some crops -> item crops (fun c -> c.Id) NavigationTarget.Crop
        | "player" :: _ ->
            if project.Scenes |> List.exists (fun s -> s.Id = project.Player.SceneId) then
                Some(NavigationTarget.Scene(project.Player.SceneId, int project.Player.X, int project.Player.Y))
            else
                None
        | "settings" :: _
        | "mine" :: _
        | "weather" :: _
        | "startSceneId" :: _
        | "currentYear" :: _
        | "mode" :: _
        | "selectedTileType" :: _
        | "schemaVersion" :: _
        | "id" :: _
        | "rngState" :: _
        | "mineDeepestFloor" :: _ -> Some NavigationTarget.Settings
        | _ -> None

    /// The JSON path of a schema issue. zod joins record keys into the dotted path as they are,
    /// so a weather-table season id that is a number or has dots would read as indices or
    /// members: the project's own keys say where the key ends.
    let private schemaJsonPath (project: GameProject) (zodPath: string) : string =
        let table = "weather.table."

        let key =
            if zodPath.StartsWith(table, StringComparison.Ordinal) then
                project.Weather.Table
                |> List.map fst
                |> List.filter (fun key ->
                    zodPath = table + key
                    || zodPath.StartsWith(table + key + ".", StringComparison.Ordinal))
                |> List.sortByDescending (fun key -> key.Length)
                |> List.tryHead
            else
                None

        match key with
        | Some key ->
            let rest = zodPath.Substring(min zodPath.Length (table.Length + key.Length + 1))
            let parent = ProblemPath.memberPath "weather.table" key

            if rest.Length = 0 then
                parent
            else
                let tail = jsonPath rest

                if tail.StartsWith "[" then
                    parent + tail
                else
                    parent + "." + tail
        | None -> jsonPath zodPath

    /// Lints the editor checks already report with their own codes: scene grids and duplicate
    /// scene ids (`ChecksWorld`: `scene.gridRows`, `scene.gridWidth`, `duplicate.scene`), a
    /// missing start scene and an empty door target (`ContentLints`) and an empty player scene
    /// (`player.sceneMissing`).
    let private reportedElsewhere (issue: SchemaIssue) =
        let segments = issue.Path.Split('.')

        match List.ofArray segments with
        | [ "startSceneId" ]
        | [ "player"; "sceneId" ]
        | [ "scenes"; _; "transitions"; _; "toSceneId" ] -> true
        | [ "scenes"; _; "id" ] -> issue.Message.StartsWith("Duplicate scene id", StringComparison.Ordinal)
        | [ "scenes"; _; "tiles" ]
        | [ "scenes"; _; "tiles"; _ ] -> issue.Message.StartsWith("Expected ", StringComparison.Ordinal)
        | _ -> false

    /// `SchemaChecks.projectChecks`: zod refinement failures (errors), then the structural lints
    /// zod cannot express (empty ids, inverted regions and day or year ranges, empty flag
    /// names; warnings, `lint.*` codes) that no editor check reports already.
    let private fromSchema (project: GameProject) (sink: Sink) =
        let issues, lints = SchemaChecks.projectChecks project

        for issue in issues do
            let segments = issue.Path.Split('.') |> List.ofArray
            sink.Error("schema." + (List.head segments), schemaJsonPath project issue.Path, issue.Message, schemaTarget project segments)

        for lint in lints do
            if not (reportedElsewhere lint) then
                let segments = lint.Path.Split('.') |> List.ofArray
                sink.Warning("lint." + (List.head segments), schemaJsonPath project lint.Path, lint.Message, schemaTarget project segments)

    let private indexOf (list: 'T list) (idOf: 'T -> string) (id: string option) : int option =
        match id with
        | None -> None
        | Some id -> List.tryFindIndex (fun x -> idOf x = id) list

    /// `ContentLints.validateProjectContent`: the web `validateProjectContent` lints, whose
    /// `subject` is an id. The path is the list entry the subject names.
    let private fromContent (project: GameProject) (sink: Sink) =
        for problem in ContentLints.validateProjectContent project do
            let severity = problem.Severity
            let subject = problem.Subject

            let entry (name: string) (list: 'T list) (idOf: 'T -> string) (make: string -> NavigationTarget) =
                match indexOf list idOf subject with
                | Some i -> sprintf "%s[%d]" name i, Some(make (idOf list.[i]))
                | None -> name, None

            let sceneEntry (suffix: string) =
                match indexOf project.Scenes (fun s -> s.Id) subject with
                | Some i -> sprintf "scenes[%d]%s" i suffix, Some(NavigationTarget.Scene(project.Scenes.[i].Id, 0, 0))
                | None -> "scenes", None

            let path, target =
                match problem.Category with
                | "scenes" ->
                    if problem.Message.StartsWith("Start scene", StringComparison.Ordinal) then
                        "startSceneId", Some NavigationTarget.Settings
                    else
                        sceneEntry ""
                | "transitions" -> sceneEntry ".transitions"
                | "crops" -> sceneEntry ".tiles"
                | "nodes" ->
                    match indexOf project.NodeTypes (fun n -> n.Id) subject with
                    | Some i -> sprintf "nodeTypes[%d].drops" i, Some(NavigationTarget.NodeType project.NodeTypes.[i].Id)
                    | None -> sceneEntry ".tiles"
                | "dialogue" ->
                    entry "npcs" project.Npcs (fun n -> n.Id) NavigationTarget.Npc
                    |> fun (p, t) -> p + ".dialogue", t
                | "npcs" -> entry "npcs" project.Npcs (fun n -> n.Id) NavigationTarget.Npc
                | "quests" -> entry "quests" project.Quests (fun q -> q.Id) NavigationTarget.Quest
                | "events" -> entry "events" project.Events (fun e -> e.Id) NavigationTarget.Event
                | "shops" -> entry "shops" project.Shops (fun s -> s.Id) NavigationTarget.Shop
                | "items" -> entry "items" project.Items (fun i -> i.Id) NavigationTarget.Item
                | "packs" -> entry "contentPacks" project.ContentPacks (fun p -> p.Pack.Manifest.Id) NavigationTarget.Pack
                | other -> other, None

            sink.Add(severity, "content." + problem.Category, path, problem.Message, target)

    // Inspect authored text, not tile grids or embedded assets. Each warning points at the
    // original record, so a creator can fix unsupported text before exporting a game.
    let private fontCoverage (project: GameProject) (sink: Sink) =
        // The skin's fonts draw the game's text when it has them (#236); else the built-in Inter.
        let skinFonts = ChecksSkin.fontRanges project

        let missing (text: string) =
            match skinFonts with
            | [] -> FontCoverage.firstMissing text |> Option.map (fun rune -> rune, "The game font")
            | fonts ->
                fonts
                |> List.tryPick (fun (name, ranges) ->
                    FontFile.firstMissing ranges text
                    |> Option.map (fun rune -> rune, sprintf "The font '%s'" name))

        let shownKeys =
            set
                [
                    "name"
                    "text"
                    "title"
                    "description"
                    "label"
                    "message"
                    "failMessage"
                    "prompt"
                    "subject"
                    "body"
                ]

        let rec walk path segments shown value =
            match value with
            | JString text when shown ->
                match missing text with
                | Some(rune, font) ->
                    sink.Add(
                        Severity.Warning,
                        "text.fontCoverage",
                        path,
                        sprintf
                            "%s cannot draw U+%04X (%s); it will appear as a box. Use characters covered by the game font."
                            font
                            rune.Value
                            (rune.ToString()),
                        schemaTarget project segments
                    )
                | None -> ()
            | JArray values ->
                values
                |> List.iteri (fun index value -> walk (sprintf "%s[%d]" path index) (segments @ [ string index ]) shown value)
            | JObject fields ->
                fields
                |> List.iter (fun (key, value) ->
                    walk
                        (path + "." + key)
                        (segments @ [ key ])
                        (shownKeys.Contains key
                         || key = "words"
                         || (shown && List.contains "words" segments))
                        value)
            | _ -> ()

        let section name encode values =
            values
            |> List.iteri (fun index value -> walk (sprintf "%s[%d]" name index) [ name; string index ] false (encode value))

        walk "name" [ "name" ] true (JString project.Name)

        project.Scenes
        |> List.iteri (fun index scene -> walk (sprintf "scenes[%d].name" index) [ "scenes"; string index; "name" ] true (JString scene.Name))

        section "npcs" SchemaJson.encodeNpc project.Npcs
        section "dialogues" SchemaJson.encodeDialogue project.Dialogues
        section "items" SchemaJson.encodeItem project.Items
        section "quests" SchemaJson.encodeQuest project.Quests
        section "shops" SchemaJson.encodeShopDefinition project.Shops
        section "recipes" SchemaJson.encodeRecipeDefinition project.Recipes
        section "nodeTypes" SchemaJson.encodeNodeTypeDefinition project.NodeTypes
        section "machineTypes" SchemaJson.encodeMachineTypeDefinition project.MachineTypes
        section "animalSpecies" SchemaJson.encodeAnimalSpeciesDefinition project.AnimalSpecies
        section "minigames" SchemaJson.encodeMinigameDef project.Minigames
        section "gamePanels" SchemaJson.encodeGamePanel (defaultArg project.GamePanels [])
        section "events" SchemaJson.encodeGameEvent project.Events
        section "actions" SchemaJson.encodeActionDef project.Actions
        section "cutscenes" SchemaJson.encodeCutscene (defaultArg project.Cutscenes [])
        section "mail" SchemaJson.encodeMailDefinition (defaultArg project.Mail [])
        section "achievements" SchemaJson.encodeAchievementDefinition (defaultArg project.Achievements [])
        section "collections" SchemaJson.encodeCollectionDefinition (defaultArg project.Collections [])
        section "bundles" SchemaJson.encodeBundleDefinition (defaultArg project.Bundles [])
        section "buildingTypes" SchemaJson.encodeBuildingDefinition (defaultArg project.BuildingTypes [])
        section "monsters" SchemaJson.encodeMonsterDefinition (defaultArg project.Monsters [])
        section "customCrops" SchemaJson.encodeCustomCropDefinition (defaultArg project.CustomCrops [])
        section "mines" SchemaJson.encodeMineDefinition (defaultArg project.Mines [])
        section "requestBoards" SchemaJson.encodeRequestBoard (defaultArg project.RequestBoards [])
        walk "settings" [ "settings" ] false (SchemaJson.encodeProjectSettings project.Settings)

    /// Everything the Problems panel shows for a project, in a stable order: schema errors,
    /// content lints, then the editor checks.
    let collect (project: GameProject) : Problem list =
        let sink = Sink()
        fromSchema project sink
        fromContent project sink
        let context = Context.create project
        ChecksWorld.run context sink
        ChecksContent.run context sink
        ChecksVocabulary.run context sink
        ChecksExport.run project sink
        ChecksUpkeep.run project sink
        ChecksGraph.run project sink
        ChecksStory.run project sink
        ChecksSkin.run project sink
        ChecksInterface.run project sink
        fontCoverage project sink
        Translations.check project (fun severity code path message -> sink.Add(severity, code, path, message, Some NavigationTarget.Settings))
        sink.ToList()

    let errors (problems: Problem list) =
        problems |> List.filter (fun p -> p.Severity = Severity.Error)

    let warnings (problems: Problem list) =
        problems |> List.filter (fun p -> p.Severity = Severity.Warning)

    /// Export is refused while any error remains (warnings and infos are advice).
    let blocksExport (problems: Problem list) =
        problems |> List.exists (fun p -> p.Severity = Severity.Error)
