using Avalonia;
using Avalonia.Controls;
using Avalonia.Controls.Primitives;
using Avalonia.Input;
using Avalonia.Interactivity;
using Avalonia.Layout;
using Avalonia.Threading;
using FarmEngine.Interop;
using Tractr.App.Localization;
using Tractr.App.Services;

namespace Tractr.App.Game;

/// <summary>
/// Play Mode: the Rust game player (<see cref="RustPlayer"/>) filling the surface — world, HUD,
/// dialogue, shops, crafting, inventory, quests, minigames and toasts are all drawn by the
/// player, exactly as the exported game shows them — plus the editor's own tools
/// (<see cref="Toolbar"/>, which the shell shows in its header): Restart, Keep changes, States,
/// Whole scene and the debug drawer.
/// <para>
/// The game starts with the whole scene in view (<see cref="WholeScene"/>), whatever the scene's
/// size and the window's shape; turned off, the game zooms and follows the player as an
/// exported game does.
/// </para>
/// <para>
/// Frames run on a worker thread (plugin hooks never block the UI); the UI thread only queues
/// input and copies finished frames to the screen. Every call into the player holds one lock,
/// so the debug drawer and "keep changes" wait for a frame in flight.
/// </para>
/// </summary>
public sealed class PlayModeView : UserControl
{
    /// <summary>The window width from which the toolbar has room for its hint beside the buttons.</summary>
    public const double HintMinWindowWidth = 1500;

    private readonly object _gate = new();
    private readonly PlayerSurface _surface = new();
    private readonly Panel _overlayLayer = new() { Name = "PlayOverlayLayer" };
    private readonly ToastHost _toasts = new() { Margin = new Thickness(16) };
    private readonly ToggleButton _keepChanges;
    private readonly ToggleButton _wholeScene;
    private readonly Button _restart;
    private readonly Button _debug;
    private readonly Button _states;
    private readonly TextBlock _playHint;
    private readonly List<PlayerInput> _pending = [];
    private RustPlayer _player;
    private Control? _debugView;
    private TopLevel? _topLevel;
    private bool _running;
    private bool _inFlight;
    private bool _faulted;
    private TimeSpan? _lastFrameTime;

    public PlayModeView(RustPlayer player, bool autoRun = true, bool wholeScene = true)
    {
        _player = player ?? throw new ArgumentNullException(nameof(player));
        AutoRun = autoRun;
        Name = "PlayModeView";

        var toolbar = new StackPanel { Name = "PlayToolbar", Orientation = Orientation.Horizontal, Spacing = 6, VerticalAlignment = VerticalAlignment.Center };
        Button Tool(string name, object content, Action action, string tip)
        {
            var button = Ui.Button(content, action, "tool");
            button.Name = name;
            button.Focusable = false;
            ToolTip.SetTip(button, tip);
            toolbar.Children.Add(button);
            return button;
        }

        // The hint sits before the buttons when the window has the room (the status bar says the same).
        _playHint = Ui.Text(EditorStrings.Get("toolbar.playHint"), "muted", "small");
        _playHint.Name = "PlayHint";
        _playHint.VerticalAlignment = VerticalAlignment.Center;
        _playHint.Margin = new Thickness(0, 0, 10, 0);
        _playHint.IsVisible = false;
        toolbar.Children.Add(_playHint);

        // The toolbar follows editor language changes while this playtest stays open.
        _restart = Tool("RestartButton", Ui.IconLabel("IconRefresh", EditorStrings.Get("toolbar.restart")), () => RestartRequested?.Invoke(this, EventArgs.Empty), EditorStrings.Get("toolbar.restartTip") + EditorShortcuts.Display(" (Ctrl+R)"));
        Avalonia.Automation.AutomationProperties.SetAcceleratorKey(_restart, EditorShortcuts.Display("Ctrl+R"));
        _keepChanges = new ToggleButton { Name = "KeepChangesButton", Content = Ui.IconLabel("IconCheckCircle", EditorStrings.Get("toolbar.keepChanges")), Focusable = false };
        _keepChanges.Classes.Add("tool");
        ToolTip.SetTip(_keepChanges, EditorStrings.Get("toolbar.keepChangesTip") + EditorShortcuts.Display(" (Ctrl+Shift+K)"));
        Avalonia.Automation.AutomationProperties.SetAcceleratorKey(_keepChanges, EditorShortcuts.Display("Ctrl+Shift+K"));
        _keepChanges.IsCheckedChanged += (_, _) =>
        {
            ShowToast(_keepChanges.IsChecked == true
                ? new ToastMessage(EditorStrings.Get("toolbar.keepOn"), ToastKind.Success)
                : new ToastMessage(EditorStrings.Get("toolbar.keepOff"), ToastKind.Info));
        };
        toolbar.Children.Add(_keepChanges);
        _states = Tool("TestStatesButton", "States", OpenStates, "Play from a test state, or save this moment as one");
        // The whole scene in view (on), or the game's own zoom and camera (off).
        _wholeScene = new ToggleButton { Name = "WholeSceneButton", Content = Ui.IconLabel("IconMap", EditorStrings.Get("toolbar.wholeScene")), Focusable = false, IsChecked = wholeScene };
        _wholeScene.Classes.Add("tool");
        ToolTip.SetTip(_wholeScene, EditorStrings.Get("toolbar.wholeSceneTip") + EditorShortcuts.Display(" (Ctrl+Shift+W)"));
        Avalonia.Automation.AutomationProperties.SetAcceleratorKey(_wholeScene, EditorShortcuts.Display("Ctrl+Shift+W"));
        _wholeScene.IsCheckedChanged += (_, _) =>
        {
            ShowToast(new ToastMessage(EditorStrings.Get(WholeScene ? "toolbar.wholeSceneOn" : "toolbar.wholeSceneOff"), ToastKind.Info));
            WholeSceneChanged?.Invoke(this, WholeScene);
            if (!AutoRun && _topLevel is not null)
            {
                // Tests drive the frames: show the change at once.
                AdvanceFrame(0);
            }
        };
        toolbar.Children.Add(_wholeScene);
        _debug = Tool("DebugButton", EditorStrings.Get("toolbar.debug"), ToggleDebug, EditorStrings.Get("toolbar.debugTip") + EditorShortcuts.Display(" (Ctrl+D)"));
        Avalonia.Automation.AutomationProperties.SetAcceleratorKey(_debug, EditorShortcuts.Display("Ctrl+D"));
        Toolbar = toolbar;

        // The game fills the view edge to edge: the picture is the game's, the frame the window's.
        var frame = new Border { Name = "GameFrame", Child = _surface, ClipToBounds = true };
        var playArea = new Grid { Name = "PlayArea" };
        playArea.Children.Add(frame);
        playArea.Children.Add(_overlayLayer);
        playArea.Children.Add(_toasts);
        Content = playArea;

        _surface.PointerMoved += OnPointerMoved;
        _surface.PointerPressed += OnPointerPressed;
        _surface.PointerReleased += OnPointerReleased;
        _surface.PointerExited += (_, _) => _pending.Add(PlayerInput.PointerLeft());
        _surface.PointerWheelChanged += OnPointerWheel;
        _surface.LostFocus += (_, _) => _pending.Add(PlayerInput.FocusLost());
        // Take the keyboard from whatever was focused (the Play button): Space and Enter belong to the game.
        _surface.AttachedToVisualTree += (_, _) => _surface.Focus();
    }

    /// <summary>
    /// The playtest's tools (the hint, Restart, Keep changes, States, Whole scene, Debug) in a row.
    /// The view does not show it itself: its host puts it in the window's header, so the game
    /// gets the height.
    /// </summary>
    public Control Toolbar { get; }

    /// <summary>
    /// The whole scene is in view, whatever its size, between the game's HUD bars (the default).
    /// Off, the game uses its own zoom and its camera follows the player, as an exported game does.
    /// </summary>
    public bool WholeScene
    {
        get => _wholeScene.IsChecked == true;
        set => _wholeScene.IsChecked = value;
    }

    /// <summary>The creator switched <see cref="WholeScene"/> (the host remembers the choice).</summary>
    public event EventHandler<bool>? WholeSceneChanged;

    /// <summary>When false, no frame loop runs; drive frames with <see cref="AdvanceFrame"/> (tests).</summary>
    public bool AutoRun { get; set; }

    public PlayerSurface Surface => _surface;

    public ToastHost Toasts => _toasts;

    public bool IsDebugOpen => _debugView is not null;

    /// <summary>What the last frame reported (screen, open modals, sounds).</summary>
    public PlayerFrameInfo LastFrame { get; private set; } = PlayerFrameInfo.Empty;

    /// <summary>The "Keep changes" toggle.</summary>
    public bool KeepChanges
    {
        get => _keepChanges.IsChecked == true;
        set => _keepChanges.IsChecked = value;
    }

    /// <summary>The user asked to restart the playtest from the pre-play snapshot.</summary>
    public event EventHandler? RestartRequested;

    /// <summary>"Play from state": restart, then put the new game in the test state with this id (#229).</summary>
    public event EventHandler<string>? PlayFromStateRequested;

    /// <summary>"Save this state": keep the running game as a test state of the project (#229).</summary>
    public event EventHandler? SaveStateRequested;

    /// <summary>"Play from the opening": a new game as an exported one starts, whatever playtest is kept.</summary>
    public event EventHandler? PlayFromOpeningRequested;

    /// <summary>The project's test states (id, name) the States menu lists.</summary>
    public Func<IReadOnlyList<(string Id, string Name)>>? TestStates { get; set; }

    /// <summary>The menu of the toolbar's States button (opened by it; tests open it directly).</summary>
    public MenuFlyout BuildStatesMenu()
    {
        var menu = new MenuFlyout();
        var opening = new MenuItem { Header = "Play from the opening", Name = "PlayFromOpening" };
        opening.Click += (_, _) => PlayFromOpeningRequested?.Invoke(this, EventArgs.Empty);
        menu.Items.Add(opening);
        menu.Items.Add(new Separator());
        var states = TestStates?.Invoke() ?? Array.Empty<(string Id, string Name)>();
        foreach (var (id, name) in states)
        {
            var item = new MenuItem { Header = $"Play from \"{name}\"", Name = "PlayFromState_" + id };
            item.Click += (_, _) => PlayFromStateRequested?.Invoke(this, id);
            menu.Items.Add(item);
        }

        if (states.Count == 0)
        {
            menu.Items.Add(new MenuItem { Header = "No test states yet", IsEnabled = false });
        }

        menu.Items.Add(new Separator());
        var save = new MenuItem { Header = "Save this state…", Name = "SaveTestState" };
        save.Click += (_, _) => SaveStateRequested?.Invoke(this, EventArgs.Empty);
        menu.Items.Add(save);
        return menu;
    }

    private void OpenStates() => BuildStatesMenu().ShowAt(_states);

    /// <summary>
    /// The game stopped (an engine or plugin failure). The loop has stopped; the host ends the
    /// playtest without keeping changes so the editor (and the autosave) survive.
    /// </summary>
    public event EventHandler<Exception>? Faulted;

    /// <summary>Runs <paramref name="action"/> on the player while no frame is in flight.</summary>
    public T Use<T>(Func<RustPlayer, T> action)
    {
        ArgumentNullException.ThrowIfNull(action);
        lock (_gate)
        {
            return action(_player);
        }
    }

    /// <summary>Runs <paramref name="action"/> on the player while no frame is in flight.</summary>
    public void Use(Action<RustPlayer> action)
    {
        ArgumentNullException.ThrowIfNull(action);
        lock (_gate)
        {
            action(_player);
        }
    }

    /// <summary>Swaps in a new player (restart) and frees the old one; the debug drawer refreshes.</summary>
    public void Attach(RustPlayer player)
    {
        ArgumentNullException.ThrowIfNull(player);
        lock (_gate)
        {
            _player.Dispose();
            _player = player;
        }

        _faulted = false;
        _pending.Clear();
        LastFrame = PlayerFrameInfo.Empty;
        if (_debugView is not null)
        {
            RebuildDebug();
        }

        StartLoop();
        if (!AutoRun)
        {
            AdvanceFrame(0);
        }
    }

    /// <summary>Stops the loop and frees the player (the host read what it needed first).</summary>
    public void Close()
    {
        EditorStrings.LanguageChanged -= OnLanguageChanged;
        _running = false;
        lock (_gate)
        {
            _player.Dispose();
        }
    }

    public void ShowToast(ToastMessage message) => _toasts.Show(message);

    /// <summary>Queues an input event for the next frame (tests; keys and the pointer arrive here too).</summary>
    public void Send(PlayerInput input) => _pending.Add(input);

    /// <summary>
    /// One frame on the calling thread: the queued input goes in, the frame is shown. Tests call
    /// it with fixed deltas; the display loop runs the same frame on a worker thread instead.
    /// </summary>
    public void AdvanceFrame(double deltaSeconds)
    {
        if (_faulted)
        {
            return;
        }

        var events = TakeInput();
        var size = _surface.FrameSize();
        var view = FrameView(size);
        PlayerStep frame;
        RustPlayer player;
        try
        {
            lock (_gate)
            {
                player = _player;
                frame = player.Advance(deltaSeconds, events, size.Width, size.Height, view: view);
            }
        }
        catch (FarmFfiException ex)
        {
            Fault(ex);
            return;
        }

        Show(frame, player);
    }

    /// <summary>How the next frame of <paramref name="size"/> is shown: the whole scene or the game's camera, and the screen's density.</summary>
    private PlayerFrameView FrameView(PixelSize size) => new(WholeScene, _surface.Density(size));

    public void ToggleDebug()
    {
        if (_debugView is null)
        {
            RebuildDebug();
        }
        else
        {
            _debugView = null;
            _overlayLayer.Children.Clear();
        }
    }

    /// <summary>Rebuilds the debug drawer from the live game (after a debug action).</summary>
    internal void RebuildDebug()
    {
        PlayerSummary summary;
        try
        {
            summary = Use(player => player.Summary());
        }
        catch (FarmFfiException ex)
        {
            ShowToast(new ToastMessage(ex.Message, ToastKind.Error));
            return;
        }

        _debugView = DebugDrawer.Build(this, summary, ToggleDebug);
        _overlayLayer.Children.Clear();
        _overlayLayer.Children.Add(_debugView);
    }

    private void OnLanguageChanged(object? sender, EventArgs e)
    {
        _restart.Content = Ui.IconLabel("IconRefresh", EditorStrings.Get("toolbar.restart"));
        ToolTip.SetTip(_restart, EditorStrings.Get("toolbar.restartTip") + EditorShortcuts.Display(" (Ctrl+R)"));
        _keepChanges.Content = Ui.IconLabel("IconCheckCircle", EditorStrings.Get("toolbar.keepChanges"));
        ToolTip.SetTip(_keepChanges, EditorStrings.Get("toolbar.keepChangesTip") + EditorShortcuts.Display(" (Ctrl+Shift+K)"));
        _debug.Content = EditorStrings.Get("toolbar.debug");
        ToolTip.SetTip(_debug, EditorStrings.Get("toolbar.debugTip") + EditorShortcuts.Display(" (Ctrl+D)"));
        _wholeScene.Content = Ui.IconLabel("IconMap", EditorStrings.Get("toolbar.wholeScene"));
        ToolTip.SetTip(_wholeScene, EditorStrings.Get("toolbar.wholeSceneTip") + EditorShortcuts.Display(" (Ctrl+Shift+W)"));
        _playHint.Text = EditorStrings.Get("toolbar.playHint");
    }

    /// <summary>The hint shows beside the buttons only in a window wide enough for both.</summary>
    private void ShowHintIfRoom() => _playHint.IsVisible = _topLevel is { } top && top.Bounds.Width >= HintMinWindowWidth;

    private void OnTopLevelPropertyChanged(object? sender, AvaloniaPropertyChangedEventArgs e)
    {
        if (e.Property == BoundsProperty)
        {
            ShowHintIfRoom();
        }
    }

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        EditorStrings.LanguageChanged += OnLanguageChanged;
        OnLanguageChanged(this, EventArgs.Empty);
        _topLevel = TopLevel.GetTopLevel(this);
        if (_topLevel is not null)
        {
            _topLevel.AddHandler(KeyDownEvent, OnKeyDown, RoutingStrategies.Tunnel);
            _topLevel.AddHandler(KeyUpEvent, OnKeyUp, RoutingStrategies.Tunnel);
            _topLevel.PropertyChanged += OnTopLevelPropertyChanged;
            if (_topLevel is Window window)
            {
                window.Deactivated += OnWindowDeactivated;
            }
        }

        ShowHintIfRoom();
        StartLoop();
        if (!AutoRun)
        {
            // Show the first frame so the surface is never blank.
            AdvanceFrame(0);
        }
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnDetachedFromVisualTree(e);
        EditorStrings.LanguageChanged -= OnLanguageChanged;
        _running = false;
        if (_topLevel is not null)
        {
            _topLevel.RemoveHandler(KeyDownEvent, OnKeyDown);
            _topLevel.RemoveHandler(KeyUpEvent, OnKeyUp);
            _topLevel.PropertyChanged -= OnTopLevelPropertyChanged;
            if (_topLevel is Window window)
            {
                window.Deactivated -= OnWindowDeactivated;
            }
        }

        _topLevel = null;
    }

    private List<PlayerInput> TakeInput()
    {
        var events = new List<PlayerInput>(_pending);
        _pending.Clear();
        return events;
    }

    private void StartLoop()
    {
        if (!AutoRun || _running || _topLevel is null || _faulted)
        {
            return;
        }

        _running = true;
        _lastFrameTime = null;
        _topLevel.RequestAnimationFrame(OnAnimationFrame);
    }

    private void OnAnimationFrame(TimeSpan time)
    {
        if (!_running || _topLevel is null)
        {
            return;
        }

        if (_inFlight)
        {
            _topLevel.RequestAnimationFrame(OnAnimationFrame);
            return;
        }

        var delta = _lastFrameTime is { } last ? Math.Clamp((time - last).TotalSeconds, 0, 0.1) : 0;
        _lastFrameTime = time;
        var events = TakeInput();
        var size = _surface.FrameSize();
        var view = FrameView(size);
        var player = _player;
        _inFlight = true;
        _ = Task.Run(() =>
        {
            lock (_gate)
            {
                // A restart swapped the player while this frame waited: skip it. The pixels stay
                // in Rust until the UI thread copies them into the bitmap.
                return ReferenceEquals(player, _player) ? player.Advance(delta, events, size.Width, size.Height, view: view) : null;
            }
        }).ContinueWith(task => Dispatcher.UIThread.Post(() => OnFrameDone(task, player)), TaskScheduler.Default);
    }

    private void OnFrameDone(Task<PlayerStep?> task, RustPlayer player)
    {
        _inFlight = false;
        if (!_running)
        {
            return;
        }

        if (task.Exception?.GetBaseException() is { } error)
        {
            Fault(error);
            return;
        }

        if (task.Result is { } frame)
        {
            Show(frame, player);
            if (_faulted)
            {
                return;
            }
        }

        _topLevel?.RequestAnimationFrame(OnAnimationFrame);
    }

    private void Show(PlayerStep frame, RustPlayer player)
    {
        LastFrame = frame.Info;
        try
        {
            lock (_gate)
            {
                // A restart since the frame ran: the new player has not drawn it.
                if (ReferenceEquals(player, _player))
                {
                    _surface.Present(frame, player);
                }
            }
        }
        catch (FarmFfiException ex)
        {
            Fault(ex);
        }
        catch (ObjectDisposedException)
        {
            // Play Mode closed while the frame was on its way.
        }
    }

    private void Fault(Exception exception)
    {
        _running = false;
        _faulted = true;
        Faulted?.Invoke(this, exception);
    }

    private void OnWindowDeactivated(object? sender, EventArgs e) => _pending.Add(PlayerInput.FocusLost());

    private static bool IsTextInput(object? source) => source is TextBox;

    private void OnKeyDown(object? sender, KeyEventArgs e)
    {
        if (!IsEffectivelyVisible || IsTextInput(e.Source))
        {
            return;
        }

        // The toolbar never takes focus (Tab and Space belong to the game), so its buttons have
        // shortcuts: Ctrl+R restarts, Ctrl+Shift+K toggles Keep changes, Ctrl+Shift+W the whole
        // scene, Ctrl+D opens Debug.
        if (e.KeyModifiers.HasFlag(EditorShortcuts.CommandModifier) && !e.KeyModifiers.HasFlag(KeyModifiers.Alt))
        {
            var shift = e.KeyModifiers.HasFlag(KeyModifiers.Shift);
            switch (e.Key)
            {
                case Key.R when !shift:
                    RestartRequested?.Invoke(this, EventArgs.Empty);
                    e.Handled = true;
                    return;
                case Key.K when shift:
                    _keepChanges.IsChecked = _keepChanges.IsChecked != true;
                    e.Handled = true;
                    return;
                case Key.W when shift:
                    WholeScene = !WholeScene;
                    e.Handled = true;
                    return;
                case Key.D when !shift:
                    ToggleDebug();
                    e.Handled = true;
                    return;
            }
        }

        // Editor shortcuts (Ctrl+N, F5/F6, Alt+F4) stay with the editor.
        if ((e.KeyModifiers & (KeyModifiers.Control | KeyModifiers.Alt | KeyModifiers.Meta)) != 0)
        {
            return;
        }

        if (PlayerKeys.FromAvalonia(e.Key) is not { } key)
        {
            return;
        }

        _pending.Add(PlayerInput.KeyDown(key));
        e.Handled = true;
    }

    private void OnKeyUp(object? sender, KeyEventArgs e)
    {
        // Always released, so a key never sticks when focus moved meanwhile.
        if (!IsEffectivelyVisible || PlayerKeys.FromAvalonia(e.Key) is not { } key)
        {
            return;
        }

        _pending.Add(PlayerInput.KeyUp(key));
        // A focused button must not see Space or Enter come up (it would click).
        if (!IsTextInput(e.Source) && (e.KeyModifiers & (KeyModifiers.Control | KeyModifiers.Alt | KeyModifiers.Meta)) == 0)
        {
            e.Handled = true;
        }
    }

    private void OnPointerMoved(object? sender, PointerEventArgs e)
    {
        var point = _surface.ToFramePixels(e.GetPosition(_surface));
        _pending.Add(PlayerInput.PointerMove(point.X, point.Y));
    }

    private void OnPointerPressed(object? sender, PointerPressedEventArgs e)
    {
        _surface.Focus();
        var point = _surface.ToFramePixels(e.GetPosition(_surface));
        _pending.Add(PlayerInput.PointerDown(point.X, point.Y, ButtonOf(e.GetCurrentPoint(_surface).Properties.PointerUpdateKind)));
        e.Handled = true;
    }

    private void OnPointerReleased(object? sender, PointerReleasedEventArgs e)
    {
        var point = _surface.ToFramePixels(e.GetPosition(_surface));
        _pending.Add(PlayerInput.PointerUp(point.X, point.Y, e.InitialPressMouseButton switch
        {
            MouseButton.Right => PlayerPointerButton.Secondary,
            MouseButton.Middle => PlayerPointerButton.Middle,
            _ => PlayerPointerButton.Primary,
        }));
        e.Handled = true;
    }

    private void OnPointerWheel(object? sender, PointerWheelEventArgs e)
    {
        _pending.Add(PlayerInput.Wheel(e.Delta.X, e.Delta.Y));
        e.Handled = true;
    }

    private static PlayerPointerButton ButtonOf(PointerUpdateKind kind) => kind switch
    {
        PointerUpdateKind.RightButtonPressed => PlayerPointerButton.Secondary,
        PointerUpdateKind.MiddleButtonPressed => PlayerPointerButton.Middle,
        _ => PlayerPointerButton.Primary,
    };
}
