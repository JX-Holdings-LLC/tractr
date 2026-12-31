using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using FarmEngine.Authoring;
using FarmEngine.Interop;
using Tractr.App.Hosting;
using Tractr.App.Projects;

namespace Tractr.App.Game;

/// <summary>Knobs for the game surface (tests turn the frame loop off and drive frames).</summary>
public sealed record GameSurfaceOptions
{
    /// <summary>Run the frame loop in Play Mode.</summary>
    public bool AutoRun { get; init; } = true;

    /// <summary>Play the game's sounds (tests turn this off).</summary>
    public bool Audio { get; init; } = true;

    /// <summary>Options for the Rust player of each playtest (seed, reduced motion, UI scale).</summary>
    public RustPlayerOptions? Player { get; init; }
}

/// <summary>
/// The central game surface (<see cref="IGameSurfaceFactory"/> output): Edit Mode or Play
/// Mode for the workspace's project, following <see cref="IShellHost.Mode"/>. Owns the
/// playtest lifecycle like the web App.tsx: entering Play snapshots the project; exiting
/// restores the snapshot, or keeps the played state ("Keep changes") through the Rust player's
/// <c>applyStateToProject</c>. An unexpected error while editing replaces Edit Mode with
/// <see cref="EditorErrorView"/> (web <c>ErrorFallback</c>), and a banner above the editor says
/// when the project can't be saved.
/// </summary>
public sealed class GameWorkspaceView : UserControl
{
    private readonly IShellHost _shell;
    private readonly ProjectWorkspace _workspace;
    private readonly GameSurfaceOptions _options;
    private readonly DockPanel _editHost = new() { Name = "EditHost" };
    private readonly Border _saveBanner = new() { Name = "SaveErrorBanner", IsVisible = false, Margin = new Thickness(0, 0, 0, 10) };
    private readonly TextBlock _saveBannerText = Ui.Wrapped("", "small");
    private Button? _retrySave;
    private StackPanel? _conflictButtons;
    private readonly Func<Exception, bool> _viewErrorHandler;
    private PlayModeView? _play;
    private FarmEngine.Schemas.GameProject? _snapshot;

    public GameWorkspaceView(IShellHost shell, ProjectWorkspace workspace, GameSurfaceOptions? options = null)
    {
        _shell = shell ?? throw new ArgumentNullException(nameof(shell));
        _workspace = workspace ?? throw new ArgumentNullException(nameof(workspace));
        _options = options ?? new GameSurfaceOptions();
        Name = "GameWorkspace";
        BuildSaveBanner();
        EditView = new EditModeView(workspace);
        _editHost.Children.Add(_saveBanner);
        _editHost.Children.Add(EditView);
        Content = _editHost;

        _shell.ModeChanged += OnModeChanged;
        _workspace.ProjectChanged += OnProjectChanged;
        _workspace.SaveStatusChanged += OnSaveStatusChanged;
        _viewErrorHandler = ShowEditorError;
        _workspace.ViewErrorHandler = _viewErrorHandler;
        SyncProjectName();
        SyncSaveBanner();
        if (_shell.Mode == EditorMode.Play)
        {
            StartPlaytest();
        }
    }

    public EditModeView EditView { get; private set; }

    /// <summary>The error screen while one is shown, else null.</summary>
    public EditorErrorView? ErrorView => Content as EditorErrorView;

    /// <summary>
    /// Shows <paramref name="error"/> instead of the editor, after ending any playtest (its
    /// changes are discarded) and saving what can be saved. False when the error screen is
    /// already up, so an error it raises itself is not caught again.
    /// </summary>
    public bool ShowEditorError(Exception error)
    {
        ArgumentNullException.ThrowIfNull(error);
        if (Content is EditorErrorView)
        {
            return false;
        }

        System.Diagnostics.Trace.TraceError($"Editor error: {error}");
        if (_play is not null)
        {
            _play.KeepChanges = false;
            EndPlaytest();
            if (_shell.Mode == EditorMode.Play)
            {
                _shell.Mode = EditorMode.Edit;
            }
        }

        _workspace.EndStroke();
        _workspace.FlushPendingSave();
        ShowErrorScreen(error);
        // The broken editor stops following the project once the failing call has unwound, so
        // a project opened from the File menu meanwhile doesn't hit it again.
        var broken = EditView;
        Avalonia.Threading.Dispatcher.UIThread.Post(() =>
        {
            if (_editHost.Children.Remove(broken))
            {
                broken.Retire();
            }
        });
        return true;
    }

    /// <summary>Builds Edit Mode (tests swap in an editor that fails to build).</summary>
    internal Func<ProjectWorkspace, EditModeView> CreateEditor { get; set; } = workspace => new EditModeView(workspace);

    /// <summary>
    /// "Try Again": a fresh editor over the open project (web <c>resetErrorBoundary</c>). The old
    /// editor stops following the project first. When the new one fails too, the error screen
    /// stays up with the new error (the app never closes over it).
    /// </summary>
    public void TryAgain()
    {
        RetireEditor();
        EditModeView fresh;
        try
        {
            fresh = CreateEditor(_workspace);
        }
#pragma warning disable CA1031 // Shown on the error screen again.
        catch (Exception ex)
#pragma warning restore CA1031
        {
            System.Diagnostics.Trace.TraceError($"Editor error on Try Again: {ex}");
            ShowErrorScreen(ex);
            return;
        }

        EditView = fresh;
        _editHost.Children.Add(EditView);
        Content = _editHost;
        SyncSaveBanner();
        _shell.ShowStatus("Editor reopened.");
    }

    /// <summary>"Undo last change and try again": the undo reaches no retired editor, and its errors stay on the screen.</summary>
    public void UndoAndTryAgain()
    {
        RetireEditor();
        try
        {
            _workspace.Undo();
        }
#pragma warning disable CA1031 // Shown on the error screen again.
        catch (Exception ex)
#pragma warning restore CA1031
        {
            System.Diagnostics.Trace.TraceError($"Editor error on Undo: {ex}");
            ShowErrorScreen(ex);
            return;
        }

        TryAgain();
    }

    private void ShowErrorScreen(Exception error)
    {
        Content = new EditorErrorView(error, _workspace.SaveError, _workspace.CanUndo, TryAgain, UndoAndTryAgain);
        _shell.ShowStatus($"The editor ran into a problem: {error.Message}");
    }

    /// <summary>Takes the current editor out (once): it no longer hears about project changes.</summary>
    private void RetireEditor()
    {
        if (_editHost.Children.Remove(EditView))
        {
            EditView.Retire();
        }
    }

    /// <summary>The Play Mode view while playtesting.</summary>
    public PlayModeView? PlayView => _play;

    public ProjectWorkspace Workspace => _workspace;

    /// <summary>Starts a playtest of the current project (snapshotting it first).</summary>
    public void StartPlaytest()
    {
        if (_play is not null || _workspace.Current is null)
        {
            return;
        }

        // What the creator typed into a form is in the game they play, saved or not: a setting
        // changed and then Play must never show the old game. A field that can't be applied
        // (text in a number box) keeps the editor open on its tab, which says what is wrong.
        if (Content is not EditorErrorView && EditView.ApplyDrafts() is { } refused)
        {
            // Its tab opens and says again what is wrong (opening a tab puts its own note there).
            EditView.SelectedTab = refused;
            EditView.ApplyDrafts();
            _shell.ShowStatus(Localization.EditorStrings.Format("status.fixBeforePlay", Localization.EditorStrings.Get("tab." + refused.ToString().ToLowerInvariant())));
            _shell.Mode = EditorMode.Edit;
            return;
        }

        _workspace.FlushPendingSave();
        if (_workspace.Current.Scenes.Length == 0)
        {
            _shell.ShowStatus("This project has no scenes to play yet.");
            _shell.Mode = EditorMode.Edit;
            return;
        }

        RustPlayer player;
        try
        {
            // A kept playtest goes on where it left off; the opening itself is never played over.
            player = CreatePlayer(Playtests.Resume(_workspace.Current));
        }
#pragma warning disable CA1031 // A broken project must not take the app down; report and stay in Edit Mode.
        catch (Exception ex)
#pragma warning restore CA1031
        {
            _shell.ShowStatus($"This project can't be played: {ex.Message}");
            _shell.Mode = EditorMode.Edit;
            return;
        }

        _snapshot = _workspace.Current;
        _play = new PlayModeView(player, _options.AutoRun, wholeScene: _workspace.Settings.Load().PlayGameView != true);
        _play.WholeSceneChanged += OnWholeSceneChanged;
        _play.RestartRequested += OnRestartRequested;
        _play.PlayFromStateRequested += OnPlayFromState;
        _play.PlayFromOpeningRequested += OnPlayFromOpening;
        _play.SaveStateRequested += OnSaveState;
        _play.TestStates = TestStateNames;
        _play.Faulted += OnPlayFaulted;
        Content = _play;
        // The playtest's tools sit in the window's header: the game has the rest of the window.
        _shell.HeaderTools = _play.Toolbar;
        _shell.ShowStatus(Localization.EditorStrings.Format(Playtests.HasKept(_snapshot) ? "status.playingKept" : "status.playing", DisplayName()));
        _play.Focus();
    }

    /// <summary>Ends the playtest: keep-changes writes the final state back, else the snapshot stays.</summary>
    public void EndPlaytest()
    {
        if (_play is null)
        {
            return;
        }

        var play = _play;
        // Read the state back only when it is kept: after a fault (Keep changes is then off)
        // the Rust player refuses every call.
        FarmEngine.Schemas.GameProject? finalProject = null;
        var unreadable = false;
        if (play.KeepChanges)
        {
            try
            {
                var state = play.Use(player => player.StateJson());
                // Kept beside the opening: New Game and exports still start as authored.
                finalProject = Playtests.Keep(_snapshot!, state);
            }
            catch (Exception ex) when (ex is FarmFfiException or FormatException)
            {
                unreadable = true;
                System.Diagnostics.Trace.TraceError($"Playtest state could not be read back: {ex}");
            }
        }

        play.WholeSceneChanged -= OnWholeSceneChanged;
        play.RestartRequested -= OnRestartRequested;
        play.PlayFromStateRequested -= OnPlayFromState;
        play.PlayFromOpeningRequested -= OnPlayFromOpening;
        play.SaveStateRequested -= OnSaveState;
        play.Faulted -= OnPlayFaulted;
        play.Close();
        _play = null;
        if (ReferenceEquals(_shell.HeaderTools, play.Toolbar))
        {
            _shell.HeaderTools = null;
        }

        Content = _editHost;

        if (finalProject is not null)
        {
            _workspace.KeepPlaytestResult(finalProject);
            _shell.ShowStatus("Playtest kept: the next playtest goes on from it. New Game and exports still start from the opening (Settings → Opening).");
        }
        else if (unreadable)
        {
            _shell.ShowStatus("Playtest changes could not be kept: the engine stopped with an error.");
        }
        else
        {
            _shell.ShowStatus("Playtest changes discarded (use \"Keep changes\" to save them).");
        }

        _snapshot = null;
    }

    /// <summary>
    /// Ends a running playtest (honouring Keep changes) and flushes pending edits. Called
    /// when the window closes, when the app shuts down, and before "Restart & install".
    /// </summary>
    /// <returns>False when fields typed into a form could not be applied (they would be lost).</returns>
    public bool PrepareForShutdown()
    {
        if (_play is not null)
        {
            EndPlaytest();
        }

        // Fields typed into a form but not saved yet are applied before the last write (#87).
        var drafts = _workspace.ApplyDrafts();
        _workspace.FlushPendingSave();
        return drafts;
    }

    protected override void OnDetachedFromVisualTree(Avalonia.VisualTreeAttachmentEventArgs e)
    {
        base.OnDetachedFromVisualTree(e);
        // Window closing: the surface lives as long as the window.
        PrepareForShutdown();
        _workspace.ReleaseLock();
        _shell.ModeChanged -= OnModeChanged;
        _workspace.ProjectChanged -= OnProjectChanged;
        _workspace.SaveStatusChanged -= OnSaveStatusChanged;
        if (ReferenceEquals(_workspace.ViewErrorHandler, _viewErrorHandler))
        {
            _workspace.ViewErrorHandler = null;
        }
    }

    private void BuildSaveBanner()
    {
        // Success announces itself (SaveStatusChanged); a failure again says so here.
        var retry = Ui.Button("Retry save", () =>
        {
            if (!_workspace.RetrySave())
            {
                _shell.ShowStatus($"Still can't save: {_workspace.SaveError}");
            }
        }, "accent");
        retry.Name = "RetrySaveButton";
        ToolTip.SetTip(retry, "Try to write the project file again");
        _retrySave = retry;

        // The file changed on disk: the creator picks which version wins.
        var keepMine = Ui.Button("Keep my version", () =>
        {
            if (!_workspace.OverwriteDiskVersion())
            {
                _shell.ShowStatus($"Still can't save: {_workspace.SaveError}");
            }
        }, "accent");
        keepMine.Name = "KeepMyVersionButton";
        ToolTip.SetTip(keepMine, "Save the project as it is in the editor, replacing the changed file");
        var loadTheirs = Ui.Button("Load the file's version", () =>
        {
            var reloaded = _workspace.ReloadFromDisk();
            _shell.ShowStatus(reloaded.Ok
                ? $"Reloaded \"{reloaded.Project!.Name}\" from disk."
                : $"The changed file could not be opened: {string.Join("; ", reloaded.Errors)}");
        }, "subtle");
        loadTheirs.Name = "LoadDiskVersionButton";
        ToolTip.SetTip(loadTheirs, "Drop the editor's unsaved changes and open the file as it is now (File → Export Project JSON… keeps a copy first)");
        _conflictButtons = Ui.HStack(8, loadTheirs, keepMine);
        _saveBannerText.Name = "SaveErrorText";
        AutomationProperties.SetLiveSetting(_saveBannerText, AutomationLiveSetting.Assertive);
        var icon = Ui.Icon("IconAlertCircle", 18);
        icon.Margin = new Thickness(0, 0, 8, 0);
        DockPanel.SetDock(icon, Dock.Left);
        var message = new DockPanel();
        message.Children.Add(icon);
        message.Children.Add(_saveBannerText);
        _saveBanner.Child = Ui.Row(message, Ui.HStack(8, _conflictButtons, retry));
        _saveBanner.Classes.Add("save-error");
        DockPanel.SetDock(_saveBanner, Dock.Top);
    }

    private void SyncSaveBanner()
    {
        var error = _workspace.SaveError;
        var conflict = _workspace.SaveConflict;
        _saveBanner.IsVisible = error is not null;
        _retrySave!.IsVisible = !conflict;
        _conflictButtons!.IsVisible = conflict;
        _saveBannerText.Text = error is null
            ? ""
            : conflict
                ? $"Your project was not saved: {error} Your changes are still open here. Keep your version (the file is replaced) or load the file's version (your unsaved changes are dropped); File → Export Project JSON… keeps a copy first."
                : $"Your project could not be saved: {error} Your changes are still open here. Free up disk space or check the folder's permissions, then choose Retry save (or File → Export Project JSON… to keep a copy).";
    }

    private void OnSaveStatusChanged(object? sender, EventArgs e)
    {
        SyncSaveBanner();
        _shell.ShowStatus(_workspace.SaveError is { } error
            ? $"Your project could not be saved: {error}"
            : "Saving works again — your project is being stored.");
    }

    private void OnPlayFaulted(object? sender, Exception exception)
    {
        if (_play is null)
        {
            return;
        }

        // The state that threw is not trusted: never write it back into the project.
        _play.KeepChanges = false;
        _shell.Mode = EditorMode.Edit;
        _shell.ShowStatus($"The playtest stopped because of an error: {exception.Message}");
        System.Diagnostics.Trace.TraceError($"Playtest faulted: {exception}");
    }

    private RustPlayer CreatePlayer(FarmEngine.Schemas.GameProject project)
    {
        // The game's interface follows the editor's language until the player picks one.
        var options = _options.Player ?? new RustPlayerOptions();
        // Play Mode runs the cartridge F# compiles, like an exported game (Keep changes then
        // writes the final state back through F#; see EndPlaytest).
        return RustPlayer.CreateCartridge(
            Playtests.Cartridge(project),
            // The system's reduced-motion preference reaches the game, as in the web demo.
            options with { Audio = _options.Audio, Locale = options.Locale ?? Localization.EditorStrings.Language, ReducedMotion = options.ReducedMotion || ReducedMotion.SystemPrefers });
    }

    /// <summary>Whole scene or the game's own view: remembered for the next playtest and the next launch.</summary>
    private void OnWholeSceneChanged(object? sender, bool wholeScene) =>
        _workspace.Settings.TryUpdate(settings => settings with { PlayGameView = wholeScene ? null : true });

    private void OnRestartRequested(object? sender, EventArgs e)
    {
        if (_play is null || _snapshot is null)
        {
            return;
        }

        RustPlayer player;
        try
        {
            player = CreatePlayer(Playtests.Resume(_snapshot));
        }
        catch (FarmFfiException ex)
        {
            _play.ShowToast(new ToastMessage($"Could not restart: {ex.Message}", ToastKind.Error));
            return;
        }

        _play.Attach(player);
        _play.ShowToast(new ToastMessage("Playtest restarted", ToastKind.Success));
    }

    /// <summary>The (id, name) of the snapshot's test states, for the States menu.</summary>
    private IReadOnlyList<(string Id, string Name)> TestStateNames() =>
        _snapshot is null
            ? new List<(string Id, string Name)>()
            : TestStatesApi.All(_snapshot).Select(state => (state.Id, string.IsNullOrEmpty(state.Name) ? state.Id : state.Name)).ToList();

    /// <summary>"Play from state" (#229): a new game from the pre-play snapshot, put in the test state.</summary>
    private void OnPlayFromState(object? sender, string id)
    {
        if (_play is null || _snapshot is null || TestStatesApi.Find(_snapshot, id) is not { } state)
        {
            return;
        }

        try
        {
            var player = CreatePlayer(Playtests.Opening(_snapshot));
            player.DebugJson(TestStatesApi.ApplyAction(state));
            _play.Attach(player);
            _play.ShowToast(new ToastMessage($"Playing from \"{(string.IsNullOrEmpty(state.Name) ? state.Id : state.Name)}\"", ToastKind.Success));
        }
        catch (FarmFfiException ex)
        {
            _play.ShowToast(new ToastMessage($"Could not play from that state: {ex.Message}", ToastKind.Error));
        }
    }

    /// <summary>"Play from the opening": a new game as the exported game starts it, leaving any kept playtest alone.</summary>
    private void OnPlayFromOpening(object? sender, EventArgs e)
    {
        if (_play is null || _snapshot is null)
        {
            return;
        }

        try
        {
            _play.Attach(CreatePlayer(Playtests.Opening(_snapshot)));
            _play.ShowToast(new ToastMessage("Playing from the opening", ToastKind.Success));
        }
        catch (FarmFfiException ex)
        {
            _play.ShowToast(new ToastMessage($"Could not play from the opening: {ex.Message}", ToastKind.Error));
        }
    }

    /// <summary>"Save this state" (#229): the running game becomes a test state of the project.</summary>
    private void OnSaveState(object? sender, EventArgs e)
    {
        if (_play is null || _snapshot is null || _workspace.Current is null)
        {
            return;
        }

        try
        {
            var json = _play.Use(player => player.CaptureTestState("", ""));
            var name = $"Playtest state {TestStatesApi.All(_snapshot).Count + 1}";
            var state = TestStatesApi.FromCapture(_snapshot, json, name);
            _workspace.Apply(TestStatesApi.Save(_workspace.Current, state));
            // Kept whether or not the playtest's changes are: the snapshot is what ending restores.
            _snapshot = TestStatesApi.WithState(_snapshot, state);
            _play.ShowToast(new ToastMessage($"Saved test state \"{state.Name}\"", ToastKind.Success));
        }
        catch (Exception ex) when (ex is FarmFfiException or FormatException)
        {
            _play.ShowToast(new ToastMessage($"Could not save the state: {ex.Message}", ToastKind.Error));
        }
    }

    private void OnModeChanged(object? sender, EditorMode mode)
    {
        if (mode == EditorMode.Play)
        {
            StartPlaytest();
        }
        else
        {
            EndPlaytest();
        }
    }

    private void OnProjectChanged(object? sender, ProjectChangedEventArgs e)
    {
        SyncProjectName();
        if (e.Kind == ProjectChangeKind.Opened && _play is not null)
        {
            // A different project was opened mid-playtest: discard the playtest.
            _play.KeepChanges = false;
            _shell.Mode = EditorMode.Edit;
        }
    }

    private void SyncProjectName() => _shell.ProjectName = DisplayName();

    private string DisplayName() => string.IsNullOrWhiteSpace(_workspace.Current?.Name) ? "Untitled Game" : _workspace.Current!.Name;
}
