using FarmEngine.Authoring;
using FarmEngine.Interop;
using FarmEngine.Schemas;
using Tractr.App.Mvvm;
using Tractr.App.Projects;

namespace Tractr.App.ViewModels.EditMode;

/// <summary>What the stage preview should show: a cutscene played to a step with these answers.</summary>
public sealed record StageRequest(string CutsceneId, IReadOnlyList<int> Choices, int? Step, string? TestStateId, string Locale);

/// <summary>
/// The Story window's state: the story graph (what is shown of it, the selected place, who
/// calls it, its answers and what nothing leads to), the selected cutscene's timeline and step,
/// the test state and language the stage preview and the rehearsal use, and the last rehearsal.
/// F# builds the graph and the timeline and makes every edit (one undo step each); the Rust
/// player plays the rehearsal. This class keeps the selection.
/// </summary>
public sealed class StoryViewModel : ObservableObject
{
    /// <summary>The focus that shows the whole story.</summary>
    public const string WholeStory = "";

    /// <summary>The focus that shows what leads to and from the selected place.</summary>
    public const string AroundSelection = "@selection";

    private readonly ProjectWorkspace _workspace;
    private StoryGraph? _graph;
    private StoryGraph? _shown;
    private string _focus = WholeStory;
    private string? _selectedNode;
    private string? _cutsceneId;
    private int _step = -1;
    private string? _testStateId;
    private string _locale = "";
    private string _message = "";
    private RehearsalCutscene? _rehearsal;
    private int _path = -1;

    public StoryViewModel(ProjectWorkspace workspace)
    {
        _workspace = workspace ?? throw new ArgumentNullException(nameof(workspace));
        _workspace.ProjectChanged += OnProjectChanged;
        _cutsceneId = Cutscenes.FirstOrDefault()?.Id;
    }

    /// <summary>Raised when the graph, a selection or the timeline changed: the view shows them again.</summary>
    public event EventHandler? Changed;

    private GameProject? Project => _workspace.Current;

    // ── The graph ──

    /// <summary>The whole story graph.</summary>
    public StoryGraph Graph => _graph ??= Project is { } project ? StoryTools.Graph(project) : new StoryGraph(Microsoft.FSharp.Collections.FSharpList<StoryNode>.Empty, Microsoft.FSharp.Collections.FSharpList<StoryLink>.Empty);

    /// <summary>What the canvas shows: the whole graph, one NPC's part, or the part around the selection.</summary>
    public StoryGraph Shown
    {
        get
        {
            if (_shown is not null) return _shown;
            _shown = _focus switch
            {
                WholeStory => Graph,
                AroundSelection => _selectedNode is { } node ? StoryTools.Around(Graph, node) : Graph,
                var npc => StoryTools.OfNpc(Graph, npc),
            };
            return _shown;
        }
    }

    /// <summary><see cref="WholeStory"/>, <see cref="AroundSelection"/> or an NPC id.</summary>
    public string Focus
    {
        get => _focus;
        set
        {
            if (_focus == value) return;
            _focus = value;
            _shown = null;
            OnPropertyChanged();
            Changed?.Invoke(this, EventArgs.Empty);
        }
    }

    /// <summary>The NPCs that say something: (id, name).</summary>
    public IReadOnlyList<(string Id, string Name)> Speakers =>
        Project is { } project ? [.. StoryTools.Speakers(project).Select(pair => (pair.Item1, pair.Item2))] : [];

    public string? SelectedNodeId => _selectedNode;

    public StoryNode? SelectedNode => _selectedNode is { } id ? StoryTools.Node(Graph, id) : null;

    /// <summary>What leads to the selected place.</summary>
    public IReadOnlyList<StoryCaller> Callers => _selectedNode is { } id ? StoryTools.Callers(Graph, id) : [];

    /// <summary>The selected dialogue's answers with their conditions, effects and where they lead.</summary>
    public IReadOnlyList<StoryAnswer> Answers =>
        Project is { } project && SelectedNode is { Kind: StoryKinds.Dialogue } node ? StoryTools.Answers(project, node.Owner, node.Ref) : [];

    /// <summary>The selected NPC's lines of the day: (conditions, text).</summary>
    public IReadOnlyList<(string Conditions, string Text)> Lines =>
        Project is { } project && SelectedNode is { Kind: StoryKinds.Npc } node
            ? [.. StoryTools.Lines(project, node.Ref).Select(pair => (pair.Item1, pair.Item2))]
            : [];

    /// <summary>Dialogues and cutscenes nothing in the game leads to.</summary>
    public IReadOnlyList<StoryNode> Unreachable => StoryTools.Unreachable(Graph);

    /// <summary>Selects a place of the graph; a cutscene also becomes the one the scene timeline shows.</summary>
    public void SelectNode(string? nodeId)
    {
        if (_selectedNode == nodeId) return;
        _selectedNode = nodeId;
        if (_focus == AroundSelection) _shown = null;
        if (SelectedNode is { Kind: StoryKinds.Cutscene } node) SetCutscene(node.Ref);
        Changed?.Invoke(this, EventArgs.Empty);
    }

    // ── The scene ──

    public IReadOnlyList<Cutscene> Cutscenes => Project is { } project ? StoryTools.Cutscenes(project) : [];

    public string? CutsceneId => _cutsceneId;

    public Cutscene? Cutscene => Project is { } project && _cutsceneId is { } id ? StoryTools.Cutscene(project, id) : null;

    /// <summary>The selected cutscene's timeline (null: no cutscene).</summary>
    public SceneTimeline? Timeline => Project is { } project && Cutscene is { } cutscene ? StoryTools.Timeline(project, cutscene) : null;

    /// <summary>The selected step's index (-1: none).</summary>
    public int SelectedStep => _step;

    public CutsceneStep? Step => Cutscene is { } cutscene && _step >= 0 && _step < cutscene.Steps.Length ? cutscene.Steps[_step] : null;

    /// <summary>The selected step's form.</summary>
    public IReadOnlyList<StepField> Fields => Step is { } step ? StoryTools.Fields(step) : [];

    public static IReadOnlyList<string> StepKinds => StoryTools.StepKinds;

    /// <summary>The status line.</summary>
    public string Message
    {
        get => _message;
        private set => SetProperty(ref _message, value);
    }

    public void SelectCutscene(string? cutsceneId)
    {
        if (_cutsceneId == cutsceneId) return;
        SetCutscene(cutsceneId);
        Changed?.Invoke(this, EventArgs.Empty);
    }

    public void SelectStep(int index)
    {
        if (_step == index) return;
        _step = index;
        Changed?.Invoke(this, EventArgs.Empty);
    }

    /// <summary>Writes a field of the selected step from text; false with the reason in <see cref="Message"/>.</summary>
    public bool SetField(string key, string value)
    {
        if (Cutscene is not { } cutscene || _step < 0) return false;
        return Run(StoryTools.SetField(cutscene, _step, key, value), "");
    }

    /// <summary>Adds a step of a kind after the selected one (at the end with none selected) and selects it.</summary>
    public void AddStep(string kind)
    {
        if (Cutscene is not { } cutscene) return;
        var after = _step >= 0 ? _step : cutscene.Steps.Length - 1;
        var tile = StoryTools.StageBefore(cutscene, after + 1).Actors.FirstOrDefault(mark => mark.Actor == "player");
        _step = after + 1;
        _workspace.Apply(StoryTools.AddStep(cutscene, after, kind, tile?.X ?? 0, tile?.Y ?? 0));
        Message = $"Added a {kind} step.";
    }

    public void RemoveStep()
    {
        if (Cutscene is not { } cutscene || Step is null) return;
        var index = _step;
        _step = Math.Min(index, cutscene.Steps.Length - 2);
        _workspace.Apply(StoryTools.RemoveStep(cutscene, index));
        Message = "Removed the step.";
    }

    /// <summary>Moves the selected step earlier (-1) or later (+1).</summary>
    public void MoveStep(int delta)
    {
        if (Cutscene is not { } cutscene || Step is null) return;
        var target = Math.Clamp(_step + delta, 0, cutscene.Steps.Length - 1);
        if (target == _step) return;
        var index = _step;
        _step = target;
        _workspace.Apply(StoryTools.MoveStep(cutscene, index, delta));
    }

    /// <summary>Moves step <paramref name="index"/> to <paramref name="target"/> (a clip dragged along the timeline) and selects it; one undo step.</summary>
    public void MoveStepTo(int index, int target)
    {
        if (Cutscene is not { } cutscene || index < 0 || index >= cutscene.Steps.Length) return;
        target = Math.Clamp(target, 0, cutscene.Steps.Length - 1);
        if (target == index)
        {
            SelectStep(index);
            return;
        }

        _step = target;
        _workspace.Apply(StoryTools.MoveStep(cutscene, index, target - index));
        Message = $"Moved step {index + 1} to {target + 1}.";
    }

    /// <summary>The kinds of step whose length is their own Seconds (a clip whose end can be dragged).</summary>
    public static bool HasSeconds(string kind) => StoryTools.HasSeconds(kind);

    /// <summary>Sets how long step <paramref name="index"/> lasts (its end dragged on the timeline) and selects it.</summary>
    public bool SetSeconds(int index, double seconds)
    {
        if (Cutscene is not { } cutscene || index < 0 || index >= cutscene.Steps.Length) return false;
        _step = index;
        var value = Math.Max(0, Math.Round(seconds, 1)).ToString(System.Globalization.CultureInfo.InvariantCulture);
        if (!SetField("Seconds", value))
        {
            Changed?.Invoke(this, EventArgs.Empty);
            return false;
        }

        Message = $"Step {index + 1} lasts {value} s.";
        return true;
    }

    /// <summary>Makes a new cutscene and selects it.</summary>
    public void NewCutscene(string name)
    {
        if (Project is not { } project) return;
        var edit = StoryTools.NewCutscene(project, name);
        var before = Cutscenes.Select(cutscene => cutscene.Id).ToHashSet();
        _workspace.Apply(edit);
        if (Cutscenes.FirstOrDefault(cutscene => !before.Contains(cutscene.Id)) is { } made) SelectCutscene(made.Id);
    }

    // ── Test state, language, stage and rehearsal ──

    /// <summary>The project's test states: (id, name).</summary>
    public IReadOnlyList<(string Id, string Name)> TestStates =>
        Project is { } project ? [.. TestStatesApi.All(project).Select(state => (state.Id, string.IsNullOrEmpty(state.Name) ? state.Id : state.Name))] : [];

    /// <summary>The test state the stage and the rehearsal start from (null: a new game).</summary>
    public string? TestStateId
    {
        get => _testStateId;
        set
        {
            if (SetProperty(ref _testStateId, string.IsNullOrEmpty(value) ? null : value)) ClearRehearsal();
        }
    }

    /// <summary>The languages the project is translated into.</summary>
    public IReadOnlyList<string> Locales => Project is { } project ? AuthoringTools.Locales(project) : [];

    /// <summary>The language the stage, the lines and the rehearsal show ("" is the game's own).</summary>
    public string Locale
    {
        get => _locale;
        set
        {
            if (SetProperty(ref _locale, value ?? "")) ClearRehearsal();
        }
    }

    /// <summary>The selected cutscene's lines in <see cref="Locale"/>: the source, the translation (null: none) and its status.</summary>
    public IReadOnlyList<(int Step, string Source, string? Translated, string Status)> LinesInLocale =>
        Project is { } project && Cutscene is { } cutscene
            ? [.. StoryTools.LinesIn(project, _locale, cutscene).Select(line => (line.Item1, line.Item2, (string?)line.Item3, line.Item4))]
            : [];

    /// <summary>The last rehearsal of the selected cutscene (null: not rehearsed since it changed).</summary>
    public RehearsalCutscene? Rehearsal => _rehearsal;

    /// <summary>The rehearsal play the stage follows (-1: none).</summary>
    public int SelectedPath => _path;

    public void SelectPath(int index)
    {
        if (_path == index) return;
        _path = index;
        Changed?.Invoke(this, EventArgs.Empty);
    }

    /// <summary>
    /// What the stage preview shows: the selected step of the selected cutscene, reached by the
    /// selected rehearsal play's answers or, without one, by the first answers that get there.
    /// </summary>
    public StageRequest? Stage()
    {
        if (Cutscene is not { } cutscene) return null;
        IReadOnlyList<int> choices = _rehearsal is { } rehearsal && _path >= 0 && _path < rehearsal.Paths.Count
            ? [.. rehearsal.Paths[_path].Choices.Select(choice => choice.Index)]
            : _step >= 0 ? StoryTools.ChoicesTo(cutscene, _step) : [];
        return new StageRequest(cutscene.Id, choices, _step >= 0 ? _step : null, _testStateId, _locale);
    }

    /// <summary>The selected test state as the JSON the player takes (null: a new game).</summary>
    public string? TestStateJson() =>
        Project is { } project && _testStateId is { } id && TestStatesApi.Find(project, id) is { } state ? TestStatesApi.ToText(state) : null;

    /// <summary>
    /// Plays every branch of the selected cutscene in the game's player from the test state, in
    /// the language: each play, the same play skipped and a second play. False when the player
    /// could not run it.
    /// </summary>
    public bool Rehearse(Func<GameProject, string, string?, string?, RehearsalReport>? run = null)
    {
        if (Project is not { } project || Cutscene is not { } cutscene) return false;
        try
        {
            run ??= static (project, id, state, locale) =>
                RustRehearsal.Run(Playtests.Cartridge(Playtests.Opening(project)), id, state, locale);
            var report = run(project, cutscene.Id, TestStateJson(), _locale.Length == 0 ? null : _locale);
            _rehearsal = report.Cutscenes.FirstOrDefault(found => found.CutsceneId == cutscene.Id);
            _path = _rehearsal is { Paths.Count: > 0 } ? 0 : -1;
            var notes = report.Notes is { Count: > 0 } ? " " + string.Join(" ", report.Notes) : "";
            Message = _rehearsal is null
                ? "The player did not play the cutscene." + notes
                : RehearsalSummary(_rehearsal) + notes;
            Changed?.Invoke(this, EventArgs.Empty);
            return _rehearsal is not null;
        }
        catch (Exception exception) when (exception is InvalidOperationException or DllNotFoundException or ArgumentException or FarmFfiException)
        {
            Message = $"No rehearsal: {exception.Message}";
            return false;
        }
    }

    /// <summary>One line on a rehearsal: how many plays, and whether anything failed.</summary>
    public static string RehearsalSummary(RehearsalCutscene rehearsal)
    {
        var plays = rehearsal.Paths.Count == 1 ? "1 play" : $"{rehearsal.Paths.Count} plays";
        var errors = rehearsal.Findings.Count(finding => finding.Error);
        var more = rehearsal.Truncated ? " (more branches than were played)" : "";
        var notes = rehearsal.Findings.Count - errors;
        return errors > 0
            ? $"Rehearsed {plays}{more}: {errors} to fix."
            : notes > 0
                ? $"Rehearsed {plays}{more}: every one ends and skips to the same result; {notes} to look at."
                : $"Rehearsed {plays}{more}: every one ends, skips to the same result and gives its rewards once.";
    }

    /// <summary>What a rehearsal play was, in one line.</summary>
    public static string DescribePath(RehearsalPath path)
    {
        var changes = path.Changes.Describe();
        var skipped = path.Skipped is null ? "" : path.Skipped.Same ? " · skip: same" : " · skip: differs";
        var again = path.Again is null || path.Again.IsEmpty ? "" : $" · again: {path.Again.Describe()}";
        return $"{path.Title} · {path.Outcome} · {(changes.Length == 0 ? "changes nothing" : changes)}{skipped}{again}";
    }

    /// <summary>Stops following the workspace (the window closed).</summary>
    public void Retire() => _workspace.ProjectChanged -= OnProjectChanged;

    private void SetCutscene(string? cutsceneId)
    {
        _cutsceneId = cutsceneId;
        _step = -1;
        _rehearsal = null;
        _path = -1;
    }

    private void ClearRehearsal()
    {
        _rehearsal = null;
        _path = -1;
        Changed?.Invoke(this, EventArgs.Empty);
    }

    private bool Run(ToolResult result, string done)
    {
        if (result.Errors.Count > 0)
        {
            Message = string.Join("\n", result.Errors);
            return false;
        }

        if (result.Edit is { } edit) _workspace.Apply(edit);
        Message = done;
        return true;
    }

    private void OnProjectChanged(object? sender, EventArgs e)
    {
        _graph = null;
        _shown = null;
        _rehearsal = null;
        _path = -1;
        if (_cutsceneId is null || Cutscene is null) _cutsceneId = Cutscenes.FirstOrDefault()?.Id;
        if (_selectedNode is not null && SelectedNode is null) _selectedNode = null;
        if (Cutscene is { } cutscene && _step >= cutscene.Steps.Length) _step = cutscene.Steps.Length - 1;
        Changed?.Invoke(this, EventArgs.Empty);
    }
}
