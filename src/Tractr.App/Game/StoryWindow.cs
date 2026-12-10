using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Controls.Primitives;
using Avalonia.Controls.Shapes;
using Avalonia.Input;
using Avalonia.Interactivity;
using Avalonia.Layout;
using Avalonia.Media;
using FarmEngine.Authoring;
using FarmEngine.Interop;
using Tractr.App.Projects;
using Tractr.App.ViewModels.EditMode;

namespace Tractr.App.Game;

/// <summary>
/// The Story window (docs/AUTHORING-AT-SCALE.md): the story graph and the scene timeline, linked.
///
/// The graph draws every dialogue and cutscene with what leads to it and what it leads to;
/// places nothing leads to are marked. Selecting a place lists its callers and, for a dialogue,
/// the conditions and effects behind each answer. Selecting a cutscene opens it on the scene
/// tab: its steps on tracks over time (lines, each actor's blocking, camera, screen, audio,
/// logic), a form for the selected step, and the stage as the game's own player draws it at
/// that step, from a named test state and in a language. Rehearse plays every branch, skipped
/// and again. Script and form editing stay where they were; every edit here is one undo step.
/// </summary>
public sealed class StoryWindow : AuthoringToolWindow
{
    private const double NodeWidth = 190;
    private const double NodeHeight = 58;
    private const double ColumnWidth = 240;
    private const double RowHeight = 70;
    private const double SecondWidth = 44;
    private const double TrackHeight = 30;
    private const double TrackLabelWidth = 96;
    private const int StageWidth = 480;
    private const int StageHeight = 300;

    private readonly ProjectWorkspace _workspace;
    private readonly TabControl _tabs = new() { Name = "StoryTabs" };
    private readonly ComboBox _focus = new() { Name = "StoryFocus", MinWidth = 200 };
    private readonly Canvas _graph = new() { Name = "StoryGraph" };
    private readonly StackPanel _detail = new() { Name = "StoryDetail", Spacing = 6, Width = 300 };
    private readonly ComboBox _cutscene = new() { Name = "StoryCutscene", MinWidth = 200 };
    private readonly Canvas _timeline = new() { Name = "SceneTimeline" };
    private readonly StackPanel _fields = new() { Name = "StepFields", Spacing = 6 };
    private readonly ComboBox _kind = new() { Name = "StepKind", MinWidth = 110 };
    private readonly ComboBox _state = new() { Name = "StoryTestState", MinWidth = 160 };
    private readonly ComboBox _locale = new() { Name = "StoryLanguage", MinWidth = 120 };
    private readonly PlayerSurface _stage = new() { Name = "StagePreview", Width = StageWidth, Height = StageHeight, HorizontalAlignment = HorizontalAlignment.Left };
    private readonly TextBlock _stageMessage = Ui.Wrapped("", "muted", "small");
    private readonly StackPanel _rehearsal = new() { Name = "RehearsalPlays", Spacing = 4 };
    private readonly StackPanel _translation = new() { Name = "SceneLines", Spacing = 4 };
    private readonly TextBlock _message = Ui.Wrapped("", "muted", "small");
    private bool _showing;

    public StoryWindow(ProjectWorkspace workspace, string? cutsceneId = null, string? npcId = null)
        : base("StoryWindow", "Story")
    {
        _workspace = workspace;
        Width = 1180;
        Height = 760;
        ViewModel = new StoryViewModel(workspace);
        _message.Name = "StoryMessage";
        _stageMessage.Name = "StageMessage";
        Ui.Label(
            (_focus, "Show"),
            (_cutscene, "Cutscene"),
            (_kind, "Step kind"),
            (_state, "Test state"),
            (_locale, "Language"),
            (_stage, "Stage preview"));

        _tabs.Items.Add(new TabItem { Name = "StoryGraphTab", Header = "Graph", Content = GraphTab() });
        _tabs.Items.Add(new TabItem { Name = "StorySceneTab", Header = "Scene", Content = SceneTab() });
        var layout = new DockPanel { Margin = new Thickness(16) };
        DockPanel.SetDock(_message, Dock.Bottom);
        _message.Margin = new Thickness(0, 8, 0, 0);
        layout.Children.Add(_message);
        layout.Children.Add(_tabs);
        Content = layout;

        ViewModel.Changed += (_, _) => Show();
        ViewModel.PropertyChanged += (_, e) =>
        {
            if (e.PropertyName == nameof(StoryViewModel.Message)) _message.Text = ViewModel.Message;
        };
        Closed += (_, _) => ViewModel.Retire();

        if (npcId is not null && ViewModel.Speakers.Any(speaker => speaker.Id == npcId)) ViewModel.Focus = npcId;
        if (cutsceneId is not null)
        {
            ViewModel.SelectNode(StoryTools.CutsceneNode(cutsceneId));
            _tabs.SelectedIndex = 1;
        }

        Show();
    }

    public StoryViewModel ViewModel { get; }

    private static string TagOf(ComboBox box) => (box.SelectedItem as ComboBoxItem)?.Tag as string ?? "";

    private static IBrush? Brush(string key) => Application.Current?.FindResource(key) as IBrush;

    private Control GraphTab()
    {
        _focus.SelectionChanged += (_, _) =>
        {
            if (!_showing) ViewModel.Focus = TagOf(_focus);
        };
        var top = Ui.HStack(8, Ui.Text("Show", "small"), _focus, Ui.Wrapped("A place with a red border is one nothing in the game leads to. Select a place to see who calls it.", "muted", "small"));
        DockPanel.SetDock(top, Dock.Top);
        var side = new ScrollViewer { Content = _detail, Margin = new Thickness(12, 8, 0, 0) };
        DockPanel.SetDock(side, Dock.Right);
        var panel = new DockPanel();
        panel.Children.Add(top);
        panel.Children.Add(side);
        panel.Children.Add(new ScrollViewer
        {
            Name = "StoryGraphScroll",
            Content = _graph,
            HorizontalScrollBarVisibility = ScrollBarVisibility.Auto,
            VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
            Margin = new Thickness(0, 8, 0, 0),
        });
        return panel;
    }

    private Control SceneTab()
    {
        _cutscene.SelectionChanged += (_, _) =>
        {
            if (!_showing) ViewModel.SelectCutscene(TagOf(_cutscene));
        };
        var add = Ui.Button("New cutscene", () => ViewModel.NewCutscene(""), "tool");
        add.Name = "NewCutsceneButton";
        foreach (var kind in StoryViewModel.StepKinds) _kind.Items.Add(new ComboBoxItem { Content = kind, Tag = kind });
        _kind.SelectedIndex = 0;
        var addStep = Ui.Button("Add step", () => ViewModel.AddStep(TagOf(_kind)), "tool");
        addStep.Name = "AddStepButton";
        var remove = Ui.Button("Remove step", ViewModel.RemoveStep, "tool");
        remove.Name = "RemoveStepButton";
        var earlier = Ui.Button("Earlier", () => ViewModel.MoveStep(-1), "tool");
        earlier.Name = "StepEarlierButton";
        var later = Ui.Button("Later", () => ViewModel.MoveStep(1), "tool");
        later.Name = "StepLaterButton";
        var top = Ui.VStack(8, Ui.HStack(8, _cutscene, add), Ui.HStack(8, _kind, addStep, remove, earlier, later));
        DockPanel.SetDock(top, Dock.Top);

        _state.SelectionChanged += (_, _) =>
        {
            if (!_showing) ViewModel.TestStateId = TagOf(_state);
        };
        _locale.SelectionChanged += (_, _) =>
        {
            if (!_showing) ViewModel.Locale = TagOf(_locale);
        };
        var showStage = Ui.Button("Show on stage", ShowStage, "tool");
        showStage.Name = "ShowStageButton";
        ToolTip.SetTip(showStage, "Play the cutscene to the selected step in the game's player and draw that moment");
        var rehearse = Ui.Button("Rehearse", () => ViewModel.Rehearse(), "accent");
        rehearse.Name = "RehearseButton";
        ToolTip.SetTip(rehearse, "Play every branch, skip it and play it again: each must end, skip to the same result and give its rewards once");
        var stageSide = Ui.VStack(
            8,
            Ui.Text("Stage", "muted", "small"),
            Ui.HStack(8, _state, _locale),
            Ui.HStack(8, showStage, rehearse),
            _stage,
            _stageMessage,
            Ui.Text("Rehearsal", "muted", "small"),
            _rehearsal,
            Ui.Text("Lines", "muted", "small"),
            _translation);
        stageSide.Width = StageWidth + 8;
        var right = new ScrollViewer { Content = stageSide, Margin = new Thickness(12, 8, 0, 0) };
        DockPanel.SetDock(right, Dock.Right);

        var timeline = new ScrollViewer
        {
            Name = "SceneTimelineScroll",
            Content = _timeline,
            HorizontalScrollBarVisibility = ScrollBarVisibility.Auto,
            VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
            MaxHeight = 280,
            Margin = new Thickness(0, 8, 0, 8),
        };
        DockPanel.SetDock(timeline, Dock.Top);
        var panel = new DockPanel();
        panel.Children.Add(top);
        panel.Children.Add(right);
        panel.Children.Add(timeline);
        panel.Children.Add(new ScrollViewer { Content = _fields });
        return panel;
    }

    private new void Show()
    {
        _showing = true;
        try
        {
            _message.Text = ViewModel.Message;
            ShowFocus();
            ShowGraph();
            ShowDetail();
            ShowPickers();
            ShowTimeline();
            ShowFields();
            ShowRehearsal();
            ShowLines();
        }
        finally
        {
            _showing = false;
        }
    }

    private static void Fill(ComboBox box, IEnumerable<(string Tag, string Text)> items, string selected)
    {
        box.Items.Clear();
        foreach (var (tag, text) in items) box.Items.Add(new ComboBoxItem { Content = text, Tag = tag });
        box.SelectedItem = box.Items.OfType<ComboBoxItem>().FirstOrDefault(item => Equals(item.Tag, selected))
            ?? box.Items.OfType<ComboBoxItem>().FirstOrDefault();
    }

    private void ShowFocus()
    {
        var items = new List<(string, string)> { (StoryViewModel.WholeStory, "The whole story"), (StoryViewModel.AroundSelection, "Around the selected place") };
        items.AddRange(ViewModel.Speakers.Select(speaker => (speaker.Id, speaker.Name)));
        Fill(_focus, items, ViewModel.Focus);
    }

    private void ShowGraph()
    {
        _graph.Children.Clear();
        var shown = ViewModel.Shown;
        var at = shown.Nodes.ToDictionary(node => node.Id, node => new Point(node.Column * ColumnWidth, node.Row * RowHeight));
        var line = Brush("FarmMutedForegroundBrush") ?? Brushes.Gray;
        var accent = Brush("FarmAccentBrush") ?? Brushes.Orange;
        foreach (var link in shown.Links)
        {
            if (!at.TryGetValue(link.From, out var from) || !at.TryGetValue(link.To, out var to)) continue;
            var forward = to.X > from.X;
            var start = new Point(from.X + (forward ? NodeWidth : NodeWidth / 2), from.Y + (forward ? NodeHeight / 2 : NodeHeight));
            var end = new Point(to.X + (forward ? 0 : NodeWidth / 2), to.Y + (forward ? NodeHeight / 2 : 0));
            var touches = link.From == ViewModel.SelectedNodeId || link.To == ViewModel.SelectedNodeId;
            var drawn = new Line
            {
                StartPoint = start,
                EndPoint = end,
                Stroke = touches ? accent : line,
                StrokeThickness = touches ? 2 : 1,
                StrokeDashArray = link.Conditions.Length > 0 ? [4, 3] : null,
            };
            var tip = link.Label + (link.Conditions.Length > 0 ? $"\nif {link.Conditions}" : "") + (link.Once ? "\nonce" : "");
            ToolTip.SetTip(drawn, tip);
            _graph.Children.Add(drawn);
        }

        foreach (var node in shown.Nodes)
        {
            var title = new TextBlock { Text = node.Kind == StoryKinds.Dialogue ? $"{node.Ref} · {node.Owner}" : node.Title, FontWeight = FontWeight.Bold, TextTrimming = TextTrimming.CharacterEllipsis };
            var text = new TextBlock { Text = node.Text.Replace('\n', ' '), TextTrimming = TextTrimming.CharacterEllipsis, FontSize = 11 };
            var kind = new TextBlock { Text = KindName(node.Kind), FontSize = 10, Opacity = 0.7 };
            var body = new StackPanel { Spacing = 0, Children = { kind, title, text } };
            var button = new Button
            {
                Name = "StoryNode_" + node.Id.Replace(':', '_'),
                Content = body,
                Width = NodeWidth,
                Height = NodeHeight,
                Padding = new Thickness(6, 2),
                HorizontalContentAlignment = HorizontalAlignment.Left,
                Tag = node.Id,
            };
            AutomationProperties.SetName(button, $"{KindName(node.Kind)} {node.Title}{(node.Reachable ? "" : ", nothing leads here")}");
            if (!node.Reachable || node.Kind == StoryKinds.Missing)
            {
                button.BorderBrush = Brush("FarmDestructiveBrush") ?? Brushes.Red;
                button.BorderThickness = new Thickness(2);
            }
            else if (node.Id == ViewModel.SelectedNodeId)
            {
                button.BorderBrush = accent;
                button.BorderThickness = new Thickness(2);
            }

            var id = node.Id;
            button.Click += (_, _) => ViewModel.SelectNode(id);
            button.DoubleTapped += (_, _) =>
            {
                if (ViewModel.SelectedNode is { Kind: StoryKinds.Cutscene }) _tabs.SelectedIndex = 1;
            };
            Canvas.SetLeft(button, at[node.Id].X);
            Canvas.SetTop(button, at[node.Id].Y);
            _graph.Children.Add(button);
        }

        _graph.Width = shown.Nodes.IsEmpty ? 0 : (shown.Nodes.Max(node => node.Column) * ColumnWidth) + NodeWidth + 16;
        _graph.Height = shown.Nodes.IsEmpty ? 0 : (shown.Nodes.Max(node => node.Row) * RowHeight) + NodeHeight + 16;
    }

    private static string KindName(string kind) => kind switch
    {
        StoryKinds.Npc => "Talk",
        StoryKinds.Dialogue => "Dialogue",
        StoryKinds.Cutscene => "Cutscene",
        StoryKinds.Quest => "Quest",
        StoryKinds.Shop => "Shop",
        StoryKinds.Action => "Action",
        StoryKinds.Event => "Event",
        StoryKinds.HeartEvent => "Heart event",
        StoryKinds.Festival => "Festival",
        StoryKinds.Minigame => "Minigame",
        StoryKinds.Mail => "Letter",
        StoryKinds.Wedding => "Wedding",
        StoryKinds.Script => "Script",
        _ => "Missing",
    };

    private void ShowDetail()
    {
        _detail.Children.Clear();
        var unreachable = ViewModel.Unreachable;
        if (ViewModel.SelectedNode is not { } node)
        {
            _detail.Children.Add(Ui.Wrapped("Select a place of the story.", "muted"));
        }
        else
        {
            _detail.Children.Add(Ui.Text(KindName(node.Kind), "muted", "small"));
            _detail.Children.Add(Ui.Wrapped(node.Kind == StoryKinds.Dialogue ? $"{node.Ref} ({node.Owner})" : node.Title, "section"));
            if (node.Text.Length > 0) _detail.Children.Add(Ui.Wrapped(node.Text));
            if (node.Kind == StoryKinds.Cutscene)
            {
                var open = Ui.Button("Open the scene", () => _tabs.SelectedIndex = 1, "tool");
                open.Name = "OpenSceneButton";
                _detail.Children.Add(open);
            }

            _detail.Children.Add(Ui.Text("Callers", "muted", "small"));
            var callers = ViewModel.Callers;
            if (callers.Count == 0)
            {
                _detail.Children.Add(Ui.Wrapped(node.Reachable ? "The game starts it." : "Nothing leads here.", "small"));
            }

            foreach (var caller in callers)
            {
                var how = $"{caller.Title}: {caller.How}" + (caller.Conditions.Length > 0 ? $" if {caller.Conditions}" : "") + (caller.Once ? " (once)" : "");
                var from = caller.Node;
                var go = Ui.Button(how, () => ViewModel.SelectNode(from), "tool");
                go.HorizontalAlignment = HorizontalAlignment.Stretch;
                go.HorizontalContentAlignment = HorizontalAlignment.Left;
                _detail.Children.Add(go);
            }

            var answers = ViewModel.Answers;
            if (answers.Count > 0) _detail.Children.Add(Ui.Text("Answers", "muted", "small"));
            foreach (var answer in answers)
            {
                var lines = new List<string> { $"“{answer.Text}”" };
                lines.Add(answer.Conditions.Length > 0 ? $"shown if {answer.Conditions}" : "always shown");
                if (answer.Once) lines.Add("once");
                if (answer.Effects.Length > 0) lines.Add(answer.Effects);
                lines.Add(answer.Leads.Length > 0 ? answer.Leads : "ends the conversation");
                var block = Ui.Wrapped(string.Join("\n", lines), "small");
                if (answer.Target.Length > 0)
                {
                    var target = answer.Target;
                    var go = Ui.Button(block, () => ViewModel.SelectNode(target), "tool");
                    go.HorizontalAlignment = HorizontalAlignment.Stretch;
                    go.HorizontalContentAlignment = HorizontalAlignment.Left;
                    _detail.Children.Add(go);
                }
                else
                {
                    _detail.Children.Add(block);
                }
            }

            var said = ViewModel.Lines;
            if (said.Count > 0) _detail.Children.Add(Ui.Text("Lines of the day", "muted", "small"));
            foreach (var (conditions, text) in said)
            {
                _detail.Children.Add(Ui.Wrapped((conditions.Length > 0 ? $"[{conditions}] " : "") + text, "small"));
            }
        }

        _detail.Children.Add(Ui.Text($"Nothing leads to ({unreachable.Count})", "muted", "small"));
        foreach (var lost in unreachable)
        {
            var id = lost.Id;
            var go = Ui.Button(lost.Kind == StoryKinds.Dialogue ? $"{lost.Ref} ({lost.Owner})" : lost.Title, () => ViewModel.SelectNode(id), "tool");
            go.HorizontalAlignment = HorizontalAlignment.Stretch;
            go.HorizontalContentAlignment = HorizontalAlignment.Left;
            _detail.Children.Add(go);
        }
    }

    private void ShowPickers()
    {
        Fill(_cutscene, ViewModel.Cutscenes.Select(cutscene => (cutscene.Id, string.IsNullOrEmpty(cutscene.Name) ? cutscene.Id : cutscene.Name)), ViewModel.CutsceneId ?? "");
        Fill(_state, new[] { ("", "A new game") }.Concat(ViewModel.TestStates), ViewModel.TestStateId ?? "");
        Fill(_locale, new[] { ("", "The game's language") }.Concat(ViewModel.Locales.Select(locale => (locale, locale))), ViewModel.Locale);
    }

    private void ShowTimeline()
    {
        _timeline.Children.Clear();
        if (ViewModel.Timeline is not { } timeline)
        {
            _timeline.Width = 0;
            _timeline.Height = 0;
            return;
        }

        var rows = timeline.Tracks.Select((track, row) => (track, row)).ToDictionary(pair => pair.track.Id, pair => pair.row);
        foreach (var (track, row) in timeline.Tracks.Select((track, row) => (track, row)))
        {
            var label = Ui.Text(track.Name, "small");
            label.Width = TrackLabelWidth - 8;
            label.TextTrimming = TextTrimming.CharacterEllipsis;
            Canvas.SetLeft(label, 0);
            Canvas.SetTop(label, (row * TrackHeight) + 6);
            _timeline.Children.Add(label);
        }

        // Steps that happen at once on a track sit side by side instead of on top of each other.
        var free = new Dictionary<string, double>();
        var right = TrackLabelWidth;
        foreach (var clip in timeline.Clips)
        {
            if (!rows.TryGetValue(clip.Track, out var row)) continue;
            var left = Math.Max(TrackLabelWidth + (clip.Start * SecondWidth), free.GetValueOrDefault(clip.Track, TrackLabelWidth));
            var width = Math.Max(clip.Duration * SecondWidth, 30);
            free[clip.Track] = left + width + 2;
            right = Math.Max(right, left + width);
            var button = new Button
            {
                Name = $"SceneClip{clip.Step}",
                Content = new TextBlock { Text = clip.Label, TextTrimming = TextTrimming.CharacterEllipsis, FontSize = 11 },
                Width = width,
                Height = TrackHeight - 4,
                Padding = new Thickness(4, 0),
                HorizontalContentAlignment = HorizontalAlignment.Left,
                Opacity = clip.Reachable ? 1 : 0.45,
            };
            AutomationProperties.SetName(button, $"Step {clip.Step + 1}: {clip.Label}{(clip.Reachable ? "" : ", never played")}");
            ToolTip.SetTip(button, $"Step {clip.Step + 1} · {clip.Type} · {clip.Start:0.#}s{(clip.Duration > 0 ? $" for {clip.Duration:0.#}s" : "")}{(clip.Holds ? "" : " · not waited for")}{(clip.Reachable ? "" : " · no play gets here")}\n{clip.Label}");
            if (clip.Step == ViewModel.SelectedStep)
            {
                button.BorderBrush = Brush("FarmAccentBrush") ?? Brushes.Orange;
                button.BorderThickness = new Thickness(2);
            }
            else if (!clip.Reachable)
            {
                button.BorderBrush = Brush("FarmDestructiveBrush") ?? Brushes.Red;
                button.BorderThickness = new Thickness(1);
            }

            var step = clip.Step;
            button.Click += (_, _) =>
            {
                // The release that ends a drag is not a click.
                if (_dragged) _dragged = false;
                else ViewModel.SelectStep(step);
            };
            if (StoryViewModel.HasSeconds(clip.Type)) ToolTip.SetTip(button, $"{ToolTip.GetTip(button)}\nDrag its right edge to make it longer or shorter.");
            Draggable(button, clip, left, width);
            Canvas.SetLeft(button, left);
            Canvas.SetTop(button, (row * TrackHeight) + 2);
            _timeline.Children.Add(button);
        }

        _timeline.Width = right + 16;
        _timeline.Height = (timeline.Tracks.Length * TrackHeight) + 8;
    }

    /// <summary>A drag on the timeline that has moved past a click: the clip, and whether it resizes.</summary>
    private bool _dragged;

    /// <summary>
    /// Lets a clip be dragged along its track: dropped elsewhere, its step moves to where it
    /// lands among the others; a step that lasts its own seconds can have its right edge dragged
    /// to change how long it lasts. Either is one undo step; Earlier and Later still work.
    /// </summary>
    private void Draggable(Button button, TimelineClip clip, double left, double width)
    {
        const double Edge = 7;
        Point? start = null;
        var resizing = false;
        var moving = false;
        button.AddHandler(InputElement.PointerPressedEvent, (_, e) =>
        {
            if (!e.GetCurrentPoint(button).Properties.IsLeftButtonPressed) return;
            start = e.GetPosition(_timeline);
            resizing = StoryViewModel.HasSeconds(clip.Type) && e.GetPosition(button).X >= button.Bounds.Width - Edge;
            moving = false;
            _dragged = false;
        }, RoutingStrategies.Tunnel, handledEventsToo: true);
        button.AddHandler(InputElement.PointerMovedEvent, (_, e) =>
        {
            if (start is not { } from) return;
            var dx = e.GetPosition(_timeline).X - from.X;
            if (!moving && Math.Abs(dx) < 6) return;
            moving = true;
            _dragged = true;
            if (resizing) button.Width = Math.Max(12, width + dx);
            else
            {
                Canvas.SetLeft(button, Math.Max(TrackLabelWidth, left + dx));
                button.ZIndex = 10;
                button.Opacity = 0.8;
            }
        }, RoutingStrategies.Tunnel, handledEventsToo: true);
        button.AddHandler(InputElement.PointerReleasedEvent, (_, e) =>
        {
            if (start is not { } from) return;
            start = null;
            if (!moving) return;
            var dx = e.GetPosition(_timeline).X - from.X;
            if (resizing) ViewModel.SetSeconds(clip.Step, Math.Max(0, (width + dx) / SecondWidth));
            else ViewModel.MoveStepTo(clip.Step, DropIndex(clip.Step, left + dx));
        }, RoutingStrategies.Tunnel, handledEventsToo: true);
        button.Cursor = new Cursor(StandardCursorType.Hand);
        button.PointerMoved += (_, e) =>
        {
            if (start is null) button.Cursor = new Cursor(StoryViewModel.HasSeconds(clip.Type) && e.GetPosition(button).X >= button.Bounds.Width - Edge ? StandardCursorType.SizeWestEast : StandardCursorType.Hand);
        };
    }

    /// <summary>Where a clip dropped with its left edge at <paramref name="x"/> goes: after every other step that starts before it.</summary>
    private int DropIndex(int step, double x)
    {
        if (ViewModel.Timeline is not { } timeline) return step;
        var seconds = (x - TrackLabelWidth) / SecondWidth;
        return timeline.Clips.Count(clip => clip.Step != step && clip.Start < seconds);
    }

    private void ShowFields()
    {
        _fields.Children.Clear();
        if (ViewModel.Cutscene is not { } cutscene)
        {
            _fields.Children.Add(Ui.Wrapped("The project has no cutscene yet. New cutscene makes one.", "muted"));
            return;
        }

        if (ViewModel.Step is not { } step)
        {
            var timeline = ViewModel.Timeline;
            _fields.Children.Add(Ui.Wrapped($"{cutscene.Steps.Length} steps, about {timeline?.Duration:0.#} seconds read at an even pace. Select a step on the timeline.", "muted"));
            if (timeline is { Unreachable.IsEmpty: false })
            {
                _fields.Children.Add(Ui.Wrapped("No play gets to step " + string.Join(", ", timeline.Unreachable.Select(index => index + 1)) + ".", "small"));
            }

            return;
        }

        _fields.Children.Add(Ui.Text($"Step {ViewModel.SelectedStep + 1}: {step.Type}", "section"));
        var before = StoryTools.StageBefore(cutscene, ViewModel.SelectedStep);
        var marks = before.Actors.Select(mark => $"{mark.Actor} at ({mark.X}, {mark.Y})").ToList();
        _fields.Children.Add(Ui.Wrapped(
            (before.SceneId.Length > 0 ? $"In {before.SceneId}. " : "") + (marks.Count > 0 ? "Placed so far: " + string.Join(", ", marks) + "." : "No step has placed an actor yet."),
            "muted",
            "small"));
        foreach (var field in ViewModel.Fields)
        {
            var multiline = field.Key is "Text" or "Options";
            var box = new TextBox
            {
                Name = "StepField" + field.Key,
                Text = field.Value,
                Width = 420,
                AcceptsReturn = multiline,
                TextWrapping = multiline ? TextWrapping.Wrap : TextWrapping.NoWrap,
                HorizontalAlignment = HorizontalAlignment.Left,
            };
            AutomationProperties.SetName(box, field.Label);
            var key = field.Key;
            var last = field.Value;
            void Apply()
            {
                var now = box.Text ?? "";
                if (now == last) return;
                last = now;
                ViewModel.SetField(key, now);
            }

            box.LostFocus += (_, _) => Apply();
            box.KeyDown += (_, e) =>
            {
                if (e.Key == Key.Enter && !multiline) Apply();
            };
            _fields.Children.Add(Ui.VStack(2, Ui.Text(field.Label, "small"), box));
        }
    }

    private void ShowRehearsal()
    {
        _rehearsal.Children.Clear();
        if (ViewModel.Rehearsal is not { } rehearsal)
        {
            _rehearsal.Children.Add(Ui.Wrapped("Not rehearsed since the last change.", "muted", "small"));
            return;
        }

        foreach (var finding in rehearsal.Findings)
        {
            var text = Ui.Wrapped((finding.Error ? "Fix: " : "Note: ") + finding.Text, "small");
            if (finding.Error) text.Foreground = Brush("FarmDestructiveBrush");
            _rehearsal.Children.Add(text);
        }

        foreach (var (path, index) in rehearsal.Paths.Select((path, index) => (path, index)))
        {
            var play = Ui.Button(Ui.Wrapped(StoryViewModel.DescribePath(path), "small"), () =>
            {
                ViewModel.SelectPath(index);
                ShowStage();
            }, "tool");
            play.Name = $"RehearsalPlay{index}";
            play.HorizontalAlignment = HorizontalAlignment.Stretch;
            play.HorizontalContentAlignment = HorizontalAlignment.Left;
            if (index == ViewModel.SelectedPath)
            {
                play.BorderBrush = Brush("FarmAccentBrush") ?? Brushes.Orange;
                play.BorderThickness = new Thickness(2);
            }

            _rehearsal.Children.Add(play);
        }
    }

    private void ShowLines()
    {
        _translation.Children.Clear();
        var translating = ViewModel.Locale.Length > 0;
        foreach (var (step, source, translated, status) in ViewModel.LinesInLocale)
        {
            var shown = translating ? translated ?? source : source;
            var note = !translating ? "" : translated is null ? " (not translated)" : status.Length > 0 && status != "translated" ? $" ({status})" : "";
            var index = step;
            var line = Ui.Button(Ui.Wrapped($"{step + 1}. {shown}{note}", "small"), () => ViewModel.SelectStep(index), "tool");
            line.HorizontalAlignment = HorizontalAlignment.Stretch;
            line.HorizontalContentAlignment = HorizontalAlignment.Left;
            _translation.Children.Add(line);
        }
    }

    /// <summary>Plays the cutscene to the selected step in the game's player and draws that moment.</summary>
    private void ShowStage()
    {
        if (_workspace.Current is not { } project || ViewModel.Stage() is not { } request) return;
        try
        {
            using var player = RustPlayer.CreateCartridge(
                Playtests.Cartridge(Playtests.Opening(project)),
                new RustPlayerOptions(Seed: "story-stage", ReducedMotion: true, Locale: request.Locale.Length == 0 ? null : request.Locale));
            player.Advance(1.0 / 60, [], StageWidth, StageHeight, render: false);
            if (request.TestStateId is { } id && TestStatesApi.Find(project, id) is { } state) player.DebugJson(TestStatesApi.ApplyAction(state));
            player.Debug(new { type = "stageCutscene", cutsceneId = request.CutsceneId, choices = request.Choices, step = request.Step });
            for (var frame = 0; frame < 3; frame++) player.Advance(1.0 / 60, [], StageWidth, StageHeight, render: false);
            var drawn = player.Advance(1.0 / 60, [], StageWidth, StageHeight, render: true);
            _stage.Present(drawn, player);
            var errors = player.Toasts().Where(toast => toast.Kind == "error").Select(toast => toast.Text).Distinct().ToList();
            _stageMessage.Text = errors.Count > 0
                ? "The game says: " + string.Join(" ", errors)
                : request.Step is { } step
                    ? $"Step {step + 1} as the game's player draws it" + (request.Choices.Count > 0 ? $", after answers {string.Join(", ", request.Choices.Select(choice => choice + 1))}." : ".")
                    : "The end of the cutscene as the game's player draws it.";
        }
        catch (Exception exception) when (exception is InvalidOperationException or DllNotFoundException or ArgumentException or FarmFfiException)
        {
            _stageMessage.Text = $"No stage: {exception.Message}";
        }
    }
}
