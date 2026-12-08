namespace FarmEngine.Authoring

open System
open System.Collections.Generic
open FarmEngine.Schemas

/// One row of a screen's widget outline (the Interface tab's tree).
type WidgetRow =
    {
        /// Where the widget is in the tree ([`InterfaceEditing`] paths): `""` is the root, `0/2` the
        /// third child of the first child, `1/template` the template of a repeat.
        Path: string
        Depth: int
        Type: string
        /// The type with what tells this widget from its neighbours (`button "Close"`).
        Label: string
    }

/// A field the editor offers for a widget.
type WidgetField =
    {
        Key: string
        Label: string
        /// `text` (may hold `{bindings}`), `number` and `flag` (a value or an expression),
        /// `choice` (one of `Options`), `action`, `art` (an image asset), `expression`.
        Kind: string
        Options: string list
        Help: string
    }

/// Editing a game's own screens and controls (`UiInterface`) for the Interface tab: the edits, the
/// templates, a screen's widget tree by path, and the fields each widget has. Everything here is
/// data in, data out; the view decides nothing.
[<AbstractClass; Sealed>]
type InterfaceEditing private () =
    static member private ReadOnly(items: 'T list) : IReadOnlyList<'T> = ResizeArray items :> IReadOnlyList<'T>

    /// The project's interface, or an empty one.
    static member Current(project: GameProject) : UiInterface =
        defaultArg project.Interface UiInterface.Default

    static member Screens(project: GameProject) : IReadOnlyList<UiScreen> =
        InterfaceEditing.ReadOnly (InterfaceEditing.Current project).Screens

    static member Templates: IReadOnlyList<ScreenTemplate> =
        InterfaceEditing.ReadOnly InterfaceTemplates.all

    // ── Edits (each one undo step) ─────────────────────────────────────────

    static member private Set(ui: UiInterface) : Edit =
        // An interface with nothing in it is no interface: the built-in screens and keys.
        if
            ui = UiInterface.Default
            || (ui.Screens.IsEmpty && ui.Controls.IsNone && ui.Extra.IsEmpty)
        then
            SetInterface None
        else
            SetInterface(Some ui)

    /// An id no screen of the project has: `wanted`, else `wanted-2`, `wanted-3`, …
    static member FreeScreenId(project: GameProject, wanted: string) : string =
        let taken =
            (InterfaceEditing.Current project).Screens |> List.map (fun screen -> screen.Id)

        let wanted =
            if String.IsNullOrWhiteSpace wanted then
                "screen"
            else
                wanted.Trim()

        if not (List.contains wanted taken) then
            wanted
        else
            Seq.initInfinite (fun n -> sprintf "%s-%d" wanted (n + 2))
            |> Seq.find (fun id -> not (List.contains id taken))

    /// A copy of the template `templateId` with an id the project does not use yet.
    static member FromTemplate(project: GameProject, templateId: string) : UiScreen =
        match InterfaceTemplates.tryFind templateId with
        | Some template ->
            { template.Screen with
                Id = InterfaceEditing.FreeScreenId(project, template.Screen.Id)
            }
        | None -> invalidArg (nameof templateId) (sprintf "There is no screen template '%s'." templateId)

    /// Adds `screen`, or replaces the screen `id` with it (which may rename it).
    static member UpsertScreen(project: GameProject, id: string, screen: UiScreen) : Edit =
        let ui = InterfaceEditing.Current project

        let screens =
            if ui.Screens |> List.exists (fun existing -> existing.Id = id) then
                ui.Screens
                |> List.map (fun existing -> if existing.Id = id then screen else existing)
            else
                ui.Screens @ [ screen ]

        InterfaceEditing.Set { ui with Screens = screens }

    /// The project the editor previews `screen` in, and the id to open there: the project with
    /// the draft in place of the screen `id`. A title screen is previewed as a plain screen (the
    /// editor's player has no title screen), reading the same `game.*` names.
    static member PreviewProject(project: GameProject, id: string, screen: UiScreen) : struct (GameProject * string) =
        let ui = InterfaceEditing.Current project

        let shown =
            if screen.Replaces = Some UiScreenSlots.Title then
                { screen with
                    Replaces = None
                    Id = InterfaceEditing.FreeScreenId(project, "preview-title")
                }
            else
                screen

        // Of two screens in place of the same built-in one the first shows: the draft goes first.
        let screens =
            shown
            :: (ui.Screens
                |> List.filter (fun existing -> existing.Id <> id && existing.Id <> shown.Id))

        struct ({ project with
                    Interface = Some { ui with Screens = screens }
                },
                shown.Id)

    static member RemoveScreen(project: GameProject, id: string) : Edit =
        let ui = InterfaceEditing.Current project

        InterfaceEditing.Set
            { ui with
                Screens = ui.Screens |> List.filter (fun screen -> screen.Id <> id)
            }

    /// Moves the screen `id` up (`delta` −1) or down (+1) in the list: of two screens that stand in
    /// for the same built-in one, the first is shown.
    static member MoveScreen(project: GameProject, id: string, delta: int) : Edit =
        let ui = InterfaceEditing.Current project
        let screens = Array.ofList ui.Screens

        match screens |> Array.tryFindIndex (fun screen -> screen.Id = id) with
        | Some index when index + delta >= 0 && index + delta < screens.Length ->
            let other = screens.[index + delta]
            screens.[index + delta] <- screens.[index]
            screens.[index] <- other

            InterfaceEditing.Set
                { ui with
                    Screens = List.ofArray screens
                }
        | _ -> InterfaceEditing.Set ui

    /// The game's own keys, buttons and inputs; an empty one goes back to the built-in controls.
    static member SetControls(project: GameProject, controls: UiControls) : Edit =
        let ui = InterfaceEditing.Current project

        InterfaceEditing.Set
            { ui with
                Controls =
                    (if controls = UiControls.Default then
                         None
                     else
                         Some controls)
            }

    // ── Controls ───────────────────────────────────────────────────────────

    static member Controls(project: GameProject) : UiControls =
        defaultArg (InterfaceEditing.Current project).Controls UiControls.Default

    /// The keys the built-in controls have until a game says otherwise (the player's
    /// `Bindings::default`).
    static member BuiltinKeys(action: string) : string =
        match action with
        | "moveUp" -> "w, arrowup"
        | "moveDown" -> "s, arrowdown"
        | "moveLeft" -> "a, arrowleft"
        | "moveRight" -> "d, arrowright"
        | "interact" -> "e, space, enter"
        | "water" -> "q"
        | "till" -> "t"
        | "axe" -> "r"
        | "pickaxe" -> "f"
        | "scythe" -> "c"
        | "sleep" -> "z"
        | "inventory" -> "i"
        | "quests" -> "j"
        | "craft" -> "x"
        | "goals" -> "g"
        | "mail" -> "m"
        | "menu" -> "escape"
        | _ -> ""

    /// Key names as the game reads them, from what a creator types (`E, Space`): lower case, with
    /// `space` for the space bar.
    static member ParseKeys(text: string | null) : string list =
        match text with
        | null -> []
        | text ->
            text.Split([| ','; ';' |], StringSplitOptions.RemoveEmptyEntries)
            |> Array.map (fun key -> key.Trim().ToLowerInvariant())
            |> Array.filter (fun key -> key <> "")
            |> Array.map (fun key -> if key = "space" || key = "spacebar" then " " else key)
            |> Array.distinct
            |> List.ofArray

    /// Keys as a creator reads them (`e, space`).
    static member KeysText(keys: seq<string>) : string =
        keys
        |> Seq.map (fun key -> if key = " " then "space" else key)
        |> String.concat ", "

    /// The keys the game gives `action` (`None` in the game: the built-in ones), as text; empty
    /// when the game leaves it to the built-in keys.
    static member KeysOf(controls: UiControls, action: string) : string =
        match controls.Keyboard |> List.tryFind (fun (name, _) -> name = action) with
        | Some(_, []) -> "none"
        | Some(_, keys) -> InterfaceEditing.KeysText keys
        | None -> ""

    /// `controls` with the keys of `action` as typed: empty text leaves the built-in keys, `none`
    /// takes its keys away.
    static member WithKeys(controls: UiControls, action: string, text: string | null) : UiControls =
        let rest = controls.Keyboard |> List.filter (fun (name, _) -> name <> action)

        match text with
        | null -> { controls with Keyboard = rest }
        | text when String.IsNullOrWhiteSpace text -> { controls with Keyboard = rest }
        | text when text.Trim().ToLowerInvariant() = "none" ->
            { controls with
                Keyboard = rest @ [ action, [] ]
            }
        | text ->
            { controls with
                Keyboard = rest @ [ action, InterfaceEditing.ParseKeys text ]
            }

    /// `controls` with the built-in action of a gamepad button: null or empty leaves the built-in
    /// one, `none` frees the button.
    static member WithGamepad(controls: UiControls, button: string, action: string | null) : UiControls =
        let rest = controls.Gamepad |> List.filter (fun (name, _) -> name <> button)

        match action with
        | null
        | "" -> { controls with Gamepad = rest }
        | "none" ->
            { controls with
                Gamepad = rest @ [ button, "" ]
            }
        | action ->
            { controls with
                Gamepad = rest @ [ button, action ]
            }

    static member GamepadOf(controls: UiControls, button: string) : string =
        match controls.Gamepad |> List.tryFind (fun (name, _) -> name = button) with
        | Some(_, "") -> "none"
        | Some(_, action) -> action
        | None -> ""

    /// Adds the input, or replaces the input `id` with it.
    static member WithInput(controls: UiControls, id: string, input: UiInputAction) : UiControls =
        if controls.Inputs |> List.exists (fun existing -> existing.Id = id) then
            { controls with
                Inputs =
                    controls.Inputs
                    |> List.map (fun existing -> if existing.Id = id then input else existing)
            }
        else
            { controls with
                Inputs = controls.Inputs @ [ input ]
            }

    static member WithoutInput(controls: UiControls, id: string) : UiControls =
        { controls with
            Inputs = controls.Inputs |> List.filter (fun input -> input.Id <> id)
        }

    // ── A screen as text ───────────────────────────────────────────────────

    /// The screen as indented JSON: what the source editor shows.
    static member ScreenText(screen: UiScreen) : string =
        Json.stringifyIndented (SchemaJson.encodeUiScreen screen)

    /// A widget tree as indented JSON.
    static member WidgetText(widget: Json) : string = Json.stringifyIndented widget

    /// Why `text` is no screen; empty when it is one.
    static member ScreenError(text: string) : string =
        match Json.parse text |> Result.bind (Decode.run SchemaJson.decodeUiScreen) with
        | Ok _ -> ""
        | Error message -> message

    /// The screen `text` holds ([`InterfaceEditing.ScreenError`] says whether it does).
    static member ScreenOf(text: string) : UiScreen =
        match Json.parse text |> Result.bind (Decode.run SchemaJson.decodeUiScreen) with
        | Ok screen -> screen
        | Error message -> invalidArg (nameof text) message

    /// Why `text` is no JSON value; empty when it is one.
    static member JsonError(text: string) : string =
        match Json.parse text with
        | Ok _ -> ""
        | Error message -> message

    static member JsonOf(text: string) : Json =
        match Json.parse text with
        | Ok json -> json
        | Error message -> invalidArg (nameof text) message

    /// The screen's widget tree (`JNull` when a script draws it).
    static member Root(screen: UiScreen) : Json = defaultArg screen.Root JNull

    static member WithRoot(screen: UiScreen, root: Json) : UiScreen =
        { screen with
            Root = (if root = JNull then None else Some root)
        }

    // ── The widget tree by path ────────────────────────────────────────────

    static member private Steps(path: string) : string list =
        if String.IsNullOrEmpty path then
            []
        else
            path.Split '/' |> List.ofArray

    static member private Join(steps: string list) : string = String.concat "/" steps

    /// The widget one step into `widget`: a child by index, or the `template` or `empty` of a
    /// repeat, list or slots grid.
    static member private Step (step: string) (widget: Json) : Json option =
        match Int32.TryParse step with
        | true, index ->
            match Json.tryGet "children" widget with
            | Some(JArray children) when index >= 0 && index < children.Length -> Some children.[index]
            | _ -> None
        | _ -> Json.tryGet step widget

    /// `widget` with the widget one step in replaced by `change` of it (removed when `None`).
    static member private Change (step: string) (change: Json -> Json option) (widget: Json) : Json =
        match widget with
        | JObject members ->
            match Int32.TryParse step with
            | true, index ->
                members
                |> List.map (fun (key, value) ->
                    match key, value with
                    | "children", JArray children ->
                        key,
                        JArray(
                            children
                            |> List.indexed
                            |> List.choose (fun (i, child) -> if i = index then change child else Some child)
                        )
                    | _ -> key, value)
                |> JObject
            | _ ->
                members
                |> List.choose (fun (key, value) ->
                    if key = step then
                        change value |> Option.map (fun changed -> key, changed)
                    else
                        Some(key, value))
                |> JObject
        | other -> other

    static member private Update (steps: string list) (change: Json -> Json option) (widget: Json) : Json =
        match steps with
        | [] -> change widget |> Option.defaultValue JNull
        | [ last ] -> InterfaceEditing.Change last change widget
        | step :: rest -> InterfaceEditing.Change step (fun inner -> Some(InterfaceEditing.Update rest change inner)) widget

    /// The widget at `path` (`JNull` when there is none).
    static member WidgetAt(root: Json, path: string) : Json =
        (Some root, InterfaceEditing.Steps path)
        ||> List.fold (fun widget step -> widget |> Option.bind (InterfaceEditing.Step step))
        |> Option.defaultValue JNull

    static member private TypeOf(widget: Json) : string =
        widget
        |> Json.tryGet "type"
        |> Option.bind Json.asString
        |> Option.defaultValue ""

    static member private Describe(widget: Json) : string =
        let kind = InterfaceEditing.TypeOf widget

        let text (key: string) =
            widget |> Json.tryGet key |> Option.bind Json.asString

        let detail =
            [ "text"; "label"; "source"; "asset"; "name"; "itemId"; "npcId" ]
            |> List.tryPick (fun key -> text key |> Option.filter (fun value -> value <> ""))

        match detail with
        | Some value when value.Length > 32 -> sprintf "%s \"%s…\"" kind (value.Substring(0, 30))
        | Some value -> sprintf "%s \"%s\"" kind value
        | None when kind = "" -> "(not a widget)"
        | None -> kind

    /// The widgets of a tree, top down, for the outline.
    static member Outline(root: Json) : IReadOnlyList<WidgetRow> =
        let rows = ResizeArray<WidgetRow>()

        let rec walk (steps: string list) (depth: int) (widget: Json) =
            match widget with
            | JObject _ when depth <= 32 ->
                rows.Add
                    {
                        Path = InterfaceEditing.Join steps
                        Depth = depth
                        Type = InterfaceEditing.TypeOf widget
                        Label = InterfaceEditing.Describe widget
                    }

                match Json.tryGet "children" widget with
                | Some(JArray children) ->
                    children
                    |> List.iteri (fun index child -> walk (steps @ [ string index ]) (depth + 1) child)
                | _ -> ()

                for key in [ "template"; "empty" ] do
                    match Json.tryGet key widget with
                    | Some(JObject _ as inner) -> walk (steps @ [ key ]) (depth + 1) inner
                    | _ -> ()
            | _ -> ()

        walk [] 0 root
        rows :> IReadOnlyList<WidgetRow>

    /// `root` with the widget at `path` replaced.
    static member ReplaceAt(root: Json, path: string, widget: Json) : Json =
        InterfaceEditing.Update (InterfaceEditing.Steps path) (fun _ -> Some widget) root

    /// `root` with the field `key` of the widget at `path` set (`JNull` takes the field away).
    static member SetField(root: Json, path: string, key: string, value: Json) : Json =
        let set (widget: Json) =
            match widget with
            | JObject members ->
                let rest = members |> List.filter (fun (name, _) -> name <> key)

                if value = JNull then
                    Some(JObject rest)
                elif members |> List.exists (fun (name, _) -> name = key) then
                    Some(
                        JObject(
                            members
                            |> List.map (fun (name, old) -> if name = key then name, value else name, old)
                        )
                    )
                else
                    Some(JObject(rest @ [ key, value ]))
            | other -> Some other

        InterfaceEditing.Update (InterfaceEditing.Steps path) set root

    /// `root` without the widget at `path` (the root itself cannot go).
    static member RemoveAt(root: Json, path: string) : Json =
        match InterfaceEditing.Steps path with
        | [] -> root
        | steps -> InterfaceEditing.Update steps (fun _ -> None) root

    /// Whether the widget at `path` holds other widgets in `children`.
    static member IsContainer(root: Json, path: string) : bool =
        List.contains (InterfaceEditing.TypeOf(InterfaceEditing.WidgetAt(root, path))) UiWidgetTypes.Containers

    /// Adds `widget` inside the container at `path` (at its end), as the template of a repeat that
    /// has none, or else after the widget at `path` in its parent. Answers the tree and the new
    /// widget's path; a root that is no container is wrapped in a column first.
    static member AddWidget(root: Json, path: string, widget: Json) : struct (Json * string) =
        let steps = InterfaceEditing.Steps path
        let target = InterfaceEditing.WidgetAt(root, path)

        let children (widget: Json) =
            match Json.tryGet "children" widget with
            | Some(JArray items) -> items
            | _ -> []

        if root = JNull then
            struct (widget, "")
        elif InterfaceEditing.IsContainer(root, path) then
            let count = (children target).Length

            let added =
                InterfaceEditing.SetField(root, path, "children", JArray(children target @ [ widget ]))

            struct (added, InterfaceEditing.Join(steps @ [ string count ]))
        elif
            InterfaceEditing.TypeOf target = UiWidgetTypes.Repeat
            && not (Json.has "template" target)
        then
            struct (InterfaceEditing.SetField(root, path, "template", widget), InterfaceEditing.Join(steps @ [ "template" ]))
        else
            match List.rev steps with
            | [] ->
                // The root is a single widget: it and the new one go in a column.
                let wrapped =
                    JObject
                        [
                            "type", JString "column"
                            "gap", JNumber 8.0
                            "children", JArray [ root; widget ]
                        ]

                struct (wrapped, "1")
            | last :: parentReversed ->
                let parent = List.rev parentReversed
                let parentPath = InterfaceEditing.Join parent

                match Int32.TryParse last with
                | true, index ->
                    let siblings = children (InterfaceEditing.WidgetAt(root, parentPath))
                    let before, after = siblings |> List.splitAt (min (index + 1) siblings.Length)

                    let added =
                        InterfaceEditing.SetField(root, parentPath, "children", JArray(before @ [ widget ] @ after))

                    struct (added, InterfaceEditing.Join(parent @ [ string (index + 1) ]))
                // A template holds one widget: the new one takes its place in a column with it.
                | _ ->
                    let wrapped =
                        JObject
                            [
                                "type", JString "column"
                                "gap", JNumber 8.0
                                "children", JArray [ target; widget ]
                            ]

                    struct (InterfaceEditing.ReplaceAt(root, path, wrapped), InterfaceEditing.Join(steps @ [ "1" ]))

    /// Moves the widget at `path` among its siblings by `delta`; answers the tree and its new path.
    static member MoveWidget(root: Json, path: string, delta: int) : struct (Json * string) =
        match List.rev (InterfaceEditing.Steps path) with
        | last :: parentReversed ->
            let parent = List.rev parentReversed
            let parentPath = InterfaceEditing.Join parent

            match Int32.TryParse last, Json.tryGet "children" (InterfaceEditing.WidgetAt(root, parentPath)) with
            | (true, index), Some(JArray siblings) when index + delta >= 0 && index + delta < siblings.Length ->
                let items = Array.ofList siblings
                let other = items.[index + delta]
                items.[index + delta] <- items.[index]
                items.[index] <- other

                let moved =
                    InterfaceEditing.SetField(root, parentPath, "children", JArray(List.ofArray items))

                struct (moved, InterfaceEditing.Join(parent @ [ string (index + delta) ]))
            | _ -> struct (root, path)
        | [] -> struct (root, path)

    /// Moves the widget at `path` to another place in the tree (a row dragged in the outline):
    /// into the container at `target` (at its end) when `inside`, else just before the widget at
    /// `target` in its parent. Answers the tree and the widget's new path; the tree unchanged
    /// (and `path`) when it cannot go there: the root, a template, or into itself.
    static member MoveWidgetTo(root: Json, path: string, target: string, inside: bool) : struct (Json * string) =
        let source = InterfaceEditing.Steps path
        let destination = InterfaceEditing.Steps target

        let within =
            destination.Length >= source.Length
            && List.take source.Length destination = source

        match List.rev source with
        | last :: parentReversed when not within ->
            match Int32.TryParse last with
            | true, index ->
                let parent = List.rev parentReversed
                let widget = InterfaceEditing.WidgetAt(root, path)
                let removed = InterfaceEditing.RemoveAt(root, path)

                // Taking the widget out moves its later siblings (and what is in them) up by one.
                let shifted =
                    if
                        destination.Length > parent.Length
                        && List.take parent.Length destination = parent
                    then
                        match Int32.TryParse destination.[parent.Length] with
                        | true, sibling when sibling > index ->
                            List.updateAt parent.Length (string (sibling - 1)) destination
                        | _ -> destination
                    else
                        destination

                let children (widget: Json) =
                    match Json.tryGet "children" widget with
                    | Some(JArray items) -> items
                    | _ -> []

                let shiftedPath = InterfaceEditing.Join shifted

                if inside && InterfaceEditing.IsContainer(removed, shiftedPath) then
                    let items = children (InterfaceEditing.WidgetAt(removed, shiftedPath))

                    struct (InterfaceEditing.SetField(removed, shiftedPath, "children", JArray(items @ [ widget ])),
                            InterfaceEditing.Join(shifted @ [ string items.Length ]))
                else
                    match List.rev shifted with
                    | step :: ownerReversed ->
                        match Int32.TryParse step with
                        | true, at ->
                            let owner = List.rev ownerReversed
                            let ownerPath = InterfaceEditing.Join owner
                            let siblings = children (InterfaceEditing.WidgetAt(removed, ownerPath))
                            let before, after = siblings |> List.splitAt (min at siblings.Length)

                            struct (InterfaceEditing.SetField(removed, ownerPath, "children", JArray(before @ [ widget ] @ after)),
                                    InterfaceEditing.Join(owner @ [ string (min at siblings.Length) ]))
                        | _ -> struct (root, path)
                    | [] -> struct (root, path)
            | _ -> struct (root, path)
        | _ -> struct (root, path)

    /// Whether the widget at `path` sits in a layer, where its `x` and `y` place it.
    static member InLayer(root: Json, path: string) : bool =
        match List.rev (InterfaceEditing.Steps path) with
        | _ :: parentReversed when not (String.IsNullOrEmpty path) ->
            InterfaceEditing.TypeOf(InterfaceEditing.WidgetAt(root, InterfaceEditing.Join(List.rev parentReversed))) = "layer"
        | _ -> false

    // ── Widgets and their fields ───────────────────────────────────────────

    /// The widget types the editor can add, `repeat` included.
    static member WidgetTypes: IReadOnlyList<string> =
        InterfaceEditing.ReadOnly(UiWidgetTypes.All @ [ UiWidgetTypes.Repeat ])

    /// A new widget of `kind` with the fields it needs to show something.
    static member NewWidget(kind: string) : Json =
        let fields =
            match kind with
            | "text" -> [ "text", JString "Text" ]
            | "heading" -> [ "text", JString "Heading" ]
            | "column" -> [ "gap", JNumber 8.0; "children", JArray [] ]
            | "row" -> [ "gap", JNumber 8.0; "children", JArray [] ]
            | "grid" -> [ "columns", JNumber 2.0; "gap", JNumber 8.0; "children", JArray [] ]
            | "box" ->
                [
                    "frame", JString "slot"
                    "padding", JNumber 12.0
                    "gap", JNumber 6.0
                    "children", JArray []
                ]
            | "layer" -> [ "height", JNumber 120.0; "children", JArray [] ]
            | "spacer" -> [ "size", JNumber 12.0 ]
            | "image" -> [ "asset", JString "" ]
            | "icon" -> [ "name", JString "star" ]
            | "list" ->
                [
                    "source", JString "inventory"
                    "item",
                    JObject
                        [
                            "text", JString "{name}"
                            "detail", JString "×{quantity}"
                            "icon", JString "{id}"
                        ]
                ]
            | "slots" ->
                [
                    "source", JString "inventory"
                    "columns", JNumber 6.0
                    "slot",
                    JObject
                        [
                            "itemId", JString "{id}"
                            "quantity", JString "{quantity}"
                            "tooltip", JString "{name}"
                        ]
                ]
            | "tabs" ->
                [
                    "tabs",
                    JArray
                        [
                            JObject [ "id", JString "first"; "label", JString "First" ]
                            JObject [ "id", JString "second"; "label", JString "Second" ]
                        ]
                    "selected", JString "{local.tab || 'first'}"
                ]
            | "button" -> [ "label", JString "Button"; "action", JString "close" ]
            | "item" -> [ "itemId", JString "" ]
            | "portrait" -> [ "npcId", JString "" ]
            | "progress" -> [ "value", JString "player.energyRatio"; "label", JString "Energy" ]
            | "repeat" ->
                [
                    "source", JString "inventory"
                    "template", JObject [ "type", JString "text"; "text", JString "{name}" ]
                ]
            | _ -> []

        JObject([ "type", JString kind ] @ fields)

    static member private Field(key: string, label: string, kind: string, help: string) : WidgetField =
        {
            Key = key
            Label = label
            Kind = kind
            Options = []
            Help = help
        }

    static member private Choice(key: string, label: string, options: string list, help: string) : WidgetField =
        {
            Key = key
            Label = label
            Kind = "choice"
            Options = options
            Help = help
        }

    /// The fields the editor offers for a widget of `kind`: its own, then those every widget has.
    static member Fields(kind: string) : IReadOnlyList<WidgetField> =
        let f (key, label, fieldKind, help) =
            InterfaceEditing.Field(key, label, fieldKind, help)

        let sources = UiBindings.Sources |> List.map fst

        let source =
            InterfaceEditing.Choice("source", "Source", sources, "The rows it shows, one for each: their fields are names inside it.")

        let filter =
            f ("filter", "Only rows where", "expression", "Rows the expression holds for (quantity > 1).")

        let limit = f ("limit", "At most", "number", "How many rows to show.")
        let gap = f ("gap", "Gap", "number", "Room between its children, in pixels.")

        let padding =
            f ("padding", "Padding", "number", "Room inside its edges, in pixels.")

        let action =
            f ("action", "Action", "action", "What choosing it does: close, open:crafting, action:<id>, or an engine command as JSON.")

        let own =
            match kind with
            | "text" ->
                [
                    f ("text", "Text", "text", "Names in braces are filled in: {player.name} has {money}.")
                    InterfaceEditing.Choice("size", "Size", [ "small"; "normal"; "large" ], "Or a number of pixels in the source.")
                    f ("bold", "Bold", "flag", "")
                    f ("muted", "Muted", "flag", "The quieter text colour.")
                    f ("color", "Colour", "text", "A palette role (accent, warning) or #rrggbb.")
                    InterfaceEditing.Choice("align", "Align", [ "left"; "center"; "right" ], "Where its lines sit.")
                ]
            | "heading" -> [ f ("text", "Text", "text", "") ]
            | "column"
            | "row" -> [ gap; padding ]
            | "grid" -> [ f ("columns", "Columns", "number", ""); gap ]
            | "box" ->
                [
                    f ("frame", "Frame", "text", "A skin part (panel, slot, hud, tooltip, dialogue), an image asset's id (drawn in nine parts), or none.")
                    f ("edge", "Frame edge", "number", "Pixels of an image frame's edges that do not stretch.")
                    f ("scale", "Frame scale", "number", "Screen pixels per image pixel of the edges (1 to 8).")
                    f ("background", "Background", "text", "A palette role or #rrggbb, when there is no frame art.")
                    f ("border", "Border", "text", "A palette role or #rrggbb.")
                    f ("radius", "Corner radius", "number", "")
                    padding
                    gap
                ]
            | "layer" -> []
            | "spacer" ->
                [
                    f ("size", "Size", "number", "Pixels of empty room; with Grow it takes what is left over.")
                ]
            | "image" ->
                [
                    f ("asset", "Image", "art", "An image of the game's art.")
                    f ("frameIndex", "Frame of a sheet", "number", "0 is the first.")
                    f ("tint", "Tint", "text", "A palette role or #rrggbb.")
                    f ("opacity", "Opacity", "number", "0 to 1.")
                    action
                ]
            | "icon" ->
                [
                    f ("name", "Icon", "text", "A skin icon (money, inventory…), a built-in one (star, coin, heart…) or an item's id.")
                    f ("color", "Colour", "text", "A palette role or #rrggbb, for a built-in icon.")
                ]
            | "list" ->
                [
                    source
                    filter
                    limit
                    f ("item", "Each row", "action", "One row as JSON: text, detail, icon (an item id), action, tooltip.")
                ]
            | "slots" ->
                [
                    source
                    filter
                    limit
                    f ("columns", "Columns", "number", "")
                    f ("size", "Slot size", "number", "The side of a slot in pixels.")
                    f ("count", "Slots shown", "expression", "The number of slots, the rest drawn empty (inventory.size).")
                    f ("slot", "Each slot", "action", "One slot as JSON: itemId, quantity, action, tooltip, selected, focusAction.")
                ]
            | "tabs" ->
                [
                    f ("tabs", "Tabs", "action", "The tabs as JSON: [{ \"id\": …, \"label\": … }]. Choosing one sets local.tab.")
                    f ("selected", "Selected", "text", "The id of the selected tab: {local.tab || 'first'}.")
                ]
            | "button" ->
                [
                    f ("label", "Label", "text", "")
                    action
                    f ("primary", "Primary", "flag", "The accent look.")
                    f ("enabled", "Enabled", "flag", "A value or an expression (craftable).")
                    f ("icon", "Icon", "text", "A skin or built-in icon before the label.")
                    f ("image", "Image as its face", "art", "Art drawn as the button, in place of the themed one.")
                    f ("keycap", "Keycap", "text", "A key shown after the label: {key.interact}.")
                ]
            | "item" ->
                [
                    f ("itemId", "Item", "text", "An item's id, or {id} in a row.")
                    f ("quantity", "Quantity", "number", "")
                ]
            | "portrait" ->
                [
                    f ("npcId", "Character", "text", "A character's id, or {dialogue.npc}.")
                    f ("expression", "Expression", "text", "")
                ]
            | "progress" ->
                [
                    f ("value", "Value", "expression", "From 0 to 1: player.energyRatio.")
                    f ("label", "Label", "text", "")
                    f ("color", "Colour", "text", "A palette role or #rrggbb.")
                ]
            | "repeat" ->
                [
                    source
                    filter
                    limit
                    InterfaceEditing.Choice("layout", "Lay rows out as", [ "column"; "row"; "grid" ], "")
                    f ("columns", "Columns (grid)", "number", "")
                    gap
                ]
            | _ -> []

        let common =
            [
                f ("when", "Show when", "expression", "Left out unless this holds: quantity > 1, flag.met-mayor.")
                f ("width", "Width", "number", "Pixels; empty: its share of the row, or the column's width.")
                f ("height", "Height", "number", "Pixels; empty: what its content needs.")
                f ("grow", "Grow", "number", "Its share of the room left over in a row or column.")
                f ("fit", "Fit its content", "flag", "In a row: as wide as it needs, not a share.")
                InterfaceEditing.Choice("align", "Align across", [ "start"; "center"; "end" ], "Where it sits across its row or column; empty: stretched.")
                f ("tooltip", "Tooltip", "text", "Shown under the pointer or the focus.")
                f ("focus", "Starts focused", "flag", "Takes the keyboard and gamepad focus when the screen opens.")
                InterfaceEditing.Choice("anchor", "Anchor (in a layer)", UiAnchors.All, "Where a layer pins it.")
                f ("x", "X offset (in a layer)", "number", "")
                f ("y", "Y offset (in a layer)", "number", "")
            ]
            // A text's own `align` is where its lines sit.
            |> List.filter (fun field -> not (kind = "text" && field.Key = "align"))

        InterfaceEditing.ReadOnly(own @ common)

    /// A field's value as the text its box shows: texts as they are, the rest as JSON.
    static member FieldText(widget: Json, key: string) : string =
        match Json.tryGet key widget with
        | None
        | Some JNull -> ""
        | Some(JString text) -> text
        | Some(JBool flag) -> if flag then "true" else "false"
        | Some(JNumber _ as number) -> Json.stringify number
        | Some other -> Json.stringifyIndented other

    /// The value a field's box holds, for [`InterfaceEditing.SetField`]: empty text takes the
    /// field away; a number or yes/no where the field is one, else an expression; JSON for an
    /// action written as an object or a list.
    static member FieldValue(kind: string, text: string | null) : Json =
        match text with
        | null -> JNull
        | text when String.IsNullOrWhiteSpace text -> JNull
        | text ->
            let trimmed = text.Trim()

            match kind with
            | "number" ->
                match Double.TryParse(trimmed, Globalization.NumberStyles.Float, Globalization.CultureInfo.InvariantCulture) with
                | true, number when not (Double.IsNaN number || Double.IsInfinity number) -> JNumber number
                | _ -> JString trimmed
            | "flag" ->
                match trimmed.ToLowerInvariant() with
                | "true"
                | "yes" -> JBool true
                | "false"
                | "no" -> JBool false
                | _ -> JString trimmed
            | "action" when trimmed.StartsWith "{" || trimmed.StartsWith "[" ->
                match Json.parse trimmed with
                | Ok json -> json
                | Error _ -> JString text
            | _ -> JString text

    /// The names a screen's texts can read, with what they are (the editor's reference list).
    static member Names: IReadOnlyList<struct (string * string)> =
        InterfaceEditing.ReadOnly(UiBindings.Values |> List.map (fun (name, what) -> struct (name, what)))

    /// The sources with the fields of their rows.
    static member Sources: IReadOnlyList<struct (string * string)> =
        InterfaceEditing.ReadOnly(
            UiBindings.Sources
            |> List.map (fun (name, fields) -> struct (name, String.concat ", " fields))
        )
