using FarmEngine.Authoring;
using FarmEngine.Schemas;
using Tractr.App.Mvvm;
using Tractr.App.Projects;

namespace Tractr.App.ViewModels.EditMode;

/// <summary>
/// The Problems tab: the F# schema and content checks of the open project, collected again when
/// the tab is opened after the project changed, and "Go to" for the problems that have a target.
/// </summary>
public sealed class ProblemsViewModel : ObservableObject
{
    private readonly ProjectWorkspace _workspace;
    private readonly Action<Problem> _navigate;
    private IReadOnlyList<Problem> _problems = [];
    private string _summary = "";
    private bool _hasProject;
    private bool _stale = true;
    private int _attentionCount;

    /// <param name="workspace">The open project.</param>
    /// <param name="navigate">Opens what a problem is about (the editor's tabs).</param>
    public ProblemsViewModel(ProjectWorkspace workspace, Action<Problem> navigate)
    {
        _workspace = workspace ?? throw new ArgumentNullException(nameof(workspace));
        _navigate = navigate ?? throw new ArgumentNullException(nameof(navigate));
        _workspace.ProjectChanged += OnProjectChanged;
    }

    /// <summary>
    /// The problems the last <see cref="Refresh"/> found, in the F# order. Raised on every
    /// refresh that ran the checks, so the rows are rebuilt even when the list reads the same.
    /// </summary>
    public IReadOnlyList<Problem> Problems => _problems;

    /// <summary>"2 errors · 1 warning · 3 tips", or "No project open".</summary>
    public string Summary
    {
        get => _summary;
        private set => SetProperty(ref _summary, value);
    }

    /// <summary>False when no project is open (the tab shows no rows at all).</summary>
    public bool HasProject
    {
        get => _hasProject;
        private set => SetProperty(ref _hasProject, value);
    }

    /// <summary>True when the project passed every check (the tab says so).</summary>
    public bool IsClean => HasProject && _problems.Count == 0;

    /// <summary>Errors and warnings the last <see cref="Refresh"/> found (tips are not counted): the tab's badge.</summary>
    public int AttentionCount
    {
        get => _attentionCount;
        private set => SetProperty(ref _attentionCount, value);
    }

    /// <summary>A severity as the tab names it: "Error", "Warning" or "Tip" (the F# "info").</summary>
    public static string SeverityLabel(Problem problem)
    {
        ArgumentNullException.ThrowIfNull(problem);
        return problem.IsError ? "Error" : problem.IsWarning ? "Warning" : "Tip";
    }

    /// <summary>A row's text: "ERROR · The message" ("TIP" for the F# "info" severity).</summary>
    public static string RowTitle(Problem problem)
    {
        ArgumentNullException.ThrowIfNull(problem);
        return $"{SeverityLabel(problem).ToUpperInvariant()} · {problem.Message}";
    }

    /// <summary>
    /// Where a problem is, as a creator names it ("Item: Flower", "Map: Farm", "Settings"), or
    /// null when it has no target; the JSON path stays as secondary text.
    /// </summary>
    public static string? Location(GameProject? project, Problem problem)
    {
        ArgumentNullException.ThrowIfNull(problem);
        if (!problem.HasTarget) return null;
        var kind = problem.TargetKind;
        var id = problem.TargetId;
        switch (kind)
        {
            case "settings": return "Settings";
            case "interface": return "Interface";
        }

        if (kind == "scene")
        {
            var scene = project?.Scenes.FirstOrDefault(candidate => candidate.Id == id);
            var name = string.IsNullOrWhiteSpace(scene?.Name) ? id : scene.Name;
            return name is null ? "Map" : $"Map: {name}";
        }

        var label = Game.EditorNavigation.ContentCategory(kind) is { } category
            ? ContentEditorViewModel.Singular(category)
            : kind switch
            {
                "pack" => "mod",
                "asset" => "art",
                _ => kind,
            };
        label = label.Length > 0 && label != "NPC" ? char.ToUpperInvariant(label[0]) + label[1..] : label;
        if (id is null) return label;
        var entry = project is null || Game.EditorNavigation.ContentCategory(kind) is not { } categoryName
            ? null
            : ContentEditorViewModel.Categories.FirstOrDefault(candidate => candidate.Name == categoryName)?.Entries(project)
                .FirstOrDefault(entity => entity.GetType().GetProperty("Id")?.GetValue(entity) as string == id);
        return $"{label}: {(entry is null ? id : ContentEditorViewModel.DisplayNameOf(entry))}";
    }

    /// <summary>"1 error", "2 errors": counts said the way people say them.</summary>
    private static string Count(int count, string one, string many) =>
        $"{count} {(count == 1 ? one : many)}";

    /// <summary>The name of a row's "Go to" button: every row has one, so the name says which problem it opens.</summary>
    public static string GoToName(Problem problem)
    {
        ArgumentNullException.ThrowIfNull(problem);
        return $"Go to: {problem.Message}";
    }

    /// <summary>Stops following the project (the editor that built this tab was replaced).</summary>
    public void Retire() => _workspace.ProjectChanged -= OnProjectChanged;

    /// <summary>True when the project changed since the checks last ran.</summary>
    public bool IsStale => _stale;

    /// <summary>Runs the checks again when the project changed since the last time.</summary>
    public void Refresh()
    {
        if (!_stale) return;
        _stale = false;
        if (_workspace.Current is not { } project)
        {
            HasProject = false;
            Summary = "No project open";
            AttentionCount = 0;
            Show([]);
            return;
        }

        var problems = FarmEngine.Authoring.Problems.Collect(project);
        var errors = problems.Count(problem => problem.IsError);
        var warnings = problems.Count(problem => problem.IsWarning);
        HasProject = true;
        Summary = $"{Count(errors, "error", "errors")} · {Count(warnings, "warning", "warnings")} · {Count(problems.Count - errors - warnings, "tip", "tips")}";
        AttentionCount = errors + warnings;
        Show(problems);
    }

    /// <summary>Opens what <paramref name="problem"/> is about; problems without a target go nowhere.</summary>
    public void GoTo(Problem problem)
    {
        ArgumentNullException.ThrowIfNull(problem);
        if (problem.HasTarget) _navigate(problem);
    }

    private void Show(IReadOnlyList<Problem> problems)
    {
        _problems = problems;
        OnPropertiesChanged(nameof(Problems), nameof(IsClean));
    }

    private void OnProjectChanged(object? sender, ProjectChangedEventArgs e) => _stale = true;
}
