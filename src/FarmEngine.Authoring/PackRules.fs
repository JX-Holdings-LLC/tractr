namespace FarmEngine.Authoring

open System
open FarmEngine.Schemas

/// Authoring rules from engine-core/packs.ts and engine-schemas/packs.ts.
module PackRules =
    [<Literal>]
    let EngineVersion = "0.5.0"

    let namespacedId (packId: string) (id: string) =
        if id.Contains ':' then id else packId + ":" + id

    /// Every plugin mutation type (Rust `farm_plugins::MUTATION_TYPES`).
    let MutationTypes =
        [
            "giveItem"
            "takeItem"
            "giveMoney"
            "takeMoney"
            "setFlag"
            "message"
            "setWeather"
            "modifyFriendship"
            "grantXp"
            "modifyEnergy"
            "startQuest"
            "warpPlayer"
            "startDialogue"
            "playSound"
            "performAction"
            "startMinigame"
            // The M3–M7 outcomes (M9).
            "moveNpc"
            "startCutscene"
            "setVariable"
            "addVariable"
            "addShopStock"
            "removeShopStock"
            "placeNode"
            "removeNode"
            "placeMachine"
            "removeMachine"
            "setRelationship"
            "sendMail"
            "setInventorySize"
            "addInventorySize"
            "addMaxEnergy"
            "addMaxHealth"
            "applyBuff"
            "modifyHealth"
            // Entities and timers (#238).
            "spawnEntity"
            "updateEntity"
            "removeEntity"
            "startTimer"
            "cancelTimer"
        ]

    /// What a pack's plugins may answer when its manifest declares no `permissions.mutations`
    /// (Rust `farm_plugins::DEFAULT_MUTATION_CAPABILITIES`).
    let DefaultMutations = [ "message"; "playSound"; "setFlag"; "giveItem"; "takeItem" ]

    /// Whether a `permissions.mutations` entry names a capability: `*`, a mutation type, or a
    /// type with `:own` or `:any` (Rust `farm_plugins::MutationGrants`).
    let isMutationCapability (entry: string) =
        let entry = entry.Trim()

        let name, scope =
            match entry.IndexOf ':' with
            | -1 -> entry, "own"
            | at -> entry.Substring(0, at), entry.Substring(at + 1)

        entry = "*"
        || (List.contains name MutationTypes && (scope = "own" || scope = "any"))

    /// What a pack's plugins may do, in one line for the install review.
    let describeMutations (permissions: PackPermissions) : string =
        match permissions.Mutations with
        | None -> "default: messages, sounds, and the pack's own flags and items (answers to onEffect and onCommand are ignored)"
        | Some [] -> "none: the plugins can only watch"
        | Some entries when entries |> List.exists (fun entry -> entry.Trim() = "*") -> "everything, including your game's and other packs' content"
        | Some entries ->
            let broad = entries |> List.exists (fun entry -> entry.Trim().EndsWith ":any")

            String.Join(", ", entries)
            + (if broad then
                   " (\":any\" reaches your game's and other packs' content)"
               else
                   " (the pack's own content only)")

    let private isDigit (c: char) = c >= '0' && c <= '9'

    /// `^([0-9]+)\.([0-9]+)\.([0-9]+)` on the trimmed text: the three numbers, or `None`.
    let private parseVersion (value: string) : (float * float * float) option =
        let text = JsNumber.trim value
        let mutable i = 0

        let digits () =
            let start = i

            while i < text.Length && isDigit text.[i] do
                i <- i + 1

            if i > start then
                Some(JsNumber.parse (text.Substring(start, i - start)))
            else
                None

        let dot () =
            if i < text.Length && text.[i] = '.' then
                i <- i + 1
                true
            else
                false

        match digits () with
        | Some a when dot () ->
            match digits () with
            | Some b when dot () ->
                match digits () with
                | Some c -> Some(a, b, c)
                | None -> None
            | _ -> None
        | _ -> None

    /// A small range language (`*`, exact, `^x.y.z`, `>=x.y.z`), with a major-only caret check
    /// for 0.x versions and prerelease suffixes ignored, as the engine checks packs.
    let isEngineCompatible (range: string option) (version: string) =
        let range =
            match range with
            | None -> "*"
            | Some s -> JsNumber.trim s

        if range = "" || range = "*" then
            true
        else
            match parseVersion version with
            | None -> true
            | Some(a, b, c) ->
                let atLeast (x, y, z) =
                    if a <> x then a > x
                    elif b <> y then b > y
                    else c >= z

                if range.StartsWith(">=", StringComparison.Ordinal) then
                    parseVersion (range.Substring 2) |> Option.exists atLeast
                elif range.StartsWith("^", StringComparison.Ordinal) then
                    parseVersion (range.Substring 1)
                    |> Option.exists (fun (x, y, z) -> a = x && (if b <> y then b > y else c >= z))
                else
                    parseVersion range |> Option.exists (fun v -> v = (a, b, c))

    /// TS `PackManifestSchema.id`: `^[a-z0-9][a-z0-9-]*$`.
    let isValidPackId (id: string) : bool =
        let lowerOrDigit (c: char) = (c >= 'a' && c <= 'z') || isDigit c

        id.Length > 0
        && lowerOrDigit id.[0]
        && id |> Seq.forall (fun c -> lowerOrDigit c || c = '-')

    /// Whether `name` can name a pack minigame kind: like a pack id, at most 64 characters (Rust
    /// `farm_plugins::is_valid_minigame_name`).
    let isValidMinigameName (name: string) = name.Length <= 64 && isValidPackId name

    /// A `minigames` entry of pack `packId` as a local name: `packId:name` and `name` both mean
    /// `name`; `None` when it is not a valid name (or names another pack).
    let minigameLocalName (packId: string) (entry: string) : string option =
        let name =
            if entry.StartsWith(packId + ":", StringComparison.Ordinal) then
                entry.Substring(packId.Length + 1)
            else
                entry

        if isValidMinigameName name then Some name else None

    /// The full minigame kinds (`packId:name`) `plugin` of `pack` may define: the names in its own
    /// `minigames` that the manifest's `permissions.minigames` also lists, in the plugin's order,
    /// without duplicates (Rust `farm_plugins::granted_minigame_kinds`).
    let grantedMinigameKinds (pack: ContentPack) (plugin: PackPlugin) : string list =
        let packId = pack.Manifest.Id

        let permitted =
            pack.Manifest.Permissions.Minigames
            |> Option.defaultValue []
            |> List.choose (minigameLocalName packId)

        plugin.Minigames
        |> Option.defaultValue []
        |> List.choose (minigameLocalName packId)
        |> List.filter (fun name -> List.contains name permitted)
        |> List.map (fun name -> packId + ":" + name)
        |> List.distinct

    /// The minigame kinds a pack's manifest allows, in one line for the install review (`None`
    /// when it allows none).
    let describeMinigames (manifest: PackManifest) : string option =
        match
            manifest.Permissions.Minigames
            |> Option.defaultValue []
            |> List.choose (minigameLocalName manifest.Id)
        with
        | [] -> None
        | names ->
            let kinds =
                names |> List.distinct |> List.map (fun name -> manifest.Id + ":" + name)

            Some(
                String.Join(", ", kinds)
                + " (the pack's plugins run and draw these minigames, and read the player's keys while one is open)"
            )

    /// The pack key that carries art: `assets`, a list of custom assets (as in a project's
    /// `customAssets`) with their images as `data:image/…` URLs, next to `manifest`, `content`
    /// and `plugins`. It lives in `ContentPack.Extra`.
    [<Literal>]
    let AssetsKey = "assets"

    /// The art a pack carries (`AssetsKey`), in pack order: every entry decoded as a custom
    /// asset with an id and a base64 `data:image/` URL. Errors name the entry (`assets.0.dataUrl`).
    let packAssets (pack: ContentPack) : Result<CustomAsset list, string list> =
        match pack.Extra |> List.tryFind (fun (key, _) -> key = AssetsKey) with
        | None -> Ok []
        | Some(_, value) ->
            match Decode.run (fun path json -> (Decode.list SchemaJson.decodeCustomAsset) (AssetsKey :: path) json) value with
            | Error message -> Error [ message ]
            | Ok assets ->
                let errors =
                    assets
                    |> List.mapi (fun i (asset: CustomAsset) ->
                        if String.IsNullOrWhiteSpace asset.Id then
                            Some(sprintf "%s.%d.id: Required" AssetsKey i)
                        elif
                            not (asset.DataUrl.StartsWith("data:image/", StringComparison.OrdinalIgnoreCase))
                            || not (asset.DataUrl.Contains ";base64,")
                        then
                            Some(sprintf "%s.%d.dataUrl: Expected a base64 data:image/ URL" AssetsKey i)
                        else
                            None)
                    |> List.choose id

                if errors.IsEmpty then Ok assets else Error errors

    /// `pack` without its art (what a project keeps once the art has been merged into its own).
    let withoutAssets (pack: ContentPack) : ContentPack =
        { pack with
            Extra = pack.Extra |> List.filter (fun (key, _) -> key <> AssetsKey)
        }

    /// Validate raw pack JSON (zod `safeParse` of `ContentPackSchema`). Never throws; errors are
    /// actionable paths. The manifest's required keys and id rule are checked first, then the
    /// first value of the wrong kind is reported, then the pack's art (`packAssets`).
    let validateContentPack (raw: Json) : Result<ContentPack, string list> =
        match raw with
        | JObject _ ->
            let errors =
                match Json.get "manifest" raw with
                | JObject _ as manifest ->
                    [
                        for key in [ "id"; "name"; "version" ] do
                            match Json.get key manifest with
                            | JString _ -> ()
                            | _ -> yield "manifest." + key + ": Required"
                        match Json.get "id" manifest with
                        | JString id when not (isValidPackId id) -> yield "manifest.id: pack ids must be lowercase letters, digits and dashes"
                        | _ -> ()
                    ]
                | _ -> [ "manifest: Required" ]

            if not (List.isEmpty errors) then
                Error errors
            else
                match Decode.run SchemaJson.decodeContentPack raw with
                | Ok pack -> packAssets pack |> Result.map (fun _ -> pack)
                | Error message -> Error [ message ]
        | _ -> Error [ "Pack data is not an object — expected { manifest, content }" ]

    let private collections =
        [
            "crops"
            "items"
            "recipes"
            "machineTypes"
            "nodeTypes"
            "animalSpecies"
            "fishTables"
            "weatherTypes"
            "npcs"
            "dialogues"
            "scenes"
            "events"
            "quests"
            "shops"
            "actions"
            "minigames"
            "cutscenes"
            "heartEvents"
            "buildingTypes"
            "collections"
            "bundles"
            "achievements"
            "mail"
            "monsters"
            "skills"
        ]

    let private referenceKeys =
        Set.ofList
            [
                "icon"
                "itemId"
                "cropType"
                "machineTypeId"
                "feedItemId"
                "productItemId"
                "npcId"
                "dialogueId"
                "nextDialogueId"
                "openShopId"
                "offerQuestId"
                "questId"
                "targetMonsterId"
                "targetBundleId"
                "targetMineId"
                "mineId"
                "targetNPCId"
                "targetCropType"
                "shopId"
                "giver"
                "typeId"
                "speciesId"
                "recipeId"
                "nodeTypeId"
                "weatherId"
                "targetItemId"
                "speciesItemId"
                "tableId"
                "requiredItemId"
                "giftItemId"
                "actionId"
                "minigameId"
                "useActionId"
                "cutsceneId"
                // M5–M7 content (M9).
                "buildingId"
                "upgradeOf"
                "collectionId"
                "bundleId"
                "achievementId"
                "mailId"
                "monsterId"
                "skill"
                "fromItemId"
                "toItemId"
            ]

    /// Keys holding lists of references (Rust `REFERENCE_LIST_KEYS`); objects in them (a bundle's
    /// lines) are rewritten like any other value.
    let private referenceListKeys =
        Set.ofList
            [
                "fishIds"
                "weatherIds"
                "prerequisites"
                "buildings"
                "animals"
                "housing"
                "items"
                // A recipe ingredient's alternatives (#246).
                "anyOf"
            ]

    let private entries (json: Json) =
        match json with
        | JArray items -> items
        | _ -> []

    /// Namespace definitions and only the reference keys used by the reference engine.
    /// In particular sceneId, plugin source and embedded dialogue ids are not rewritten. Vocabulary
    /// (terrains, tools, item categories, crop qualities and mutations) keeps its plain ids (M11).
    let namespacePack (pack: ContentPack) : ContentPack =
        if pack.Manifest.Base then
            pack
        else
            let content = SchemaJson.encodePackContent pack.Content
            let packId = pack.Manifest.Id

            let ids =
                [
                    for key in collections do
                        yield! entries (Json.get key content)
                    for npc in entries (Json.get "npcs" content) do
                        yield! entries (Json.get "dialogue" npc)
                ]
                |> List.choose (Json.get "id" >> Json.asString)
                |> List.filter (fun id -> not (id.Contains ':'))
                |> Set.ofList

            let reference (json: Json) : Json =
                match json with
                | JString id when ids.Contains id -> JString(namespacedId packId id)
                | other -> other

            let rec rewrite (json: Json) : Json =
                match json with
                | JArray items -> JArray(List.map rewrite items)
                | JObject members ->
                    JObject(
                        members
                        |> List.map (fun (key, value) ->
                            key,
                            if referenceKeys.Contains key then
                                match value with
                                | JString _ -> reference value
                                | _ -> rewrite value
                            elif referenceListKeys.Contains key then
                                match value with
                                | JArray items ->
                                    JArray(
                                        items
                                        |> List.map (fun item ->
                                            match item with
                                            | JString _ -> reference item
                                            | other -> rewrite other)
                                    )
                                | _ -> rewrite value
                            else
                                rewrite value)
                    )
                | other -> other

            let definition (json: Json) =
                match rewrite json with
                | JObject members as rewritten ->
                    match Json.get "id" rewritten with
                    | JString id -> JObject(Json.setMember "id" (JString(namespacedId packId id)) members)
                    | _ -> rewritten
                | rewritten -> rewritten

            let strings (json: Json) =
                match json with
                | JObject locales ->
                    JObject(
                        locales
                        |> List.map (fun (locale, table) ->
                            match table with
                            | JObject members ->
                                locale,
                                JObject(
                                    members
                                    |> List.map (fun (key, value) ->
                                        let parts = key.Split ':'

                                        let id =
                                            if parts.Length >= 3 then
                                                String.Join(":", parts.[1 .. parts.Length - 2])
                                            else
                                                ""

                                        if parts.Length >= 3 && ids.Contains id then
                                            parts.[0] + ":" + namespacedId packId id + ":" + parts.[parts.Length - 1], value
                                        else
                                            key, value)
                                )
                            | other -> locale, other)
                    )
                | other -> other

            let rewritten =
                Json.spread content
                |> List.map (fun (key, value) ->
                    if List.contains key collections then
                        match value with
                        | JArray [] -> key, value
                        | JArray items when key = "events" ->
                            // A trigger's subject names the pack's content like a reference (M9).
                            let subject (json: Json) =
                                match json with
                                | JObject members ->
                                    match Json.get "subject" json with
                                    | JString _ as value -> JObject(Json.setMember "subject" (reference value) members)
                                    | _ -> json
                                | other -> other

                            key, JArray(List.map (definition >> subject) items)
                        | JArray items when key = "skills" ->
                            let subjects json =
                                match json with
                                | JObject members ->
                                    let training =
                                        entries (Json.get "training" json)
                                        |> List.map (fun row ->
                                            match row with
                                            | JObject fields ->
                                                match Json.get "subject" row with
                                                | JString _ as value -> JObject(Json.setMember "subject" (reference value) fields)
                                                | _ -> row
                                            | _ -> row)

                                    JObject(Json.setMember "training" (JArray training) members)
                                | _ -> json

                            key, JArray(List.map (definition >> subjects) items)
                        | JArray items -> key, JArray(List.map definition items)
                        | _ -> key, value
                    elif key = "gamePanels" then
                        // Ids namespaced, and the items and actions entries show or run when the
                        // pack defines them (Rust `packs::namespace_panels`); flags as written.
                        let entry (json: Json) =
                            match json with
                            | JObject members ->
                                match Json.get "kind" json, Json.get "value" json with
                                | JString kind, (JString _ as target) when kind = GamePanelEntryKinds.Item || kind = GamePanelEntryKinds.Action ->
                                    JObject(Json.setMember "value" (reference target) members)
                                | _ -> json
                            | other -> other

                        let panel (json: Json) =
                            match json with
                            | JObject members ->
                                let members =
                                    match Json.get "id" json with
                                    | JString id -> Json.setMember "id" (JString(namespacedId packId id)) members
                                    | _ -> members

                                let members =
                                    match Json.get "entries" (JObject members) with
                                    | JArray entries -> Json.setMember "entries" (JArray(List.map entry entries)) members
                                    | _ -> members

                                JObject members
                            | other -> other

                        match value with
                        | JArray panels -> key, JArray(List.map panel panels)
                        | _ -> key, value
                    elif key = "playerStart" && not (Json.isNullish value) then
                        key, rewrite value
                    elif key = "strings" then
                        key, strings value
                    else
                        key, value)

            match Decode.run SchemaJson.decodePackContent (JObject rewritten) with
            | Ok content -> { pack with Content = content }
            | Error message -> invalidOp ("Pack content does not fit the schema after namespacing: " + message)

/// Diagnostics belong to authoring; the fallback engine retains its separate compatibility type.
type PackProblem =
    {
        PackId: string
        Severity: string
        Message: string
    }
