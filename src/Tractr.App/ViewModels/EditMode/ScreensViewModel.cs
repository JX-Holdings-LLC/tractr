using FarmEngine.Authoring;
using FarmEngine.Authoring.Net;
using FarmEngine.Schemas;
using Tractr.App.Mvvm;
using Tractr.App.Projects;

namespace Tractr.App.ViewModels.EditMode;

/// <summary>
/// The Interface tab's screens: the game's own screens (<see cref="UiScreen"/>), the selected
/// one and the selected widget of its tree. Every change is one F# edit (one undo step), applied
/// when the creator commits a field, so the project, Problems and the preview never show a
/// half-made screen and nothing waits in a draft. The tree is edited through
/// <see cref="InterfaceEditing"/>; this class only keeps the selection.
/// </summary>
public sealed class ScreensViewModel : ObservableObject
{
    private readonly ProjectWorkspace _workspace;
    private readonly Func<bool> _isShown;
    private string? _selectedId;
    private string _selectedPath = "";
    private string _message = "Add a screen from a template, or select one.";

    /// <param name="workspace">The open project.</param>
    /// <param name="isShown">Whether the tab is on show: project changes refresh it only then (opening it refreshes too).</param>
    public ScreensViewModel(ProjectWorkspace workspace, Func<bool>? isShown = null)
    {
        _workspace = workspace ?? throw new ArgumentNullException(nameof(workspace));
        _isShown = isShown ?? (() => true);
        _workspace.ProjectChanged += OnProjectChanged;
    }

    /// <summary>Raised when the screens, the selection or the selected screen's tree changed: the view shows them again.</summary>
    public event EventHandler? Changed;

    /// <summary>The project's screens, in order.</summary>
    public IReadOnlyList<UiScreen> Screens => _workspace.Current is { } project ? InterfaceEditing.Screens(project) : [];

    /// <summary>The templates a screen starts from.</summary>
    public static IReadOnlyList<ScreenTemplate> Templates => InterfaceEditing.Templates;

    /// <summary>The selected screen's id (null: none).</summary>
    public string? SelectedId => _selectedId;

    /// <summary>The selected screen.</summary>
    public UiScreen? Selected => Screens.FirstOrDefault(screen => screen.Id == _selectedId);

    /// <summary>The selected widget's path in the selected screen's tree (empty: the root).</summary>
    public string SelectedPath => _selectedPath;

    /// <summary>The selected screen's widget tree (JSON null when a script draws it or none is selected).</summary>
    public Json Root => Selected is { } screen ? InterfaceEditing.Root(screen) : Json.JNull;

    /// <summary>The selected widget (JSON null when there is none).</summary>
    public Json Widget => InterfaceEditing.WidgetAt(Root, _selectedPath);

    /// <summary>The selected widget's type ("" when there is none).</summary>
    public string WidgetType => Outline.FirstOrDefault(row => row.Path == _selectedPath)?.Type ?? "";

    /// <summary>The selected screen's widgets, top down.</summary>
    public IReadOnlyList<WidgetRow> Outline => InterfaceEditing.Outline(Root);

    /// <summary>The status line.</summary>
    public string Message
    {
        get => _message;
        private set => SetProperty(ref _message, value);
    }

    /// <summary>The project's images, for art pickers: (id, name).</summary>
    public IReadOnlyList<(string Id, string Name)> Art =>
        [.. (_workspace.Current?.CustomAssets ?? [])
            .Where(asset => asset.Type != CustomAssetTypes.Font && asset.Type != CustomAssetTypes.Sound && asset.Type != CustomAssetTypes.Music)
            .Select(asset => (asset.Id, asset.Name))];

    /// <summary>The selected screen as JSON, for the source box.</summary>
    public string Source => Selected is { } screen ? InterfaceEditing.ScreenText(screen) : "";

    /// <summary>Stops following the workspace (the editor that built the view was replaced).</summary>
    public void Retire() => _workspace.ProjectChanged -= OnProjectChanged;

    /// <summary>Catches up with the project.</summary>
    public void Refresh()
    {
        if (_selectedId is not null && Selected is null) _selectedId = null;
        if (InterfaceEditing.WidgetAt(Root, _selectedPath).IsJNull) _selectedPath = "";
        Changed?.Invoke(this, EventArgs.Empty);
    }

    public void Select(string? id)
    {
        if (id == _selectedId) return;
        _selectedId = Screens.Any(screen => screen.Id == id) ? id : null;
        _selectedPath = "";
        Message = Selected is { } screen ? Describe(screen) : "Add a screen from a template, or select one.";
        Changed?.Invoke(this, EventArgs.Empty);
    }

    public void SelectWidget(string? path)
    {
        path ??= "";
        if (path == _selectedPath) return;
        _selectedPath = InterfaceEditing.WidgetAt(Root, path).IsJNull ? "" : path;
        Changed?.Invoke(this, EventArgs.Empty);
    }

    /// <summary>Adds a copy of the template under a free id and selects it.</summary>
    public void AddFromTemplate(string templateId)
    {
        if (_workspace.Current is not { } project) return;
        var template = Templates.FirstOrDefault(candidate => candidate.Id == templateId);
        if (template is null) return;
        var screen = InterfaceEditing.FromTemplate(project, templateId);
        _selectedId = screen.Id;
        _selectedPath = "";
        _workspace.Apply(InterfaceEditing.UpsertScreen(project, screen.Id, screen));
        var replaces = screen.Replaces.OrNull();
        Message = replaces is null
            ? $"Added \"{template.Name}\". Play the game and press its key, or open it from another screen."
            : $"Added \"{template.Name}\": the game shows it in place of the built-in {replaces}. Remove it to get the built-in one back.";
        Refresh();
    }

    public void RemoveSelected()
    {
        if (_workspace.Current is not { } project || _selectedId is not { } id) return;
        _selectedId = null;
        _selectedPath = "";
        _workspace.Apply(InterfaceEditing.RemoveScreen(project, id));
        Message = $"Removed {id}. What it stood in for is the built-in screen again.";
        Refresh();
    }

    /// <summary>Moves the selected screen up (−1) or down (+1): of two that stand in for the same built-in screen the first is shown.</summary>
    public void MoveSelected(int delta)
    {
        if (_workspace.Current is not { } project || _selectedId is not { } id) return;
        _workspace.Apply(InterfaceEditing.MoveScreen(project, id, delta));
        Refresh();
    }

    /// <summary>Applies a change to the selected screen (its id may change with it).</summary>
    public void Change(Func<UiScreen, UiScreen> change)
    {
        ArgumentNullException.ThrowIfNull(change);
        if (_workspace.Current is not { } project || Selected is not { } screen) return;
        var changed = change(screen);
        if (Equals(changed, screen)) return;
        if (string.IsNullOrWhiteSpace(changed.Id))
        {
            Message = "A screen needs an id.";
            Refresh();
            return;
        }

        if (changed.Id != screen.Id && Screens.Any(other => other.Id == changed.Id))
        {
            Message = $"Another screen is already called {changed.Id}.";
            Refresh();
            return;
        }

        _selectedId = changed.Id;
        _workspace.Apply(InterfaceEditing.UpsertScreen(project, screen.Id, changed));
        Message = _workspace.SavedText("Screen");
        Refresh();
    }

    private void ChangeRoot(Json root, string path)
    {
        _selectedPath = path;
        Change(screen => InterfaceEditing.WithRoot(screen, root));
    }

    /// <summary>Adds a widget in the selected container, or after the selected widget.</summary>
    public void AddWidget(string kind)
    {
        if (Selected is null) return;
        var (root, path) = InterfaceEditing.AddWidget(Root, _selectedPath, InterfaceEditing.NewWidget(kind));
        ChangeRoot(root, path);
    }

    public void RemoveWidget()
    {
        if (Selected is null || _selectedPath.Length == 0)
        {
            Message = "The first widget holds the others: change it, or remove what is inside.";
            return;
        }

        var parent = _selectedPath.Contains('/', StringComparison.Ordinal) ? _selectedPath[.._selectedPath.LastIndexOf('/')] : "";
        ChangeRoot(InterfaceEditing.RemoveAt(Root, _selectedPath), parent);
    }

    public void MoveWidget(int delta)
    {
        if (Selected is null) return;
        var (root, path) = InterfaceEditing.MoveWidget(Root, _selectedPath, delta);
        ChangeRoot(root, path);
    }

    /// <summary>
    /// Moves the selected widget to the widget at <paramref name="target"/> (a row dropped on
    /// another in the outline): into it when <paramref name="inside"/> and it holds widgets, else
    /// just before it. One undo step; a place it cannot go leaves the tree as it is and says why.
    /// </summary>
    public void MoveWidgetTo(string target, bool inside)
    {
        ArgumentNullException.ThrowIfNull(target);
        if (Selected is null || target == _selectedPath) return;
        var (root, path) = InterfaceEditing.MoveWidgetTo(Root, _selectedPath, target, inside);
        if (path == _selectedPath && root.Equals(Root))
        {
            Message = _selectedPath.Length == 0 ? "The first widget holds the others and stays where it is." : "A widget cannot go inside itself.";
            return;
        }

        ChangeRoot(root, path);
    }

    /// <summary>Whether the selected widget sits in a layer, where its x and y place it (a drag on the preview moves it, not the screen).</summary>
    public bool WidgetInLayer => Selected is not null && InterfaceEditing.InLayer(Root, _selectedPath);

    /// <summary>
    /// A drag on the preview by (<paramref name="dx"/>, <paramref name="dy"/>) UI pixels: the
    /// selected widget's x and y when it sits in a layer, else the screen's offset from its
    /// anchor. One undo step.
    /// </summary>
    public void DragBy(double dx, double dy)
    {
        if (Selected is not { } screen) return;
        static double Rounded(double value) => Math.Round(value);
        if (WidgetInLayer)
        {
            static double Number(Json widget, string key) =>
                double.TryParse(InterfaceEditing.FieldText(widget, key), System.Globalization.NumberStyles.Float, System.Globalization.CultureInfo.InvariantCulture, out var value) ? value : 0;
            var widget = Widget;
            var x = Rounded(Number(widget, "x") + dx);
            var y = Rounded(Number(widget, "y") + dy);
            var moved = InterfaceEditing.SetField(InterfaceEditing.SetField(Root, _selectedPath, "x", Json.NewJNumber(x)), _selectedPath, "y", Json.NewJNumber(y));
            ChangeRoot(moved, _selectedPath);
            Message = $"Moved the widget to x {x}, y {y} in its layer.";
            return;
        }

        var screenX = Rounded((screen.X.OrNullable() ?? 0) + dx);
        var screenY = Rounded((screen.Y.OrNullable() ?? 0) + dy);
        Change(s => s.WithX(screenX).WithY(screenY));
        Message = $"Moved the screen to {screenX}, {screenY} from its anchor.";
    }

    /// <summary>Sets a field of the selected widget from what its box holds (empty takes the field away).</summary>
    public void SetWidgetField(WidgetField field, string? text)
    {
        ArgumentNullException.ThrowIfNull(field);
        if (Selected is null) return;
        var value = InterfaceEditing.FieldValue(field.Kind, text);
        ChangeRoot(InterfaceEditing.SetField(Root, _selectedPath, field.Key, value), _selectedPath);
    }

    /// <summary>The selected widget's field as its box shows it.</summary>
    public string FieldText(string key) => InterfaceEditing.FieldText(Widget, key);

    /// <summary>Replaces the selected screen with the JSON in the source box; false (and why) when it is no screen.</summary>
    public bool ApplySource(string text)
    {
        if (Selected is null) return false;
        var error = InterfaceEditing.ScreenError(text ?? "");
        if (error.Length > 0)
        {
            Message = $"That is not a screen yet: {error}";
            return false;
        }

        var screen = InterfaceEditing.ScreenOf(text!);
        _selectedPath = "";
        Change(_ => screen);
        return true;
    }

    private static string Describe(UiScreen screen)
    {
        var kind = screen.Kind.OrNull() == UiScreenKinds.Overlay ? "an overlay drawn over the game" : "a screen over the game";
        var role = screen.Replaces.OrNull() is { } slot ? $", in place of the built-in {slot}" : "";
        var key = screen.Hotkey.OrNull() is { Length: > 0 } hotkey ? $", on the {hotkey.ToUpperInvariant()} key" : "";
        return $"Editing {screen.Id}: {kind}{role}{key}.";
    }

    private void OnProjectChanged(object? sender, ProjectChangedEventArgs e)
    {
        if (e.Kind == ProjectChangeKind.Opened)
        {
            _selectedId = null;
            _selectedPath = "";
        }

        if (_isShown()) Refresh();
    }
}
