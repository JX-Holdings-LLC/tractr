/// The story graph and the scene timeline (Milestone D): who calls a dialogue or cutscene, what
/// nothing leads to, the conditions behind each answer, a cutscene's tracks and the steps no
/// play reaches.
module FarmEngine.Authoring.Tests.StoryTests

open System.IO
open Xunit
open FarmEngine.Authoring
open FarmEngine.Authoring.Net
open FarmEngine.Authoring.Tests.TestProjects
open FarmEngine.Schemas

let private repo (parts: string list) =
    Path.Combine(Array.ofList (__SOURCE_DIRECTORY__ :: ".." :: ".." :: parts))

/// The Harvest Fair example: a festival staged across two maps.
let private fair () =
    match ProjectFiles.load (repo [ "docs"; "examples"; "harvest-fair" ]) with
    | Ok project -> project
    | Error errors -> failwith (String.concat "\n" errors)

let private fairScene (project: GameProject) =
    defaultArg project.Cutscenes [] |> List.find (fun c -> c.Id = "cutscene-fair")

let private step (kind: string) =
    { CutsceneStep.Default with
        Type = kind
    }

let private say (text: string) =
    { step CutsceneStepTypes.Say with
        Text = Some text
    }

let private cutscene (id: string) (steps: CutsceneStep list) =
    { Cutscene.Default with
        Id = id
        Name = id
        Steps = steps
    }

let private withCutscenes (cutscenes: Cutscene list) (project: GameProject) =
    { project with
        Cutscenes = Some cutscenes
    }

let private codes (code: string) (project: GameProject) =
    Problems.collect project |> List.filter (fun p -> p.Code = code)

[<Fact>]
let ``the graph links a festival to its guests' dialogue and its cutscene`` () =
    let graph = StoryGraph.build (fair ())
    let scene = StoryGraph.nodeId StoryKinds.Cutscene "cutscene-fair"
    let callers = StoryGraph.callers scene graph
    Assert.Equal<string list>([ "Harvest Fair" ], callers |> List.map (fun c -> c.Title))
    Assert.Equal("activity", callers.Head.How)

    let festival = StoryGraph.nodeId StoryKinds.Festival "festival-harvest-fair"
    let talk = StoryGraph.dialogueNode "npc-odile" "dialogue-odile-fair"

    Assert.Contains(graph.Links, fun l -> l.From = festival && l.To = talk && l.Kind = "talk")
    Assert.True((StoryGraph.tryNode scene graph).Value.Reachable)
    Assert.Empty(StoryGraph.unreachable graph)

[<Fact>]
let ``an answer shows its conditions, effects and where it leads`` () =
    let project = fair ()
    let answers = StoryGraph.answers project "npc-odile" "dialogue-odile-fair"
    Assert.Equal<string list>([ "friendship 250"; "" ], answers |> List.map (fun a -> a.Conditions))
    Assert.Equal(StoryGraph.dialogueNode "npc-odile" "dialogue-odile-thanks", answers.[0].Target)
    Assert.Equal("goes to dialogue-odile-thanks", answers.[0].Leads)
    Assert.Equal("", answers.[1].Leads)

    let hello = StoryGraph.answers project "npc-odile" "dialogue-odile-hello"
    Assert.Equal("not flag fair-judged", hello.[0].Conditions)
    Assert.Equal("offers quest Windfalls for Odile", hello.[0].Leads)

    // The link carries the answer's condition too.
    let graph = StoryGraph.build project

    let link =
        graph.Links
        |> List.find (fun l -> l.To = StoryGraph.dialogueNode "npc-odile" "dialogue-odile-thanks")

    Assert.Equal("friendship 250", link.Conditions)
    Assert.Equal("You'll win it.", link.Label)

[<Fact>]
let ``a dialogue nothing leads to and a cutscene nothing starts are unreachable`` () =
    let project = fair ()
    let odile = npc project "npc-odile"

    let orphan =
        { Dialogue.Default with
            Id = "dialogue-odile-orphan"
            NpcId = odile.Id
            Text = "Nobody hears this."
        }

    let project =
        { project with
            Npcs =
                project.Npcs
                |> List.map (fun n ->
                    if n.Id = odile.Id then
                        { n with
                            Dialogue = n.Dialogue @ [ orphan ]
                        }
                    else
                        n)
        }
        |> withCutscenes (fairScene project :: [ cutscene "cutscene-lost" [ say "Unseen." ] ])

    let lost =
        StoryGraph.unreachable (StoryGraph.build project) |> List.map (fun n -> n.Ref)

    Assert.Equal<string list>([ "dialogue-odile-orphan"; "cutscene-lost" ], lost)

    let problem = codes "cutscene.neverStarted" project |> List.exactlyOne
    Assert.Equal(Severity.Warning, problem.Severity)
    Assert.Equal("cutscenes[1]", problem.Path)

[<Fact>]
let ``events, heart events, the wedding and scripts count as callers`` () =
    let project = starter ()

    let event =
        { GameEvent.Default with
            Id = "event-door"
            Name = "Door"
            SceneId = project.StartSceneId
            Trigger = EventTriggers.Enter
            Active = true
            Outcomes =
                [
                    { EventOutcome.Default with
                        Type = EventOutcomeTypes.StartCutscene
                        CutsceneId = Some "by-event"
                    }
                ]
        }

    let npcId = project.Npcs.Head.Id

    let heart =
        { HeartEvent.Default with
            Id = "heart"
            Name = "Heart"
            NpcId = npcId
            Hearts = 2.0
            CutsceneId = "by-heart"
        }

    let script =
        { ProjectScript.Default with
            Id = "night"
            Source = "game.on('day', () => game.startCutscene('by-script'))"
        }

    let project =
        { project with
            Events = project.Events @ [ event ]
            HeartEvents = Some [ heart ]
            Scripts = Some [ script ]
        }
        |> withCutscenes (
            [ "by-event"; "by-heart"; "by-script"; "by-nothing" ]
            |> List.map (fun id -> cutscene id [ say id ])
        )

    let graph = StoryGraph.build project

    let callersOf (id: string) =
        StoryGraph.callers (StoryGraph.nodeId StoryKinds.Cutscene id) graph

    Assert.Equal("Door", (callersOf "by-event").Head.Title)
    Assert.True((callersOf "by-event").Head.Once)
    Assert.Equal(sprintf "hearts %s 2.." npcId, (callersOf "by-heart").Head.Conditions)
    Assert.Equal("names", (callersOf "by-script").Head.How)
    Assert.Empty(callersOf "by-nothing")

    Assert.Equal<string list>(
        [ "by-nothing" ],
        StoryGraph.unreachable graph
        |> List.filter (fun n -> n.Kind = StoryKinds.Cutscene)
        |> List.map (fun n -> n.Ref)
    )

[<Fact>]
let ``the graph lays callers out before what they call`` () =
    let graph = StoryGraph.build (fair ())

    let column (id: string) =
        (StoryGraph.tryNode id graph).Value.Column

    Assert.True(column (StoryGraph.nodeId StoryKinds.Festival "festival-harvest-fair") < column (StoryGraph.nodeId StoryKinds.Cutscene "cutscene-fair"))
    Assert.True(column (StoryGraph.nodeId StoryKinds.Npc "npc-odile") < column (StoryGraph.dialogueNode "npc-odile" "dialogue-odile-hello"))

    // No two places share a cell.
    let cells = graph.Nodes |> List.map (fun n -> n.Column, n.Row)
    Assert.Equal(cells.Length, (List.distinct cells).Length)

    // One NPC's part keeps its talk, its dialogues and what they touch.
    let bram = StoryGraph.ofNpc "npc-bram" graph
    Assert.Contains(bram.Nodes, fun n -> n.Id = StoryGraph.dialogueNode "npc-bram" "dialogue-bram-hello")
    Assert.DoesNotContain(bram.Nodes, fun n -> n.Owner = "npc-odile")

[<Fact>]
let ``the timeline puts a cutscene's steps on tracks`` () =
    let project = fair ()
    let timeline = SceneTimeline.build project (fairScene project)

    Assert.Equal<string list>([ "Lines"; "Player"; "Odile"; "Bram"; "Camera"; "Screen"; "Audio"; "Logic" ], timeline.Tracks |> List.map (fun t -> t.Name))
    Assert.Equal<string list>([ "scene-hill"; "scene-fair" ], timeline.Scenes)
    Assert.Empty(timeline.Unreachable)

    let clip (index: int) =
        timeline.Clips |> List.find (fun c -> c.Step = index)

    let index (id: string) =
        (fairScene project).Steps |> List.findIndex (fun s -> s.Id = Some id)

    // Clips start in order and a waited step pushes the next one back.
    let welcome = clip (index "welcome")
    Assert.Equal(TrackKinds.Dialogue, welcome.Track)
    Assert.Equal(0.5, welcome.Start)
    Assert.True((clip (index "walk-up")).Start >= welcome.Start + welcome.Duration)
    Assert.Equal("actor:player", (clip (index "walk-up")).Track)
    Assert.Equal("actor:npc-odile", (clip (index "odile-hill")).Track)
    Assert.Equal(Some(5, 3), (clip (index "bonfire")).Tile)
    Assert.Equal("cut to scene-hill (5, 6)", (clip (index "cut-hill")).Label)
    Assert.Equal("appear at (6, 6) in scene-hill", (clip (index "odile-hill")).Label)

    let question = timeline.Choices |> List.exactlyOne
    Assert.Equal<(string * int) list>([ "Stay", index "if-won"; "Head home", index "goodnight" ], question.Answers)

[<Fact>]
let ``the stage before a step says where the steps put everyone`` () =
    let project = fair ()
    let scene = fairScene project

    let index (id: string) =
        scene.Steps |> List.findIndex (fun s -> s.Id = Some id)

    let early = SceneTimeline.stageBefore scene (index "verdict")
    Assert.Equal("", early.SceneId)
    Assert.Equal("npc-bram", early.CameraOn)

    Assert.Equal<(string * int * int * string) list>(
        [ "npc-odile", 5, 4, "down"; "npc-bram", 7, 3, "down"; "player", 6, 5, "up" ],
        early.Actors |> List.map (fun a -> a.Actor, a.X, a.Y, a.Direction)
    )

    let hill = SceneTimeline.stageBefore scene (index "ask")
    Assert.Equal("scene-hill", hill.SceneId)
    Assert.Equal("tile", hill.CameraOn)
    Assert.Equal(Some(5, 3), hill.CameraTile)
    Assert.Equal<(string * int * int) list>([ "player", 5, 6; "npc-odile", 6, 6 ], hill.Actors |> List.map (fun a -> a.Actor, a.X, a.Y))

[<Fact>]
let ``steps behind an end or an unconditional jump are unreachable`` () =
    let steps =
        [
            say "one"
            { step CutsceneStepTypes.Jump with
                Goto = Some "after"
            }
            say "skipped"
            { say "after" with
                Label = Some "after"
            }
            step CutsceneStepTypes.End
            say "past the end"
        ]

    let scene = cutscene "cut" steps
    Assert.Equal<int list>([ 2; 5 ], SceneTimeline.unreachable scene)

    // A conditional jump can fall through, and a label an answer names is reached.
    let conditional =
        steps
        |> List.mapi (fun k s ->
            if k = 1 then
                { s with
                    Conditions = [ EventCondition.Flag { Flag = "x"; Value = true } ]
                }
            else
                s)

    Assert.Equal<int list>([ 5 ], SceneTimeline.unreachable (cutscene "cut" conditional))

    let project = starter () |> withCutscenes [ scene ]
    let problems = codes "cutscene.unreachableStep" project
    Assert.Equal<string list>([ "cutscenes[0].steps[2]"; "cutscenes[0].steps[5]" ], problems |> List.map (fun p -> p.Path))
    Assert.Contains("step 3", problems.Head.Message)

[<Fact>]
let ``step edits write the cutscene back`` () =
    let scene = cutscene "cut" [ say "one"; say "two"; say "three" ]

    let texts (c: Cutscene) =
        c.Steps |> List.map (fun s -> defaultArg s.Text s.Type)

    Assert.Equal<string list>([ "one"; "wait"; "two"; "three" ], texts (SceneTimeline.insertStep scene 0 (SceneTimeline.newStep CutsceneStepTypes.Wait None)))
    Assert.Equal<string list>([ "one"; "three" ], texts (SceneTimeline.removeStep scene 1))
    let moved, at = SceneTimeline.moveStep scene 0 5
    Assert.Equal<string list>([ "two"; "three"; "one" ], texts moved)
    Assert.Equal(2, at)

    let placed = SceneTimeline.newStep CutsceneStepTypes.Place (Some(3, 4))
    Assert.Equal((Some "player", Some 3.0, Some 4.0), (placed.Actor, placed.X, placed.Y))

[<Fact>]
let ``the Story tools read and write a step's fields as text`` () =
    let project = fair ()
    let scene = fairScene project

    let index (id: string) =
        scene.Steps |> List.findIndex (fun s -> s.Id = Some id)

    let fields (id: string) =
        StoryTools.Fields scene.Steps.[index id]
        |> Seq.map (fun f -> f.Key, f.Value)
        |> List.ofSeq

    Assert.Equal<(string * string) list>([ "Label", ""; "SceneId", "scene-hill"; "X", "5"; "Y", "6"; "Direction", "up" ], fields "cut-hill")
    Assert.Equal<(string * string) list>([ "Label", ""; "Goto", "friend"; "Conditions", "friendship npc-odile 250" ], fields "if-friends")
    Assert.Equal(("Options", "Stay -> stay\nHead home -> leave"), fields "ask" |> List.last)

    let edited (id: string) (key: string) (value: string) =
        match StoryTools.SetField(scene, index id, key, value).Edit with
        | null -> failwith "no edit"
        | edit -> (defaultArg (apply edit project).Cutscenes []).Head.Steps.[index id]

    Assert.Equal(Some 9.0, (edited "cut-hill" "X" "9").X)
    Assert.Equal(Some false, (edited "walk-up" "Wait" "no").Wait)
    Assert.Equal<EventCondition list>([ EventCondition.Flag { Flag = "met"; Value = true } ], (edited "if-friends" "Conditions" "flag met").Conditions)

    // Answers keep their ids (and so their translations) by place.
    let answers = (edited "ask" "Options" "Stay a while -> stay\nGo -> leave").Options

    Assert.Equal<(string * string * string option) list>(
        [ "Stay a while", "stay", Some "stay"; "Go", "leave", Some "home" ],
        answers |> List.map (fun o -> o.Text, o.Goto, o.Id)
    )

    Assert.Equal<string list>([ "\"nine\" is not a number." ], StoryTools.SetField(scene, index "cut-hill", "X", "nine").Errors |> List.ofSeq)
    Assert.Empty(StoryTools.SetField(scene, index "cut-hill", "X", "5").Errors)

    // The answers that reach a step: one per question on the way.
    Assert.Equal<int list>([ 1 ], StoryTools.ChoicesTo(scene, index "goodnight") |> List.ofSeq)
    Assert.Equal<int list>([ 0 ], StoryTools.ChoicesTo(scene, index "favourite") |> List.ofSeq)
    Assert.Empty(StoryTools.ChoicesTo(scene, index "verdict"))

[<Fact>]
let ``a line reads in a language through its translation key`` () =
    let project = fair ()
    let scene = fairScene project
    let lines = StoryTools.LinesIn(project, "de", scene) |> List.ofSeq
    Assert.Equal(12, lines.Length)

    for struct (_, source, translated, _) in lines do
        Assert.False(isNull translated, source)
        Assert.NotEqual<string>(source, translated)

    Assert.Equal("cutscene:cutscene-fair:step:welcome", StoryTools.LineKey(scene, 4))
    Assert.Null(StoryTools.Translated(project, "fr", "cutscene:cutscene-fair:step:welcome"))
    // The game's own language: the source, with nothing to say about a translation.
    let own = StoryTools.LinesIn(project, "", scene) |> List.ofSeq
    Assert.All(own, fun (struct (_, _, translated, status)) -> Assert.True(isNull translated && status = ""))

[<Fact>]
let ``the templates and examples have no story problems`` () =
    for id, project in templates () do
        let found =
            Problems.collect project
            |> List.filter (fun p -> p.Code = "cutscene.neverStarted" || p.Code = "cutscene.unreachableStep")

        Assert.True(found.IsEmpty, sprintf "%s: %s" id (describe found))

[<Fact>]
let ``steps that last their own seconds can have their clip's end dragged`` () =
    for kind in [ "wait"; "camera"; "fade"; "emote"; "animate" ] do
        Assert.True(StoryTools.HasSeconds kind, kind)

    for kind in [ "say"; "choice"; "move"; "scene"; "jump" ] do
        Assert.False(SceneTimeline.hasSeconds kind, kind)
