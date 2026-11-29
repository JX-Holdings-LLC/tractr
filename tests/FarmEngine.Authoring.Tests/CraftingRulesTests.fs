/// Crafting rules (#246) in the authoring core: flexible ingredients (a tag, alternatives, a
/// lowest quality), catalysts, fuel, output quality and machine production queues: their JSON,
/// checks, content graph, clean-up and what the cartridge carries.
module FarmEngine.Authoring.Tests.CraftingRulesTests

open Xunit
open FarmEngine.Authoring
open FarmEngine.Schemas
open FarmEngine.Authoring.Tests.TestProjects

let private codes (prefix: string) (project: GameProject) =
    Problems.collect project
    |> List.filter (fun p -> p.Code.StartsWith(prefix, System.StringComparison.Ordinal))

let private has (code: string) (project: GameProject) : Problem =
    match Problems.collect project |> List.tryFind (fun p -> p.Code = code) with
    | Some problem -> problem
    | None -> failwithf "expected %s in %A" code (Problems.collect project |> List.map (fun p -> p.Code, p.Message))

let private item id tags =
    { Item.Default with
        Id = id
        Name = id
        Type = ItemTypes.Material
        Stackable = true
        MaxStack = 99.0
        Value = 10.0
        Tags = tags
    }

let private one (itemId: string) =
    { RecipeIngredient.Default with
        ItemId = itemId
        Quantity = 1.0
    }

let private tagged (tag: string) =
    { RecipeIngredient.Default with
        Tag = Some tag
        Quantity = 1.0
    }

/// Fruit to press into juice: any fruit (by tag) of silver or better, coal or charcoal burnt, a
/// press held, juice as good as the fruit was.
let private juice =
    { RecipeDefinition.Default with
        Id = "recipe-juice"
        Name = "Juice"
        Inputs =
            [
                { tagged "fruit" with
                    MinQuality = Some CropQualities.Silver
                }
            ]
        Outputs = [ one "juice" ]
        Fuel =
            Some
                [
                    { one "coal" with
                        AnyOf = Some [ "charcoal" ]
                    }
                ]
        Catalysts = Some [ one "press" ]
        OutputQuality = Some OutputQualities.Highest
    }

let private withCrafting (recipes: RecipeDefinition list) (project: GameProject) =
    { project with
        Items =
            project.Items
            @ [
                item "apple" (Some [ "fruit" ])
                item "pear" (Some [ "fruit" ])
                item "juice" None
                item "coal" None
                item "charcoal" None
                item "press" None
            ]
        Recipes = project.Recipes @ recipes
    }

let private selling (itemIds: string list) (project: GameProject) =
    match project.Shops with
    | shop :: rest ->
        { project with
            Shops =
                { shop with
                    Stock =
                        shop.Stock
                        @ (itemIds
                           |> List.map (fun id ->
                               { ShopStockEntry.Default with
                                   ItemId = id
                               }))
                }
                :: rest
        }
    | [] -> failwith "the starter has a shop"

let private roundTrip (decode: Path -> Json -> 'T) (encode: 'T -> Json) (value: 'T) =
    match Decode.run decode (encode value) with
    | Ok decoded -> Assert.Equal<'T>(value, decoded)
    | Error message -> failwith message

// ── JSON ─────────────────────────────────────────────────────────────────────

[<Fact>]
let ``the crafting rule fields round-trip and are left out when unset`` () =
    let recipe =
        { juice with
            Unlock =
                Some
                    { RecipeUnlock.Default with
                        Conditions = Some [ EventCondition.Flag { Flag = "orchard-open"; Value = true } ]
                    }
        }

    roundTrip SchemaJson.decodeRecipeDefinition SchemaJson.encodeRecipeDefinition recipe
    let json = SchemaJson.encodeRecipeDefinition recipe

    for key in [ "catalysts"; "fuel"; "outputQuality"; "unlock" ] do
        Assert.True(Json.has key json, key)

    let input =
        match Json.get "inputs" json with
        | JArray [ input ] -> input
        | other -> failwithf "%A" other

    Assert.Equal(JString "fruit", Json.get "tag" input)
    Assert.Equal(JString "silver", Json.get "minQuality" input)
    Assert.Equal(JString "", Json.get "itemId" input)
    Assert.Equal(JArray [ JString "charcoal" ], Json.get "anyOf" (Json.get "fuel" json |> Json.elements "fuel" |> List.head))

    let plain = SchemaJson.encodeRecipeDefinition RecipeDefinition.Default

    for key in [ "catalysts"; "fuel"; "outputQuality" ] do
        Assert.False(Json.has key plain, key)

    let ingredient = SchemaJson.encodeRecipeIngredient (one "apple")

    for key in [ "tag"; "anyOf"; "minQuality"; "quality" ] do
        Assert.False(Json.has key ingredient, key)

    let machineType =
        { MachineTypeDefinition.Default with
            Id = "press"
            Queue = Some 3.0
            OutputCapacity = Some 12.0
        }

    roundTrip SchemaJson.decodeMachineTypeDefinition SchemaJson.encodeMachineTypeDefinition machineType
    Assert.Equal(JNumber 3.0, Json.get "queue" (SchemaJson.encodeMachineTypeDefinition machineType))
    Assert.Equal(JNumber 12.0, Json.get "outputCapacity" (SchemaJson.encodeMachineTypeDefinition machineType))

    let machine =
        { TileMachine.Default with
            TypeId = "press"
            Processing =
                Some
                    {
                        RecipeId = "recipe-juice"
                        CompletesAtMinute = 600.0
                        Quality = Some CropQualities.Gold
                    }
            Output =
                Some
                    [
                        { one "juice" with
                            Quality = Some CropQualities.Gold
                        }
                    ]
            Queue =
                Some
                    [
                        {
                            RecipeId = "recipe-juice"
                            Minutes = 90.5
                            Quality = None
                        }
                    ]
        }

    roundTrip SchemaJson.decodeTileMachine SchemaJson.encodeTileMachine machine

    let queued =
        match Json.get "queue" (SchemaJson.encodeTileMachine machine) with
        | JArray [ job ] -> job
        | other -> failwithf "%A" other

    Assert.Equal(JNumber 90.5, Json.get "minutes" queued)
    Assert.False(Json.has "quality" queued)

[<Fact>]
let ``a project using crafting rules needs the version that knows them`` () =
    let project = starter ()
    Assert.Equal(project.SchemaVersion, ProjectVersion.required project)
    let crafting = project |> withCrafting [ juice ]
    Assert.Equal(ProjectSchema.CurrentProjectSchemaVersion, ProjectVersion.required crafting)

    let queued =
        { project with
            MachineTypes =
                project.MachineTypes
                @ [
                    { MachineTypeDefinition.Default with
                        Id = "press"
                        Queue = Some 2.0
                    }
                ]
        }

    Assert.Equal(ProjectSchema.CurrentProjectSchemaVersion, ProjectVersion.required queued)

// ── Problems ─────────────────────────────────────────────────────────────────

[<Fact>]
let ``a valid flexible recipe has no recipe problems`` () =
    let project = starter () |> withCrafting [ juice ]
    Assert.Empty(codes "recipe." project)

[<Fact>]
let ``flexible ingredients must name something the game has`` () =
    let project = starter () |> withCrafting []

    let withRecipe (recipe: RecipeDefinition) =
        { project with
            Recipes = project.Recipes @ [ recipe ]
        }

    // Nothing named: no item, tag or alternatives.
    let empty =
        has
            "recipe.emptyIngredient"
            (withRecipe
                { juice with
                    Inputs = [ { one "" with Quantity = 2.0 } ]
                })

    Assert.Equal(sprintf "recipes[%d].inputs[0].itemId" project.Recipes.Length, empty.Path)
    Assert.Equal(Severity.Error, empty.Severity)
    // A tag or alternatives without an item is not a missing item "".
    Assert.DoesNotContain(codes "recipe." (withRecipe juice), fun p -> p.Code = "recipe.unknownInput")
    // Alternatives, fuel and catalysts name items that exist.
    let ghostly =
        { juice with
            Inputs =
                [
                    { one "apple" with
                        AnyOf = Some [ "ghost-fruit" ]
                    }
                ]
            Fuel = Some [ one "ghost-coal" ]
            Catalysts =
                Some
                    [
                        { tagged "fruit" with
                            AnyOf = Some [ "ghost-press" ]
                        }
                    ]
        }

    let broken = withRecipe ghostly
    Assert.EndsWith(".inputs[0].anyOf[0]", (has "recipe.unknownInput" broken).Path)
    Assert.EndsWith(".fuel[0].itemId", (has "recipe.unknownFuel" broken).Path)
    Assert.EndsWith(".catalysts[0].anyOf[0]", (has "recipe.unknownCatalyst" broken).Path)
    Assert.True((codes "recipe." broken) |> List.forall (fun p -> p.Severity = Severity.Error))
    // A tag no item carries.
    Assert.EndsWith(
        ".inputs[0].tag",
        (has
            "recipe.unknownTag"
            (withRecipe
                { juice with
                    Inputs = [ tagged "berry" ]
                }))
            .Path
    )
    // Qualities are tiers of the game; the output rule is a rule or a tier.
    let badQuality =
        { juice with
            Inputs =
                [
                    { tagged "fruit" with
                        MinQuality = Some "platinum"
                    }
                ]
            Outputs =
                [
                    { one "juice" with
                        Quality = Some "diamond"
                    }
                ]
            OutputQuality = Some "best"
        }

    let qualities = codes "recipe." (withRecipe badQuality)

    Assert.Equal(
        2,
        qualities
        |> List.filter (fun p -> p.Code = "recipe.unknownQuality")
        |> List.length
    )

    Assert.Contains(qualities, fun p -> p.Code = "recipe.unknownOutputQuality" && p.Path.EndsWith ".outputQuality")

    Assert.Empty(
        codes
            "recipe.unknownOutputQuality"
            (withRecipe
                { juice with
                    OutputQuality = Some CropQualities.Gold
                })
    )
    // A tag on an output means nothing to the game.
    has
        "recipe.flexibleOutput"
        (withRecipe
            { juice with
                Outputs = [ { one "juice" with Tag = Some "fruit" } ]
            })
    |> ignore

[<Fact>]
let ``recipe unlock conditions are checked like other conditions`` () =
    let recipe =
        { juice with
            Unlock =
                Some
                    { RecipeUnlock.Default with
                        Conditions =
                            Some
                                [
                                    EventCondition.Flag
                                        {
                                            Flag = "nobody-sets-this"
                                            Value = true
                                        }
                                ]
                    }
        }

    let project = starter () |> withCrafting [ recipe ]
    let problem = has "recipe.conditionUnknownFlag" project
    Assert.EndsWith(".unlock.conditions[0].flag", problem.Path)

[<Fact>]
let ``machine queues and output capacity stay within what the game holds`` () =
    let project = starter ()

    let withMachine (machine: MachineTypeDefinition) =
        { project with
            MachineTypes = project.MachineTypes @ [ machine ]
        }

    let press =
        { MachineTypeDefinition.Default with
            Id = "press"
            Name = "Press"
            ItemId = project.Items |> List.tryHead |> Option.map (fun i -> i.Id)
            Queue = Some 3.0
            OutputCapacity = Some 10.0
        }

    let fine = withMachine press
    Assert.Empty(codes "machineType.queue" fine)
    Assert.Empty(codes "machineType.outputCapacity" fine)

    for queue in [ -1.0; 100.0 ] do
        Assert.Equal(Severity.Error, (has "machineType.queue" (withMachine { press with Queue = Some queue })).Severity)

    Assert.Empty(codes "machineType.queue" (withMachine { press with Queue = Some 99.0 }))
    Assert.Equal(Severity.Error, (has "machineType.outputCapacity" (withMachine { press with OutputCapacity = Some 0.0 })).Severity)

// ── Content graph ────────────────────────────────────────────────────────────

[<Fact>]
let ``a tag ingredient is obtainable when any item carrying the tag is`` () =
    let recipe =
        { RecipeDefinition.Default with
            Id = "recipe-juice"
            Name = "Juice"
            Inputs = [ tagged "fruit" ]
            Outputs = [ one "juice" ]
        }

    let project = starter () |> withCrafting [ recipe ]
    // Nobody gives fruit yet: the juice cannot be had, and the recipe is gated.
    let graph = ContentGraph.ofProject project
    Assert.False(graph.Obtainable.Contains(GraphKinds.Item, "juice"))
    Assert.Contains(codes "graph." project, fun p -> p.Code = "graph.recipeGated" && p.Message.Contains "anything tagged fruit")
    // One fruit on sale is enough.
    let selling = project |> selling [ "pear" ]
    let graph = ContentGraph.ofProject selling
    Assert.True(graph.Obtainable.Contains(GraphKinds.Item, "juice"))
    Assert.DoesNotContain(codes "graph." selling, fun p -> p.Code = "graph.recipeGated")
    // Both fruits are its ingredients.
    for fruit in [ "apple"; "pear" ] do
        let entry = ContentGraph.tryFind GraphKinds.Item fruit graph |> Option.get
        Assert.Contains(entry.Uses, fun u -> u.Via = "ingredient" && u.Id = "recipe-juice")

    let source =
        (ContentGraph.tryFind GraphKinds.Item "juice" graph |> Option.get).Sources
        |> List.find (fun s -> s.Via = "recipe")

    Assert.Equal<(string * string) list list>([ [ GraphKinds.Item, "apple"; GraphKinds.Item, "pear" ] ], source.NeedsAny)
    Assert.Equal("item apple or item pear", ContentGraphApi.Needs(graph, source))

[<Fact>]
let ``fuel and catalysts are requirements of the content graph`` () =
    let project = starter () |> withCrafting [ juice ] |> selling [ "apple"; "coal" ]
    // The press is held, not used up, but nothing gives it.
    let graph = ContentGraph.ofProject project
    Assert.False(graph.Obtainable.Contains(GraphKinds.Item, "juice"))
    Assert.Contains(codes "graph." project, fun p -> p.Code = "graph.recipeGated" && p.Path.EndsWith ".catalysts")

    let press = ContentGraph.tryFind GraphKinds.Item "press" graph |> Option.get
    Assert.Contains(press.Uses, fun u -> u.Via = "catalyst")
    // Charcoal is fuel too, as the coal's alternative.
    let charcoal = ContentGraph.tryFind GraphKinds.Item "charcoal" graph |> Option.get
    Assert.Contains(charcoal.Uses, fun u -> u.Via = "ingredient" && u.Label.StartsWith "Fuel for")

    let withPress = project |> selling [ "press" ]
    Assert.True((ContentGraph.ofProject withPress).Obtainable.Contains(GraphKinds.Item, "juice"))
    Assert.DoesNotContain(codes "graph." withPress, fun p -> p.Code = "graph.recipeGated")

// ── Edits, readouts and tables ───────────────────────────────────────────────

[<Fact>]
let ``removing an item keeps an ingredient that has other choices`` () =
    let project = starter () |> withCrafting [ juice ]
    let noCoal = project |> apply (RemoveItem "coal")
    let recipe = noCoal.Recipes |> List.find (fun r -> r.Id = juice.Id)
    // Coal or charcoal → charcoal.
    match recipe.Fuel with
    | Some [ fuel ] ->
        Assert.Equal("", fuel.ItemId)
        Assert.Equal(Some [ "charcoal" ], fuel.AnyOf)
    | other -> failwithf "%A" other

    Assert.Empty(codes "recipe." noCoal)
    // The press was the only choice of its catalyst: it goes.
    let noPress = project |> apply (RemoveItem "press")
    Assert.Equal(Some [], (noPress.Recipes |> List.find (fun r -> r.Id = juice.Id)).Catalysts)
    // A tag ingredient stays: the tag still names the other fruit.
    let noApple = project |> apply (RemoveItem "apple")
    Assert.Equal<RecipeIngredient list>(juice.Inputs, (noApple.Recipes |> List.find (fun r -> r.Id = juice.Id)).Inputs)

[<Fact>]
let ``a flexible input costs its cheapest item and fuel is a cost`` () =
    let project =
        starter ()
        |> withCrafting [ juice ]
        |> fun p ->
            { p with
                Items =
                    p.Items
                    |> List.map (fun i ->
                        match i.Id with
                        | "apple" -> { i with Value = 4.0 }
                        | "juice" -> { i with Value = 50.0 }
                        | "charcoal" -> { i with Value = 3.0 }
                        | _ -> i)
            }
    // 50 juice − 4 cheapest fruit − 3 cheapest fuel; the press is not used up.
    Assert.Equal(43.0, Readouts.recipeProfit project juice)
    // A tag nothing carries costs nothing rather than failing.
    Assert.Equal(
        50.0 - 3.0,
        Readouts.recipeProfit
            project
            { juice with
                Inputs = [ tagged "berry" ]
            }
    )

[<Fact>]
let ``the recipes table shows and writes flexible ingredients`` () =
    let project = starter () |> withCrafting [ juice ]
    let columns = ContentTables.columns "recipes"
    let inputs = columns |> List.findIndex (fun c -> c.Key = "inputs")

    let row =
        ContentTables.rows "recipes" project |> List.find (fun r -> r.Id = juice.Id)

    Assert.Equal("1 #fruit @silver", row.Cells.[inputs])

    let written =
        match ContentTables.setCells "recipes" project [ juice.Id, "inputs", "2 apple|pear|#fruit @gold, 1 coal" ] with
        | Ok edit -> (apply edit project).Recipes |> List.find (fun r -> r.Id = juice.Id)
        | Error errors -> failwithf "%A" errors

    Assert.Equal<RecipeIngredient list>(
        [
            {
                ItemId = "apple"
                Quantity = 2.0
                Tag = Some "fruit"
                AnyOf = Some [ "pear" ]
                MinQuality = Some CropQualities.Gold
                Quality = None
            }
            one "coal"
        ],
        written.Inputs
    )

// ── Cartridge ────────────────────────────────────────────────────────────────

[<Fact>]
let ``a cartridge carries the crafting rules and the item tags they match`` () =
    let machine =
        { MachineTypeDefinition.Default with
            Id = "machine-press"
            Name = "Press"
            ItemId = Some "press"
            Queue = Some 4.0
            OutputCapacity = Some 8.0
        }

    let project =
        starter ()
        |> withCrafting
            [
                { juice with
                    MachineTypeId = Some machine.Id
                    ProcessingMinutes = 60.0
                }
            ]
        |> fun p ->
            { p with
                MachineTypes = p.MachineTypes @ [ machine ]
            }

    Assert.Empty(Problems.collect project |> Problems.errors)

    let cart =
        match CartridgeReader.read (CartridgeCompiler.Compile project) with
        | Ok cart -> cart
        | Error message -> failwith message

    let content =
        match Json.parse cart.ContentJson with
        | Ok json -> json
        | Error message -> failwith message

    let recipe =
        Json.elements "recipes" (Json.get "recipes" content)
        |> List.find (fun r -> Json.get "id" r = JString "recipe-juice")

    Assert.Equal(JString "highest", Json.get "outputQuality" recipe)
    Assert.Equal(JString "fruit", Json.get "tag" (Json.get "inputs" recipe |> Json.elements "inputs" |> List.head))
    Assert.True(Json.has "fuel" recipe)
    Assert.True(Json.has "catalysts" recipe)

    let press =
        Json.elements "machineTypes" (Json.get "machineTypes" content)
        |> List.find (fun m -> Json.get "id" m = JString "machine-press")

    Assert.Equal(JNumber 4.0, Json.get "queue" press)
    Assert.Equal(JNumber 8.0, Json.get "outputCapacity" press)

    let apple =
        Json.elements "items" (Json.get "items" content)
        |> List.find (fun i -> Json.get "id" i = JString "apple")

    Assert.Equal(JArray [ JString "fruit" ], Json.get "tags" apple)
    Assert.Equal(uint32 ProjectSchema.CurrentProjectSchemaVersion, cart.ProjectSchemaVersion)
