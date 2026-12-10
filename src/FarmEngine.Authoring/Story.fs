namespace FarmEngine.Authoring

open System
open System.Collections.Generic
open FarmEngine.Schemas

/// What a place in the story graph is (`StoryNode.Kind`).
[<RequireQualifiedAccess>]
module StoryKinds =
    /// Talking to an NPC.
    [<Literal>]
    let Npc = "npc"

    [<Literal>]
    let Dialogue = "dialogue"

    [<Literal>]
    let Cutscene = "cutscene"

    [<Literal>]
    let Quest = "quest"

    [<Literal>]
    let Shop = "shop"

    [<Literal>]
    let Action = "action"

    [<Literal>]
    let Event = "event"

    [<Literal>]
    let HeartEvent = "heartEvent"

    [<Literal>]
    let Festival = "festival"

    [<Literal>]
    let Minigame = "minigame"

    [<Literal>]
    let Mail = "mail"

    /// The wedding the relationship rules play.
    [<Literal>]
    let Wedding = "wedding"

    /// A project script whose code names the dialogue or cutscene.
    [<Literal>]
    let Script = "script"

    /// Something a link names that the project does not have.
    [<Literal>]
    let Missing = "missing"

/// A place in the story graph: something said or played, or what starts it.
type StoryNode =
    {
        /// `KIND:ID` (`dialogue:NPC:ID` for a dialogue).
        Id: string
        /// One of `StoryKinds`.
        Kind: string
        /// The content id (the dialogue's, the cutscene's, the quest's…).
        Ref: string
        Title: string
        /// What is said: a dialogue's text, a cutscene's first line.
        Text: string
        /// The NPC a dialogue belongs to, or the NPC talked to.
        Owner: string
        /// Something leads here from the game: a talk, an event, a festival…
        Reachable: bool
        /// Where the graph view draws it: columns run from what starts a story to what it leads to.
        Column: int
        Row: int
    }

/// One step from a place to another: an answer, or something that starts something.
type StoryLink =
    {
        From: string
        To: string
        /// `talk`, `answer`, `starts`, `plays`, `offers`, `opens`, `runs` or `names` (a script).
        Kind: string
        /// The answer's text, or what the caller does.
        Label: string
        /// What must hold, as condition text ("flag mill-fixed, friendship 250"); empty: always.
        Conditions: string
        /// It happens once.
        Once: bool
    }

/// An answer of a dialogue with what stands behind it.
type StoryAnswer =
    {
        Index: int
        Text: string
        /// When the player sees it, as condition text; empty: always.
        Conditions: string
        Once: bool
        /// What choosing it gives, takes and sets ("give item bread 2, set flag met").
        Effects: string
        /// The node it leads to; empty: the conversation ends.
        Target: string
        /// What it leads to, in words ("offers quest Silent Mill"); empty: ends the conversation.
        Leads: string
    }

/// Something that leads to a place, for the "Callers" list.
type StoryCaller =
    {
        /// The calling node.
        Node: string
        Title: string
        /// How ("answer “What do you need?”", "starts", "plays").
        How: string
        Conditions: string
        Once: bool
    }

type StoryGraph =
    {
        Nodes: StoryNode list
        Links: StoryLink list
    }

/// The story graph: every dialogue and cutscene of a project linked to what leads to it and
/// what it leads to. Talking to an NPC opens its first dialogue; answers go to other dialogues,
/// offer quests, open shops and run actions; events, actions, minigame results, letters,
/// festivals, heart events and the wedding start dialogues and cutscenes through their
/// outcomes. A project script whose code names a dialogue or cutscene id counts as something
/// that may start it. The graph answers who calls a dialogue or cutscene, what nothing calls,
/// and the conditions behind each answer.
[<CompilationRepresentation(CompilationRepresentationFlags.ModuleSuffix)>]
module StoryGraph =
    let private orEmpty (list: 'T list option) = defaultArg list []

    let nodeId (kind: string) (reference: string) = kind + ":" + reference

    /// The node of dialogue `dialogueId` of NPC `npcId`.
    let dialogueNode (npcId: string) (dialogueId: string) =
        sprintf "%s:%s:%s" StoryKinds.Dialogue npcId dialogueId

    let private hasText (value: string option) =
        match value with
        | Some v -> v <> ""
        | None -> false

    let private shorten (limit: int) (text: string) =
        let flat = text.Replace('\n', ' ').Trim()

        if flat.Length <= limit then
            flat
        else
            flat.Substring(0, limit - 1).TrimEnd() + "…"

    /// The conditions an answer stores, as condition text.
    let answerConditions (option: DialogueOption) : string =
        [
            match option.RequiresFlag with
            | Some flag when flag <> "" -> "flag " + ConditionText.word flag
            | _ -> ()
            match option.HiddenIfFlag with
            | Some flag when flag <> "" -> "not flag " + ConditionText.word flag
            | _ -> ()
            match option.RequiresItem with
            | Some item when item <> "" -> "item " + ConditionText.word item
            | _ -> ()
            match option.RequiresFriendship with
            | Some points -> "friendship " + ConditionText.number points
            | None -> ()
        ]
        |> String.concat ", "

    /// What choosing an answer gives, takes and sets.
    let answerEffects (option: DialogueOption) : string =
        [
            match option.GiveItem with
            | Some item when item <> "" ->
                match option.GiveItemQuantity with
                | Some n when n <> 1.0 -> sprintf "give item %s %s" (ConditionText.word item) (ConditionText.number n)
                | _ -> "give item " + ConditionText.word item
            | _ -> ()
            match option.GiveMoney with
            | Some n when n <> 0.0 -> "give money " + ConditionText.number n
            | _ -> ()
            match option.TakeMoney with
            | Some n when n <> 0.0 -> "take money " + ConditionText.number n
            | _ -> ()
            match option.EventFlag with
            | Some flag when flag <> "" -> "set flag " + ConditionText.word flag
            | _ -> ()
        ]
        |> String.concat ", "

    /// What an outcome list gives the player, in words (for a cutscene's rewards).
    let outcomeGifts (outcomes: EventOutcome list) : string list =
        outcomes
        |> List.choose (fun outcome ->
            match outcome.Type with
            | EventOutcomeTypes.GiveItem when hasText outcome.ItemId ->
                let quantity = defaultArg outcome.ItemQuantity 1.0
                Some(sprintf "%s %s" (ConditionText.number quantity) outcome.ItemId.Value)
            | EventOutcomeTypes.GiveMoney ->
                match outcome.Amount with
                | Some amount when amount > 0.0 -> Some(ConditionText.number amount + " money")
                | _ -> None
            | _ -> None)

    type private Builder(project: GameProject) =
        let nodes = Dictionary<string, StoryNode>()
        let order = List<string>()
        let links = List<StoryLink>()
        let npcs = project.Npcs |> List.map (fun n -> n.Id, n) |> dict

        member _.Nodes = nodes
        member _.Order = order
        member _.Links = links

        member _.Add(kind: string, id: string, reference: string, title: string, text: string, owner: string) =
            if not (nodes.ContainsKey id) then
                order.Add id

                nodes.[id] <-
                    {
                        Id = id
                        Kind = kind
                        Ref = reference
                        Title = title
                        Text = text
                        Owner = owner
                        Reachable = false
                        Column = 0
                        Row = 0
                    }

        member this.Link(from: string, target: string, kind: string, label: string, conditions: string, once: bool) =
            if not (nodes.ContainsKey target) then
                // Something the project does not have: Problems names it; the graph shows where it is asked for.
                let reference = target.Substring(target.IndexOf(':') + 1)
                this.Add(StoryKinds.Missing, target, reference, reference, "Not in the project.", "")

            links.Add
                {
                    From = from
                    To = target
                    Kind = kind
                    Label = label
                    Conditions = conditions
                    Once = once
                }

        /// The node of dialogue `dialogueId` as NPC `npcId` says it: that NPC's, else any NPC's.
        member _.Dialogue(npcId: string, dialogueId: string) : string =
            let owns (npc: Npc) =
                npc.Dialogue |> List.exists (fun d -> d.Id = dialogueId)

            match npcs.TryGetValue npcId with
            | true, npc when owns npc -> dialogueNode npcId dialogueId
            | _ ->
                match project.Npcs |> List.tryFind owns with
                | Some npc -> dialogueNode npc.Id dialogueId
                | None -> dialogueNode npcId dialogueId

        /// The links an outcome list makes from `from`.
        member this.Outcomes(from: string, outcomes: EventOutcome list, conditions: string, once: bool) =
            for outcome in outcomes do
                match outcome.Type with
                | EventOutcomeTypes.StartCutscene when hasText outcome.CutsceneId ->
                    this.Link(from, nodeId StoryKinds.Cutscene outcome.CutsceneId.Value, "plays", "plays", conditions, once)
                | EventOutcomeTypes.StartDialogue when hasText outcome.NpcId ->
                    let npcId = outcome.NpcId.Value

                    let dialogueId =
                        match outcome.DialogueId with
                        | Some id when id <> "" -> Some id
                        | _ ->
                            match npcs.TryGetValue npcId with
                            | true, npc -> npc.Dialogue |> List.tryHead |> Option.map (fun d -> d.Id)
                            | _ -> None

                    match dialogueId with
                    | Some id -> this.Link(from, this.Dialogue(npcId, id), "starts", "starts", conditions, once)
                    | None -> ()
                | EventOutcomeTypes.StartQuest
                | EventOutcomeTypes.CompleteQuest when hasText outcome.QuestId ->
                    let verb =
                        if outcome.Type = EventOutcomeTypes.StartQuest then
                            "starts"
                        else
                            "completes"

                    this.Link(from, nodeId StoryKinds.Quest outcome.QuestId.Value, "starts", verb, conditions, once)
                | EventOutcomeTypes.PerformAction when hasText outcome.ActionId ->
                    this.Link(from, nodeId StoryKinds.Action outcome.ActionId.Value, "runs", "runs", conditions, once)
                | EventOutcomeTypes.StartMinigame when hasText outcome.MinigameId ->
                    this.Link(from, nodeId StoryKinds.Minigame outcome.MinigameId.Value, "starts", "starts", conditions, once)
                | _ -> ()

    /// The first line a cutscene says.
    let private firstLine (cutscene: Cutscene) : string =
        cutscene.Steps
        |> List.tryPick (fun step ->
            match step.Type, step.Text with
            | (CutsceneStepTypes.Say | CutsceneStepTypes.Choice), Some text when text <> "" -> Some text
            | _ -> None)
        |> Option.defaultValue ""

    /// Columns by distance from what starts a story, rows in project order within a column.
    let private layout (nodes: StoryNode list) (links: StoryLink list) (roots: string list) : StoryNode list =
        let forward = Dictionary<string, List<string>>()

        for link in links do
            match forward.TryGetValue link.From with
            | true, list -> list.Add link.To
            | _ -> forward.[link.From] <- List<string>([ link.To ])

        let depth = Dictionary<string, int>()
        let queue = Queue<string>()

        for root in roots do
            if not (depth.ContainsKey root) then
                depth.[root] <- 0
                queue.Enqueue root

        while queue.Count > 0 do
            let current = queue.Dequeue()

            match forward.TryGetValue current with
            | true, targets ->
                for target in targets do
                    if not (depth.ContainsKey target) then
                        depth.[target] <- depth.[current] + 1
                        queue.Enqueue target
            | _ -> ()

        // What nothing leads to starts a column of its own run, so its own links still read left to right.
        for node in nodes do
            if not (depth.ContainsKey node.Id) then
                depth.[node.Id] <- 0
                queue.Enqueue node.Id

                while queue.Count > 0 do
                    let current = queue.Dequeue()

                    match forward.TryGetValue current with
                    | true, targets ->
                        for target in targets do
                            if not (depth.ContainsKey target) then
                                depth.[target] <- depth.[current] + 1
                                queue.Enqueue target
                    | _ -> ()

        let rows = Dictionary<int, int>()

        nodes
        |> List.map (fun node ->
            let column = depth.[node.Id]

            let row =
                match rows.TryGetValue column with
                | true, used -> used
                | _ -> 0

            rows.[column] <- row + 1

            { node with Column = column; Row = row })

    /// The ids a script's code writes as texts ('id', "id" or `id`).
    let private scriptNames (source: string) : HashSet<string> =
        let names = HashSet<string>()
        let mutable i = 0

        while i < source.Length do
            let quote = source.[i]

            if quote = '\'' || quote = '"' || quote = '`' then
                let close = source.IndexOf(quote, i + 1)

                if close > i then
                    let text = source.Substring(i + 1, close - i - 1)

                    if text.Length > 0 && text.Length <= 80 && not (text.Contains '\n') then
                        names.Add text |> ignore

                    i <- close + 1
                else
                    i <- source.Length
            else
                i <- i + 1

        names

    /// The story graph of a project.
    let build (project: GameProject) : StoryGraph =
        let b = Builder project
        let cutscenes = orEmpty project.Cutscenes
        let roots = List<string>()

        // ── What is said and played ──
        for npc in project.Npcs do
            let lines = orEmpty npc.Lines

            if not npc.Dialogue.IsEmpty || not lines.IsEmpty then
                let talk = nodeId StoryKinds.Npc npc.Id

                let text =
                    match lines.Length with
                    | 0 -> ""
                    | 1 -> "1 line of the day"
                    | n -> sprintf "%d lines of the day" n

                b.Add(StoryKinds.Npc, talk, npc.Id, npc.Name, text, npc.Id)
                roots.Add talk

            for dialogue in npc.Dialogue do
                b.Add(StoryKinds.Dialogue, dialogueNode npc.Id dialogue.Id, dialogue.Id, dialogue.Id, dialogue.Text, npc.Id)

        for cutscene in cutscenes do
            let title = if cutscene.Name = "" then cutscene.Id else cutscene.Name
            b.Add(StoryKinds.Cutscene, nodeId StoryKinds.Cutscene cutscene.Id, cutscene.Id, title, firstLine cutscene, "")

        for quest in project.Quests do
            b.Add(StoryKinds.Quest, nodeId StoryKinds.Quest quest.Id, quest.Id, quest.Name, quest.Description, defaultArg quest.Giver "")

        for shop in project.Shops do
            b.Add(StoryKinds.Shop, nodeId StoryKinds.Shop shop.Id, shop.Id, shop.Name, "", "")

        for action in project.Actions do
            b.Add(StoryKinds.Action, nodeId StoryKinds.Action action.Id, action.Id, action.Name, action.Description, "")

        for minigame in project.Minigames do
            b.Add(StoryKinds.Minigame, nodeId StoryKinds.Minigame minigame.Id, minigame.Id, minigame.Name, "", "")

        // ── Talking and answering ──
        for npc in project.Npcs do
            match npc.Dialogue with
            | first :: _ -> b.Link(nodeId StoryKinds.Npc npc.Id, dialogueNode npc.Id first.Id, "talk", "talk", "", false)
            | [] -> ()

            for dialogue in npc.Dialogue do
                let from = dialogueNode npc.Id dialogue.Id

                for option in dialogue.Options do
                    let conditions = answerConditions option
                    let once = option.Once = Some true
                    let label = shorten 60 option.Text

                    match option.NextDialogueId with
                    | Some next when next <> "" -> b.Link(from, b.Dialogue(npc.Id, next), "answer", label, conditions, once)
                    | _ -> ()

                    match option.OfferQuestId with
                    | Some quest when quest <> "" -> b.Link(from, nodeId StoryKinds.Quest quest, "offers", label, conditions, once)
                    | _ -> ()

                    match option.OpenShopId with
                    | Some shop when shop <> "" -> b.Link(from, nodeId StoryKinds.Shop shop, "opens", label, conditions, once)
                    | _ -> ()

                    match option.ActionId with
                    | Some action when action <> "" -> b.Link(from, nodeId StoryKinds.Action action, "runs", label, conditions, once)
                    | _ -> ()

        // ── What starts dialogues and cutscenes ──
        for event in project.Events do
            let starts =
                event.Outcomes
                |> List.exists (fun o ->
                    match o.Type with
                    | EventOutcomeTypes.StartCutscene
                    | EventOutcomeTypes.StartDialogue -> true
                    | _ -> false)

            if starts then
                let id = nodeId StoryKinds.Event event.Id
                let where = if event.SceneId = "" then "" else " in " + event.SceneId
                b.Add(StoryKinds.Event, id, event.Id, event.Name, sprintf "On %s%s" event.Trigger where, "")

                if event.Active then
                    roots.Add id

                b.Outcomes(id, event.Outcomes, ConditionText.printList event.Conditions, not event.Repeatable)

        for action in project.Actions do
            // Any tile, item, key or answer may run an action: it is taken as something the game does.
            let id = nodeId StoryKinds.Action action.Id
            roots.Add id
            b.Outcomes(id, action.Outcomes, ConditionText.printList action.Conditions, false)

        for minigame in project.Minigames do
            let id = nodeId StoryKinds.Minigame minigame.Id

            for tier in minigame.ResultTiers do
                b.Outcomes(id, tier.Outcomes, sprintf "score %s or more" (ConditionText.number tier.MinScore), false)

        for mail in orEmpty project.Mail do
            if not mail.Outcomes.IsEmpty then
                let id = nodeId StoryKinds.Mail mail.Id
                b.Add(StoryKinds.Mail, id, mail.Id, mail.Subject, "Read in the mailbox", "")
                roots.Add id
                b.Outcomes(id, mail.Outcomes, "", not mail.Repeat)

        for quest in project.Quests do
            let id = nodeId StoryKinds.Quest quest.Id
            b.Outcomes(id, orEmpty quest.OnFail, "the quest fails", false)

            if quest.AutoStart = Some true then
                roots.Add id

        for festival in project.Settings.Calendar.Festivals do
            match festival.Program with
            | None -> ()
            | Some program ->
                let id = nodeId StoryKinds.Festival festival.Id
                b.Add(StoryKinds.Festival, id, festival.Id, festival.Name, sprintf "%s %s" festival.SeasonId (ConditionText.number festival.Day), "")
                roots.Add id
                let conditions = ConditionText.printList program.Conditions

                for guest in program.Attendance do
                    match guest.DialogueId with
                    | Some dialogue when dialogue <> "" -> b.Link(id, b.Dialogue(guest.NpcId, dialogue), "talk", "talk at the festival", conditions, false)
                    | _ -> ()

                match program.Activity with
                | None -> ()
                | Some activity ->
                    match activity.CutsceneId with
                    | Some cutscene when cutscene <> "" -> b.Link(id, nodeId StoryKinds.Cutscene cutscene, "plays", "activity", conditions, false)
                    | _ -> ()

                    match activity.ActionId with
                    | Some action when action <> "" -> b.Link(id, nodeId StoryKinds.Action action, "runs", "activity", conditions, false)
                    | _ -> ()

                    match activity.MinigameId with
                    | Some minigame when minigame <> "" -> b.Link(id, nodeId StoryKinds.Minigame minigame, "starts", "activity", conditions, false)
                    | _ -> ()

                match program.ShopId with
                | Some shop when shop <> "" -> b.Link(id, nodeId StoryKinds.Shop shop, "opens", "stall", conditions, false)
                | _ -> ()

                b.Outcomes(id, program.OnMiss, "the festival is missed", false)

        for heart in orEmpty project.HeartEvents do
            let id = nodeId StoryKinds.HeartEvent heart.Id

            let where =
                match heart.SceneId with
                | Some scene when scene <> "" -> "On entering " + scene
                | _ -> "On talking to " + heart.NpcId

            b.Add(StoryKinds.HeartEvent, id, heart.Id, heart.Name, where, heart.NpcId)
            roots.Add id

            let conditions =
                [
                    sprintf "hearts %s %s.." (ConditionText.word heart.NpcId) (ConditionText.number heart.Hearts)
                    if not heart.Conditions.IsEmpty then
                        ConditionText.printList heart.Conditions
                ]
                |> String.concat ", "

            b.Link(id, nodeId StoryKinds.Cutscene heart.CutsceneId, "plays", "plays", conditions, true)

        match project.Settings.Relationships with
        | Some rules ->
            match rules.WeddingCutsceneId with
            | Some cutscene when cutscene <> "" ->
                let id = nodeId StoryKinds.Wedding "wedding"
                b.Add(StoryKinds.Wedding, id, "wedding", "The wedding", "The day of the wedding", "")
                roots.Add id
                b.Link(id, nodeId StoryKinds.Cutscene cutscene, "plays", "plays", "", false)
            | _ -> ()
        | None -> ()

        // ── What cutscenes start ──
        for cutscene in cutscenes do
            let id = nodeId StoryKinds.Cutscene cutscene.Id

            for step in cutscene.Steps do
                if step.Type = CutsceneStepTypes.Outcomes then
                    // A cutscene never starts another while it plays (the engine ignores it).
                    b.Outcomes(
                        id,
                        step.Outcomes
                        |> List.filter (fun o -> o.Type <> EventOutcomeTypes.StartCutscene),
                        "",
                        false
                    )

        // ── Scripts: the ids their code names ──
        for script in orEmpty project.Scripts do
            if not script.Disabled && script.Id.Trim() <> "" && script.Source <> "" then
                let names = scriptNames script.Source
                let id = nodeId StoryKinds.Script script.Id
                let mutable added = false

                let name (target: string) =
                    if not added then
                        b.Add(StoryKinds.Script, id, script.Id, defaultArg script.Name script.Id, "Code names it", "")
                        roots.Add id
                        added <- true

                    b.Link(id, target, "names", "names", "", false)

                for cutscene in cutscenes do
                    if names.Contains cutscene.Id then
                        name (nodeId StoryKinds.Cutscene cutscene.Id)

                for npc in project.Npcs do
                    for dialogue in npc.Dialogue do
                        if names.Contains dialogue.Id then
                            name (dialogueNode npc.Id dialogue.Id)

        // ── Reachability ──
        let links = List.ofSeq b.Links
        let forward = links |> List.groupBy (fun l -> l.From) |> dict
        let reached = HashSet<string>()
        let queue = Queue<string>()

        for root in roots do
            if reached.Add root then
                queue.Enqueue root

        while queue.Count > 0 do
            match forward.TryGetValue(queue.Dequeue()) with
            | true, out ->
                for link in out do
                    if reached.Add link.To then
                        queue.Enqueue link.To
            | _ -> ()

        let nodes =
            b.Order
            |> Seq.map (fun id ->
                let node = b.Nodes.[id]

                { node with
                    // Quests, shops and minigames are reached in ways of their own (boards, tiles, stalls).
                    Reachable =
                        reached.Contains id
                        || (node.Kind <> StoryKinds.Dialogue
                            && node.Kind <> StoryKinds.Cutscene
                            && node.Kind <> StoryKinds.Missing)
                })
            |> List.ofSeq

        {
            Nodes = layout nodes links (List.ofSeq roots)
            Links = links
        }

    let tryNode (id: string) (graph: StoryGraph) : StoryNode option =
        graph.Nodes |> List.tryFind (fun n -> n.Id = id)

    /// The part of the graph around `ids`: everything they lead to, and everything that leads to
    /// them, laid out again.
    let around (ids: string list) (graph: StoryGraph) : StoryGraph =
        let keep = HashSet<string>()

        let walk (next: string -> string list) =
            let queue = Queue<string>(ids)
            let seen = HashSet<string>(ids)

            while queue.Count > 0 do
                let current = queue.Dequeue()
                keep.Add current |> ignore

                for other in next current do
                    if seen.Add other then
                        queue.Enqueue other

        let outOf = graph.Links |> List.groupBy (fun l -> l.From) |> dict
        let into = graph.Links |> List.groupBy (fun l -> l.To) |> dict

        walk (fun id ->
            match outOf.TryGetValue id with
            | true, links -> links |> List.map (fun l -> l.To)
            | _ -> [])

        walk (fun id ->
            match into.TryGetValue id with
            | true, links -> links |> List.map (fun l -> l.From)
            | _ -> [])

        let nodes = graph.Nodes |> List.filter (fun n -> keep.Contains n.Id)

        let links =
            graph.Links |> List.filter (fun l -> keep.Contains l.From && keep.Contains l.To)

        let called = HashSet<string>(links |> List.map (fun l -> l.To))

        let roots =
            nodes
            |> List.filter (fun n -> not (called.Contains n.Id))
            |> List.map (fun n -> n.Id)

        {
            Nodes = layout nodes links roots
            Links = links
        }

    /// The part of the graph that is NPC `npcId`'s: its talk, its dialogues and what they touch.
    let ofNpc (npcId: string) (graph: StoryGraph) : StoryGraph =
        let own =
            graph.Nodes
            |> List.filter (fun n -> n.Owner = npcId && (n.Kind = StoryKinds.Npc || n.Kind = StoryKinds.Dialogue))
            |> List.map (fun n -> n.Id)

        around own graph

    /// What leads to node `id`.
    let callers (id: string) (graph: StoryGraph) : StoryCaller list =
        graph.Links
        |> List.filter (fun l -> l.To = id)
        |> List.map (fun link ->
            let title =
                match tryNode link.From graph with
                | Some node when node.Kind = StoryKinds.Dialogue -> sprintf "%s (%s)" node.Ref node.Owner
                | Some node -> node.Title
                | None -> link.From

            {
                Node = link.From
                Title = title
                How =
                    match link.Kind with
                    | "answer"
                    | "offers"
                    | "opens"
                    | "runs" when link.Label <> link.Kind && link.Label <> "activity" && link.Label <> "stall" -> sprintf "answer “%s”" link.Label
                    | _ -> link.Label
                Conditions = link.Conditions
                Once = link.Once
            })

    /// The answers of dialogue `dialogueId` of NPC `npcId`, each with its conditions, effects and
    /// where it leads.
    let answers (project: GameProject) (npcId: string) (dialogueId: string) : StoryAnswer list =
        let name (list: 'T list) (idOf: 'T -> string) (nameOf: 'T -> string) (id: string) =
            match list |> List.tryFind (fun x -> idOf x = id) with
            | Some x when nameOf x <> "" -> nameOf x
            | _ -> id

        match project.Npcs |> List.tryFind (fun n -> n.Id = npcId) with
        | None -> []
        | Some npc ->
            match npc.Dialogue |> List.tryFind (fun d -> d.Id = dialogueId) with
            | None -> []
            | Some dialogue ->
                dialogue.Options
                |> List.mapi (fun index option ->
                    let targets =
                        [
                            match option.NextDialogueId with
                            | Some next when next <> "" ->
                                let owner =
                                    if npc.Dialogue |> List.exists (fun d -> d.Id = next) then
                                        npc.Id
                                    else
                                        project.Npcs
                                        |> List.tryFind (fun n -> n.Dialogue |> List.exists (fun d -> d.Id = next))
                                        |> Option.map (fun n -> n.Id)
                                        |> Option.defaultValue npc.Id

                                dialogueNode owner next, "goes to " + next
                            | _ -> ()
                            match option.OfferQuestId with
                            | Some quest when quest <> "" ->
                                nodeId StoryKinds.Quest quest, "offers quest " + name project.Quests (fun q -> q.Id) (fun q -> q.Name) quest
                            | _ -> ()
                            match option.OpenShopId with
                            | Some shop when shop <> "" ->
                                nodeId StoryKinds.Shop shop, "opens shop " + name project.Shops (fun s -> s.Id) (fun s -> s.Name) shop
                            | _ -> ()
                            match option.ActionId with
                            | Some action when action <> "" ->
                                nodeId StoryKinds.Action action, "runs action " + name project.Actions (fun a -> a.Id) (fun a -> a.Name) action
                            | _ -> ()
                        ]

                    {
                        Index = index
                        Text = option.Text
                        Conditions = answerConditions option
                        Once = option.Once = Some true
                        Effects = answerEffects option
                        Target =
                            match targets with
                            | (target, _) :: _ -> target
                            | [] -> ""
                        Leads = targets |> List.map snd |> String.concat ", "
                    })

    /// The lines of the day of NPC `npcId`: each with its conditions as text.
    let linesOf (project: GameProject) (npcId: string) : (string * string) list =
        match project.Npcs |> List.tryFind (fun n -> n.Id = npcId) with
        | None -> []
        | Some npc ->
            orEmpty npc.Lines
            |> List.map (fun line -> ConditionText.printList line.Conditions, line.Text)

    /// Dialogues and cutscenes nothing in the game leads to.
    let unreachable (graph: StoryGraph) : StoryNode list =
        graph.Nodes
        |> List.filter (fun n ->
            not n.Reachable
            && (n.Kind = StoryKinds.Dialogue || n.Kind = StoryKinds.Cutscene))

/// A track of the scene timeline (`TimelineTrack.Kind`).
[<RequireQualifiedAccess>]
module TrackKinds =
    /// Lines and questions.
    [<Literal>]
    let Dialogue = "dialogue"

    /// One actor's blocking: moves, places, turns, emotes and clips.
    [<Literal>]
    let Actor = "actor"

    [<Literal>]
    let Camera = "camera"

    /// Fades and cuts to another scene.
    [<Literal>]
    let Screen = "screen"

    /// Music and sounds.
    [<Literal>]
    let Audio = "audio"

    /// Jumps, outcomes and the end.
    [<Literal>]
    let Logic = "logic"

type TimelineTrack =
    {
        /// `dialogue`, `actor:ID`, `camera`, `screen`, `audio` or `logic`.
        Id: string
        /// One of `TrackKinds`.
        Kind: string
        Name: string
    }

/// One step of a cutscene on its track.
type TimelineClip =
    {
        /// The step's index in the cutscene.
        Step: int
        Track: string
        Type: string
        /// Seconds from the start, when the steps run in order and every line is read at the pace the timeline assumes.
        Start: float
        /// Seconds it lasts (0: at once).
        Duration: float
        /// It holds the next step back while it lasts.
        Holds: bool
        Label: string
        /// The tile a move, place, camera or scene step names.
        Tile: (int * int) option
        /// A play can get to it.
        Reachable: bool
    }

/// Where an actor stands as far as the steps say.
type StageMark =
    {
        Actor: string
        X: int
        Y: int
        /// Empty when no step turned it.
        Direction: string
    }

/// The stage before a step as the steps before it leave it: the scene (empty until a `scene`
/// step names one: the cutscene plays where it starts), where the camera looks and where the
/// actors were put. What a play really shows is the game's to say (the stage preview).
type StageState =
    {
        SceneId: string
        /// `player`, an actor id or `tile`.
        CameraOn: string
        CameraTile: (int * int) option
        Actors: StageMark list
    }

/// A question of a cutscene with its answers and where each goes.
type TimelineChoice =
    {
        Step: int
        Question: string
        /// `(answer, step it goes on from)`.
        Answers: (string * int) list
    }

type SceneTimeline =
    {
        CutsceneId: string
        Tracks: TimelineTrack list
        Clips: TimelineClip list
        /// Seconds the steps take run in order.
        Duration: float
        Choices: TimelineChoice list
        /// Steps no play can get to.
        Unreachable: int list
        /// The actors the steps name, the player first when named.
        Actors: string list
        /// The scenes the cutscene cuts to, in order.
        Scenes: string list
    }

/// The scene timeline: a cutscene's steps laid out on tracks over time (lines, each actor's
/// blocking, the camera, the screen, audio and logic) with what each step waits for, the
/// questions and where their answers go, and the steps no play can reach.
///
/// Times are an estimate for laying the steps out, not a measurement: a line takes as long as
/// the player reads it (`readingSeconds`), a walk as long as its distance at the player's speed
/// from where the steps last put the actor (a second when they have not), and jumps are not
/// followed. The rehearsal plays the real thing.
[<CompilationRepresentation(CompilationRepresentationFlags.ModuleSuffix)>]
module SceneTimeline =
    /// Seconds a line of `text` is given on the timeline: 15 characters a second, 1.5 at least.
    let readingSeconds (text: string) : float =
        max 1.5 (Math.Round(float text.Length / 15.0, 1))

    let private trackOf (step: CutsceneStep) : string =
        let actor () =
            match step.Actor with
            | Some actor when actor <> "" -> "actor:" + actor
            | _ -> TrackKinds.Logic

        match step.Type with
        | CutsceneStepTypes.Say
        | CutsceneStepTypes.Choice -> TrackKinds.Dialogue
        | CutsceneStepTypes.Move
        | CutsceneStepTypes.Face
        | CutsceneStepTypes.Emote
        | CutsceneStepTypes.Animate
        | CutsceneStepTypes.Place -> actor ()
        | CutsceneStepTypes.Camera -> TrackKinds.Camera
        | CutsceneStepTypes.Fade
        | CutsceneStepTypes.Scene -> TrackKinds.Screen
        | CutsceneStepTypes.Music
        | CutsceneStepTypes.Sound -> TrackKinds.Audio
        | _ -> TrackKinds.Logic

    let private tileOf (step: CutsceneStep) : (int * int) option =
        match step.X, step.Y with
        | Some x, Some y -> Some(int x, int y)
        | _ -> None

    /// What a step does, in a few words.
    let describe (step: CutsceneStep) : string =
        let text (value: string option) = defaultArg value ""

        let at () =
            match tileOf step with
            | Some(x, y) -> sprintf "(%d, %d)" x y
            | None -> "?"

        let short (value: string) =
            let flat = value.Replace('\n', ' ')

            if flat.Length <= 48 then
                flat
            else
                flat.Substring(0, 47).TrimEnd() + "…"

        match step.Type with
        | CutsceneStepTypes.Say ->
            match step.Speaker with
            | Some speaker when speaker <> "" -> sprintf "%s: %s" speaker (short (text step.Text))
            | _ -> short (text step.Text)
        | CutsceneStepTypes.Choice -> sprintf "? %s (%d answers)" (short (text step.Text)) step.Options.Length
        | CutsceneStepTypes.Jump ->
            if step.Conditions.IsEmpty then
                "jump to " + text step.Goto
            else
                sprintf "jump to %s if %s" (text step.Goto) (ConditionText.printList step.Conditions)
        | CutsceneStepTypes.Move -> sprintf "walk to %s%s" (at ()) (if step.Wait = Some false then ", not waited for" else "")
        | CutsceneStepTypes.Place ->
            match step.SceneId with
            | Some scene when scene <> "" -> sprintf "appear at %s in %s" (at ()) scene
            | _ -> "appear at " + at ()
        | CutsceneStepTypes.Face -> "face " + text step.Direction
        | CutsceneStepTypes.Emote -> "emote " + text step.Emote
        | CutsceneStepTypes.Animate -> "clip " + text step.Animation
        | CutsceneStepTypes.Wait -> "wait"
        | CutsceneStepTypes.Camera ->
            match step.Actor, tileOf step with
            | Some actor, _ when actor <> "" -> "follow " + actor
            | _, Some _ -> "pan to " + at ()
            | _ -> "back to the player"
        | CutsceneStepTypes.Fade -> sprintf "fade %s%s" (text step.Mode) (if text step.Color = "" then "" else " " + text step.Color)
        | CutsceneStepTypes.Scene -> sprintf "cut to %s %s" (text step.SceneId) (if tileOf step = None then "" else at ())
        | CutsceneStepTypes.Music ->
            if text step.SoundId = "" then
                "the game's music"
            else
                "music " + text step.SoundId
        | CutsceneStepTypes.Sound -> "sound " + text step.SoundId
        | CutsceneStepTypes.Outcomes ->
            match step.Outcomes |> List.map (fun o -> o.Type) with
            | [] -> "outcomes"
            | types -> String.concat ", " types
        | CutsceneStepTypes.End -> "end"
        | other -> other

    /// The index of the step labelled `label`.
    let private labelled (cutscene: Cutscene) (label: string) : int option =
        if label = "" then
            None
        else
            cutscene.Steps |> List.tryFindIndex (fun s -> s.Label = Some label)

    /// The steps a step can hand over to, by index (the count of steps: the end).
    let successors (cutscene: Cutscene) (index: int) : int list =
        let step = cutscene.Steps.[index]
        let next = index + 1

        match step.Type with
        | CutsceneStepTypes.End -> []
        | CutsceneStepTypes.Choice when not step.Options.IsEmpty ->
            step.Options
            |> List.map (fun option -> labelled cutscene option.Goto |> Option.defaultValue next)
            |> List.distinct
        | CutsceneStepTypes.Jump ->
            let target = labelled cutscene (defaultArg step.Goto "") |> Option.defaultValue next

            if step.Conditions.IsEmpty then
                [ target ]
            else
                List.distinct [ target; next ]
        | _ -> [ next ]

    /// The steps no play can get to.
    let unreachable (cutscene: Cutscene) : int list =
        let count = cutscene.Steps.Length
        let reached = HashSet<int>()
        let queue = Queue<int>()

        if count > 0 then
            reached.Add 0 |> ignore
            queue.Enqueue 0

        while queue.Count > 0 do
            for next in successors cutscene (queue.Dequeue()) do
                if next < count && reached.Add next then
                    queue.Enqueue next

        [ 0 .. count - 1 ] |> List.filter (fun k -> not (reached.Contains k))

    /// The stage as the steps before `index` leave it (see `StageState`).
    let stageBefore (cutscene: Cutscene) (index: int) : StageState =
        let actors = Dictionary<string, StageMark>()
        let order = List<string>()
        let mutable scene = ""
        let mutable cameraOn = "player"
        let mutable cameraTile = None

        let put (actor: string) (x: int) (y: int) (direction: string option) =
            let before =
                match actors.TryGetValue actor with
                | true, mark -> mark.Direction
                | _ -> ""

            if not (actors.ContainsKey actor) then
                order.Add actor

            actors.[actor] <-
                {
                    Actor = actor
                    X = x
                    Y = y
                    Direction = defaultArg direction before
                }

        for step in cutscene.Steps |> List.truncate (max 0 index) do
            let actor = defaultArg step.Actor ""

            match step.Type, tileOf step with
            | CutsceneStepTypes.Scene, tile ->
                match step.SceneId with
                | Some id when id <> "" ->
                    scene <- id
                    // Another map: where the others stood no longer says where they are.
                    actors.Clear()
                    order.Clear()
                    cameraOn <- "player"
                    cameraTile <- None

                    match tile with
                    | Some(x, y) -> put "player" x y step.Direction
                    | None -> ()
                | _ -> ()
            | (CutsceneStepTypes.Move | CutsceneStepTypes.Place), Some(x, y) when actor <> "" -> put actor x y step.Direction
            | CutsceneStepTypes.Face, _ when actor <> "" ->
                match actors.TryGetValue actor, step.Direction with
                | (true, mark), Some direction -> actors.[actor] <- { mark with Direction = direction }
                | _ -> ()
            | CutsceneStepTypes.Camera, tile ->
                if actor <> "" then
                    cameraOn <- actor
                    cameraTile <- None
                else
                    match tile with
                    | Some t ->
                        cameraOn <- "tile"
                        cameraTile <- Some t
                    | None ->
                        cameraOn <- "player"
                        cameraTile <- None
            | _ -> ()

        {
            SceneId = scene
            CameraOn = cameraOn
            CameraTile = cameraTile
            Actors = order |> Seq.map (fun actor -> actors.[actor]) |> List.ofSeq
        }

    /// The timeline of `cutscene` in `project` (its walking speed and names).
    let build (project: GameProject) (cutscene: Cutscene) : SceneTimeline =
        let speed = max 0.1 project.Settings.Movement.PlayerSpeed
        let unreached = HashSet<int>(unreachable cutscene)
        let positions = Dictionary<string, int * int>()
        let mutable clock = 0.0
        let clips = List<TimelineClip>()

        cutscene.Steps
        |> List.iteri (fun index step ->
            let seconds (fallback: float) =
                defaultArg step.Seconds fallback |> max 0.0

            let actor = defaultArg step.Actor ""
            let tile = tileOf step

            let duration, holds =
                match step.Type with
                | CutsceneStepTypes.Say -> readingSeconds (defaultArg step.Text ""), true
                | CutsceneStepTypes.Choice ->
                    let answers = step.Options |> List.sumBy (fun o -> o.Text.Length)
                    readingSeconds (defaultArg step.Text "" + String(' ', answers)), true
                | CutsceneStepTypes.Wait
                | CutsceneStepTypes.Camera
                | CutsceneStepTypes.Fade -> seconds 1.0, true
                | CutsceneStepTypes.Emote -> seconds 1.5, true
                | CutsceneStepTypes.Animate -> seconds 1.0, step.Wait <> Some false
                | CutsceneStepTypes.Move ->
                    let walk =
                        match positions.TryGetValue actor, tile with
                        | (true, (fromX, fromY)), Some(x, y) -> float (abs (x - fromX) + abs (y - fromY)) / speed
                        | _ -> 1.0

                    Math.Round(walk, 2), step.Wait <> Some false
                | _ -> 0.0, false

            match step.Type, tile with
            | CutsceneStepTypes.Scene, _ ->
                positions.Clear()

                match tile with
                | Some t -> positions.["player"] <- t
                | None -> ()
            | (CutsceneStepTypes.Move | CutsceneStepTypes.Place), Some t when actor <> "" -> positions.[actor] <- t
            | _ -> ()

            clips.Add
                {
                    Step = index
                    Track = trackOf step
                    Type = step.Type
                    Start = Math.Round(clock, 2)
                    Duration = duration
                    Holds = holds
                    Label = describe step
                    Tile = tile
                    Reachable = not (unreached.Contains index)
                }

            if holds then
                clock <- clock + duration)

        let actors =
            cutscene.Steps
            |> List.collect (fun step -> [ step.Actor; step.Speaker ] |> List.choose id)
            |> List.filter (fun actor -> actor <> "")
            |> List.distinct
            |> List.sortBy (fun actor -> if actor = "player" then 0 else 1)

        let used = HashSet<string>(clips |> Seq.map (fun clip -> clip.Track))

        let name (actor: string) =
            if actor = "player" then
                "Player"
            else
                match project.Npcs |> List.tryFind (fun n -> n.Id = actor) with
                | Some npc when npc.Name <> "" -> npc.Name
                | _ -> actor

        let tracks =
            [
                yield
                    {
                        Id = TrackKinds.Dialogue
                        Kind = TrackKinds.Dialogue
                        Name = "Lines"
                    }
                for actor in actors do
                    if used.Contains("actor:" + actor) then
                        yield
                            {
                                Id = "actor:" + actor
                                Kind = TrackKinds.Actor
                                Name = name actor
                            }
                yield
                    {
                        Id = TrackKinds.Camera
                        Kind = TrackKinds.Camera
                        Name = "Camera"
                    }
                yield
                    {
                        Id = TrackKinds.Screen
                        Kind = TrackKinds.Screen
                        Name = "Screen"
                    }
                yield
                    {
                        Id = TrackKinds.Audio
                        Kind = TrackKinds.Audio
                        Name = "Audio"
                    }
                yield
                    {
                        Id = TrackKinds.Logic
                        Kind = TrackKinds.Logic
                        Name = "Logic"
                    }
            ]
            |> List.filter (fun track -> track.Kind = TrackKinds.Dialogue || used.Contains track.Id)

        let choices =
            cutscene.Steps
            |> List.indexed
            |> List.filter (fun (_, step) -> step.Type = CutsceneStepTypes.Choice && not step.Options.IsEmpty)
            |> List.map (fun (index, step) ->
                {
                    Step = index
                    Question = defaultArg step.Text ""
                    Answers =
                        step.Options
                        |> List.map (fun option -> option.Text, (labelled cutscene option.Goto |> Option.defaultValue (index + 1)))
                })

        {
            CutsceneId = cutscene.Id
            Tracks = tracks
            Clips = List.ofSeq clips
            Duration = Math.Round(clock, 2)
            Choices = choices
            Unreachable = List.ofSeq unreached |> List.sort
            Actors = actors
            Scenes =
                cutscene.Steps
                |> List.filter (fun step -> step.Type = CutsceneStepTypes.Scene)
                |> List.choose (fun step -> step.SceneId)
                |> List.filter (fun id -> id <> "")
                |> List.distinct
        }

    // ── Editing: every change is the cutscene written back (one undo step) ──

    let private withSteps (cutscene: Cutscene) (steps: CutsceneStep list) : Cutscene = { cutscene with Steps = steps }

    /// `cutscene` with step `index` replaced.
    let setStep (cutscene: Cutscene) (index: int) (step: CutsceneStep) : Cutscene =
        cutscene.Steps
        |> List.mapi (fun k old -> if k = index then step else old)
        |> withSteps cutscene

    /// `cutscene` with `step` put after step `index` (at the start for -1).
    let insertStep (cutscene: Cutscene) (index: int) (step: CutsceneStep) : Cutscene =
        let at = min cutscene.Steps.Length (max 0 (index + 1))

        List.truncate at cutscene.Steps @ step :: List.skip at cutscene.Steps
        |> withSteps cutscene

    /// Whether a step of `kind` lasts its own `Seconds` (a wait, camera, fade, emote or
    /// animation): the timeline lets its clip's end be dragged.
    let hasSeconds (kind: string) =
        kind = CutsceneStepTypes.Wait
        || kind = CutsceneStepTypes.Camera
        || kind = CutsceneStepTypes.Fade
        || kind = CutsceneStepTypes.Emote
        || kind = CutsceneStepTypes.Animate

    let removeStep (cutscene: Cutscene) (index: int) : Cutscene =
        cutscene.Steps
        |> List.indexed
        |> List.filter (fun (k, _) -> k <> index)
        |> List.map snd
        |> withSteps cutscene

    /// `cutscene` with step `index` moved `delta` places (clamped); the second value is where it is now.
    let moveStep (cutscene: Cutscene) (index: int) (delta: int) : Cutscene * int =
        let count = cutscene.Steps.Length

        if index < 0 || index >= count then
            cutscene, index
        else
            let target = min (count - 1) (max 0 (index + delta))
            let step = cutscene.Steps.[index]
            let rest = (removeStep cutscene index).Steps
            withSteps cutscene (List.truncate target rest @ step :: List.skip target rest), target

    /// A new step of `kind` with the fields it needs filled in, at tile `tile` when it takes one.
    let newStep (kind: string) (tile: (int * int) option) : CutsceneStep =
        let x, y =
            match tile with
            | Some(x, y) -> Some(float x), Some(float y)
            | None -> None, None

        let blank =
            { CutsceneStep.Default with
                Type = kind
            }

        match kind with
        | CutsceneStepTypes.Say -> { blank with Text = Some "..." }
        | CutsceneStepTypes.Choice ->
            { blank with
                Text = Some "?"
                Options =
                    [
                        { CutsceneChoice.Default with
                            Text = "Yes"
                        }
                        { CutsceneChoice.Default with
                            Text = "No"
                        }
                    ]
            }
        | CutsceneStepTypes.Move
        | CutsceneStepTypes.Place ->
            { blank with
                Actor = Some "player"
                X = Some(defaultArg x 0.0)
                Y = Some(defaultArg y 0.0)
            }
        | CutsceneStepTypes.Face ->
            { blank with
                Actor = Some "player"
                Direction = Some Directions.Down
            }
        | CutsceneStepTypes.Emote ->
            { blank with
                Actor = Some "player"
                Emote = Some "exclaim"
            }
        | CutsceneStepTypes.Animate ->
            { blank with
                Actor = Some "player"
                Animation = Some "hold-up"
            }
        | CutsceneStepTypes.Camera -> { blank with X = x; Y = y }
        | CutsceneStepTypes.Fade -> { blank with Mode = Some "out" }
        | CutsceneStepTypes.Wait -> { blank with Seconds = Some 1.0 }
        | _ -> blank

/// The story checks: cutscene steps no play can reach, and cutscenes nothing starts. A plugin
/// can start a cutscene in ways the graph cannot see, so with pack plugins installed a cutscene
/// nothing starts is info.
module internal ChecksStory =
    let run (project: GameProject) (sink: Sink) =
        let cutscenes = defaultArg project.Cutscenes []

        if not cutscenes.IsEmpty then
            let graph = StoryGraph.build project

            let pluginsCanStart =
                project.ContentPacks
                |> List.exists (fun install -> install.Enabled && not (List.isEmpty install.Pack.Plugins))

            let unstarted =
                StoryGraph.unreachable graph
                |> List.filter (fun node -> node.Kind = StoryKinds.Cutscene)
                |> List.map (fun node -> node.Ref)
                |> set

            cutscenes
            |> List.iteri (fun c cutscene ->
                let path = sprintf "cutscenes[%d]" c
                let target = Some(NavigationTarget.Cutscene cutscene.Id)
                let label = sprintf "Cutscene \"%s\"" cutscene.Name

                if unstarted.Contains cutscene.Id then
                    sink.Add(
                        (if pluginsCanStart then Severity.Info else Severity.Warning),
                        "cutscene.neverStarted",
                        path,
                        sprintf "%s is never played (no event, action, festival, heart event or script starts it)" label,
                        target
                    )

                for index in SceneTimeline.unreachable cutscene do
                    sink.Warning(
                        "cutscene.unreachableStep",
                        sprintf "%s.steps[%d]" path index,
                        sprintf
                            "%s never gets to step %d (%s): a jump or an end before it always leaves"
                            label
                            (index + 1)
                            (SceneTimeline.describe cutscene.Steps.[index]),
                        target
                    ))
