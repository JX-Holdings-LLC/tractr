/// A game's own screens and controls (`UiInterface`): the templates, the checks, the expressions,
/// editing a widget tree, and what the cartridge carries.
module FarmEngine.Authoring.Tests.InterfaceTests

open System
open System.IO
open Xunit
open FarmEngine.Authoring
open FarmEngine.Authoring.Tests.TestProjects
open FarmEngine.Schemas

let private repo (parts: string list) =
    Path.Combine(Array.ofList (__SOURCE_DIRECTORY__ :: ".." :: ".." :: parts))

let private json (text: string) : Json =
    match Json.parse text with
    | Ok value -> value
    | Error message -> failwithf "test JSON: %s" message

let private screenOf (text: string) : UiScreen =
    SchemaJson.decodeUiScreen [] (json text)

let private withScreens (screens: UiScreen list) (project: GameProject) =
    project
    |> apply (
        SetInterface(
            Some
                { UiInterface.Default with
                    Screens = screens
                }
        )
    )

let private interfaceProblems (project: GameProject) =
    Problems.collect project
    |> List.filter (fun p -> p.Code.StartsWith("interface.", StringComparison.Ordinal))

let private codes (project: GameProject) =
    interfaceProblems project |> List.map (fun p -> p.Code) |> List.distinct

[<Fact>]
let ``every template is a screen the starter farm has nothing to say against`` () =
    Assert.True(InterfaceTemplates.all.Length >= 12)

    for template in InterfaceTemplates.all do
        let project = starter () |> withScreens [ template.Screen ]
        let problems = interfaceProblems project
        Assert.True(problems.IsEmpty, sprintf "%s: %s" template.Id (describe problems))
        // It survives its own JSON.
        let text = InterfaceEditing.ScreenText template.Screen
        Assert.Equal("", InterfaceEditing.ScreenError text)
        Assert.Equal(template.Screen, InterfaceEditing.ScreenOf text)

    // The genre's menus are all there, each in place of its built-in screen.
    let replaced =
        InterfaceTemplates.all
        |> List.choose (fun template -> template.Screen.Replaces)
        |> List.distinct

    // The goals panel has no template yet: screens have no source for collections and bundles.
    for slot in UiScreenSlots.All |> List.filter (fun slot -> slot <> UiScreenSlots.Goals) do
        Assert.Contains(slot, replaced)

    Assert.Equal(
        InterfaceTemplates.all.Length,
        InterfaceTemplates.all
        |> List.map (fun t -> t.Id)
        |> List.distinct
        |> List.length
    )

[<Fact>]
let ``a template is added under a free id and replaced, moved and removed as one edit each`` () =
    let project = starter ()
    let first = InterfaceEditing.FromTemplate(project, "backpack-grid")
    Assert.Equal("backpack", first.Id)

    let project =
        project |> apply (InterfaceEditing.UpsertScreen(project, first.Id, first))

    let second = InterfaceEditing.FromTemplate(project, "backpack-list")
    Assert.Equal("backpack-2", second.Id)

    let project =
        project |> apply (InterfaceEditing.UpsertScreen(project, second.Id, second))

    Assert.Equal<string list>([ "backpack"; "backpack-2" ], InterfaceEditing.Screens project |> Seq.map (fun s -> s.Id) |> List.ofSeq)
    // Two screens in place of the inventory: the first is shown, and Problems says so.
    Assert.Contains("interface.duplicateSlot", codes project)

    let moved =
        project |> apply (InterfaceEditing.MoveScreen(project, "backpack-2", -1))

    Assert.Equal("backpack-2", (InterfaceEditing.Screens moved).[0].Id)
    // Replacing by id renames.
    let renamed =
        project
        |> apply (InterfaceEditing.UpsertScreen(project, "backpack-2", { second with Id = "sack" }))

    Assert.Equal<string list>([ "backpack"; "sack" ], InterfaceEditing.Screens renamed |> Seq.map (fun s -> s.Id) |> List.ofSeq)
    // Removing the last screen leaves no interface at all.
    let one = project |> apply (InterfaceEditing.RemoveScreen(project, "backpack-2"))
    let none = one |> apply (InterfaceEditing.RemoveScreen(one, "backpack"))
    Assert.Equal(None, none.Interface)

    Assert.Throws<ArgumentException>(fun () -> InterfaceEditing.FromTemplate(project, "nope") |> ignore)
    |> ignore

[<Fact>]
let ``expressions read as the game reads them`` () =
    let names (text: string) =
        match ScreenExpressions.names text with
        | Ok found -> found
        | Error message -> failwith message

    Assert.Equal<string list>([ "player.money"; "player.name" ], names "player.money >= 100 && player.name == 'Ada'")
    Assert.Equal<string list>([ "quantity"; "local.tab" ], names "quantity > 1 && local.tab == \"tools\"")
    // Ids keep their hyphens and colons; a minus needs spaces.
    Assert.Equal<string list>([ "flag.county-fair:open" ], names "!flag.county-fair:open || false")
    Assert.Equal<string list>([ "a"; "b" ], names "a - b")
    Assert.Equal<string list>([ "a-b" ], names "a-b")
    Assert.Equal<string list>([ "count.3-day-pass" ], names "count.3-day-pass * 2.5")
    Assert.Equal<string list>([ "3-day-pass" ], names "3-day-pass")
    Assert.Equal<string list>([ "quantity" ], names "{quantity > 1}")
    Assert.Equal<string list>([], names "")
    Assert.Equal<string list>([], names "(1 + 2) * 3 % 5 == -4")

    let fails (text: string) (part: string) =
        match ScreenExpressions.names text with
        | Ok _ -> failwithf "%s reads" text
        | Error message -> Assert.Contains(part, message)

    fails "1 +" "ends early"
    fails "(1" "bracket"
    fails "1 2" "more than one"
    // As deep as the game reads (screen_bind::MAX_NESTING), and no deeper: no stack overflow.
    let nested n =
        String.replicate n "(" + "1" + String.replicate n ")"

    Assert.Equal<string list>([], names (nested (ScreenExpressions.MaxNesting - 1)))
    fails (nested ScreenExpressions.MaxNesting) "nested too deeply"
    fails (nested 100_000) "nested too deeply"
    fails (String.replicate 100_000 "!" + "1") "nested too deeply"
    fails "'open" "no end"
    fails "a ? b" "unexpected"
    fails ")" "unexpected"

    Assert.Equal(Ok [ "a"; "c" ], ScreenExpressions.inText "{a} of {{b}} {c}")
    Assert.Equal(Ok [ "player.name"; "money" ], ScreenExpressions.namesInText "{player.name}: {money}")
    Assert.True((ScreenExpressions.inText "{open").IsError)

[<Fact>]
let ``problems say what a screen gets wrong`` () =
    let broken =
        screenOf
            """
            { "id": "broken", "title": "Broken {player.gold}", "frame": "missing-frame", "root": { "type": "column", "children": [
                { "type": "carousel" },
                { "type": "text", "text": "{quantity}" },
                { "type": "text", "text": "{1 +}" },
                { "type": "repeat", "source": "pockets", "template": { "type": "divider" } },
                { "type": "repeat", "source": "inventory" },
                { "type": "slots", "source": "inventory", "slot": { "itemId": "{id}", "selected": "index == local.picked", "tooltip": "{hearts}" } },
                { "type": "button", "label": "Dance", "action": "dance" },
                { "type": "button", "label": "Open", "action": "open:nowhere" },
                { "type": "button", "label": "Run", "action": "action:missing-action" },
                { "type": "button", "label": "Fly", "action": { "type": "teleportHome" } },
                { "type": "button", "label": "Shell", "action": "shell:reboot" },
                { "type": "button", "label": "No action" },
                { "type": "image", "asset": "missing-art" },
                { "type": "item", "itemId": "no-such-item" },
                { "type": "text", "text": "{count.no-such-item} {key.jump} {property.heat}" },
                { "type": "icon", "name": "sparkle" },
                { "type": "divider", "anchor": "middle" }
            ] } }
            """

    let found = starter () |> withScreens [ broken ] |> codes

    for code in
        [
            "interface.unknownWidget"
            "interface.unknownName"
            "interface.expression"
            "interface.unknownSource"
            "interface.widget"
            "interface.unknownAction"
            "interface.unknownScreen"
            "interface.unknownActionId"
            "interface.unknownShell"
            "interface.missingArt"
            "interface.unknownItem"
            "interface.unknownControl"
            "interface.unknownProperty"
            "interface.unknownIcon"
            "interface.unknownAnchor"
        ] do
        Assert.Contains(code, found)

    // A row's fields are names only inside its own repeat, slots or list: `quantity` outside one
    // and `hearts` in an inventory slot are both unknown.
    let unknown =
        starter ()
        |> withScreens [ broken ]
        |> interfaceProblems
        |> List.filter (fun p -> p.Code = "interface.unknownName")
        |> List.map (fun p -> p.Message)
        |> String.concat " "

    Assert.Contains("'quantity'", unknown)
    Assert.Contains("'hearts'", unknown)
    Assert.Contains("'player.gold'", unknown)
    Assert.DoesNotContain("'index'", unknown)
    Assert.DoesNotContain("'local.picked'", unknown)
    // What blocks nothing in the game is a warning; a screen the game cannot draw is an error.
    let problems = starter () |> withScreens [ broken ] |> interfaceProblems
    Assert.Contains(problems, fun p -> p.Code = "interface.unknownWidget" && p.Severity = Severity.Error)
    Assert.Contains(problems, fun p -> p.Code = "interface.unknownName" && p.Severity = Severity.Warning)
    Assert.All(problems, fun p -> Assert.Equal(Some NavigationTarget.Interface, p.Target))

[<Fact>]
let ``problems hold screens to their kind, their slot and their keys`` () =
    let screen (text: string) = screenOf text

    let project =
        starter ()
        |> withScreens
            [
                screen """{ "id": "a", "title": "A", "replaces": "hud", "root": { "type": "divider" } }"""
                screen """{ "id": "b", "title": "B", "kind": "overlay", "replaces": "shop", "hotkey": "b", "root": { "type": "divider" } }"""
                screen
                    """{ "id": "a", "title": "A2", "kind": "window", "replaces": "cellar", "anchor": "middle", "button": "paddle", "root": { "type": "divider" } }"""
                screen """{ "id": "inventory", "title": "Reserved", "hotkey": "k", "root": { "type": "divider" } }"""
                screen """{ "id": "c", "title": "C", "hotkey": "K", "visibleWhen": "player.money > 5", "root": { "type": "divider" } }"""
                screen """{ "id": "d", "title": "D" }"""
                screen
                    """{ "id": "front", "title": "", "replaces": "title", "root": { "type": "column", "children": [
                         { "type": "text", "text": "{game.title} {player.money}" },
                         { "type": "button", "label": "{tr.title.newGame}", "action": "shell:newGame" },
                         { "type": "button", "label": "Eat", "action": { "type": "useItem", "itemId": "x" } } ] } }"""
                screen """{ "id": "coded", "title": "Coded", "script": "ledger" }"""
                screen """{ "id": "paused", "title": "", "replaces": "pause", "script": "ledger" }"""
            ]

    let found = codes project

    for code in
        [
            "interface.slotKind"
            "interface.duplicateScreen"
            "interface.unknownKind"
            "interface.unknownSlot"
            "interface.unknownAnchor"
            "interface.unknownButton"
            "interface.reservedId"
            "interface.overlayKey"
            "interface.keyClash"
            "interface.visibleWhen"
            "interface.noRoot"
            "interface.shellName"
            "interface.shellAction"
            "interface.unknownScript"
            "interface.shellScript"
        ] do
        Assert.Contains(code, found)

    // A script the project has is known by the name it gives api.screen.
    let scripted =
        { project with
            Scripts =
                Some
                    [
                        { ProjectScript.Default with
                            Id = "ui"
                            Source = "api.screen('ledger', { draw: () => ({ type: 'divider' }) });"
                        }
                    ]
        }
        |> withScreens [ screen """{ "id": "coded", "title": "Coded", "script": "ledger" }""" ]

    Assert.Empty(interfaceProblems scripted)

[<Fact>]
let ``problems check the game's own controls`` () =
    let input (id: string) (keys: string list) (action: string) =
        { UiInputAction.Default with
            Id = id
            Label = id
            Keys = keys
            Action = Some(json action)
        }

    let controls =
        { UiControls.Default with
            Keyboard = [ "inventory", [ "tab" ]; "jump", [ "space" ]; "menu", [] ]
            Gamepad = [ "west", "inventory"; "paddle", "sleep"; "north", "fly" ]
            Inputs =
                [
                    input "nap" [ "n" ] """{ "type": "sleep" }"""
                    input "nap" [ "n" ] "\"toggle:almanac\""
                    input "idle" [] "\"close\""
                    input "doze" [ "N" ] """{ "type": "sleep" }"""
                    { input "empty" [ "u" ] "null" with
                        Action = None
                    }
                ]
        }

    let project = starter ()
    let project = project |> apply (InterfaceEditing.SetControls(project, controls))
    let found = codes project

    for code in
        [
            "interface.unknownControl"
            "interface.noMenuKey"
            "interface.unknownButton"
            "interface.duplicateInput"
            "interface.noKey"
            "interface.action"
            "interface.unknownScreen"
            "interface.keyClash"
        ] do
        Assert.Contains(code, found)

    // Sound controls raise nothing, and empty controls are no controls.
    let fine =
        InterfaceEditing.WithKeys(UiControls.Default, "inventory", "Tab, B")
        |> fun c -> InterfaceEditing.WithGamepad(c, "west", "inventory")
        |> fun c -> InterfaceEditing.WithInput(c, "nap", input "nap" [ "n" ] """{ "type": "sleep" }""")

    let project = starter ()
    let withControls = project |> apply (InterfaceEditing.SetControls(project, fine))
    Assert.Empty(interfaceProblems withControls)
    Assert.Equal<string list>([ "tab"; "b" ], (InterfaceEditing.Controls withControls).Keyboard |> List.head |> snd)
    Assert.Equal("tab, b", InterfaceEditing.KeysOf(fine, "inventory"))
    Assert.Equal("", InterfaceEditing.KeysOf(fine, "sleep"))
    Assert.Equal("none", InterfaceEditing.KeysOf(InterfaceEditing.WithKeys(fine, "sleep", "none"), "sleep"))
    Assert.Equal<string list>([ "e"; " " ], InterfaceEditing.ParseKeys "E, Space; e")
    Assert.Equal("e, space", InterfaceEditing.KeysText [ "e"; " " ])
    Assert.Equal("none", InterfaceEditing.GamepadOf(InterfaceEditing.WithGamepad(fine, "north", "none"), "north"))

    let cleared =
        InterfaceEditing.WithoutInput(InterfaceEditing.WithGamepad(InterfaceEditing.WithKeys(fine, "inventory", ""), "west", null), "nap")

    Assert.Equal(UiControls.Default, cleared)
    Assert.Equal(None, (withControls |> apply (InterfaceEditing.SetControls(withControls, cleared))).Interface)

    for action in UiControlActions.All do
        Assert.NotEqual<string>("", InterfaceEditing.BuiltinKeys action)

[<Fact>]
let ``a widget tree is edited by path`` () =
    let root = InterfaceEditing.NewWidget "column"

    let struct (root, text) =
        InterfaceEditing.AddWidget(root, "", InterfaceEditing.NewWidget "text")

    Assert.Equal("0", text)

    let struct (root, row) =
        InterfaceEditing.AddWidget(root, "", InterfaceEditing.NewWidget "row")

    Assert.Equal("1", row)

    let struct (root, button) =
        InterfaceEditing.AddWidget(root, row, InterfaceEditing.NewWidget "button")

    Assert.Equal("1/0", button)
    // Adding at a widget that holds nothing puts the new one after it.
    let struct (root, second) =
        InterfaceEditing.AddWidget(root, button, InterfaceEditing.NewWidget "icon")

    Assert.Equal("1/1", second)

    let struct (root, repeat) =
        InterfaceEditing.AddWidget(root, "", json """{ "type": "repeat", "source": "quests" }""")

    let struct (root, template) =
        InterfaceEditing.AddWidget(root, repeat, InterfaceEditing.NewWidget "text")

    Assert.Equal("2/template", template)

    let outline =
        InterfaceEditing.Outline root
        |> Seq.map (fun r -> r.Path, r.Depth, r.Label)
        |> List.ofSeq

    Assert.Equal<(string * int * string) list>(
        [
            "", 0, "column"
            "0", 1, "text \"Text\""
            "1", 1, "row"
            "1/0", 2, "button \"Button\""
            "1/1", 2, "icon \"star\""
            "2", 1, "repeat \"quests\""
            "2/template", 2, "text \"Text\""
        ],
        outline
    )

    Assert.True(InterfaceEditing.IsContainer(root, "1"))
    Assert.False(InterfaceEditing.IsContainer(root, "0"))
    // Fields: set, changed in place, taken away.
    let root = InterfaceEditing.SetField(root, "1/0", "label", JString "Close")

    let root =
        InterfaceEditing.SetField(root, "1/0", "primary", InterfaceEditing.FieldValue("flag", "yes"))

    let root =
        InterfaceEditing.SetField(root, "1/0", "width", InterfaceEditing.FieldValue("number", "120"))

    let root =
        InterfaceEditing.SetField(root, "1/0", "enabled", InterfaceEditing.FieldValue("flag", "player.money > 5"))

    let root =
        InterfaceEditing.SetField(root, "1/0", "action", InterfaceEditing.FieldValue("action", """{ "type": "sleep" }"""))

    let button = InterfaceEditing.WidgetAt(root, "1/0")
    Assert.Equal("Close", InterfaceEditing.FieldText(button, "label"))
    Assert.Equal("true", InterfaceEditing.FieldText(button, "primary"))
    Assert.Equal("120", InterfaceEditing.FieldText(button, "width"))
    Assert.Equal("player.money > 5", InterfaceEditing.FieldText(button, "enabled"))
    Assert.Equal(Some(JObject [ "type", JString "sleep" ]), Json.tryGet "action" button)
    Assert.Equal("", InterfaceEditing.FieldText(button, "tooltip"))

    let root =
        InterfaceEditing.SetField(root, "1/0", "width", InterfaceEditing.FieldValue("number", ""))

    Assert.False(Json.has "width" (InterfaceEditing.WidgetAt(root, "1/0")))
    // Moving and removing.
    let struct (root, moved) = InterfaceEditing.MoveWidget(root, "1/0", 1)
    Assert.Equal("1/1", moved)
    Assert.Equal("Close", InterfaceEditing.FieldText(InterfaceEditing.WidgetAt(root, "1/1"), "label"))
    let struct (same, stayed) = InterfaceEditing.MoveWidget(root, "1/1", 1)
    Assert.Equal((root, "1/1"), (same, stayed))
    let root = InterfaceEditing.RemoveAt(root, "1/0")
    Assert.Equal("button \"Close\"", (InterfaceEditing.Outline root).[3].Label)
    Assert.Equal(root, InterfaceEditing.RemoveAt(root, ""))
    Assert.Equal(JNull, InterfaceEditing.WidgetAt(root, "7/2"))
    // A root that holds nothing is wrapped when a second widget joins it.
    let struct (wrapped, path) =
        InterfaceEditing.AddWidget(InterfaceEditing.NewWidget "text", "", InterfaceEditing.NewWidget "button")

    Assert.Equal("1", path)
    Assert.Equal(3, (InterfaceEditing.Outline wrapped).Count)
    // The tree it made is a screen the checks accept.
    let screen =
        InterfaceEditing.WithRoot(
            { UiScreen.Default with
                Id = "made"
                Title = "Made"
            },
            root
        )

    Assert.Empty(starter () |> withScreens [ screen ] |> interfaceProblems)

[<Fact>]
let ``every widget the editor adds checks out and has its fields`` () =
    for kind in InterfaceEditing.WidgetTypes do
        let widget = InterfaceEditing.NewWidget kind
        let fields = InterfaceEditing.Fields kind
        Assert.True(fields.Count >= 10, kind)
        Assert.Equal(fields.Count, fields |> Seq.map (fun f -> f.Key) |> Seq.distinct |> Seq.length)

        for field in fields do
            Assert.Contains(field.Kind, [ "text"; "number"; "flag"; "choice"; "action"; "art"; "expression" ])
            Assert.Equal(field.Kind = "choice", not field.Options.IsEmpty)

        // Only an image is incomplete: it needs art of the game.
        let screen =
            InterfaceEditing.WithRoot(
                { UiScreen.Default with
                    Id = "one"
                    Title = "One"
                },
                widget
            )

        let found = starter () |> withScreens [ screen ] |> codes
        let expected = if kind = "image" then [ "interface.missingArt" ] else []

        Assert.Equal<string list>(expected, found)

    Assert.Equal(UiBindings.Values.Length, InterfaceEditing.Names.Count)
    Assert.Equal(UiBindings.Sources.Length, InterfaceEditing.Sources.Count)

[<Fact>]
let ``the cartridge carries the interface and the art its screens draw`` () =
    let art (id: string) =
        { CustomAsset.Default with
            Id = id
            Name = id
            Type = CustomAssetTypes.Art
            DataUrl = "data:image/png;base64,AAAA"
            Width = Some 12.0
            Height = Some 12.0
        }

    let screen =
        screenOf
            """{ "id": "cargo", "title": "Cargo", "replaces": "inventory", "frame": "cargo-frame", "root": { "type": "column", "children": [
                 { "type": "image", "asset": "cargo-banner" },
                 { "type": "button", "label": "", "image": "cargo-button", "action": "close" } ] } }"""

    let project = starter ()

    let project =
        { project with
            CustomAssets =
                project.CustomAssets
                @ [ art "cargo-frame"; art "cargo-banner"; art "cargo-button"; art "unused-art" ]
        }
        |> withScreens [ screen ]

    Assert.Empty(interfaceProblems project)
    let presentation = CartridgeCompiler.PresentationSection project
    let carried = presentation |> Json.get "interface" |> Json.get "screens"
    Assert.Equal(JArray [ SchemaJson.encodeUiScreen screen ], carried)

    let shipped =
        match Json.get "customAssets" presentation with
        | JArray assets -> assets |> List.choose (Json.get "id" >> Json.asString)
        | _ -> []

    for id in [ "cargo-frame"; "cargo-banner"; "cargo-button" ] do
        Assert.Contains(id, shipped)

    Assert.DoesNotContain("unused-art", shipped)
    // A font is no art for a screen.
    let font =
        { art "cargo-frame" with
            Type = CustomAssetTypes.Font
        }

    let wrong =
        { project with
            CustomAssets =
                project.CustomAssets
                |> List.map (fun a -> if a.Id = "cargo-frame" then font else a)
        }

    Assert.Contains("interface.notArt", codes wrong)
    // Without an interface the cartridge says nothing of one.
    Assert.Equal(None, Json.tryGet "interface" (CartridgeCompiler.PresentationSection(starter ())))

/// What Rust's side of the interface reads to stay in step (`crates/farm-ui` tests): the
/// vocabularies, and every template as the game gets it.
let private vocabulary () : Json =
    let strings (items: string list) = JArray(items |> List.map JString)

    JObject
        [
            "widgetTypes", strings UiWidgetTypes.All
            "screenKinds", strings UiScreenKinds.All
            "screenSlots", strings UiScreenSlots.All
            "anchors", strings UiAnchors.All
            "gamepadButtons", strings UiGamepadButtons.All
            "controlActions", strings UiControlActions.All
            "icons", strings UiIcons.All
            "screenActions", strings UiScreenActions.All
            "shellActions", strings UiShellActions.All
            "commands", strings UiCommands.All
            "values", strings (UiBindings.Values |> List.map fst)
            "sources", JObject(UiBindings.Sources |> List.map (fun (name, fields) -> name, strings fields))
            "builtinKeys",
            JObject(
                UiControlActions.All
                |> List.map (fun action -> action, JString(InterfaceEditing.BuiltinKeys action))
            )
            "templates",
            JArray(
                InterfaceTemplates.all
                |> List.map (fun template ->
                    JObject
                        [
                            "id", JString template.Id
                            "screen", SchemaJson.encodeUiScreen template.Screen
                        ])
            )
        ]

[<Fact>]
let ``the interface vocabulary Rust checks is current`` () =
    let path = repo [ "fixtures"; "interface"; "vocabulary.json" ]
    let text = Json.stringifyIndented (vocabulary ()) + "\n"

    if Environment.GetEnvironmentVariable "FARM_RECORD_PARITY" = "1" then
        Directory.CreateDirectory(Path.GetDirectoryName path) |> ignore
        File.WriteAllText(path, text)

    Assert.True(
        File.Exists path && File.ReadAllText path = text,
        "stale fixtures/interface/vocabulary.json (rerun with FARM_RECORD_PARITY=1, then cargo test -p farm-ui interface_vocabulary)"
    )

[<Fact>]
let ``a widget dragged in the outline moves before a row or into a container`` () =
    let text (label: string) =
        JObject [ "type", JString "text"; "text", JString label ]

    let root =
        JObject
            [
                "type", JString "column"
                "children",
                JArray
                    [
                        text "A"
                        JObject [ "type", JString "row"; "children", JArray [ text "B"; text "C" ] ]
                        text "D"
                        JObject [ "type", JString "layer"; "children", JArray [ text "E" ] ]
                    ]
            ]

    // Before a later sibling: the rows after it move up as it leaves.
    let struct (moved, path) = InterfaceEditing.MoveWidgetTo(root, "0", "2", false)
    Assert.Equal("1", path)
    Assert.Equal("text \"A\"", InterfaceEditing.Outline(moved).[4].Label)
    Assert.Equal("D", InterfaceEditing.FieldText(InterfaceEditing.WidgetAt(moved, "2"), "text"))
    // Into a container, at its end, from inside another one.
    let struct (moved, path) = InterfaceEditing.MoveWidgetTo(root, "1/0", "3", true)
    Assert.Equal("3/1", path)
    Assert.Equal("B", InterfaceEditing.FieldText(InterfaceEditing.WidgetAt(moved, "3/1"), "text"))
    Assert.Equal("C", InterfaceEditing.FieldText(InterfaceEditing.WidgetAt(moved, "1/0"), "text"))
    // Out of a container, before a row of the root, when a sibling before it shifts its target.
    let struct (moved, path) = InterfaceEditing.MoveWidgetTo(root, "0", "1/1", false)
    Assert.Equal("0/1", path)
    Assert.Equal("A", InterfaceEditing.FieldText(InterfaceEditing.WidgetAt(moved, "0/1"), "text"))
    // "inside" a widget that holds nothing means before it.
    let struct (_, path) = InterfaceEditing.MoveWidgetTo(root, "3/0", "2", true)
    Assert.Equal("2", path)
    // Never the root, never into itself.
    let struct (same, path) = InterfaceEditing.MoveWidgetTo(root, "", "2", false)
    Assert.Equal((root, ""), (same, path))
    let struct (same, path) = InterfaceEditing.MoveWidgetTo(root, "1", "1/0", true)
    Assert.Equal((root, "1"), (same, path))

[<Fact>]
let ``a widget in a layer is placed by its x and y`` () =
    let root =
        JObject
            [
                "type", JString "column"
                "children",
                JArray
                    [
                        JObject [ "type", JString "text"; "text", JString "A" ]
                        JObject
                            [
                                "type", JString "layer"
                                "children", JArray [ JObject [ "type", JString "icon" ] ]
                            ]
                    ]
            ]

    Assert.True(InterfaceEditing.InLayer(root, "1/0"))
    Assert.False(InterfaceEditing.InLayer(root, "0"))
    Assert.False(InterfaceEditing.InLayer(root, ""))
