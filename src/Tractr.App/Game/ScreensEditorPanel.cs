using System.Globalization;
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Input;
using Avalonia.Interactivity;
using Avalonia.Media;
using Avalonia.VisualTree;
using FarmEngine.Authoring;
using FarmEngine.Authoring.Net;
using FarmEngine.Interop;
using FarmEngine.Schemas;
using Tractr.App.Projects;
using Tractr.App.ViewModels.EditMode;

namespace Tractr.App.Game;

/// <summary>
/// The Interface tab's screens section: the game's own screens, started from the genre's
/// templates and edited as a tree of widgets, with the fields of the selected widget, the screen
/// as JSON for what the form has no field for, and a preview drawn by the game's own player.
/// A field applies when it is committed (Enter, or leaving it); each change is one undo step.
/// </summary>
public sealed class ScreensEditorPanel : StackPanel
{
    private const int PreviewWidth = 1280;
    private const int PreviewHeight = 800;
    private readonly ProjectWorkspace _workspace;
    private readonly ListBox _screens = new() { Name = "ScreenList", MinHeight = 96, MaxHeight = 180 };
    private readonly ComboBox _templates = new() { Name = "ScreenTemplate", MinWidth = 200, PlaceholderText = "Choose a template" };
    private readonly TextBlock _templateHelp = Ui.Wrapped("", "muted", "small");
    private readonly StackPanel _details = new() { Name = "ScreenDetails", Spacing = 8 };
    private readonly ListBox _tree = new() { Name = "ScreenWidgetTree", MinHeight = 120, MaxHeight = 260 };
    private readonly ComboBox _widgetTypes = new() { Name = "ScreenWidgetType", MinWidth = 120 };
    private readonly StackPanel _fields = new() { Name = "ScreenWidgetFields", Spacing = 6 };
    private readonly TextBox _source = new() { Name = "ScreenSource", AcceptsReturn = true, AcceptsTab = true, MinHeight = 160, MaxHeight = 360, FontFamily = new FontFamily("Cascadia Mono, Consolas, Menlo, monospace"), TextWrapping = TextWrapping.NoWrap };
    private readonly PlayerSurface _preview = new() { Name = "ScreenPreview", Width = 640, Height = 400, HorizontalAlignment = Avalonia.Layout.HorizontalAlignment.Left };
    private readonly CheckBox _livePreview = new() { Name = "ScreenLivePreview", Content = "Update as I edit", IsChecked = true };
    private readonly TextBlock _previewMessage = Ui.Wrapped("", "muted", "small");
    private readonly TextBlock _message = Ui.Wrapped("", "muted", "small");
    private readonly StackPanel _editor = new() { Name = "ScreenEditor", Spacing = 10, IsVisible = false };
    private bool _showing;

    /// <summary>The list whose own selection change is being answered: its rows are not rebuilt under it.</summary>
    private ListBox? _keep;

    public ScreensEditorPanel(ProjectWorkspace workspace)
    {
        _workspace = workspace ?? throw new ArgumentNullException(nameof(workspace));
        ViewModel = new ScreensViewModel(workspace, () => IsEffectivelyVisible);
        Name = "ScreensEditor";
        Spacing = 8;
        _message.Name = "ScreenMessage";
        _previewMessage.Name = "ScreenPreviewMessage";
        AutomationProperties.SetLiveSetting(_message, AutomationLiveSetting.Polite);
        Ui.Label((_screens, "Screens of the game"), (_templates, "Screen template"), (_tree, "Widgets of the screen"), (_widgetTypes, "Widget to add"), (_source, "The screen as JSON"));

        Children.Add(Ui.Text("SCREENS", "section"));
        Children.Add(Ui.Wrapped("Screens of your game's own, built from widgets: the backpack, the shop, the HUD, the pause menu, the title screen, or anything new. Start from a template, then change its widgets. A screen that stands in for a built-in one is shown in its place; remove it to get the built-in one back.", "muted", "small"));
        foreach (var template in ScreensViewModel.Templates) _templates.Items.Add(new ComboBoxItem { Content = template.Name, Tag = template.Id });
        _templates.SelectionChanged += (_, _) =>
            _templateHelp.Text = ScreensViewModel.Templates.FirstOrDefault(template => template.Id == TagOf(_templates))?.Description ?? "";
        var add = Ui.Button("Add screen", () =>
        {
            if (TagOf(_templates) is { Length: > 0 } id) ViewModel.AddFromTemplate(id);
            else ViewModel.AddFromTemplate("blank");
        }, "accent");
        add.Name = "AddScreenButton";
        Children.Add(Ui.HStack(8, _templates, add));
        Children.Add(_templateHelp);
        Children.Add(_screens);
        _screens.SelectionChanged += (_, _) =>
        {
            if (_showing) return;
            // The list is mid-selection: it keeps its rows while the rest is shown again.
            _keep = _screens;
            try { ViewModel.Select((_screens.SelectedItem as ListBoxItem)?.Tag as string); }
            finally { _keep = null; }
        };
        var remove = Ui.Button("Remove screen", ViewModel.RemoveSelected, "tool");
        remove.Name = "RemoveScreenButton";
        var up = Ui.Button("Move up", () => ViewModel.MoveSelected(-1), "tool");
        up.Name = "ScreenUpButton";
        var down = Ui.Button("Move down", () => ViewModel.MoveSelected(1), "tool");
        down.Name = "ScreenDownButton";
        Children.Add(Ui.HStack(8, remove, up, down));
        Children.Add(_message);

        // ── The selected screen ──
        _editor.Children.Add(Ui.Text("Screen", "muted", "small"));
        _editor.Children.Add(_details);
        _editor.Children.Add(Ui.Text("Widgets", "muted", "small"));
        _editor.Children.Add(Ui.Wrapped("A screen is a tree of widgets. Texts fill in names in braces ({money}, {player.name}); repeat, slots and list show one row per item of a source (inventory, recipes, shopStock…), whose fields are names inside them.", "muted", "small"));
        _editor.Children.Add(_tree);
        _tree.SelectionChanged += (_, _) =>
        {
            if (_showing) return;
            _keep = _tree;
            try { ViewModel.SelectWidget((_tree.SelectedItem as ListBoxItem)?.Tag as string); }
            finally { _keep = null; }
        };
        foreach (var kind in InterfaceEditing.WidgetTypes) _widgetTypes.Items.Add(new ComboBoxItem { Content = kind, Tag = kind });
        _widgetTypes.SelectedIndex = 0;
        var addWidget = Ui.Button("Add widget", () => ViewModel.AddWidget(TagOf(_widgetTypes)), "tool");
        addWidget.Name = "AddWidgetButton";
        var removeWidget = Ui.Button("Remove", ViewModel.RemoveWidget, "tool");
        removeWidget.Name = "RemoveWidgetButton";
        var widgetUp = Ui.Button("Up", () => ViewModel.MoveWidget(-1), "tool");
        widgetUp.Name = "WidgetUpButton";
        var widgetDown = Ui.Button("Down", () => ViewModel.MoveWidget(1), "tool");
        widgetDown.Name = "WidgetDownButton";
        _editor.Children.Add(Ui.HStack(8, _widgetTypes, addWidget, removeWidget, widgetUp, widgetDown));
        _editor.Children.Add(_fields);

        _editor.Children.Add(Ui.Wrapped("Drag a widget's row onto another to move it there: onto the top half of a row it goes before that widget, onto the bottom half of a column, row, box or layer it goes inside.", "muted", "small"));
        DragRows();

        _editor.Children.Add(Ui.Text("Preview", "muted", "small"));
        _editor.Children.Add(Ui.Wrapped("Drag on the preview to move the screen from its anchor, or, when the selected widget sits in a layer, that widget.", "muted", "small"));
        DragPreview();
        var refresh = Ui.Button("Show preview", () => ShowPreview(force: true), "tool");
        refresh.Name = "ScreenPreviewButton";
        _editor.Children.Add(Ui.HStack(8, refresh, _livePreview));
        _editor.Children.Add(_preview);
        _editor.Children.Add(_previewMessage);

        _editor.Children.Add(Ui.Text("Source", "muted", "small"));
        _editor.Children.Add(Ui.Wrapped("The whole screen as JSON, for what the fields above have no box for. Apply replaces the screen with what is written here.", "muted", "small"));
        _editor.Children.Add(_source);
        var apply = Ui.Button("Apply source", () => ViewModel.ApplySource(_source.Text ?? ""), "tool");
        apply.Name = "ApplyScreenSourceButton";
        _editor.Children.Add(apply);
        _editor.Children.Add(Reference());
        Children.Add(_editor);

        ViewModel.Changed += (_, _) => Show();
        ViewModel.PropertyChanged += (_, e) =>
        {
            if (e.PropertyName == nameof(ScreensViewModel.Message)) _message.Text = ViewModel.Message;
        };
        _message.Text = ViewModel.Message;
        Show();
    }

    public ScreensViewModel ViewModel { get; }

    /// <summary>
    /// Rows of the widget outline can be dragged onto others: the selected widget goes before
    /// the row it is dropped on, or inside it when dropped on the lower half of a container.
    /// </summary>
    private void DragRows()
    {
        ListBoxItem? from = null;
        Point start = default;
        var moving = false;
        ListBoxItem? RowAt(Point point) =>
            (_tree.InputHitTest(point) as Visual)?.FindAncestorOfType<ListBoxItem>(includeSelf: true);
        _tree.AddHandler(InputElement.PointerPressedEvent, (_, e) =>
        {
            if (!e.GetCurrentPoint(_tree).Properties.IsLeftButtonPressed) return;
            start = e.GetPosition(_tree);
            from = RowAt(start);
            moving = false;
        }, RoutingStrategies.Tunnel, handledEventsToo: true);
        _tree.AddHandler(InputElement.PointerMovedEvent, (_, e) =>
        {
            if (from is null) return;
            var point = e.GetPosition(_tree);
            if (!moving && Math.Abs(point.Y - start.Y) < 6) return;
            moving = true;
            _tree.Cursor = new Cursor(StandardCursorType.DragMove);
        }, RoutingStrategies.Tunnel, handledEventsToo: true);
        _tree.AddHandler(InputElement.PointerReleasedEvent, (_, e) =>
        {
            var source = from;
            from = null;
            _tree.Cursor = Cursor.Default;
            if (!moving || source?.Tag is not string path) return;
            moving = false;
            var point = e.GetPosition(_tree);
            if (RowAt(point) is not { Tag: string target } row || ReferenceEquals(row, source)) return;
            var inside = (row.TranslatePoint(new Point(0, 0), _tree) is { } top) && point.Y - top.Y > row.Bounds.Height / 2;
            ViewModel.SelectWidget(path);
            ViewModel.MoveWidgetTo(target, inside);
        }, RoutingStrategies.Tunnel, handledEventsToo: true);
    }

    /// <summary>
    /// A drag on the preview moves what is selected by as much as the pointer moved, in the
    /// game's UI pixels (the preview is drawn at half size): a widget in a layer, else the screen.
    /// </summary>
    private void DragPreview()
    {
        Point? start = null;
        var scale = PreviewWidth / _preview.Width;
        _preview.Cursor = new Cursor(StandardCursorType.SizeAll);
        ToolTip.SetTip(_preview, "Drag to move the screen, or the selected widget in its layer");
        _preview.AddHandler(InputElement.PointerPressedEvent, (_, e) =>
        {
            if (e.GetCurrentPoint(_preview).Properties.IsLeftButtonPressed) start = e.GetPosition(_preview);
        }, RoutingStrategies.Tunnel, handledEventsToo: true);
        _preview.AddHandler(InputElement.PointerReleasedEvent, (_, e) =>
        {
            if (start is not { } from) return;
            start = null;
            var to = e.GetPosition(_preview);
            var (dx, dy) = ((to.X - from.X) * scale, (to.Y - from.Y) * scale);
            if (Math.Abs(dx) < 2 && Math.Abs(dy) < 2) return;
            ViewModel.DragBy(dx, dy);
        }, RoutingStrategies.Tunnel, handledEventsToo: true);
    }

    /// <summary>Catches up with the project (the tab was opened).</summary>
    public void Load() => ViewModel.Refresh();

    /// <summary>Stops following the project.</summary>
    public void Retire() => ViewModel.Retire();

    private static string TagOf(ComboBox box) => (box.SelectedItem as ComboBoxItem)?.Tag as string ?? "";

    /// <summary>What a screen can name: the editor's reference list, folded away until asked for.</summary>
    private static Expander Reference()
    {
        var body = new StackPanel { Spacing = 4 };
        body.Children.Add(Ui.Text("Names", "muted", "small"));
        foreach (var (name, what) in InterfaceEditing.Names) body.Children.Add(Ui.Wrapped($"{name}: {what}", "small"));
        body.Children.Add(Ui.Text("Sources and the fields of their rows", "muted", "small"));
        foreach (var (name, fields) in InterfaceEditing.Sources) body.Children.Add(Ui.Wrapped($"{name}: {fields}", "small"));
        body.Children.Add(Ui.Text("Actions", "muted", "small"));
        body.Children.Add(Ui.Wrapped("close · menu · open:<screen> · toggle:<screen> · action:<action id> · set:<name>=<value> · hold:<item> · sound:<id> · shell:<newGame, continue, load, save, settings, credits, resume, title, quit> · script:<screen>:<action> · or an engine command as JSON, such as { \"type\": \"useItem\", \"itemId\": \"{id}\" }. A list of actions runs in order.", "small"));
        return new Expander { Name = "ScreenReference", Header = "What a screen can name", Content = body };
    }

    private void Show()
    {
        _showing = true;
        try
        {
            if (!ReferenceEquals(_keep, _screens))
            {
                _screens.Items.Clear();
                foreach (var screen in ViewModel.Screens)
                {
                    var role = screen.Replaces.OrNull() is { } slot ? $"  ·  in place of {slot}" : screen.Kind.OrNull() == UiScreenKinds.Overlay ? "  ·  overlay" : "";
                    _screens.Items.Add(new ListBoxItem { Content = $"{screen.Id}{role}", Tag = screen.Id });
                }

                _screens.SelectedItem = _screens.Items.OfType<ListBoxItem>().FirstOrDefault(item => Equals(item.Tag, ViewModel.SelectedId));
            }

            var selected = ViewModel.Selected;
            _editor.IsVisible = selected is not null;
            _fields.Children.Clear();
            // Choosing a widget changes only the fields shown.
            if (ReferenceEquals(_keep, _tree))
            {
                ShowFields();
                return;
            }

            _details.Children.Clear();
            _tree.Items.Clear();
            if (selected is null) return;
            ShowDetails(selected);
            foreach (var row in ViewModel.Outline)
            {
                _tree.Items.Add(new ListBoxItem { Content = new string(' ', row.Depth * 3) + row.Label, Tag = row.Path });
            }

            _tree.SelectedItem = _tree.Items.OfType<ListBoxItem>().FirstOrDefault(item => Equals(item.Tag, ViewModel.SelectedPath));
            ShowFields();
            _source.Text = ViewModel.Source;
        }
        finally
        {
            _showing = false;
        }

        if (_livePreview.IsChecked == true && !ReferenceEquals(_keep, _tree)) ShowPreview(force: false);
    }

    /// <summary>A text box that applies what it holds when the creator commits it (Enter, or leaving it).</summary>
    private static TextBox Committed(string name, string label, string text, string placeholder, Action<string> commit, double width = 150)
    {
        var box = new TextBox { Name = name, Text = text, PlaceholderText = placeholder, Width = width };
        AutomationProperties.SetName(box, label);
        var last = text;
        void Apply()
        {
            var now = box.Text ?? "";
            if (now == last) return;
            last = now;
            commit(now);
        }

        box.LostFocus += (_, _) => Apply();
        box.KeyDown += (_, e) =>
        {
            if (e.Key == Key.Enter && !box.AcceptsReturn) Apply();
        };
        return box;
    }

    /// <summary>A picker that applies its choice at once; the first entry is "no value".</summary>
    private static ComboBox Choice(string name, string label, string none, IEnumerable<(string Value, string Text)> options, string selected, Action<string> commit)
    {
        var box = new ComboBox { Name = name, MinWidth = 140 };
        AutomationProperties.SetName(box, label);
        box.Items.Add(new ComboBoxItem { Content = none, Tag = "" });
        foreach (var (value, text) in options) box.Items.Add(new ComboBoxItem { Content = text, Tag = value });
        // A value the list does not have (hand-written JSON) stays visible and kept.
        if (selected.Length > 0 && !box.Items.OfType<ComboBoxItem>().Any(item => Equals(item.Tag, selected)))
        {
            box.Items.Add(new ComboBoxItem { Content = selected, Tag = selected });
        }

        box.SelectedItem = box.Items.OfType<ComboBoxItem>().First(item => Equals(item.Tag, selected));
        box.SelectionChanged += (_, _) =>
        {
            if (TagOf(box) != selected) commit(TagOf(box));
        };
        return box;
    }

    private static Control Labeled(string label, Control control, string? help = null)
    {
        var caption = Ui.Text(label, "small");
        caption.Width = 150;
        caption.VerticalAlignment = Avalonia.Layout.VerticalAlignment.Center;
        if (!string.IsNullOrEmpty(help)) ToolTip.SetTip(control, help);
        return Ui.HStack(8, caption, control);
    }

    private static string? Null(string text) => string.IsNullOrWhiteSpace(text) ? null : text.Trim();

    private static double? Number(string text) =>
        double.TryParse(text, NumberStyles.Float, CultureInfo.InvariantCulture, out var value) ? value : null;

    private static string Num(double? value) => value?.ToString(CultureInfo.InvariantCulture) ?? "";

    private void ShowDetails(UiScreen screen)
    {
        var overlay = screen.Kind.OrNull() == UiScreenKinds.Overlay;
        void Add(string label, Control control, string? help = null) => _details.Children.Add(Labeled(label, control, help));
        Add("Id", Committed("ScreenId", "Screen id", screen.Id, "", text => ViewModel.Change(s => s.WithId(text.Trim()))), "What other screens open it by (open:<id>).");
        Add("Title", Committed("ScreenTitle", "Screen title", screen.Title, "", text => ViewModel.Change(s => s.WithTitle(text)), 220), "Shown in the header and the controls hint; may hold names in braces ({shop.name}).");
        Add("Kind", Choice("ScreenKind", "Screen kind", "modal (over the game)", [(UiScreenKinds.Overlay, "overlay (drawn while playing)")], overlay ? UiScreenKinds.Overlay : "", value => ViewModel.Change(s => s.WithKind(Null(value)))));
        Add("In place of", Choice("ScreenReplaces", "Built-in screen it stands in for", "(nothing: a screen of its own)", UiScreenSlots.All.Select(slot => (slot, slot)), screen.Replaces.OrNull() ?? "", value => ViewModel.Change(s => s.WithReplaces(Null(value)))),
            "The built-in screen this one is shown in place of. The HUD takes an overlay; the others a modal.");
        Add("Key", Committed("ScreenHotkey", "Key that opens it", screen.Hotkey.OrNull() ?? "", "b, tab, f1…", text => ViewModel.Change(s => s.WithHotkey(Null(text)?.ToLowerInvariant())), 90), "Opens and closes it while the game is played.");
        Add("Gamepad button", Choice("ScreenButton", "Gamepad button that opens it", "(none)", UiGamepadButtons.All.Select(button => (button, button)), screen.Button.OrNull() ?? "", value => ViewModel.Change(s => s.WithButton(Null(value)))));
        Add("Anchor", Choice("ScreenAnchor", "Where it sits", overlay ? "(top left)" : "(centre)", UiAnchors.All.Select(anchor => (anchor, anchor)), screen.Anchor.OrNull() ?? "", value => ViewModel.Change(s => s.WithAnchor(Null(value)))));
        var offsets = Ui.HStack(6,
            Committed("ScreenX", "Offset x", Num(screen.X.OrNullable()), "x", text => ViewModel.Change(s => s.WithX(Number(text))), 60),
            Committed("ScreenY", "Offset y", Num(screen.Y.OrNullable()), "y", text => ViewModel.Change(s => s.WithY(Number(text))), 60));
        Add("Offset", offsets, "Pixels from the anchor.");
        var size = Ui.HStack(6,
            Committed("ScreenWidth", "Width", Num(screen.Width.OrNullable()), "width", text => ViewModel.Change(s => s.WithWidth(Number(text))), 60),
            Committed("ScreenHeight", "Height", Num(screen.Height.OrNullable()), "height", text => ViewModel.Change(s => s.WithHeight(Number(text))), 60));
        Add("Size", size, "Pixels; empty: 600 wide for a modal, what its widgets need for an overlay.");
        var frames = UiSkinParts.All.Select(part => (part, $"{part} (skin part)")).Append(("none", "none")).Concat(ViewModel.Art.Select(art => (art.Id, $"{art.Name} (your art, in nine parts)")));
        Add("Frame", Choice("ScreenFrame", "Frame", overlay ? "(none)" : "(panel with header)", frames, screen.Frame.OrNull() ?? "", value => ViewModel.Change(s => s.WithFrame(Null(value)))),
            "What is drawn behind the widgets: a part of the interface skin, an image of your own, or nothing.");
        var header = new CheckBox { Name = "ScreenHeader", Content = "Header with title and close button", IsChecked = screen.Header.OrNullable() ?? true };
        header.IsCheckedChanged += (_, _) => ViewModel.Change(s => s.WithHeader(header.IsChecked == false ? false : null));
        var backdrop = new CheckBox { Name = "ScreenBackdrop", Content = "Dim the game behind it", IsChecked = screen.Backdrop.OrNullable() ?? true };
        backdrop.IsCheckedChanged += (_, _) => ViewModel.Change(s => s.WithBackdrop(backdrop.IsChecked == false ? false : null));
        if (!overlay) _details.Children.Add(Ui.HStack(12, header, backdrop));
        if (overlay)
        {
            Add("Show when", Committed("ScreenVisibleWhen", "Show when", screen.VisibleWhen.OrNull() ?? "", "always", text => ViewModel.Change(s => s.WithVisibleWhen(Null(text))), 260), "An expression: player.money >= 500, flag.met-mayor.");
        }

        Add("Drawn by script", Committed("ScreenScript", "Script screen that draws it", screen.Script.OrNull() ?? "", "(its widgets below)", text => ViewModel.Change(s => s.WithScript(Null(text))), 180),
            "The name a project script gives api.screen(name, …): its draw answers the widgets, and its action hears what the player chose.");
    }

    private void ShowFields()
    {
        var kind = ViewModel.WidgetType;
        if (kind.Length == 0)
        {
            _fields.Children.Add(Ui.Wrapped(ViewModel.Selected?.Script.OrNull() is null ? "This screen has no widgets yet: add one." : "A script draws this screen.", "muted", "small"));
            return;
        }

        _fields.Children.Add(Ui.Text($"{kind.ToUpperInvariant()} FIELDS", "section"));
        foreach (var field in InterfaceEditing.Fields(kind))
        {
            var current = ViewModel.FieldText(field.Key);
            var name = "WidgetField-" + field.Key;
            Control control = field.Kind switch
            {
                "choice" => Choice(name, field.Label, "(default)", field.Options.Select(option => (option, option)), current, value => ViewModel.SetWidgetField(field, value)),
                "art" => Choice(name, field.Label, "(none)", ViewModel.Art.Select(art => (art.Id, art.Name)), current, value => ViewModel.SetWidgetField(field, value)),
                "flag" => Committed(name, field.Label, current, "yes, no or when…", text => ViewModel.SetWidgetField(field, text), 180),
                "number" => Committed(name, field.Label, current, "number", text => ViewModel.SetWidgetField(field, text), 180),
                "action" => Multiline(name, field.Label, current, text => ViewModel.SetWidgetField(field, text)),
                _ => Committed(name, field.Label, current, "", text => ViewModel.SetWidgetField(field, text), 260),
            };
            // A colour (a palette role or #rrggbb) has a swatch that picks one.
            if (field.Key is "color" or "background" or "border" or "tint" && control is TextBox colour)
            {
                colour.Width = 180;
                control = FieldControls.Colour(colour, field.Label, () => ViewModel.SetWidgetField(field, colour.Text));
            }

            _fields.Children.Add(Labeled(field.Label, control, field.Help));
        }
    }

    private static TextBox Multiline(string name, string label, string text, Action<string> commit)
    {
        var box = Committed(name, label, text, "close, open:crafting, or JSON", commit, 320);
        // An action or a row may be a JSON object over several lines; a short action stays one line.
        box.AcceptsReturn = text.Contains('\n', StringComparison.Ordinal) || text.TrimStart().StartsWith('{') || text.TrimStart().StartsWith('[');
        box.MaxHeight = 140;
        box.TextWrapping = TextWrapping.NoWrap;
        return box;
    }

    /// <summary>
    /// Draws the selected screen with the game's own player: the project as it is, the screen
    /// opened over it (a shop or a conversation for a screen that stands in for theirs).
    /// </summary>
    private void ShowPreview(bool force)
    {
        if (_workspace.Current is not { } project || ViewModel.Selected is not { } screen)
        {
            return;
        }

        // The native player is not there in every host (design-time, a failed load): say so once.
        if (!force && !IsEffectivelyVisible) return;
        try
        {
            var (shown, id) = InterfaceEditing.PreviewProject(project, screen.Id, screen);
            using var player = RustPlayer.CreateCartridge(
                Playtests.Cartridge(Playtests.Opening(shown)),
                new RustPlayerOptions(Seed: "screen-preview", ReducedMotion: true, Locale: Localization.EditorStrings.Language));
            player.Advance(1.0 / 60, [], PreviewWidth, PreviewHeight, render: false);
            player.Debug(new { type = "openScreen", id });
            // A card settles to its content's size on its second frame.
            for (var frame = 0; frame < 3; frame++) player.Advance(1.0 / 60, [], PreviewWidth, PreviewHeight, render: false);
            var step = player.Advance(1.0 / 60, [], PreviewWidth, PreviewHeight, render: true);
            _preview.Present(step, player);
            var errors = player.Toasts().Where(toast => toast.Kind == "error").Select(toast => toast.Text).Distinct().ToList();
            _previewMessage.Text = errors.Count > 0
                ? "The game says: " + string.Join(" ", errors)
                : screen.Replaces.OrNull() == UiScreenSlots.Title
                    ? "Shown as a card over the game: in an exported game it is the title screen, before a game is loaded."
                    : "Drawn by the game's player, with the project as it starts.";
        }
        catch (Exception exception) when (exception is InvalidOperationException or DllNotFoundException or ArgumentException or FarmFfiException)
        {
            _previewMessage.Text = $"No preview: {exception.Message}";
        }
    }
}
