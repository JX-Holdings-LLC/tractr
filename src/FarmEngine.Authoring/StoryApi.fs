namespace FarmEngine.Authoring

open System.Collections.Generic
open FarmEngine.Schemas

/// A step's form for the Story window: the fields its kind uses, as text.
type StepField =
    {
        /// The schema field (`Text`, `Actor`, `X`…).
        Key: string
        Label: string
        Value: string
    }

/// The story graph and scene timeline for C# (the Story window): the linked graph of dialogues
/// and cutscenes with callers, unreachable places and the conditions behind each answer; a
/// cutscene's timeline with its tracks; step edits as one undo step each; and a text as a
/// language shows it.
[<AbstractClass; Sealed>]
type StoryTools =
    static member private ReadOnly(list: 'T list) : IReadOnlyList<'T> = Array.ofList list :> IReadOnlyList<'T>

    // ── The graph ──

    static member Graph(project: GameProject) : StoryGraph = StoryGraph.build project

    /// The part of `graph` around a node: what leads to it and what it leads to.
    static member Around(graph: StoryGraph, nodeId: string) : StoryGraph = StoryGraph.around [ nodeId ] graph

    /// The part of `graph` that is one NPC's conversations.
    static member OfNpc(graph: StoryGraph, npcId: string) : StoryGraph = StoryGraph.ofNpc npcId graph

    static member Node(graph: StoryGraph, nodeId: string) : StoryNode | null =
        match StoryGraph.tryNode nodeId graph with
        | Some node -> node
        | None -> null

    static member DialogueNode(npcId: string, dialogueId: string) : string =
        StoryGraph.dialogueNode npcId dialogueId

    static member CutsceneNode(cutsceneId: string) : string =
        StoryGraph.nodeId StoryKinds.Cutscene cutsceneId

    static member Callers(graph: StoryGraph, nodeId: string) : IReadOnlyList<StoryCaller> =
        StoryGraph.callers nodeId graph |> StoryTools.ReadOnly

    static member Answers(project: GameProject, npcId: string, dialogueId: string) : IReadOnlyList<StoryAnswer> =
        StoryGraph.answers project npcId dialogueId |> StoryTools.ReadOnly

    /// An NPC's lines of the day as `(conditions, text)`.
    static member Lines(project: GameProject, npcId: string) : IReadOnlyList<struct (string * string)> =
        StoryGraph.linesOf project npcId
        |> List.map (fun (conditions, text) -> struct (conditions, text))
        |> StoryTools.ReadOnly

    /// Dialogues and cutscenes nothing in the game leads to.
    static member Unreachable(graph: StoryGraph) : IReadOnlyList<StoryNode> =
        StoryGraph.unreachable graph |> StoryTools.ReadOnly

    /// The NPCs that say something, as `(id, name)`.
    static member Speakers(project: GameProject) : IReadOnlyList<struct (string * string)> =
        project.Npcs
        |> List.filter (fun npc -> not npc.Dialogue.IsEmpty || not (defaultArg npc.Lines []).IsEmpty)
        |> List.map (fun npc -> struct (npc.Id, (if npc.Name = "" then npc.Id else npc.Name)))
        |> StoryTools.ReadOnly

    // ── Cutscenes and their timeline ──

    static member Cutscenes(project: GameProject) : IReadOnlyList<Cutscene> =
        defaultArg project.Cutscenes [] |> StoryTools.ReadOnly

    static member Cutscene(project: GameProject, cutsceneId: string) : Cutscene | null =
        match defaultArg project.Cutscenes [] |> List.tryFind (fun c -> c.Id = cutsceneId) with
        | Some cutscene -> cutscene
        | None -> null

    static member Timeline(project: GameProject, cutscene: Cutscene) : SceneTimeline = SceneTimeline.build project cutscene

    /// The stage as the steps before `step` leave it.
    static member StageBefore(cutscene: Cutscene, step: int) : StageState = SceneTimeline.stageBefore cutscene step

    static member Describe(step: CutsceneStep) : string = SceneTimeline.describe step

    /// The step kinds a writer can add, in menu order.
    static member StepKinds: IReadOnlyList<string> = CutsceneStepTypes.All |> StoryTools.ReadOnly

    /// The answers that lead a play to step `step`: one answer index per question on the way
    /// (the first way found); empty when no question is on the way or no play gets there.
    static member ChoicesTo(cutscene: Cutscene, step: int) : IReadOnlyList<int> =
        let count = cutscene.Steps.Length
        let came = Dictionary<int, int * int>()
        let queue = Queue<int>()
        let seen = HashSet<int>()

        if count > 0 then
            seen.Add 0 |> ignore
            queue.Enqueue 0

        let label (name: string) (fallback: int) =
            if name = "" then
                fallback
            else
                cutscene.Steps
                |> List.tryFindIndex (fun s -> s.Label = Some name)
                |> Option.defaultValue fallback

        while queue.Count > 0 do
            let current = queue.Dequeue()
            let at = cutscene.Steps.[current]

            let nexts =
                if at.Type = CutsceneStepTypes.Choice && not at.Options.IsEmpty then
                    at.Options |> List.mapi (fun k option -> label option.Goto (current + 1), k)
                else
                    SceneTimeline.successors cutscene current |> List.map (fun next -> next, -1)

            for next, answer in nexts do
                if next < count && seen.Add next then
                    came.[next] <- (current, answer)
                    queue.Enqueue next

        let answers = List<int>()
        let mutable at = step

        while came.ContainsKey at do
            let from, answer = came.[at]

            if answer >= 0 then
                answers.Insert(0, answer)

            at <- from

        answers :> IReadOnlyList<int>

    // ── A step's form ──

    /// The fields step `step` uses, as text.
    static member Fields(step: CutsceneStep) : IReadOnlyList<StepField> =
        let text (value: string option) = defaultArg value ""

        let number (value: float option) =
            match value with
            | Some v -> ConditionText.number v
            | None -> ""

        let field (key: string) (label: string) (value: string) =
            {
                Key = key
                Label = label
                Value = value
            }

        let position =
            [ field "X" "Tile X" (number step.X); field "Y" "Tile Y" (number step.Y) ]

        let actor = field "Actor" "Actor (player or an NPC id)" (text step.Actor)

        let facing =
            field "Direction" "Facing (up, down, left, right)" (text step.Direction)

        let seconds = field "Seconds" "Seconds" (number step.Seconds)

        let own =
            match step.Type with
            | CutsceneStepTypes.Say ->
                [
                    field "Speaker" "Speaker (an NPC id; empty: narration)" (text step.Speaker)
                    field "Expression" "Portrait expression" (text step.Expression)
                    field "Text" "Line" (text step.Text)
                ]
            | CutsceneStepTypes.Choice ->
                [
                    field "Speaker" "Speaker (an NPC id; empty: narration)" (text step.Speaker)
                    field "Text" "Question" (text step.Text)
                    field
                        "Options"
                        "Answers (one a line: TEXT -> LABEL)"
                        (step.Options
                         |> List.map (fun o ->
                             if o.Goto = "" then
                                 o.Text
                             else
                                 sprintf "%s -> %s" o.Text o.Goto)
                         |> String.concat "\n")
                ]
            | CutsceneStepTypes.Jump ->
                [
                    field "Goto" "Go to the step labelled" (text step.Goto)
                    field "Conditions" "Only if (conditions; empty: always)" (ConditionText.printList step.Conditions)
                ]
            | CutsceneStepTypes.Move ->
                actor :: position
                @ [
                    field "Wait" "Wait for the walk (yes or no)" (if step.Wait = Some false then "no" else "yes")
                ]
            | CutsceneStepTypes.Place ->
                actor
                :: field "SceneId" "Scene (empty: where the player is)" (text step.SceneId)
                :: position
                @ [ facing ]
            | CutsceneStepTypes.Face -> [ actor; facing ]
            | CutsceneStepTypes.Emote -> [ actor; field "Emote" "Emote" (text step.Emote); seconds ]
            | CutsceneStepTypes.Animate ->
                [
                    actor
                    field "Animation" "Clip" (text step.Animation)
                    seconds
                    field "Wait" "Wait for the clip (yes or no)" (if step.Wait = Some false then "no" else "yes")
                ]
            | CutsceneStepTypes.Wait -> [ seconds ]
            | CutsceneStepTypes.Camera ->
                field "Actor" "Follow (player or an NPC id; empty: the tile)" (text step.Actor)
                :: position
                @ [ seconds ]
            | CutsceneStepTypes.Fade ->
                [
                    field "Mode" "Fade (out or in)" (text step.Mode)
                    field "Color" "Colour" (text step.Color)
                    seconds
                ]
            | CutsceneStepTypes.Scene -> field "SceneId" "Scene" (text step.SceneId) :: position @ [ facing ]
            | CutsceneStepTypes.Music -> [ field "SoundId" "Music (empty: the game's own)" (text step.SoundId) ]
            | CutsceneStepTypes.Sound -> [ field "SoundId" "Sound" (text step.SoundId) ]
            | _ -> []

        field "Label" "Label (what jumps and answers name)" (text step.Label) :: own
        |> StoryTools.ReadOnly

    /// `step` with field `key` set from text; the error says what the text should be.
    static member WithField(step: CutsceneStep, key: string, value: string) : Result<CutsceneStep, string> =
        let value = value.Trim()
        let optional = if value = "" then None else Some value

        let number () : Result<float option, string> =
            if value = "" then
                Ok None
            else
                match System.Double.TryParse(value, System.Globalization.NumberStyles.Float, System.Globalization.CultureInfo.InvariantCulture) with
                | true, parsed -> Ok(Some parsed)
                | _ -> Error(sprintf "\"%s\" is not a number." value)

        let yesNo () : Result<bool option, string> =
            match value.ToLowerInvariant() with
            | ""
            | "yes"
            | "true" -> Ok None
            | "no"
            | "false" -> Ok(Some false)
            | _ -> Error "Write yes or no."

        match key with
        | "Label" -> Ok { step with Label = optional }
        | "Speaker" -> Ok { step with Speaker = optional }
        | "Expression" -> Ok { step with Expression = optional }
        | "Text" -> Ok { step with Text = optional }
        | "Goto" -> Ok { step with Goto = optional }
        | "Actor" -> Ok { step with Actor = optional }
        | "Direction" -> Ok { step with Direction = optional }
        | "Emote" -> Ok { step with Emote = optional }
        | "Animation" -> Ok { step with Animation = optional }
        | "Mode" -> Ok { step with Mode = optional }
        | "Color" -> Ok { step with Color = optional }
        | "SceneId" -> Ok { step with SceneId = optional }
        | "SoundId" -> Ok { step with SoundId = optional }
        | "X" -> number () |> Result.map (fun n -> { step with X = n })
        | "Y" -> number () |> Result.map (fun n -> { step with Y = n })
        | "Seconds" -> number () |> Result.map (fun n -> { step with Seconds = n })
        | "Wait" -> yesNo () |> Result.map (fun w -> { step with Wait = w })
        | "Conditions" ->
            match ConditionText.parseList value with
            | Ok conditions -> Ok { step with Conditions = conditions }
            | Error message -> Error message
        | "Options" ->
            let lines =
                value.Split('\n')
                |> Array.map (fun line -> line.Trim())
                |> Array.filter (fun line -> line <> "")
                |> List.ofArray

            let options =
                lines
                |> List.mapi (fun k line ->
                    let text, goto =
                        match line.LastIndexOf "->" with
                        | -1 -> line, ""
                        | arrow -> line.Substring(0, arrow).Trim(), line.Substring(arrow + 2).Trim()

                    // An answer keeps its id (and so its translations) by its place in the list.
                    let id = step.Options |> List.tryItem k |> Option.bind (fun o -> o.Id)

                    { Text = text; Goto = goto; Id = id })

            Ok { step with Options = options }
        | other -> Error(sprintf "A step has no field \"%s\"." other)

    // ── Edits: each is the cutscene written back, one undo step ──

    /// Sets a field of step `index` from text.
    static member SetField(cutscene: Cutscene, index: int, key: string, value: string) : ToolResult =
        match cutscene.Steps |> List.tryItem index with
        | None -> ToolResult(None, [ sprintf "The cutscene has no step %d." (index + 1) ])
        | Some step ->
            match StoryTools.WithField(step, key, value) with
            | Ok changed when changed = step -> ToolResult(None, [])
            | Ok changed -> ToolResult(Some(Edit.UpsertCutscene(SceneTimeline.setStep cutscene index changed)), [])
            | Error message -> ToolResult(None, [ message ])

    /// Adds a step of `kind` after step `after` (-1: at the start), at tile (`x`, `y`) when it takes one.
    static member AddStep(cutscene: Cutscene, after: int, kind: string, x: int, y: int) : Edit =
        Edit.UpsertCutscene(SceneTimeline.insertStep cutscene after (SceneTimeline.newStep kind (Some(x, y))))

    /// Whether a step of `kind` lasts its own Seconds, so its clip's end can be dragged.
    static member HasSeconds(kind: string) : bool = SceneTimeline.hasSeconds kind

    static member RemoveStep(cutscene: Cutscene, index: int) : Edit =
        Edit.UpsertCutscene(SceneTimeline.removeStep cutscene index)

    /// Moves step `index` by `delta` places.
    static member MoveStep(cutscene: Cutscene, index: int, delta: int) : Edit =
        Edit.UpsertCutscene(fst (SceneTimeline.moveStep cutscene index delta))

    /// Puts step `index` (a move, place, camera or scene step) at a tile: what a click on the stage does.
    static member SetTile(cutscene: Cutscene, index: int, x: int, y: int) : ToolResult =
        match cutscene.Steps |> List.tryItem index with
        | Some step when
            (match step.Type with
             | CutsceneStepTypes.Move
             | CutsceneStepTypes.Place
             | CutsceneStepTypes.Camera
             | CutsceneStepTypes.Scene -> true
             | _ -> false)
            ->
            let moved =
                { step with
                    X = Some(float x)
                    Y = Some(float y)
                }

            ToolResult(Some(Edit.UpsertCutscene(SceneTimeline.setStep cutscene index moved)), [])
        | Some step -> ToolResult(None, [ sprintf "A %s step has no tile." step.Type ])
        | None -> ToolResult(None, [ sprintf "The cutscene has no step %d." (index + 1) ])

    /// A new cutscene under a free id.
    static member NewCutscene(project: GameProject, name: string) : Edit =
        let taken = defaultArg project.Cutscenes [] |> List.map (fun c -> c.Id) |> set

        let stem =
            let slug =
                name.Trim().ToLowerInvariant()
                |> String.map (fun c -> if System.Char.IsLetterOrDigit c then c else '-')

            if slug.Trim('-') = "" then "cutscene" else slug.Trim('-')

        let id =
            Seq.initInfinite (fun k -> if k = 0 then stem else sprintf "%s-%d" stem (k + 1))
            |> Seq.find (fun candidate -> not (taken.Contains candidate))

        Edit.UpsertCutscene
            { Cutscene.Default with
                Id = id
                Name = (if name.Trim() = "" then "New cutscene" else name.Trim())
                Steps = [ SceneTimeline.newStep CutsceneStepTypes.Say None ]
            }

    // ── Translation in context ──

    /// The translation key of step `index`'s line or question.
    static member LineKey(cutscene: Cutscene, index: int) : string =
        let part =
            match cutscene.Steps |> List.tryItem index |> Option.bind (fun step -> step.Id) with
            | Some id when id <> "" -> id
            | _ -> sprintf "#%d" index

        sprintf "cutscene:%s:step:%s" cutscene.Id part

    /// The text under `key` as language `locale` shows it; null when it has no translation (the
    /// game then shows the source text).
    static member Translated(project: GameProject, locale: string, key: string) : string | null =
        defaultArg project.Translations []
        |> List.tryFind (fun table -> table.Locale = locale)
        |> Option.bind (fun table -> table.Strings |> List.tryFind (fun (k, _) -> k = key))
        |> Option.map (fun (_, translated) -> translated.Text)
        |> Option.filter (fun text -> text <> "")
        |> Option.toObj

    /// A cutscene's lines in language `locale`: `(step, source, translated or null, status)`.
    static member LinesIn(project: GameProject, locale: string, cutscene: Cutscene) : IReadOnlyList<struct (int * string * (string | null) * string)> =
        let fields = Translations.catalog project |> List.map (fun f -> f.Key, f) |> dict

        cutscene.Steps
        |> List.indexed
        |> List.choose (fun (index, step) ->
            match step.Type, step.Text with
            | (CutsceneStepTypes.Say | CutsceneStepTypes.Choice), Some source when source <> "" ->
                let key = StoryTools.LineKey(cutscene, index)

                let status =
                    match fields.TryGetValue key with
                    | true, field when locale <> "" -> Translations.status project locale field
                    | _ -> ""

                Some(struct (index, source, StoryTools.Translated(project, locale, key), status))
            | _ -> None)
        |> StoryTools.ReadOnly
