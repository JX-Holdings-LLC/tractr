using System.Diagnostics;
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Controls.Primitives;
using Avalonia.Data;
using Avalonia.Input;
using Avalonia.Interactivity;
using Avalonia.Layout;
using Avalonia.LogicalTree;
using Avalonia.Media;
using FarmEngine.Authoring;
using FarmEngine.Authoring.Net;
using FarmEngine.Schemas;
using Tractr.App.Localization;
using Tractr.App.Projects;
using Tractr.App.Services;
using Tractr.App.ViewModels.EditMode;

namespace Tractr.App.Game;

/// <summary>
/// Native editor: map tools and the content workspace, with F# document undo/redo.
/// </summary>
public sealed partial class EditModeView : UserControl
{
    /// <summary>The map tools panel's width until the creator drags its splitter.</summary>
    public const double DefaultPanelWidth = 340;

    /// <summary>Edit-mode tile size (web GameView: 28 outside play).</summary>
    public const double TileSize = 28;

    /// <summary>The Map tab's first hint (until it is dismissed): how to paint, how to play, and the keyboard's way.</summary>
    public const string PortingNotice = "Pick a tile below, then click or drag on the map to paint. Play Mode (F5) plays your game as it is now. Keyboard: arrow keys move the map's cursor, Enter or Space uses the tool, letters pick tools (B, R, G, E…).";

    private readonly ProjectWorkspace _workspace;
    private readonly EditorPreview _preview = new();
    private readonly MapCanvas _canvas;
    private readonly ScrollViewer _scroller;
    private readonly Border _hover = new() { Name = "HoverHighlight", BorderThickness = new Thickness(2), IsHitTestVisible = false, IsVisible = false, HorizontalAlignment = HorizontalAlignment.Left, VerticalAlignment = VerticalAlignment.Top };
    /// <summary>The keyboard editing cursor (web GameView edit cursor): a gold frame over one tile.</summary>
    private readonly Border _cursor = new()
    {
        Name = "EditCursor",
        BorderThickness = new Thickness(2),
        BorderBrush = new SolidColorBrush(Color.Parse("#E3A83A")),
        BoxShadow = BoxShadows.Parse("0 0 0 1 #B33A2A1E, 0 0 0 3 #66E3A83A"),
        IsHitTestVisible = false,
        IsVisible = false,
        HorizontalAlignment = HorizontalAlignment.Left,
        VerticalAlignment = VerticalAlignment.Top,
    };
    /// <summary>One line (so the map never shifts as it changes); screen readers get the whole text.</summary>
    private readonly TextBlock _cursorStatus = new() { Name = "EditCursorStatus", TextTrimming = TextTrimming.CharacterEllipsis, Margin = new Thickness(4, 8, 4, 0) };
    private readonly ComboBox _sceneSelector = new() { Name = "SceneSelector", MinWidth = 200 };
    private readonly TextBlock _hoverInfo = new() { Name = "HoverInfo", VerticalAlignment = VerticalAlignment.Center, TextTrimming = TextTrimming.CharacterEllipsis };
    private readonly TextBlock _zoomText = new() { Name = "ZoomText", VerticalAlignment = VerticalAlignment.Center, MinWidth = 44, TextAlignment = TextAlignment.Center };
    private readonly StackPanel _info = new() { Spacing = 12 };
    private readonly WrapPanel _palette = new() { Name = "TilePalette" };
    /// <summary>The terrains the palette shows, to rebuild it only when they change (not per painted tile).</summary>
    private string? _paletteKey;
    /// <summary>The map tools panel; it shows on the Map tab only.</summary>
    private readonly Grid _sidePanel;
    /// <summary>The Edit Mode tabs, in <see cref="EditorTab"/> order.</summary>
    private readonly TabControl _tabs;
    private readonly ContentEditorView _contentEditor;
    private readonly ProblemsView _problems;
    private readonly SettingsEditorView _settingsEditor;
    private readonly ModsEditorView _modsEditor;
    private readonly ArtEditorView _artEditor;
    private readonly WorkshopView _workshop;
    private readonly InterfaceEditorView _interfaceEditor;
    private GameProject? _projectForCanvas;
    /// <summary>What the project info panel shows, to rebuild it only when that changed (not per painted tile).</summary>
    private string? _infoKey;
    private string? _sceneId { get => ViewModel.SceneId; set => ViewModel.SceneId = value; }
    private string? _brush { get => ViewModel.Brush; set => ViewModel.Brush = value; }
    /// <summary>The brush's art (null: none). With <see cref="_brush"/> the editor owns the brush, not the history.</summary>
    private VisualRef? _brushVisual { get => ViewModel.BrushVisual; set => ViewModel.BrushVisual = value; }
    private string? _strokeId { get => ViewModel.StrokeId; set => ViewModel.StrokeId = value; }
    private int _strokeCount { get => ViewModel.StrokeCount; set => ViewModel.StrokeCount = value; }
    private (int X, int Y)? _lastPainted { get => ViewModel.LastPainted; set => ViewModel.LastPainted = value; }
    private bool _fitPending = true;
    private double _zoom = 1;
    private (int X, int Y) _cursorTile { get => ViewModel.CursorTile; set => ViewModel.CursorTile = value; }
    private bool _updatingScenes;
    private TopLevel? _topLevel;

    public MapEditorViewModel ViewModel { get; }

    public EditModeView(ProjectWorkspace workspace)
    {
        _workspace = workspace ?? throw new ArgumentNullException(nameof(workspace));
        ViewModel = new MapEditorViewModel(workspace);
        _editorMessage.Bind(TextBlock.TextProperty, new Binding(nameof(MapEditorViewModel.Message)) { Source = ViewModel });
        void DraftText(TextBox box, Action<string> update)
        {
            box.PropertyChanged += (_, e) => { if (e.Property == TextBox.TextProperty) update(box.Text ?? ""); };
        }
        DraftText(_sceneName, value => ViewModel.SceneName = value);
        DraftText(_sceneWidth, value => ViewModel.SceneWidth = value);
        DraftText(_sceneHeight, value => ViewModel.SceneHeight = value);
        DraftText(_doorX, value => ViewModel.DoorX = value);
        DraftText(_doorY, value => ViewModel.DoorY = value);
        _doorReturn.IsCheckedChanged += (_, _) => ViewModel.ReturnDoor = _doorReturn.IsChecked == true;
        _doorDestination.SelectionChanged += (_, _) => ViewModel.DoorDestinationId = (_doorDestination.SelectedItem as ComboBoxItem)?.Tag as string;
        _canvas = new MapCanvas { Name = "EditCanvas", Cursor = new Cursor(StandardCursorType.Hand), SharedPreview = _preview };
        Name = "EditModeView";
        _hover.BorderBrush = (IBrush?)Application.Current?.FindResource("FarmAccentBrush") ?? Brushes.Gold;
        _hover.Background = new SolidColorBrush(Color.Parse("#33FFFFFF"));

        // Canvas + hover highlight + editing cursor in a scroll viewer. Focusing the map must not
        // scroll it to its top-left corner; keyboard moves bring the cursor into view instead.
        var stage = new Grid { HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(12) };
        stage.Children.Add(_canvas);
        stage.Children.Add(_markerLayer);
        stage.Children.Add(_hover);
        stage.Children.Add(_cursor);
        _scroller = new ScrollViewer
        {
            Name = "EditScroller",
            Content = stage,
            HorizontalScrollBarVisibility = ScrollBarVisibility.Auto,
            VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
            BringIntoViewOnFocusChange = false,
        };
        var center = BuildMapCenter();

        // Side panel: map tools, scene and transition controls, history.
        _sidePanel = BuildSidePanel();

        // The tabs, in EditorTab order.
        _tabs = new TabControl { Name = "EditorTabs" };
        ViewModel.NavigationRequested += (tab, scene) =>
        {
            if (scene is not null && _workspace.Current?.Scenes.Any(candidate => candidate.Id == scene) == true) SelectScene(scene);
            _tabs.SelectedIndex = (int)tab;
        };
        _contentEditor = new ContentEditorView(workspace, PickOnMap, _preview);
        _settingsEditor = new SettingsEditorView(workspace, PickOnMap);
        _modsEditor = new ModsEditorView(workspace);
        _artEditor = new ArtEditorView(workspace, (type, visual) =>
        {
            UseBrush(type, visual);
            SelectedTab = EditorTab.Map;
        }, _preview);
        _workshop = new WorkshopView(workspace, () => _sceneId, PickOnMap, OpenWorkshopLink);
        _interfaceEditor = new InterfaceEditorView(workspace);
        _problems = new ProblemsView(workspace, OpenProblem);
        AddTab(EditorTab.Map, EditorStrings.Get("tab.map"), center);
        AddTab(EditorTab.Content, EditorStrings.Get("tab.content"), _contentEditor);
        AddTab(EditorTab.Problems, EditorStrings.Get("tab.problems"), _problems);
        AddTab(EditorTab.Settings, EditorStrings.Get("tab.settings"), _settingsEditor);
        AddTab(EditorTab.Mods, EditorStrings.Get("tab.mods"), _modsEditor);
        AddTab(EditorTab.Art, EditorStrings.Get("tab.art"), _artEditor);
        AddTab(EditorTab.Workshop, EditorStrings.Get("tab.workshop"), _workshop);
        AddTab(EditorTab.Interface, EditorStrings.Get("tab.interface"), _interfaceEditor);
        _tabs.SelectionChanged += OnTabChanged;
        _problemCountTimer.Tick += (_, _) => CountProblems();
        _tabs.AddHandler(TextBox.TextChangedEvent, (_, _) => QueueUnsavedMarkers(), handledEventsToo: true);
        _tabs.AddHandler(SelectingItemsControl.SelectionChangedEvent, (_, _) => QueueUnsavedMarkers(), handledEventsToo: true);
        _tabs.AddHandler(ToggleButton.IsCheckedChangedEvent, (_, _) => QueueUnsavedMarkers(), handledEventsToo: true);
        _tabs.AddHandler(Button.ClickEvent, (_, _) => QueueUnsavedMarkers(), handledEventsToo: true);
        _problems.ViewModel.PropertyChanged += (_, e) =>
        {
            if (e.PropertyName == nameof(ProblemsViewModel.AttentionCount)) ShowProblemCount();
        };
        SelectedTab = EditorTab.Map;
        var dock = new DockPanel();
        dock.Children.Add(_sidePanel);
        dock.Children.Add(_tabs);
        var root = new Grid();
        root.Children.Add(dock);
        root.Children.Add(BuildQuickOpen());
        Content = root;

        _workspace.ProjectChanged += OnProjectChanged;
        _workspace.Leaving += OnLeaving;
        try
        {
            Refresh();
            ScheduleProblemCount();
        }
        catch
        {
            // A project this editor can't show: the half-built editor must not stay subscribed.
            Retire();
            throw;
        }
    }

    /// <summary>The Map tab's page: the toolbar (scene, sky preview, markers, zoom, hover readout), the framed map and the cursor status line.</summary>
    private DockPanel BuildMapCenter()
    {
        var frame = new Border { Child = _scroller, Background = new SolidColorBrush(Color.Parse("#80E9DAB6")) }.WithClasses("game-frame");
        frame.Background = new SolidColorBrush(Color.Parse("#66E4D5B0"));

        _canvas.PointerMoved += OnCanvasPointerMoved;
        _canvas.PointerExited += (_, _) =>
        {
            // A rectangle started from the keyboard keeps its preview.
            _hover.IsVisible = _gestureStart is not null;
            _hoverInfo.Text = "Hover a tile to inspect it.";
        };
        _canvas.PointerPressed += OnCanvasPointerPressed;
        _canvas.PointerReleased += OnCanvasPointerReleased;
        _canvas.PointerCaptureLost += (_, _) => EndStroke();
        _canvas.KeyDown += OnCanvasKeyDown;
        // The status line under the map is a polite live region: screen readers announce each cursor move.
        _cursorStatus.Classes.Add("muted");
        _cursorStatus.Classes.Add("small");
        AutomationProperties.SetLiveSetting(_cursorStatus, AutomationLiveSetting.Polite);
        _scroller.SizeChanged += (_, _) =>
        {
            if (_fitPending)
            {
                FitToView();
            }
        };

        // Toolbar above the canvas: scene selector, zoom, hover readout.
        _sceneSelector.SelectionChanged += (_, _) =>
        {
            if (!_updatingScenes && _sceneSelector.SelectedItem is ComboBoxItem { Tag: string id })
            {
                _sceneId = id;
                ClearSelection();
                _fitPending = true;
                Refresh();
                FitToView();
            }
        };
        _hoverInfo.Classes.Add("muted");
        _hoverInfo.Text = "Hover a tile to inspect it.";
        AutomationProperties.SetName(_sceneSelector, "Scene");
        var zoomOut = Ui.Button("−", () => SetZoom(_zoom - 0.25), "tool");
        zoomOut.Name = "ZoomOutButton";
        AutomationProperties.SetName(zoomOut, "Zoom out");
        var zoomIn = Ui.Button("+", () => SetZoom(_zoom + 0.25), "tool");
        zoomIn.Name = "ZoomInButton";
        AutomationProperties.SetName(zoomIn, "Zoom in");
        var fit = Ui.Button("Fit", FitToView, "tool");
        fit.Name = "ZoomFitButton";
        AutomationProperties.SetName(fit, "Fit map to view");
        var toolbarLeft = Ui.HStack(8, Ui.Icon("IconMap", 18), Ui.Text("Scene", "hud-label"), _sceneSelector);
        _showMarkers.IsCheckedChanged += (_, _) => RefreshMarkers(force: true);
        ToolTip.SetTip(_showMarkers, "Show doors, arrivals, event tiles, the mine entrance and the player start on the map");
        var toolbarRight = Ui.HStack(6, BuildSkyToggle(), _showMarkers, zoomOut, _zoomText, zoomIn, fit);
        var toolbar = new Grid { ColumnDefinitions = new ColumnDefinitions("Auto,*,Auto"), RowDefinitions = new RowDefinitions("Auto,Auto"), Margin = new Thickness(0, 0, 0, 10) };
        toolbar.Children.Add(toolbarLeft);
        var hoverBox = new Border { Child = _hoverInfo, Margin = new Thickness(16, 0) };
        Grid.SetColumn(hoverBox, 1);
        toolbar.Children.Add(hoverBox);
        Grid.SetColumn(toolbarRight, 2);
        toolbar.Children.Add(toolbarRight);
        var skyRow = BuildSkyRow();
        Grid.SetRow(skyRow, 1);
        Grid.SetColumnSpan(skyRow, 3);
        toolbar.Children.Add(skyRow);
        var toolbarBorder = new Border { Name = "MapToolbar", Child = toolbar, Padding = new Thickness(12, 8), Margin = new Thickness(0, 0, 0, 12) }.WithClasses("hud");

        var center = new DockPanel();
        DockPanel.SetDock(toolbarBorder, Dock.Top);
        center.Children.Add(toolbarBorder);
        DockPanel.SetDock(_cursorStatus, Dock.Bottom);
        center.Children.Add(_cursorStatus);
        center.Children.Add(frame);
        return center;
    }

    /// <summary>
    /// The map tools panel left of the tabs (shown on the Map tab only): the keyboard tip, then
    /// folding groups (tile brush, map tools, place, scene, transitions, and the project's
    /// counts last), in a column the creator can resize. Undo and Redo are in the window's
    /// header and Edit menu, on every tab.
    /// </summary>
    private Grid BuildSidePanel()
    {
        var settings = _workspace.Settings.Load();
        var side = new StackPanel { Spacing = 14, Margin = new Thickness(0, 0, 10, 0) };

        // The first hint (how to paint and play, and the keyboard's way), until the creator dismisses it (remembered).
        if (settings.MapTipDismissed != true)
        {
            var notice = Ui.Wrapped(PortingNotice, "small");
            notice.Name = "EditorNotice";
            notice.Width = 228;
            Border? noticeBox = null;
            var dismiss = Ui.Button("×", () =>
            {
                noticeBox!.IsVisible = false;
                _workspace.Settings.TryUpdate(current => current with { MapTipDismissed = true });
            }, "tool", "small");
            dismiss.Name = "DismissEditorNotice";
            AutomationProperties.SetName(dismiss, "Dismiss the map tip");
            ToolTip.SetTip(dismiss, "Hide this tip");
            dismiss.VerticalAlignment = VerticalAlignment.Top;
            noticeBox = new Border { Name = "EditorNoticeBox", Child = Ui.HStack(8, Ui.Icon("IconInfo", 16), notice, dismiss) }.WithClasses("notice");
            side.Children.Add(noticeBox);
        }

        // Each group folds away, and stays as the creator left it.
        var collapsed = new HashSet<string>(settings.CollapsedMapSections ?? [], StringComparer.Ordinal);
        StackPanel Section(string key, string title)
        {
            var content = new StackPanel { Spacing = 10, Margin = new Thickness(0, 6, 0, 0) };
            var expander = new Expander
            {
                Name = $"MapSection_{key}",
                Header = Ui.Text(title.ToUpperInvariant(), "section"),
                Content = content,
                IsExpanded = !collapsed.Contains(key),
                HorizontalAlignment = HorizontalAlignment.Stretch,
            };
            AutomationProperties.SetName(expander, title);
            expander.PropertyChanged += (_, e) =>
            {
                if (e.Property != Expander.IsExpandedProperty) return;
                if (expander.IsExpanded) collapsed.Remove(key);
                else collapsed.Add(key);
                var keys = collapsed.Order(StringComparer.Ordinal).ToList();
                _workspace.Settings.TryUpdate(current => current with { CollapsedMapSections = keys });
            };
            side.Children.Add(expander);
            return content;
        }

        // The tools come first: they are what a creator reaches for all the time.
        Section("brush", "Tile brush").Children.Add(_palette);
        BuildEditorPanels(Section);
        side.Children.Add(_editorMessage);
        Section("project", "Project").Children.Add(_info);
        var sideBorder = new Border
        {
            Name = "ProjectInfoPanel",
            Child = new ScrollViewer { Content = side, HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled },
        }.WithClasses("side-panel");
        // The tool panel is as wide as the creator dragged it last (#56).
        var sideWidth = Math.Clamp(_workspace.Settings.Load().MapPanelWidth ?? DefaultPanelWidth, 220, 640);
        var sidePanel = new Grid { Name = "MapSidePanel", Margin = new Thickness(0, 0, 10, 0) };
        sidePanel.ColumnDefinitions.Add(new ColumnDefinition(sideWidth, GridUnitType.Pixel) { MinWidth = 220, MaxWidth = 640 });
        sidePanel.ColumnDefinitions.Add(new ColumnDefinition(GridLength.Auto));
        sidePanel.Children.Add(sideBorder);
        var sideSplitter = new GridSplitter { Name = "MapPanelSplitter", Width = 6, ResizeDirection = GridResizeDirection.Columns, Background = Brushes.Transparent };
        AutomationProperties.SetName(sideSplitter, "Resize the map tools panel");
        sideSplitter.DragCompleted += (_, _) =>
        {
            var width = sidePanel.ColumnDefinitions[0].ActualWidth;
            if (width > 0) _workspace.Settings.TryUpdate(settings => settings with { MapPanelWidth = Math.Round(width) });
        };
        Grid.SetColumn(sideSplitter, 1);
        sidePanel.Children.Add(sideSplitter);
        DockPanel.SetDock(sidePanel, Dock.Left);
        return sidePanel;
    }

    // ---- Tabs ----

    /// <summary>The Edit Mode tab on show.</summary>
    public EditorTab SelectedTab
    {
        get => (EditorTab)_tabs.SelectedIndex;
        set => ViewModel.Navigate(value);
    }

    private void AddTab(EditorTab tab, string header, Control content)
    {
        Debug.Assert(_tabs.ItemCount == (int)tab, $"The {tab} tab must be added in EditorTab order.");
        var item = new TabItem { Header = header, Content = content };
        // What the tab is for, before it is opened.
        ToolTip.SetTip(item, EditorStrings.Get(TipKey(tab)));
        _tabs.Items.Add(item);
    }

    /// <summary>The string key of a tab's tooltip ("tab.map.tip").</summary>
    private static string TipKey(EditorTab tab) => "tab." + tab.ToString().ToLowerInvariant() + ".tip";

    /// <summary>The map tools show on the Map tab only; the other tabs catch up with the project when opened.</summary>
    private void OnTabChanged(object? sender, SelectionChangedEventArgs args)
    {
        if (!ReferenceEquals(args.Source, _tabs)) return;
        var tab = SelectedTab;
        ViewModel.SelectedTab = tab;
        _sidePanel.IsVisible = tab == EditorTab.Map;
        switch (tab)
        {
            case EditorTab.Content: _contentEditor.Refresh(); break;
            case EditorTab.Problems: _problems.Refresh(); break;
            case EditorTab.Settings: _settingsEditor.Refresh(); break;
            case EditorTab.Mods: _modsEditor.Refresh(); break;
            case EditorTab.Art: _artEditor.Refresh(); break;
            case EditorTab.Workshop: _workshop.Refresh(); break;
            case EditorTab.Interface: _interfaceEditor.Refresh(); break;
        }
    }

    /// <summary>A Workshop "Build your game" shortcut (a web editor tab key).</summary>
    private void OpenWorkshopLink(string tabKey)
    {
        if (EditorNavigation.WorkshopTarget(tabKey) is not { } target) return;
        SelectedTab = target.Tab;
        if (target.Category is { } category) _contentEditor.ViewModel.SelectCategory(category);
    }

    /// <summary>A Problems row: opens what the problem is about.</summary>
    private void OpenProblem(Problem problem)
    {
        if (problem.TargetKind == "scene" && problem.TargetId is { } sceneId)
        {
            SelectedTab = EditorTab.Map;
            SelectScene(sceneId);
            return;
        }

        if (problem.TargetKind == "settings")
        {
            SelectedTab = EditorTab.Settings;
            return;
        }
        if (problem.TargetKind == "interface")
        {
            SelectedTab = EditorTab.Interface;
            return;
        }
        if (problem.TargetKind == "pack" && problem.TargetId is { } packId)
        {
            SelectedTab = EditorTab.Mods;
            _modsEditor.ViewModel.SelectPack(packId);
            return;
        }
        if (problem.TargetKind == "asset" && problem.TargetId is { } assetId)
        {
            SelectedTab = EditorTab.Art;
            _artEditor.SelectAsset(assetId);
            return;
        }

        if (EditorNavigation.ContentCategory(problem.TargetKind) is { } category && problem.TargetId is { } id)
        {
            SelectedTab = EditorTab.Content;
            _contentEditor.ViewModel.SelectEntry(category, id);
        }
    }
    /// <summary>The scene shown (defaults to the player's scene).</summary>
    public string? SceneId => _sceneId;

    public MapCanvas Canvas => _canvas;

    /// <summary>Selected brush tile type (null = inspect only).</summary>
    public string? Brush
    {
        get => _brush;
        set => SetBrush(value, null);
    }

    private void UseBrush(string type, VisualRef visual) => SetBrush(type, visual);

    private void SetBrush(string? value, VisualRef? visual)
    {
        ViewModel.SelectBrush(value, visual);
        _fillScene.IsEnabled = value is not null;
        if (value is not null)
        {
            // The terrain's own layer (a game can paint its own terrains on any layer).
            _selectedLayer = _workspace.Current is { } project ? Edits.LayerIn(project, value) : Edits.LayerFor(value);
            SyncLayerSelector();
            Tool = MapTool.Brush;
        }
        else
        {
            Tool = MapTool.Inspect;
        }
        foreach (var swatch in _palette.Children.OfType<ToggleButton>())
        {
            swatch.IsChecked = Equals(swatch.Tag, value);
        }
    }

    /// <summary>Map zoom (1 = the web editor's 28px tiles).</summary>
    public double Zoom => _zoom;

    /// <summary>Last hover readout (tile coords + type).</summary>
    public string HoverText => _hoverInfo.Text ?? "";

    /// <summary>The keyboard editing cursor: arrow keys move it, Enter or Space applies the tool there.</summary>
    public (int X, int Y) CursorTile => _cursorTile;

    /// <summary>Moves the editing cursor by whole tiles (clamped to the scene) and scrolls it into view.</summary>
    public void MoveCursor(int dx, int dy)
    {
        SetCursor((_cursorTile.X + dx, _cursorTile.Y + dy));
        if (_canvas.Geometry is not null)
        {
            _canvas.BringIntoView(_canvas.TileRect(_cursorTile.X, _cursorTile.Y).Inflate(4));
        }
    }

    /// <summary>Selects a scene by id.</summary>
    public void SelectScene(string sceneId)
    {
        _sceneId = sceneId;
        ClearSelection();
        Refresh();
        FitToView();
    }

    /// <summary>Hover readout for a tile (tests and pointer moves share it).</summary>
    public string DescribeTile(int x, int y)
    {
        var scene = CurrentScene();
        if (scene is null || y < 0 || y >= scene.Tiles.Length || x < 0 || x >= scene.Tiles[y].Length)
        {
            return "";
        }

        var tile = scene.Tiles[y][x];
        var parts = new List<string> { $"({x}, {y})", Ui.Capitalize(string.IsNullOrEmpty(tile.Type) ? tile.Background : tile.Type) };
        var layers = new List<string>();
        if (!string.IsNullOrEmpty(tile.Background))
        {
            layers.Add($"bg {tile.Background}");
        }

        if (tile.Overlay.OrNull() is { } overlay)
        {
            layers.Add($"overlay {overlay}");
        }

        if (tile.Object.OrNull() is { } tileObject)
        {
            layers.Add($"object {tileObject}");
        }

        if (layers.Count > 0)
        {
            parts.Add(string.Join(", ", layers));
        }

        if (tile.Crop is not null)
        {
            parts.Add($"crop {tile.Crop.Value.Type} (stage {Ui.Num(tile.Crop.Value.Stage)})");
        }

        if (tile.Node is not null)
        {
            parts.Add($"node {tile.Node.Value.TypeId}");
        }

        if (tile.Machine is not null)
        {
            parts.Add($"machine {tile.Machine.Value.TypeId}");
        }

        if (tile.Item is not null)
        {
            parts.Add($"item {tile.Item.Value.Name}");
        }

        if (tile.Collision)
        {
            parts.Add("blocked");
        }

        if (scene.Transitions.FirstOrDefault(t => t.FromX == x && t.FromY == y) is { } transition)
        {
            parts.Add($"→ {transition.ToSceneId}");
        }

        var npc = _workspace.Current?.Npcs.FirstOrDefault(n => n.SceneId == scene.Id && Math.Floor(n.X) == x && Math.Floor(n.Y) == y);
        if (npc is not null)
        {
            parts.Add($"NPC {npc.Name}");
        }

        foreach (var animal in _workspace.Current?.Animals.Where(a => a.SceneId == scene.Id && Math.Floor(a.X) == x && Math.Floor(a.Y) == y) ?? [])
        {
            parts.Add($"animal {animal.Name}");
        }

        // Event triggers, arrivals, the mine entrance and the player start (doors are above).
        if (_workspace.Current is { } project)
        {
            foreach (var marker in MapMarkers.ForScene(project, scene.Id).Where(m => m.Kind != "door" && x >= m.X && x <= m.X2 && y >= m.Y && y <= m.Y2))
            {
                parts.Add(marker.Label);
            }
        }

        return string.Join(" · ", parts);
    }

    /// <summary>
    /// Paints one tile with the current brush and selected layer through the F# edit
    /// (clears crop and node, updates the selected tile type).
    /// Inside a drag stroke the paints merge into one undo entry.
    /// </summary>
    public void PaintTile(int x, int y) => ViewModel.PaintTile(x, y);

    private void OnLanguageChanged(object? sender, EventArgs e)
    {
        foreach (var tab in Enum.GetValues<EditorTab>())
        {
            if (_tabs.Items[(int)tab] is TabItem item)
            {
                item.Header = EditorStrings.Get("tab." + tab.ToString().ToLowerInvariant());
                ToolTip.SetTip(item, EditorStrings.Get(TipKey(tab)));
            }
        }

        ShowProblemCount();
        ShowUnsavedMarkers();
    }

    /// <summary>The mark a tab's header gets while its form holds fields that are not saved yet (#282).</summary>
    public const string UnsavedMark = " •";

    private bool _unsavedCheckQueued;

    /// <summary>After any input in a tab, checks once whether its form now holds unsaved fields.</summary>
    private void QueueUnsavedMarkers()
    {
        if (_unsavedCheckQueued) return;
        _unsavedCheckQueued = true;
        Avalonia.Threading.Dispatcher.UIThread.Post(() =>
        {
            _unsavedCheckQueued = false;
            ShowUnsavedMarkers();
        });
    }

    /// <summary>"Content •" and "Settings •" while their forms have fields that are not saved.</summary>
    private void ShowUnsavedMarkers()
    {
        void Mark(EditorTab tab, bool unsaved)
        {
            if (_tabs.Items[(int)tab] is not TabItem item) return;
            var name = EditorStrings.Get("tab." + tab.ToString().ToLowerInvariant());
            item.Header = unsaved ? name + UnsavedMark : name;
            AutomationProperties.SetName(item, unsaved ? $"{name} (unsaved changes)" : name);
        }

        Mark(EditorTab.Content, _contentEditor.ViewModel.HasUnsavedChanges);
        Mark(EditorTab.Settings, _settingsEditor.HasUnsavedChanges);
    }

    /// <summary>How long the checks wait after an edit before counting Problems for the tab (#291).</summary>
    public static readonly TimeSpan ProblemCountDelay = TimeSpan.FromSeconds(1.5);

    private readonly Avalonia.Threading.DispatcherTimer _problemCountTimer = new() { Interval = ProblemCountDelay };

    /// <summary>Counts errors and warnings once edits pause, so the tab shows them before it is opened.</summary>
    private void ScheduleProblemCount()
    {
        _problemCountTimer.Stop();
        _problemCountTimer.Start();
    }

    /// <summary>Runs the checks now if the project changed, and shows the count on the tab.</summary>
    public void CountProblems()
    {
        _problemCountTimer.Stop();
        _problems.Refresh();
        ShowProblemCount();
    }

    /// <summary>"Problems (2)": errors and warnings; tips are not counted.</summary>
    private void ShowProblemCount()
    {
        if (_tabs.Items[(int)EditorTab.Problems] is not TabItem item) return;
        var name = EditorStrings.Get("tab.problems");
        var count = _problems.ViewModel.AttentionCount;
        item.Header = count > 0 ? $"{name} ({count.ToString(System.Globalization.CultureInfo.CurrentCulture)})" : name;
        AutomationProperties.SetName(item, count > 0 ? $"{name}: {count} to look at" : name);
    }

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        EditorStrings.LanguageChanged += OnLanguageChanged;
        OnLanguageChanged(this, EventArgs.Empty);
        _topLevel = TopLevel.GetTopLevel(this);
        _topLevel?.AddHandler(KeyDownEvent, OnKeyDown, RoutingStrategies.Tunnel);
    }

    /// <summary>
    /// Stops following the project for good (the error screen's Try Again replaced this editor
    /// with a fresh one) and frees the map renderer.
    /// </summary>
    public void Retire()
    {
        _problemCountTimer.Stop();
        _workspace.ProjectChanged -= OnProjectChanged;
        _workspace.Leaving -= OnLeaving;
        foreach (var view in this.GetLogicalDescendants().OfType<IRetirable>().ToList())
        {
            view.Retire();
        }

        _canvas.Dispose();
        _preview.Dispose();
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnDetachedFromVisualTree(e);
        EditorStrings.LanguageChanged -= OnLanguageChanged;
        _topLevel?.RemoveHandler(KeyDownEvent, OnKeyDown);
        _topLevel = null;
        EndStroke();
    }

    private void OnKeyDown(object? sender, KeyEventArgs e)
    {
        if (!IsEffectivelyVisible || !e.KeyModifiers.HasFlag(EditorShortcuts.CommandModifier))
        {
            return;
        }

        var shift = e.KeyModifiers.HasFlag(KeyModifiers.Shift);
        // Ctrl+K / Ctrl+P: find content, scenes and art from anywhere in Edit Mode (#56).
        if ((e.Key == Key.K || e.Key == Key.P) && !shift)
        {
            OpenQuickOpen();
            e.Handled = true;
            return;
        }

        if (e.Source is TextBox)
        {
            return;
        }

        if (e.Key == Key.Z && !shift)
        {
            ViewModel.Undo();
            e.Handled = true;
        }
        else if (e.Key == Key.Y || (e.Key == Key.Z && shift))
        {
            ViewModel.Redo();
            e.Handled = true;
        }
    }

    private void OnProjectChanged(object? sender, ProjectChangedEventArgs e)
    {
        ScheduleProblemCount();
        QueueUnsavedMarkers();
        // Undo and redo bring back the brush an entry was recorded with; the brush on show
        // stays the one painting (#45), so its art keeps riding along with its type.
        if (e.Kind == ProjectChangeKind.Edited && _brush is not null && _workspace.Current is { } current
            && (current.SelectedTileType != _brush || !Equals(current.SelectedTileVisual.OrNull(), _brushVisual)))
        {
            ViewModel.ApplyWithoutHistory(Edits.SelectBrush(_brush, _brushVisual));
            return;
        }

        if (e.Kind == ProjectChangeKind.Opened)
        {
            _sceneId = null;
            _sceneControlsSceneId = null;
            _copiedTiles = null;
            ClearSelection();
            _fitPending = true;
        }

        Refresh();
        if (e.Kind == ProjectChangeKind.Opened)
        {
            FitToView();
        }
    }

    private Scene? CurrentScene() => ViewModel.Scene;

    private void Refresh()
    {
        var project = _workspace.Current;
        if (project is null)
        {
            _canvas.Geometry = null;
            UpdateCursor(null);
            RefreshMarkers();
            return;
        }

        if (!ReferenceEquals(project, _projectForCanvas))
        {
            _projectForCanvas = project;
            _canvas.SetProject(project);
        }

        var scene = CurrentScene();
        _sceneId = scene?.Id;
        RefreshSceneSelector(project);
        RefreshSky(project, scene);
        RefreshInfo(project);
        RefreshPalette(project);
        RefreshEditorPanels(project, scene);
        if (scene is null)
        {
            _canvas.Geometry = null;
            UpdateCursor(null);
            RefreshMarkers();
            return;
        }

        // Zoom re-lays the map at a whole-pixel tile size (instead of scaling the canvas) so
        // the 1px grid seams stay exactly one pixel at every zoom level. The Rust renderer draws it.
        _canvas.Geometry = new MapGeometry(scene.Id, (int)scene.Width, (int)scene.Height, Math.Max(8, Math.Round(TileSize * _zoom)), Math.Round(12 * _zoom));
        _zoomText.Text = $"{Math.Round(_zoom * 100)}%";
        RefreshMarkers();
        AutomationProperties.SetName(_canvas, $"Scene editor canvas: {scene.Name}, {Ui.Num(scene.Width)} by {Ui.Num(scene.Height)} tiles. Arrow keys move the editing cursor. Enter or Space applies the current tool.");
        UpdateCursor(scene);
    }

    /// <summary>
    /// Clamps the editing cursor to the scene (after a scene switch or resize) and moves its frame,
    /// the status line and a rectangle preview that is waiting for its second corner.
    /// </summary>
    private void UpdateCursor(Scene? scene)
    {
        if (scene is null || _canvas.Geometry is null)
        {
            _cursor.IsVisible = false;
            _cursorStatus.Text = "";
            return;
        }

        _cursorTile = (Math.Clamp(_cursorTile.X, 0, Math.Max(0, (int)scene.Width - 1)), Math.Clamp(_cursorTile.Y, 0, Math.Max(0, (int)scene.Height - 1)));
        var rect = _canvas.TileRect(_cursorTile.X, _cursorTile.Y);
        _cursor.Margin = new Thickness(rect.X, rect.Y, 0, 0);
        _cursor.Width = rect.Width;
        _cursor.Height = rect.Height;
        _cursor.IsVisible = true;
        // One convention everywhere a tile is named (status, hover, forms, Workshop): (x, y) from (0, 0) at the top left.
        _cursorStatus.Text = $"Editing tile {DescribeTile(_cursorTile.X, _cursorTile.Y)}";
        if (_gestureStart is { } start)
        {
            UpdateGesturePreview(start, _lastPainted ?? start);
        }
    }

    private void SetCursor((int X, int Y) tile)
    {
        _cursorTile = tile;
        if (_gestureStart is not null)
        {
            // A rectangle started from the keyboard stretches to the cursor.
            _lastPainted = tile;
        }

        UpdateCursor(CurrentScene());
    }

    private void RefreshSceneSelector(GameProject project)
    {
        _updatingScenes = true;
        try
        {
            var scenes = project.Scenes.Where(s => !s.Extra.ContainsKey("generated")).ToList();
            var existing = _sceneSelector.Items.OfType<ComboBoxItem>().Select(i => (string?)i.Tag).ToList();
            var ids = scenes.Select(s => (string?)s.Id).ToList();
            if (!existing.SequenceEqual(ids) || _sceneSelector.Items.OfType<ComboBoxItem>().Select(i => i.Content as string).Where((name, i) => name != $"{scenes[i].Name}  ({Ui.Num(scenes[i].Width)}×{Ui.Num(scenes[i].Height)})").Any())
            {
                _sceneSelector.Items.Clear();
                foreach (var scene in scenes)
                {
                    _sceneSelector.Items.Add(new ComboBoxItem { Content = $"{scene.Name}  ({Ui.Num(scene.Width)}×{Ui.Num(scene.Height)})", Tag = scene.Id });
                }
            }

            _sceneSelector.SelectedItem = _sceneSelector.Items.OfType<ComboBoxItem>().FirstOrDefault(i => Equals(i.Tag, _sceneId));
        }
        finally
        {
            _updatingScenes = false;
        }
    }

    private void RefreshInfo(GameProject project)
    {
        var scene = CurrentScene();
        var key = string.Join(
            '\u001f',
            project.Name,
            project.Version,
            project.SchemaVersion,
            project.Scenes.Count(s => !s.Extra.ContainsKey("generated")),
            project.Npcs.Length,
            project.Items.Length,
            project.Quests.Length,
            project.Shops.Length,
            project.Recipes.Length,
            project.Dialogues.Length,
            project.CustomAssets.Length,
            scene is null ? "" : $"{scene.Id}\u001f{scene.Name}\u001f{scene.Width}\u001f{scene.Height}\u001f{scene.Transitions.Length}",
            scene is null ? "" : string.Join(",", project.Npcs.Where(n => n.SceneId == scene.Id).Select(n => n.Name)));
        if (key == _infoKey)
        {
            return;
        }

        _infoKey = key;
        _info.Children.Clear();
        var name = Ui.Wrapped(string.IsNullOrWhiteSpace(project.Name) ? "Untitled Game" : project.Name, "h2");
        name.Name = "ProjectInfoName";
        var version = Ui.Text($"Version {project.Version}", "muted", "small");
        version.Name = "ProjectInfoVersion";
        ToolTip.SetTip(version, $"Project file format {Ui.Num(project.SchemaVersion)}");
        _info.Children.Add(Ui.VStack(2, name, version));

        // Three columns keep the eight counts to three rows, so the map tools below stay in view.
        var stats = new UniformGrid { Name = "ProjectStats", Columns = 3 };
        void Stat(string label, int count)
        {
            var value = Ui.Text(count.ToString(System.Globalization.CultureInfo.InvariantCulture), "stat-value");
            value.Name = $"Stat_{label}";
            var box = new Border { Child = Ui.VStack(0, value, Ui.Text(label, "muted", "small")), Margin = new Thickness(0, 0, 6, 6) }.WithClasses("stat");
            stats.Children.Add(box);
        }

        Stat("Scenes", project.Scenes.Count(s => !s.Extra.ContainsKey("generated")));
        Stat("NPCs", project.Npcs.Length);
        Stat("Items", project.Items.Length);
        Stat("Quests", project.Quests.Length);
        Stat("Shops", project.Shops.Length);
        Stat("Recipes", project.Recipes.Length);
        Stat("Dialogue", project.Dialogues.Length);
        Stat("Assets", project.CustomAssets.Length);
        _info.Children.Add(stats);

        if (scene is not null)
        {
            var npcs = project.Npcs.Where(n => n.SceneId == scene.Id).Select(n => n.Name).ToList();
            var details = $"{scene.Name}: {Ui.Num(scene.Width)}×{Ui.Num(scene.Height)} tiles · {scene.Transitions.Length} exits";
            if (npcs.Count > 0)
            {
                details += $" · {string.Join(", ", npcs)}";
            }

            _info.Children.Add(Ui.Wrapped(details, "muted", "small"));
        }
    }

    /// <summary>
    /// The tile brushes: the game's terrains (built-in and its own, F#
    /// <see cref="ContentReadouts.Terrains"/>), each with its colour and art as the game draws
    /// them. Rebuilt only when the terrains change.
    /// </summary>
    private void RefreshPalette(GameProject project)
    {
        var terrains = ContentReadouts.Terrains(project);
        string ArtKey(VisualRef? visual) =>
            visual is null ? "" : $"{visual}\u001e{project.CustomAssets.FirstOrDefault(asset => asset.Id == visual.AssetId)?.DataUrl.GetHashCode()}";
        var key = string.Join('\u001f', terrains.Select(terrain => $"{terrain.Id}\u001e{terrain.Name}\u001e{terrain.Color}\u001e{terrain.Layer}\u001e{ArtKey(terrain.Visual.OrNull())}"));
        if (key == _paletteKey) return;
        _paletteKey = key;
        foreach (var image in _palette.GetLogicalDescendants().OfType<Image>()) VisualPreview.Release(image);
        _palette.Children.Clear();
        using var art = terrains.Any(terrain => terrain.Visual.OrNull() is not null) ? new VisualPreview(_preview) : null;
        void Swatch(TerrainDefinition? terrain)
        {
            var label = terrain is null ? EditorStrings.Get("palette.inspect") : string.IsNullOrWhiteSpace(terrain.Name) ? terrain.Id : terrain.Name;
            var chip = new Border
            {
                Width = 18,
                Height = 18,
                CornerRadius = new CornerRadius(4),
                BorderThickness = new Thickness(1),
                BorderBrush = (IBrush?)Application.Current?.FindResource("FarmBorderBrush") ?? Brushes.Gray,
                ClipToBounds = true,
                // The terrain's own colour: the game's look, not the editor's.
                Background = terrain is not null && Color.TryParse(terrain.Color, out var color) ? new SolidColorBrush(color) : Brushes.Transparent,
            };
            if (terrain is null)
            {
                chip.Child = Ui.Icon("IconInfo", 14);
                chip.BorderThickness = default;
            }
            else if (terrain.Visual.OrNull() is { } visual && art?.Render(project, visual, 0, 16) is { } image)
            {
                image.Stretch = Stretch.Uniform;
                chip.Child = image;
            }

            var toggle = new ToggleButton { Tag = terrain?.Id, Content = Ui.HStack(6, chip, Ui.Text(label, "small")), Margin = new Thickness(0, 0, 6, 6), Name = $"Brush_{terrain?.Id ?? "inspect"}" };
            toggle.Classes.Add("swatch");
            AutomationProperties.SetName(toggle, terrain is null ? EditorStrings.Get("palette.inspectName") : EditorStrings.Format("palette.brushName", label));
            if (terrain is not null) ToolTip.SetTip(toggle, ContentReadouts.TerrainListNote(terrain, !project.Terrains.OrEmpty().Any(own => own.Id == terrain.Id)));
            toggle.IsChecked = Equals(terrain?.Id, _brush);
            var id = terrain?.Id;
            toggle.Click += (_, _) => Brush = id;
            _palette.Children.Add(toggle);
        }

        // Inspect is one of the map tools, not a brush.
        foreach (var terrain in terrains) Swatch(terrain);
    }

    private void OnCanvasPointerMoved(object? sender, PointerEventArgs e)
    {
        var point = e.GetPosition(_canvas);
        if (_canvas.TileAt(point) is not { } tile)
        {
            _hover.IsVisible = _gestureStart is not null;
            return;
        }

        // While a rectangle is open the highlight is its preview, not the hovered tile.
        if (_gestureStart is null)
        {
            var rect = _canvas.TileRect(tile.X, tile.Y);
            _hover.Margin = new Thickness(rect.X, rect.Y, 0, 0);
            _hover.Width = rect.Width;
            _hover.Height = rect.Height;
            _hover.IsVisible = true;
        }

        _hoverInfo.Text = DescribeTile(tile.X, tile.Y);

        if (_gestureStart is { } start && e.GetCurrentPoint(_canvas).Properties.IsLeftButtonPressed)
        {
            UpdateGesturePreview(start, tile);
        }
        else if (_strokeId is not null && e.GetCurrentPoint(_canvas).Properties.IsLeftButtonPressed && _lastPainted != tile)
        {
            _lastPainted = tile;
            ApplyStrokeTile(tile.X, tile.Y);
        }
    }

    private void OnCanvasPointerPressed(object? sender, PointerPressedEventArgs e)
    {
        if (!e.GetCurrentPoint(_canvas).Properties.IsLeftButtonPressed || _canvas.TileAt(e.GetPosition(_canvas)) is not { } tile)
        {
            return;
        }

        SetCursor(tile);
        if (BeginToolAt(tile))
        {
            e.Pointer.Capture(_canvas);
            e.Handled = true;
        }
    }

    private void OnCanvasPointerReleased(object? sender, PointerReleasedEventArgs e)
    {
        var tile = _canvas.TileAt(e.GetPosition(_canvas)) ?? _lastPainted;
        if (tile is { } end)
        {
            CompleteGesture(end);
        }
        EndStroke();
    }

    /// <summary>
    /// Keyboard map editing (web GameView): arrow keys move the editing cursor, Enter or Space
    /// applies the current tool there like a click, and Escape drops a rectangle's first corner.
    /// Only the focused map sees these keys, so text boxes keep theirs.
    /// </summary>
    private void OnCanvasKeyDown(object? sender, KeyEventArgs e)
    {
        if (CurrentScene() is null || (e.KeyModifiers & (KeyModifiers.Control | KeyModifiers.Alt | KeyModifiers.Meta)) != 0)
        {
            return;
        }

        switch (e.Key)
        {
            case Key.Left:
                MoveCursor(-1, 0);
                break;
            case Key.Right:
                MoveCursor(1, 0);
                break;
            case Key.Up:
                MoveCursor(0, -1);
                break;
            case Key.Down:
                MoveCursor(0, 1);
                break;
            case Key.Enter:
            case Key.Space:
                ApplyToolAtCursor();
                break;
            case Key.Escape when _pick is not null:
                CancelPick();
                break;
            case Key.Escape when _gestureStart is not null:
                CancelCorner();
                break;
            case var key when (e.KeyModifiers & KeyModifiers.Shift) == 0 && ToolKeys.TryGetValue(key, out var tool):
                Tool = tool;
                ViewModel.Message = $"{ToolLabel(tool)} tool.";
                break;
            default:
                return;
        }

        e.Handled = true;
    }

    /// <summary>Single-key map tools while the map has focus (listed in Help → Keyboard Shortcuts).</summary>
    private static readonly IReadOnlyDictionary<Key, MapTool> ToolKeys = new Dictionary<Key, MapTool>
    {
        [Key.V] = MapTool.Inspect,
        [Key.B] = MapTool.Brush,
        [Key.R] = MapTool.Rectangle,
        [Key.G] = MapTool.Fill,
        [Key.I] = MapTool.Pick,
        [Key.M] = MapTool.Select,
        [Key.E] = MapTool.Erase,
        [Key.X] = MapTool.Block,
        [Key.U] = MapTool.Unblock,
        [Key.D] = MapTool.Door,
        [Key.P] = MapTool.PlayerStart,
    };

    /// <summary>
    /// The current tool at the cursor, exactly as a click there (one undo step). Rectangle and
    /// Select take two presses: the first marks a corner, the second the opposite corner.
    /// </summary>
    private void ApplyToolAtCursor()
    {
        var tile = _cursorTile;
        if (_gestureStart is not null)
        {
            CompleteGesture(tile);
            EndStroke();
            return;
        }

        if (!BeginToolAt(tile))
        {
            return;
        }

        if (_gestureStart is not null)
        {
            UpdateGesturePreview(tile, tile);
            ViewModel.Message = $"Corner marked at ({tile.X}, {tile.Y}). Move to the opposite corner and press Enter; Escape cancels.";
            return;
        }

        EndStroke();
    }

    private void CancelCorner()
    {
        _gestureStart = null;
        _lastPainted = null;
        _hover.IsVisible = false;
        ViewModel.Message = Tool == MapTool.Select ? "Selection cancelled." : "Rectangle cancelled.";
    }

    private void EndStroke()
    {
        _gestureStart = null;
        if (_strokeId is not null)
        {
            _strokeId = null;
            _workspace.EndStroke();
        }

        _lastPainted = null;
    }

    private void FitToView()
    {
        var geometry = _canvas.Geometry;
        var viewport = _scroller.Bounds.Size;
        if (geometry is null || viewport.Width <= 0 || viewport.Height <= 0)
        {
            _fitPending = true;
            return;
        }

        _fitPending = false;
        // World size at 100%: 12px padding each side, 28px tiles with 1px seams.
        var width = 24 + (geometry.Width * (TileSize + 1)) - 1;
        var height = 24 + (geometry.Height * (TileSize + 1)) - 1;
        var zoom = Math.Min((viewport.Width - 28) / width, (viewport.Height - 28) / height);
        SetZoom(Math.Floor(zoom * 20) / 20);
    }

    private void SetZoom(double zoom)
    {
        _zoom = Math.Clamp(zoom, 0.5, 4);
        _hover.IsVisible = false;
        Refresh();
    }
}
