using System.ComponentModel;
using Avalonia.Controls;
using Tractr.App.Hosting;
using Tractr.App.Localization;
using Tractr.App.Mvvm;
using Tractr.App.Projects;
using Tractr.Updates;

namespace Tractr.App.ViewModels;

/// <summary>
/// Main window state: header (title, "Playing/Editing" subtitle, mode toggle, update badge),
/// menu commands, status bar, and <see cref="GameContent"/> — the object shown in the
/// central <c>GameHostPresenter</c>.
/// </summary>
public sealed class MainWindowViewModel : ObservableObject, IShellHost
{
    private readonly IProjectCommandHandler _projectCommands;
    private readonly ShellComposition _composition;
    private readonly AppSettingsStore? _settings;
    private string _projectName = "Untitled Game";
    private EditorMode _mode = EditorMode.Edit;
    private object? _gameContent;
    private object? _headerTools;
    private string _statusMessage = "Ready";

    public MainWindowViewModel(UpdateCoordinator updates, ShellComposition composition)
    {
        ArgumentNullException.ThrowIfNull(composition);
        Updates = updates ?? throw new ArgumentNullException(nameof(updates));
        _projectCommands = composition.ProjectCommands;
        _composition = composition;
        _settings = composition.Workspace?.Settings;

        NewProjectCommand = ProjectCommand(() => _projectCommands.NewProjectAsync(this));
        OpenProjectCommand = ProjectCommand(() => _projectCommands.OpenProjectAsync(this));
        ImportProjectJsonCommand = ProjectCommand(() => _projectCommands.ImportProjectJsonAsync(this));
        ExportProjectJsonCommand = ProjectCommand(() => _projectCommands.ExportProjectJsonAsync(this));
        ExportGameCommand = ProjectCommand(() => _projectCommands.ExportGameAsync(this));
        ExitCommand = new RelayCommand(() => ExitRequested?.Invoke(this, EventArgs.Empty));
        PlayModeCommand = new RelayCommand(() => Mode = EditorMode.Play);
        EditModeCommand = new RelayCommand(() => Mode = EditorMode.Edit);
        ToggleModeCommand = new RelayCommand(() => Mode = Mode == EditorMode.Play ? EditorMode.Edit : EditorMode.Play);
        OpenUpdateCenterCommand = new RelayCommand(() => UpdateCenterRequested?.Invoke(this, EventArgs.Empty));
        AboutCommand = new RelayCommand(() => AboutRequested?.Invoke(this, EventArgs.Empty));
        WelcomeCommand = new RelayCommand(() => WelcomeRequested?.Invoke(this, EventArgs.Empty));
        CreatorGuideCommand = new RelayCommand(() => CreatorGuideRequested?.Invoke(this, EventArgs.Empty));
        ShortcutsCommand = new RelayCommand(() => ShortcutsRequested?.Invoke(this, EventArgs.Empty));
        UndoCommand = new RelayCommand(() => _composition.Workspace?.Undo(), () => IsEditMode && _composition.Workspace is { CanUndo: true });
        RedoCommand = new RelayCommand(() => _composition.Workspace?.Redo(), () => IsEditMode && _composition.Workspace is { CanRedo: true });
        FindCommand = new RelayCommand(() => _composition.OpenFind(), () => IsEditMode);
        OpenRecentProjectCommand = new ParameterCommand(id => _ = OpenRecentAsync(id));
        if (_composition.Workspace is { } workspace)
        {
            workspace.ProjectChanged += OnWorkspaceChanged;
        }

        Updates.PropertyChanged += OnUpdatesChanged;
        EditorStrings.LanguageChanged += OnLanguageChanged;
        GameContent = composition.GameSurfaceFactory.CreateGameSurface(this);
    }

    public event EventHandler<EditorMode>? ModeChanged;

    /// <summary>The view opens the Update Center dialog.</summary>
    public event EventHandler? UpdateCenterRequested;

    /// <summary>The view opens the About dialog.</summary>
    public event EventHandler? AboutRequested;

    /// <summary>The view closes the main window.</summary>
    public event EventHandler? ExitRequested;

    /// <summary>The view opens the welcome tour (Help → Welcome Tour).</summary>
    public event EventHandler? WelcomeRequested;

    /// <summary>The view opens the creator guide (Help → Creator Guide).</summary>
    public event EventHandler? CreatorGuideRequested;

    /// <summary>The view opens the keyboard shortcuts (Help → Keyboard Shortcuts).</summary>
    public event EventHandler? ShortcutsRequested;

    public UpdateCoordinator Updates { get; }

    public string Title => "Tractr";

    public string ProjectName
    {
        get => _projectName;
        set
        {
            if (SetProperty(ref _projectName, string.IsNullOrWhiteSpace(value) ? "Untitled Game" : value))
            {
                OnPropertyChanged(nameof(Subtitle));
            }
        }
    }

    public EditorMode Mode
    {
        get => _mode;
        set
        {
            if (SetProperty(ref _mode, value))
            {
                OnPropertiesChanged(nameof(IsPlayMode), nameof(IsEditMode), nameof(Subtitle), nameof(ModeToggleText), nameof(ModeToggleTip));
                RefreshHistory();
                FindCommand.NotifyCanExecuteChanged();
                ModeChanged?.Invoke(this, value);
            }
        }
    }

    public bool IsPlayMode => _mode == EditorMode.Play;

    public bool IsEditMode => _mode == EditorMode.Edit;

    /// <summary>"Playing: name" / "Editing: name", like the web header.</summary>
    public string Subtitle => EditorStrings.Format(IsPlayMode ? "header.playing" : "header.editing", _projectName);

    /// <summary>The toggle offers the other mode.</summary>
    public string ModeToggleText => EditorStrings.Get(IsPlayMode ? "mode.edit" : "mode.play");

    /// <summary>What the toggle does, with its key: "… (F5)" in Edit Mode, "… (F6)" in Play Mode.</summary>
    public string ModeToggleTip => IsPlayMode ? $"{EditorStrings.Get("mode.editTip")} (F6)" : $"{EditorStrings.Get("mode.playTip")} (F5)";

    /// <summary>The current mode's own controls, shown in the header beside the toggle (<see cref="IShellHost.HeaderTools"/>).</summary>
    public object? HeaderTools
    {
        get => _headerTools;
        set => SetProperty(ref _headerTools, value);
    }

    public string FileMenuText => EditorStrings.Get("menu.file");

    public string RecentProjectsMenuText => EditorStrings.Get("menu.recentProjects");

    public string NoRecentProjectsText => EditorStrings.Get("menu.noRecentProjects");

    public string EditMenuText => EditorStrings.Get("menu.edit");

    /// <summary>Edit → Undo, naming the step in English ("Undo paint tiles").</summary>
    public string UndoMenuText => StepText("menu.undo", "menu.undoStep", _composition.Workspace?.UndoLabel);

    /// <summary>Edit → Redo, naming the step in English ("Redo paint tiles").</summary>
    public string RedoMenuText => StepText("menu.redo", "menu.redoStep", _composition.Workspace?.RedoLabel);

    public string FindMenuText => EditorStrings.Get("menu.find");

    /// <summary>The header Undo button's tooltip: the step it takes back and its shortcut.</summary>
    public string UndoTip => HistoryTip(UndoMenuText, "Ctrl+Z");

    /// <summary>The header Redo button's tooltip: the step it does again and its shortcut.</summary>
    public string RedoTip => HistoryTip(RedoMenuText, "Ctrl+Y");

    /// <summary>The stored projects opened most recently, newest first (File → Recent Projects).</summary>
    public IReadOnlyList<ProjectSummary> RecentProjects => _composition.Workspace?.RecentProjects() ?? [];

    public string NewProjectMenuText => EditorStrings.Get("menu.newProject");

    public string OpenProjectMenuText => EditorStrings.Get("menu.openProject");

    public string ImportJsonMenuText => EditorStrings.Get("menu.importJson");

    public string ExportJsonMenuText => EditorStrings.Get("menu.exportJson");

    public string ExportGameMenuText => EditorStrings.Get("menu.exportGame");

    public string ExitMenuText => EditorStrings.Get("menu.exit");

    public string GameMenuText => EditorStrings.Get("menu.game");

    public string PlayModeMenuText => EditorStrings.Get("menu.playMode");

    public string EditModeMenuText => EditorStrings.Get("menu.editMode");

    public string HelpMenuText => EditorStrings.Get("menu.help");

    public string WelcomeMenuText => EditorStrings.Get("menu.welcome");

    public string CreatorGuideMenuText => EditorStrings.Get("menu.creatorGuide");

    public string ShortcutsMenuText => EditorStrings.Get("menu.shortcuts");

    public string LanguageMenuText => EditorStrings.Get("menu.language");

    public string UpdateCenterMenuText => EditorStrings.Get("menu.updateCenter");

    public string AboutMenuText => EditorStrings.Get("menu.about");

    /// <summary>The editor's language (<see cref="EditorStrings.Language"/>).</summary>
    public string Language => EditorStrings.Language;

    /// <summary>True until the welcome tour has been dismissed once (kept in the app settings).</summary>
    public bool ShouldShowWelcome => _settings is { } settings && settings.Load().WelcomeSeen != true;

    /// <summary>
    /// Content of the central <c>GameHostPresenter</c>: an Avalonia control or a view model with a
    /// registered DataTemplate. Created by <see cref="IGameSurfaceFactory"/>; may be replaced at runtime.
    /// </summary>
    public object? GameContent
    {
        get => _gameContent;
        set => SetProperty(ref _gameContent, value);
    }

    public string StatusMessage
    {
        get => _statusMessage;
        private set => SetProperty(ref _statusMessage, value);
    }

    public string VersionText => $"v{Updates.CurrentVersion}";

    public bool IsUpdateBadgeVisible => Updates.IsBadgeVisible;

    public string UpdateBadgeText => Updates.BadgeText;

    public TopLevel? TopLevel { get; set; }

    public AsyncRelayCommand NewProjectCommand { get; }

    public AsyncRelayCommand OpenProjectCommand { get; }

    public AsyncRelayCommand ImportProjectJsonCommand { get; }

    public AsyncRelayCommand ExportProjectJsonCommand { get; }

    /// <summary>File → Export Game… (standalone Windows and Linux builds).</summary>
    public AsyncRelayCommand ExportGameCommand { get; }

    public RelayCommand ExitCommand { get; }

    public RelayCommand PlayModeCommand { get; }

    public RelayCommand EditModeCommand { get; }

    public RelayCommand ToggleModeCommand { get; }

    public RelayCommand OpenUpdateCenterCommand { get; }

    public RelayCommand AboutCommand { get; }

    public RelayCommand WelcomeCommand { get; }

    public RelayCommand CreatorGuideCommand { get; }

    public RelayCommand ShortcutsCommand { get; }

    /// <summary>Edit → Undo and the header button (the shortcut is Edit Mode's own key handling).</summary>
    public RelayCommand UndoCommand { get; }

    /// <summary>Edit → Redo and the header button.</summary>
    public RelayCommand RedoCommand { get; }

    /// <summary>Edit → Find: Edit Mode's search (Ctrl+K).</summary>
    public RelayCommand FindCommand { get; }

    /// <summary>File → Recent Projects: the parameter is the project's id.</summary>
    public ParameterCommand OpenRecentProjectCommand { get; }

    public void ShowStatus(string message) => StatusMessage = message;

    /// <summary>
    /// Before the app exits (window closing, Restart &amp; install): ends a playtest and writes
    /// pending edits. False when edits could not be saved, or typed fields could not be
    /// applied, and would be lost (<see cref="ResolveUnsavedChangesAsync"/> then asks what to do).
    /// </summary>
    public bool PrepareForExit()
    {
        var drafts = _composition.PrepareForShutdown();
        return drafts && _composition.Workspace is not { HasUnsavedChanges: true };
    }

    /// <summary>
    /// Saving failed: asks whether to retry, export a copy, go on without the edits
    /// (<paramref name="discardText"/>) or stay. True when it is fine to go on.
    /// </summary>
    public Task<bool> ResolveUnsavedChangesAsync(string discardText) => _projectCommands.ResolveUnsavedChangesAsync(this, discardText);

    /// <summary>The window has opened: shows startup problems (projects that failed to load).</summary>
    public Task ShowStartupMessagesAsync() => _composition.ShowStartupMessagesAsync(this);

    /// <summary>Remembers that the welcome tour was seen, so it no longer opens at startup.</summary>
    public void MarkWelcomeSeen() => _settings?.TryUpdate(settings => settings with { WelcomeSeen = true });

    /// <summary>Switches the editor's language and remembers the choice.</summary>
    public void SetLanguage(string code)
    {
        EditorStrings.SetLanguage(code);
        _settings?.TryUpdate(settings => settings with { EditorLanguage = EditorStrings.Language });
    }

    private static string StepText(string plainKey, string stepKey, string? step) =>
        step is not null && EditorStrings.Language == EditorStrings.English
            ? EditorStrings.Format(stepKey, step)
            : EditorStrings.Get(plainKey);

    private static string HistoryTip(string menuText, string keys) =>
        $"{menuText.Replace("_", "", StringComparison.Ordinal)} ({Services.EditorShortcuts.Display(keys)})";

    private async Task OpenRecentAsync(string id)
    {
        try
        {
            await _projectCommands.OpenRecentProjectAsync(this, id).ConfigureAwait(true);
        }
#pragma warning disable CA1031 // UI commands must not take down the app.
        catch (Exception ex)
#pragma warning restore CA1031
        {
            System.Diagnostics.Trace.TraceError($"Command failed: {ex}");
            ShowStatus($"Something went wrong: {ex.Message}");
        }
    }

    private void OnWorkspaceChanged(object? sender, ProjectChangedEventArgs e)
    {
        RefreshHistory();
        if (e.Kind == ProjectChangeKind.Opened)
        {
            OnPropertyChanged(nameof(RecentProjects));
        }
    }

    /// <summary>Undo and Redo follow the history and the mode.</summary>
    private void RefreshHistory()
    {
        UndoCommand.NotifyCanExecuteChanged();
        RedoCommand.NotifyCanExecuteChanged();
        OnPropertiesChanged(nameof(UndoMenuText), nameof(RedoMenuText), nameof(UndoTip), nameof(RedoTip));
    }

    private void OnLanguageChanged(object? sender, EventArgs e) => OnPropertiesChanged(
        nameof(Language),
        nameof(RecentProjectsMenuText),
        nameof(NoRecentProjectsText),
        nameof(EditMenuText),
        nameof(UndoMenuText),
        nameof(RedoMenuText),
        nameof(FindMenuText),
        nameof(UndoTip),
        nameof(RedoTip),
        nameof(Subtitle),
        nameof(ModeToggleText),
        nameof(ModeToggleTip),
        nameof(FileMenuText),
        nameof(NewProjectMenuText),
        nameof(OpenProjectMenuText),
        nameof(ImportJsonMenuText),
        nameof(ExportJsonMenuText),
        nameof(ExportGameMenuText),
        nameof(ExitMenuText),
        nameof(GameMenuText),
        nameof(PlayModeMenuText),
        nameof(EditModeMenuText),
        nameof(HelpMenuText),
        nameof(WelcomeMenuText),
        nameof(CreatorGuideMenuText),
        nameof(ShortcutsMenuText),
        nameof(LanguageMenuText),
        nameof(UpdateCenterMenuText),
        nameof(AboutMenuText));

    private AsyncRelayCommand ProjectCommand(Func<Task> action) =>
        new(action, onError: ex => ShowStatus($"Something went wrong: {ex.Message}"));

    private void OnUpdatesChanged(object? sender, PropertyChangedEventArgs e)
    {
        switch (e.PropertyName)
        {
            case nameof(UpdateCoordinator.IsBadgeVisible):
                OnPropertyChanged(nameof(IsUpdateBadgeVisible));
                break;
            case nameof(UpdateCoordinator.BadgeText):
                OnPropertyChanged(nameof(UpdateBadgeText));
                break;
            case nameof(UpdateCoordinator.State) when Updates.State == UpdateState.ReadyToInstall:
                ShowStatus("An update is ready — restart to install it.");
                break;
        }
    }
}
