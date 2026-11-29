namespace FarmEngine.Authoring

open System
open FarmEngine.Schemas

/// The checks of a game's own screens and controls (`UiInterface`): widget trees the game can
/// draw, names and sources it can read, actions it can run, art it has, and keys that do one
/// thing. A screen that does not check out shows what is wrong in its place in the game, so most
/// of these are errors.
module internal ChecksInterface =
    /// Fields of the binding itself (`farm_runtime::screen_bind`).
    let private bindingKeys =
        [
            "when"
            "source"
            "template"
            "filter"
            "limit"
            "empty"
            "layout"
            "slot"
            "item"
            "count"
        ]

    /// Fields whose text is an expression, not a text with braces.
    let private expressionKeys =
        [
            "when"
            "filter"
            "limit"
            "count"
            "enabled"
            "selected"
            "primary"
            "muted"
            "bold"
            "focus"
            "fit"
            "value"
            "quantity"
            "frameIndex"
            "opacity"
            "columns"
            "width"
            "height"
            "grow"
            "x"
            "y"
            "gap"
            "padding"
            "edge"
            "scale"
            "radius"
        ]

    let private actionKeys = [ "action"; "focusAction" ]

    /// The built-in panels a screen's `open` can name.
    let private panelSlots =
        [
            UiScreenSlots.Inventory
            UiScreenSlots.Quests
            UiScreenSlots.Crafting
            UiScreenSlots.Goals
            UiScreenSlots.Mail
        ]

    let private isImage (asset: CustomAsset) =
        asset.Type <> CustomAssetTypes.Font
        && asset.Type <> CustomAssetTypes.Sound
        && asset.Type <> CustomAssetTypes.Music

    let private bound (text: string) = text.Contains "{"

    /// The names of the script screens the project's code adds (`api.screen('name', …)`), as
    /// far as its text shows them: project scripts by the name written, pack plugins by
    /// `pack:name`.
    let private scriptScreens (project: GameProject) : string list =
        let named (source: string) =
            Text.RegularExpressions.Regex.Matches(source, @"api\s*\.\s*screen\s*\(\s*['""`]([^'""`]+)['""`]")
            |> Seq.map (fun m -> m.Groups.[1].Value)
            |> List.ofSeq

        [
            for script in defaultArg project.Scripts [] do
                yield! named script.Source
            for install in project.ContentPacks do
                for plugin in install.Pack.Plugins do
                    for screen in defaultArg plugin.Screens [] do
                        yield install.Pack.Manifest.Id + ":" + screen.Name
        ]

    let run (project: GameProject) (sink: Sink) =
        match project.Interface with
        | None -> ()
        | Some ui ->
            let target = Some NavigationTarget.Interface

            let error code path message =
                sink.Error("interface." + code, "interface." + path, message, target)

            let warning code path message =
                sink.Warning("interface." + code, "interface." + path, message, target)

            let asset (id: string) =
                project.CustomAssets |> List.tryFind (fun a -> a.Id = id)

            let screenIds = ui.Screens |> List.map (fun screen -> screen.Id)
            let scripted = scriptScreens project

            let checkArt (path: string) (what: string) (id: string) =
                if not (bound id) then
                    match asset id with
                    | None -> error "missingArt" path (sprintf "%s uses art '%s', which the game doesn't have." what id)
                    | Some a when not (isImage a) -> error "notArt" path (sprintf "%s uses '%s', which is not an image." what a.Name)
                    | Some _ -> ()

            /// A frame: a skin part, `none`, or an image asset.
            let checkFrame (path: string) (what: string) (frame: string) =
                if frame <> "none" && not (List.contains frame UiSkinParts.All) then
                    checkArt path what frame

            /// One name an expression reads. `fields` are the row fields in reach; `shell` is a
            /// screen shown outside a running game (the title screen, the pause menu).
            let checkName (path: string) (fields: string list) (shell: bool) (name: string) =
                let after (prefix: string) =
                    if name.StartsWith(prefix, StringComparison.Ordinal) then
                        Some(name.Substring prefix.Length)
                    else
                        None

                if not (UiBindings.isKnown fields name) then
                    warning
                        "unknownName"
                        path
                        (sprintf
                            "'%s' is no name a screen can read. See the list under Screens in the Creator guide; a row's fields only work inside its repeat, slots or list."
                            name)
                elif
                    shell
                    && not (List.contains name fields)
                    && name <> "index"
                    && (after "game.").IsNone
                    && (after "tr.").IsNone
                    && (after "local.").IsNone
                then
                    error
                        "shellName"
                        path
                        (sprintf
                            "'%s' reads a running game, but the title screen and the pause menu can only read game.*, tr.* and their own local.* names."
                            name)
                else
                    match after "count." with
                    | Some item when not (project.Items |> List.exists (fun i -> i.Id = item)) ->
                        warning "unknownItem" path (sprintf "'%s' counts an item the game doesn't have." name)
                    | _ -> ()

                    match after "property." with
                    | Some id when not (defaultArg project.Properties [] |> List.exists (fun p -> p.Id = id)) ->
                        warning "unknownProperty" path (sprintf "'%s' reads a property the game doesn't have." name)
                    | _ -> ()

                    match after "key." with
                    | Some action when not (List.contains action UiControlActions.All) ->
                        warning "unknownControl" path (sprintf "'%s' names no control. The controls are: %s." name (String.concat ", " UiControlActions.All))
                    | _ -> ()

            let checkNames (path: string) (fields: string list) (shell: bool) (found: Result<string list, string>) =
                match found with
                | Error message -> error "expression" path (sprintf "This does not read as an expression: %s." message)
                | Ok names ->
                    for name in names do
                        checkName path fields shell name

            let checkText (path: string) (fields: string list) (shell: bool) (text: string) =
                if text.Contains "{" || text.Contains "}" then
                    checkNames path fields shell (ScreenExpressions.namesInText text)

            let checkExpression (path: string) (fields: string list) (shell: bool) (text: string) =
                checkNames path fields shell (ScreenExpressions.names text)

            /// A screen name an action opens: one of the game's own modal screens, or a built-in
            /// panel.
            let checkScreenName (path: string) (name: string) =
                if not (bound name) && not (List.contains name panelSlots) then
                    match ui.Screens |> List.tryFind (fun screen -> screen.Id = name) with
                    | None ->
                        error
                            "unknownScreen"
                            path
                            (sprintf "This opens '%s', which is no screen of the game. Built-in screens are: %s." name (String.concat ", " panelSlots))
                    | Some screen when screen.Kind = Some UiScreenKinds.Overlay ->
                        error "opensOverlay" path (sprintf "This opens '%s', an overlay: overlays show by themselves (give it a 'visibleWhen')." name)
                    | Some _ -> ()

            let rec checkAction (path: string) (fields: string list) (shell: bool) (action: Json) =
                let texts (value: Json) =
                    let rec walk (value: Json) =
                        match value with
                        | JString text -> checkText path fields shell text
                        | JArray items -> List.iter walk items
                        | JObject members -> members |> List.iter (snd >> walk)
                        | _ -> ()

                    walk value

                let shellOnly (kind: string) =
                    if
                        shell
                        && kind <> "shell"
                        && kind <> "close"
                        && kind <> "sound"
                        && kind <> "set"
                        && kind <> "open"
                    then
                        warning
                            "shellAction"
                            path
                            (sprintf
                                "A '%s' action does nothing on the title screen or the pause menu: use shell actions (shell:newGame, shell:resume, …)."
                                kind)

                match action with
                | JNull -> ()
                | JArray items ->
                    for item in items do
                        checkAction path fields shell item
                | JString text ->
                    checkText path fields shell text

                    let name, rest =
                        match text.IndexOf ':' with
                        | -1 -> text.Trim(), ""
                        | i -> text.Substring(0, i).Trim(), text.Substring(i + 1)

                    if not (List.contains name UiScreenActions.All) then
                        error
                            "unknownAction"
                            path
                            (sprintf
                                "'%s' is no screen action. Short actions are: %s; an engine command is written as an object ({ \"type\": \"useItem\", … })."
                                text
                                (String.concat ", " UiScreenActions.All))
                    else
                        shellOnly name

                        match name with
                        | "close"
                        | "menu" -> ()
                        | _ when rest = "" -> error "action" path (sprintf "The action '%s' needs something after it ('%s:…')." text name)
                        | "open"
                        | "toggle" -> checkScreenName path rest
                        | "action" when not (bound rest) && not (project.Actions |> List.exists (fun a -> a.Id = rest)) ->
                            error "unknownActionId" path (sprintf "This runs the action '%s', which the game doesn't have." rest)
                        | "shell" when not (bound rest) && not (List.contains rest UiShellActions.All) ->
                            error "unknownShell" path (sprintf "'%s' is no shell action. They are: %s." rest (String.concat ", " UiShellActions.All))
                        | "set" when not (rest.Contains "=") -> error "action" path (sprintf "'%s' sets nothing: write set:name=value." text)
                        | "script" when not (rest.Contains ":") -> error "action" path (sprintf "'%s' names no action: write script:screen:action." text)
                        | "script" when not (List.contains (rest.Substring(0, rest.IndexOf ':')) scripted) ->
                            warning
                                "unknownScript"
                                path
                                (sprintf "No script of the game adds a screen '%s' (api.screen)." (rest.Substring(0, rest.IndexOf ':')))
                        | _ -> ()
                | JObject members ->
                    texts action

                    let field (key: string) =
                        action |> Json.tryGet key |> Option.bind Json.asString

                    match field "type" with
                    | None -> error "action" path "An action object needs a 'type': a screen action or an engine command."
                    | Some kind when List.contains kind UiScreenActions.All ->
                        shellOnly kind

                        let need (key: string) =
                            match field key with
                            | Some value when value <> "" -> Some value
                            | _ ->
                                error "action" path (sprintf "A '%s' action needs '%s'." kind key)
                                None

                        match kind with
                        | "open"
                        | "toggle" -> need "screen" |> Option.iter (checkScreenName path)
                        | "set" -> need "name" |> ignore
                        | "action" ->
                            match need "id" with
                            | Some id when not (bound id) && not (project.Actions |> List.exists (fun a -> a.Id = id)) ->
                                error "unknownActionId" path (sprintf "This runs the action '%s', which the game doesn't have." id)
                            | _ -> ()
                        | "script" ->
                            need "action" |> ignore

                            match need "screen" with
                            | Some name when not (List.contains name scripted) ->
                                warning "unknownScript" path (sprintf "No script of the game adds a screen '%s' (api.screen)." name)
                            | _ -> ()
                        | "shell" ->
                            match need "action" with
                            | Some name when not (bound name) && not (List.contains name UiShellActions.All) ->
                                error "unknownShell" path (sprintf "'%s' is no shell action. They are: %s." name (String.concat ", " UiShellActions.All))
                            | _ -> ()
                        | "hold" -> need "itemId" |> ignore
                        | "sound" -> need "id" |> ignore
                        | _ -> ()
                    | Some kind when List.contains kind UiCommands.All ->
                        shellOnly kind
                        ignore members
                    | Some kind ->
                        error
                            "unknownAction"
                            path
                            (sprintf "'%s' is no screen action and no engine command. Commands a screen can send: %s." kind (String.concat ", " UiCommands.All))
                | _ -> error "action" path "An action is a short text, an object or a list of them."

            /// The fields of a widget, list row, slot or tab.
            let checkFields (path: string) (fields: string list) (shell: bool) (members: (string * Json) list) (skip: string list) =
                for key, value in members do
                    if not (List.contains key skip) then
                        let at = path + "." + key

                        if List.contains key actionKeys then
                            checkAction at fields shell value
                        else
                            match value with
                            | JString text when List.contains key expressionKeys -> checkExpression at fields shell text
                            // A text size is a name or a number of pixels.
                            | JString text when key = "size" && not (List.contains text [ "small"; "normal"; "large" ]) -> checkExpression at fields shell text
                            | JString text -> checkText at fields shell text
                            | _ -> ()

            /// The row fields of a widget's `source`, when it has one the game knows.
            let sourceFields (path: string) (widget: Json) : string list option =
                match widget |> Json.tryGet "source" |> Option.bind Json.asString with
                | None -> None
                | Some source when bound source -> Some []
                | Some source ->
                    match UiBindings.Sources |> List.tryFind (fun (name, _) -> name = source) with
                    | Some(_, fields) -> Some fields
                    | None ->
                        error
                            "unknownSource"
                            (path + ".source")
                            (sprintf "'%s' is no source. The sources are: %s." source (UiBindings.Sources |> List.map fst |> String.concat ", "))

                        Some []

            let checkEntries (path: string) (fields: string list) (shell: bool) (entries: Json) =
                match entries with
                | JArray items ->
                    items
                    |> List.iteri (fun index entry ->
                        match entry with
                        | JObject members -> checkFields (sprintf "%s[%d]" path index) fields shell members []
                        | _ -> error "widget" (sprintf "%s[%d]" path index) "This entry is not an object.")
                | _ -> error "widget" path "This is not a list."

            let rec checkWidget (path: string) (fields: string list) (shell: bool) (depth: int) (widget: Json) =
                match widget with
                | JObject members ->
                    let text (key: string) =
                        widget |> Json.tryGet key |> Option.bind Json.asString

                    let literal (key: string) =
                        text key |> Option.filter (fun value -> value <> "" && not (bound value))

                    let children (inner: string list) =
                        match widget |> Json.tryGet "children" with
                        | Some(JArray items) ->
                            items
                            |> List.iteri (fun index child -> checkWidget (sprintf "%s.children[%d]" path index) inner shell (depth + 1) child)
                        | Some _ -> error "widget" (path + ".children") "The children of a widget are a list of widgets."
                        | None -> error "widget" path "This widget needs 'children' (an empty list holds nothing)."

                    /// The row fields a template inside this widget can read.
                    let rows () =
                        match sourceFields path widget with
                        | Some more -> more @ fields
                        | None -> fields

                    if depth > 16 then
                        error "tooDeep" path "Widgets are nested deeper than 16."

                    match text "type" with
                    | None -> error "widget" path "This widget has no 'type'."
                    | Some UiWidgetTypes.Repeat ->
                        let inner = rows ()

                        if (sourceFields path widget).IsNone then
                            error "widget" path "A repeat needs a 'source'."

                        // The filter and the template read the row; the rest reads what is around it.
                        widget
                        |> Json.tryGet "filter"
                        |> Option.bind Json.asString
                        |> Option.iter (checkExpression (path + ".filter") inner shell)

                        checkFields path fields shell members [ "filter"; "template"; "empty"; "children"; "type"; "layout"; "source" ]

                        match widget |> Json.tryGet "template" with
                        | Some template -> checkWidget (path + ".template") inner shell (depth + 1) template
                        | None -> error "widget" path "A repeat needs a 'template': the widget it shows for each row."

                        widget
                        |> Json.tryGet "empty"
                        |> Option.iter (checkWidget (path + ".empty") fields shell (depth + 1))

                        match text "layout" with
                        | Some layout when not (List.contains layout [ "column"; "row"; "grid" ]) ->
                            error "widget" (path + ".layout") (sprintf "A repeat lays its rows out as a column, a row or a grid, not '%s'." layout)
                        | _ -> ()
                    | Some kind when not (List.contains kind UiWidgetTypes.All) ->
                        error
                            "unknownWidget"
                            (path + ".type")
                            (sprintf "'%s' is no widget. The widgets are: %s and repeat." kind (String.concat ", " UiWidgetTypes.All))
                    | Some kind ->
                        let sourced = (kind = "slots" || kind = "list") && Json.has "source" widget
                        let inner = if sourced then rows () else fields
                        let entryKey = if kind = "slots" then "slot" else "item"

                        if sourced then
                            widget
                            |> Json.tryGet "filter"
                            |> Option.bind Json.asString
                            |> Option.iter (checkExpression (path + ".filter") inner shell)

                            match widget |> Json.tryGet entryKey with
                            | Some(JObject entry) -> checkFields (path + "." + entryKey) inner shell entry []
                            | Some _ ->
                                error "widget" (path + "." + entryKey) (sprintf "'%s' is one %s as an object: it is shown for each row." entryKey entryKey)
                            | None -> ()

                            widget
                            |> Json.tryGet "empty"
                            |> Option.iter (checkWidget (path + ".empty") fields shell (depth + 1))

                        checkFields
                            path
                            fields
                            shell
                            members
                            [
                                "filter"
                                "slot"
                                "item"
                                "empty"
                                "children"
                                "items"
                                "slots"
                                "tabs"
                                "type"
                                "source"
                            ]

                        if List.contains kind UiWidgetTypes.Containers then
                            children fields

                        match kind with
                        | "list" when not sourced ->
                            match widget |> Json.tryGet "items" with
                            | Some items -> checkEntries (path + ".items") fields shell items
                            | None -> error "widget" path "A list needs 'items', or a 'source' and one 'item'."
                        | "slots" when not sourced ->
                            match widget |> Json.tryGet "slots" with
                            | Some slots -> checkEntries (path + ".slots") fields shell slots
                            | None -> error "widget" path "A slots grid needs 'slots', or a 'source' and one 'slot'."
                        | "tabs" ->
                            match widget |> Json.tryGet "tabs" with
                            | Some tabs -> checkEntries (path + ".tabs") fields shell tabs
                            | None -> error "widget" path "A tabs strip needs 'tabs'."
                        | "text"
                        | "heading" when (text "text").IsNone -> error "widget" path (sprintf "A %s needs 'text'." kind)
                        | "button" when not (Json.has "action" widget) -> error "widget" path "A button needs an 'action'."
                        | "image" ->
                            match text "asset" with
                            | None -> error "widget" path "An image needs an 'asset': the id of an image in the game's art."
                            | Some id -> checkArt (path + ".asset") "This image" id
                        | "item" when (text "itemId").IsNone -> error "widget" path "An item widget needs an 'itemId'."
                        | "portrait" when (text "npcId").IsNone -> error "widget" path "A portrait needs an 'npcId'."
                        | "icon" ->
                            match literal "name" with
                            | Some name when
                                not (List.contains name UiSkinIcons.All)
                                && not (List.contains name UiIcons.All)
                                && not (project.Items |> List.exists (fun i -> i.Id = name))
                                ->
                                warning
                                    "unknownIcon"
                                    (path + ".name")
                                    (sprintf "'%s' is no icon: use a skin icon, a built-in one (%s) or an item's id." name (String.concat ", " UiIcons.All))
                            | None when (text "name").IsNone -> error "widget" path "An icon needs a 'name'."
                            | _ -> ()
                        | _ -> ()

                        match kind, literal "image" with
                        | "button", Some id -> checkArt (path + ".image") "This button" id
                        | _ -> ()

                        match kind, literal "frame" with
                        | "box", Some frame -> checkFrame (path + ".frame") "This box" frame
                        | _ -> ()

                        match literal "itemId" with
                        | Some id when not (project.Items |> List.exists (fun i -> i.Id = id)) ->
                            warning "unknownItem" (path + ".itemId") (sprintf "The game has no item '%s'." id)
                        | _ -> ()

                        match literal "npcId" with
                        | Some id when not (project.Npcs |> List.exists (fun n -> n.Id = id)) ->
                            warning "unknownNpc" (path + ".npcId") (sprintf "The game has no character '%s'." id)
                        | _ -> ()

                        match literal "anchor" with
                        | Some anchor when not (List.contains anchor UiAnchors.All) ->
                            error "unknownAnchor" (path + ".anchor") (sprintf "'%s' is no anchor. They are: %s." anchor (String.concat ", " UiAnchors.All))
                        | _ -> ()

                        ignore bindingKeys
                | _ -> error "widget" path "A widget is an object with a 'type'."

            // ── Screens ──
            ui.Screens
            |> List.iteri (fun index screen ->
                let path = sprintf "screens[%d]" index

                let name =
                    if screen.Title <> "" && not (bound screen.Title) then
                        screen.Title
                    else
                        screen.Id

                let overlay = screen.Kind = Some UiScreenKinds.Overlay

                let shell =
                    screen.Replaces = Some UiScreenSlots.Title
                    || screen.Replaces = Some UiScreenSlots.Pause

                if screen.Id.Trim() = "" then
                    error "noId" (path + ".id") "A screen needs an id."
                elif screenIds |> List.filter (fun id -> id = screen.Id) |> List.length > 1 then
                    error "duplicateScreen" (path + ".id") (sprintf "Two screens have the id '%s'." screen.Id)
                elif List.contains screen.Id panelSlots then
                    error
                        "reservedId"
                        (path + ".id")
                        (sprintf "'%s' is the name of a built-in screen: give this screen another id, and set what it replaces to stand in for it." screen.Id)

                match screen.Kind with
                | Some kind when not (List.contains kind UiScreenKinds.All) ->
                    error "unknownKind" (path + ".kind") (sprintf "'%s' is no kind of screen: use modal or overlay." kind)
                | _ -> ()

                match screen.Replaces with
                | None -> ()
                | Some slot when not (List.contains slot UiScreenSlots.All) ->
                    error "unknownSlot" (path + ".replaces") (sprintf "'%s' is no built-in screen. They are: %s." slot (String.concat ", " UiScreenSlots.All))
                | Some slot ->
                    if ui.Screens |> List.findIndex (fun other -> other.Replaces = Some slot) <> index then
                        warning
                            "duplicateSlot"
                            (path + ".replaces")
                            (sprintf "Another screen already stands in for the %s: the first one listed is shown." slot)

                    if slot = UiScreenSlots.Hud && not overlay then
                        error "slotKind" (path + ".kind") (sprintf "'%s' stands in for the HUD, so it has to be an overlay." name)
                    elif slot <> UiScreenSlots.Hud && overlay then
                        error "slotKind" (path + ".kind") (sprintf "'%s' stands in for the %s, so it has to be a modal." name slot)

                match screen.Anchor with
                | Some anchor when not (List.contains anchor UiAnchors.All) ->
                    error "unknownAnchor" (path + ".anchor") (sprintf "'%s' is no anchor. They are: %s." anchor (String.concat ", " UiAnchors.All))
                | _ -> ()

                match screen.Button with
                | Some button when not (List.contains button UiGamepadButtons.All) ->
                    error
                        "unknownButton"
                        (path + ".button")
                        (sprintf "'%s' is no gamepad button. They are: %s." button (String.concat ", " UiGamepadButtons.All))
                | _ -> ()

                if overlay && (screen.Hotkey.IsSome || screen.Button.IsSome) then
                    warning "overlayKey" path (sprintf "'%s' is an overlay: it shows by itself, so its key and button do nothing." name)

                if shell && (screen.Hotkey.IsSome || screen.Button.IsSome) then
                    warning
                        "shellKey"
                        path
                        (sprintf "'%s' stands in for a menu of the game shell: it opens when that menu does, so its key and button do nothing." name)

                screen.Frame
                |> Option.iter (checkFrame (path + ".frame") (sprintf "The frame of '%s'" name))

                checkText (path + ".title") [] shell screen.Title

                match screen.VisibleWhen with
                | Some expression when expression.Trim() <> "" ->
                    checkExpression (path + ".visibleWhen") [] shell expression

                    if not overlay then
                        warning "visibleWhen" (path + ".visibleWhen") (sprintf "'%s' is a modal: only an overlay shows by a condition." name)
                | _ -> ()

                match screen.Script, screen.Root with
                | Some script, _ ->
                    if not (List.contains script scripted) then
                        warning
                            "unknownScript"
                            (path + ".script")
                            (sprintf "'%s' is drawn by the script screen '%s', but no script of the game adds one (api.screen('%s', …))." name script script)

                    if shell then
                        error
                            "shellScript"
                            (path + ".script")
                            (sprintf "'%s' is shown outside a running game, where scripts do not run: build it from widgets." name)
                | None, None
                | None, Some JNull -> error "noRoot" (path + ".root") (sprintf "'%s' has no widgets." name)
                | None, Some root -> checkWidget (path + ".root") [] shell 0 root)

            // ── Controls ──
            match ui.Controls with
            | None -> ()
            | Some controls ->
                for action, keys in controls.Keyboard do
                    if not (List.contains action UiControlActions.All) then
                        error
                            "unknownControl"
                            ("controls.keyboard." + action)
                            (sprintf "'%s' is no control. They are: %s." action (String.concat ", " UiControlActions.All))

                    if action = "menu" && List.isEmpty keys then
                        warning "noMenuKey" "controls.keyboard.menu" "The menu has no key: a keyboard player cannot pause or close a screen."

                for button, action in controls.Gamepad do
                    if not (List.contains button UiGamepadButtons.All) then
                        error
                            "unknownButton"
                            ("controls.gamepad." + button)
                            (sprintf "'%s' is no gamepad button. They are: %s." button (String.concat ", " UiGamepadButtons.All))

                    if action <> "" && not (List.contains action UiControlActions.All) then
                        error
                            "unknownControl"
                            ("controls.gamepad." + button)
                            (sprintf "'%s' is no control. They are: %s." action (String.concat ", " UiControlActions.All))

                controls.Inputs
                |> List.iteri (fun index input ->
                    let path = sprintf "controls.inputs[%d]" index

                    if input.Id.Trim() = "" then
                        error "noId" (path + ".id") "An input needs an id."
                    elif controls.Inputs |> List.filter (fun other -> other.Id = input.Id) |> List.length > 1 then
                        error "duplicateInput" (path + ".id") (sprintf "Two inputs have the id '%s'." input.Id)

                    if List.isEmpty input.Keys && input.Button.IsNone then
                        warning "noKey" path (sprintf "The input '%s' has no key and no button: nothing runs it." input.Id)

                    match input.Button with
                    | Some button when not (List.contains button UiGamepadButtons.All) ->
                        error "unknownButton" (path + ".button") (sprintf "'%s' is no gamepad button." button)
                    | _ -> ()

                    match input.Action with
                    | None
                    | Some JNull -> error "action" (path + ".action") (sprintf "The input '%s' does nothing: give it an action." input.Id)
                    | Some action -> checkAction (path + ".action") [] false action)

            // A key or a button that opens two things does both.
            let keyed =
                [
                    for screen in ui.Screens do
                        if screen.Kind <> Some UiScreenKinds.Overlay then
                            match screen.Hotkey with
                            | Some key when key <> "" -> yield "key " + key.ToLowerInvariant(), sprintf "the screen '%s'" screen.Id
                            | _ -> ()

                            match screen.Button with
                            | Some button -> yield "button " + button, sprintf "the screen '%s'" screen.Id
                            | None -> ()
                    for input in ui.Controls |> Option.map (fun c -> c.Inputs) |> Option.defaultValue [] do
                        for key in input.Keys do
                            yield "key " + key.ToLowerInvariant(), sprintf "the input '%s'" input.Id

                        match input.Button with
                        | Some button -> yield "button " + button, sprintf "the input '%s'" input.Id
                        | None -> ()
                ]

            for what, users in keyed |> List.groupBy fst do
                match users |> List.map snd |> List.distinct with
                | first :: second :: _ -> warning "keyClash" "screens" (sprintf "The %s belongs to %s and to %s: it does both." what first second)
                | _ -> ()
