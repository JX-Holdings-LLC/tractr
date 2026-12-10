using Avalonia.Controls;
using Avalonia.Headless.XUnit;
using Avalonia.Interactivity;
using FarmEngine.Authoring;
using FarmEngine.Authoring.Net;
using FarmEngine.Schemas;
using Tractr.App.Game;
using static Tractr.App.Tests.Ui.UiTestHelpers;

namespace Tractr.App.Tests.Game;

/// <summary>
/// The Interface tab's Screens and Controls sections: a game's own screens start from templates,
/// are edited as a tree of widgets (each change one undo step), and preview in the game's player.
/// </summary>
public sealed class ScreensEditorTests
{
    private static void OpenInterface(GameTestHost host)
    {
        FindByName<TabControl>(host.Window, "EditorTabs").SelectedIndex = 7;
        Pump();
    }

    private static void Press(Control root, string name)
    {
        FindByName<Button>(root, name).RaiseEvent(new RoutedEventArgs(Button.ClickEvent));
        Pump();
    }

    private static void Choose(ComboBox box, string tag)
    {
        box.SelectedItem = box.Items.OfType<ComboBoxItem>().Single(item => Equals(item.Tag, tag));
        Pump();
    }

    /// <summary>Types into a field and presses Enter, as a creator does.</summary>
    private static void Commit(Control root, string name, string text)
    {
        var box = FindByName<TextBox>(root, name);
        box.Text = text;
        box.RaiseEvent(new Avalonia.Input.KeyEventArgs { RoutedEvent = Avalonia.Input.InputElement.KeyDownEvent, Key = Avalonia.Input.Key.Enter });
        Pump();
    }

    private static ScreensEditorPanel Panel(GameTestHost host) => FindByName<ScreensEditorPanel>(host.Window, "ScreensEditor");

    private static IReadOnlyList<UiScreen> Screens(GameTestHost host) => InterfaceEditing.Screens(host.Workspace.Current!);

    private static UiScreen AddTemplate(GameTestHost host, string template)
    {
        OpenInterface(host);
        Choose(FindByName<ComboBox>(host.Window, "ScreenTemplate"), template);
        Press(host.Window, "AddScreenButton");
        return Screens(host)[^1];
    }

    [AvaloniaFact]
    public void ATemplateBecomesAnEditableScreenOfTheGame()
    {
        using var host = new GameTestHost();
        OpenInterface(host);
        var templates = FindByName<ComboBox>(host.Window, "ScreenTemplate");
        Assert.Equal(InterfaceEditing.Templates.Select(template => template.Id), templates.Items.OfType<ComboBoxItem>().Select(item => item.Tag));
        Assert.False(FindByName<StackPanel>(host.Window, "ScreenEditor").IsVisible);

        var screen = AddTemplate(host, "backpack-grid");
        Assert.Equal(("backpack", "inventory"), (screen.Id, screen.Replaces.OrNull()));
        // It is selected, its widgets are listed and Problems has nothing to say about it.
        Assert.True(FindByName<StackPanel>(host.Window, "ScreenEditor").IsVisible);
        var list = FindByName<ListBox>(host.Window, "ScreenList");
        Assert.Equal("backpack", (list.SelectedItem as ListBoxItem)?.Tag);
        Assert.Contains("in place of inventory", (string)((ListBoxItem)list.SelectedItem!).Content!);
        var tree = FindByName<ListBox>(host.Window, "ScreenWidgetTree");
        Assert.Equal(InterfaceEditing.Outline(InterfaceEditing.Root(screen)).Select(row => row.Path), tree.Items.OfType<ListBoxItem>().Select(item => item.Tag));
        Assert.DoesNotContain(Problems.Collect(host.Workspace.Current!), problem => problem.Code.StartsWith("interface.", StringComparison.Ordinal));
        Assert.Contains("in place of the built-in inventory", FindByName<TextBlock>(host.Window, "ScreenMessage").Text);

        // A second copy gets its own id; removing a screen is one undo step.
        var second = AddTemplate(host, "backpack-list");
        Assert.Equal("backpack-2", second.Id);
        Press(host.Window, "ScreenUpButton");
        Assert.Equal(["backpack-2", "backpack"], Screens(host).Select(s => s.Id));
        Press(host.Window, "RemoveScreenButton");
        Assert.Equal(["backpack"], Screens(host).Select(s => s.Id));
        host.Workspace.Undo();
        Assert.Equal(["backpack-2", "backpack"], Screens(host).Select(s => s.Id));
    }

    [AvaloniaFact]
    public void ScreenFieldsApplyWhenCommittedAsOneUndoStepEach()
    {
        using var host = new GameTestHost();
        AddTemplate(host, "blank");
        Commit(host.Window, "ScreenId", "almanac");
        Commit(host.Window, "ScreenTitle", "Almanac");
        Commit(host.Window, "ScreenHotkey", "B");
        Commit(host.Window, "ScreenWidth", "420");
        Choose(FindByName<ComboBox>(host.Window, "ScreenButton"), "north");
        Choose(FindByName<ComboBox>(host.Window, "ScreenAnchor"), "topRight");
        Choose(FindByName<ComboBox>(host.Window, "ScreenFrame"), "tooltip");
        var screen = Screens(host).Single();
        Assert.Equal(("almanac", "Almanac", "b", 420.0, "north", "topRight", "tooltip"),
            (screen.Id, screen.Title, screen.Hotkey.OrNull(), screen.Width.OrNullable(), screen.Button.OrNull(), screen.Anchor.OrNull(), screen.Frame.OrNull()));
        // The renamed screen stays selected.
        Assert.Equal("almanac", Panel(host).ViewModel.SelectedId);
        host.Workspace.Undo();
        Assert.Null(Screens(host).Single().Frame.OrNull());

        // An overlay has a condition in place of a header and a backdrop.
        Assert.NotNull(host.Window.FindControl<CheckBox>("ScreenHeader") ?? FindByName<CheckBox>(host.Window, "ScreenHeader"));
        Choose(FindByName<ComboBox>(host.Window, "ScreenKind"), UiScreenKinds.Overlay);
        Commit(host.Window, "ScreenVisibleWhen", "player.money >= 500");
        screen = Screens(host).Single();
        Assert.Equal((UiScreenKinds.Overlay, "player.money >= 500"), (screen.Kind.OrNull(), screen.VisibleWhen.OrNull()));
        // An id another screen has is refused, and said.
        AddTemplate(host, "journal");
        Commit(host.Window, "ScreenId", "almanac");
        Assert.Equal(["almanac", "journal"], Screens(host).Select(s => s.Id));
        Assert.Contains("already called almanac", FindByName<TextBlock>(host.Window, "ScreenMessage").Text);
    }

    [AvaloniaFact]
    public void WidgetsAreAddedArrangedAndEditedInTheTree()
    {
        using var host = new GameTestHost();
        AddTemplate(host, "blank");
        var panel = Panel(host);
        var tree = FindByName<ListBox>(host.Window, "ScreenWidgetTree");
        string[] Paths() => [.. tree.Items.OfType<ListBoxItem>().Select(item => (string)item.Tag!)];
        var before = Paths();

        // A new widget goes into the selected container (the root column) and is selected.
        Choose(FindByName<ComboBox>(host.Window, "ScreenWidgetType"), "button");
        Press(host.Window, "AddWidgetButton");
        Assert.Equal(before.Length + 1, Paths().Length);
        var added = panel.ViewModel.SelectedPath;
        Assert.Equal("button", panel.ViewModel.WidgetType);
        Assert.Equal(added, (tree.SelectedItem as ListBoxItem)?.Tag);

        // Its fields: a text, a yes/no with an expression, an action as JSON, a number.
        Commit(host.Window, "WidgetField-label", "To bed");
        Commit(host.Window, "WidgetField-enabled", "clock.hour >= 18");
        Commit(host.Window, "WidgetField-action", "[{ \"type\": \"sleep\" }, \"close\"]");
        Commit(host.Window, "WidgetField-width", "140");
        Commit(host.Window, "WidgetField-tooltip", "Ends the day");
        var widget = panel.ViewModel.Widget;
        Assert.Equal("To bed", InterfaceEditing.FieldText(widget, "label"));
        Assert.Equal("clock.hour >= 18", InterfaceEditing.FieldText(widget, "enabled"));
        Assert.Equal("140", InterfaceEditing.FieldText(widget, "width"));
        Assert.StartsWith("[", InterfaceEditing.FieldText(widget, "action"));
        Assert.Contains("To bed", (string)((ListBoxItem)tree.SelectedItem!).Content!);
        Assert.DoesNotContain(Problems.Collect(host.Workspace.Current!), problem => problem.Code.StartsWith("interface.", StringComparison.Ordinal));
        // Clearing a box takes the field away.
        Commit(host.Window, "WidgetField-width", "");
        Assert.Equal("", InterfaceEditing.FieldText(panel.ViewModel.Widget, "width"));

        // Up moves it among its siblings; Remove takes it out and selects its parent.
        Press(host.Window, "WidgetUpButton");
        Assert.NotEqual(added, panel.ViewModel.SelectedPath);
        Assert.Equal("To bed", InterfaceEditing.FieldText(panel.ViewModel.Widget, "label"));
        Press(host.Window, "RemoveWidgetButton");
        Assert.Equal(before, Paths());
        Assert.Equal("", panel.ViewModel.SelectedPath);
        // The root stays: the others hang from it.
        Press(host.Window, "RemoveWidgetButton");
        Assert.Equal(before, Paths());
        Assert.Contains("first widget", FindByName<TextBlock>(host.Window, "ScreenMessage").Text);

        // Selecting a row shows that widget's fields.
        tree.SelectedItem = tree.Items.OfType<ListBoxItem>().First(item => (string)item.Tag! == "0");
        Pump();
        Assert.Equal("text", panel.ViewModel.WidgetType);
        Assert.Equal("Hello, {player.name}!", FindByName<TextBox>(host.Window, "WidgetField-text").Text);
    }

    [AvaloniaFact]
    public void TheSourceBoxReplacesTheScreenOrSaysWhyNot()
    {
        using var host = new GameTestHost();
        AddTemplate(host, "blank");
        var source = FindByName<TextBox>(host.Window, "ScreenSource");
        Assert.Contains("\"type\": \"column\"", source.Text);
        var before = host.Workspace.Current;
        source.Text = "{ \"id\": \"screen\", ";
        Press(host.Window, "ApplyScreenSourceButton");
        Assert.Same(before, host.Workspace.Current);
        Assert.Contains("not a screen yet", FindByName<TextBlock>(host.Window, "ScreenMessage").Text);

        source.Text = """{ "id": "cargo", "title": "Cargo", "replaces": "inventory", "root": { "type": "slots", "source": "inventory", "slot": { "itemId": "{id}", "selected": "held" } } }""";
        Press(host.Window, "ApplyScreenSourceButton");
        var screen = Screens(host).Single();
        Assert.Equal(("cargo", "inventory"), (screen.Id, screen.Replaces.OrNull()));
        Assert.Equal("slots", Panel(host).ViewModel.WidgetType);
        // The box shows the screen as the project keeps it.
        Assert.Equal(InterfaceEditing.ScreenText(screen), FindByName<TextBox>(host.Window, "ScreenSource").Text);
    }

    [AvaloniaFact]
    public void ThePreviewIsDrawnByTheGamesPlayer()
    {
        using var host = new GameTestHost();
        AddTemplate(host, "shop");
        var surface = FindByName<PlayerSurface>(host.Window, "ScreenPreview");
        var message = FindByName<TextBlock>(host.Window, "ScreenPreviewMessage");
        Press(host.Window, "ScreenPreviewButton");
        Assert.True(surface.FrameCount > 0, message.Text);
        Assert.StartsWith("Drawn by the game's player", message.Text);
        // A screen the game cannot draw says so under the preview.
        var frames = surface.FrameCount;
        var source = FindByName<TextBox>(host.Window, "ScreenSource");
        source.Text = """{ "id": "broken", "title": "Broken", "root": { "type": "carousel" } }""";
        Press(host.Window, "ApplyScreenSourceButton");
        Press(host.Window, "ScreenPreviewButton");
        Assert.True(surface.FrameCount > frames);
        Assert.Contains("unknown widget", message.Text);
        // The title screen previews as a card over the game.
        AddTemplate(host, "title-menu");
        Press(host.Window, "ScreenPreviewButton");
        Assert.Contains("title screen", message.Text);
    }

    [AvaloniaFact]
    public void ControlsSaveTheGamesKeysButtonsAndInputs()
    {
        using var host = new GameTestHost();
        AddTemplate(host, "journal");
        FindByName<TextBox>(host.Window, "ControlKeys-inventory").Text = "Tab, B";
        FindByName<TextBox>(host.Window, "ControlKeys-sleep").Text = "none";
        Choose(FindByName<ComboBox>(host.Window, "ControlButton-west"), "inventory");
        Choose(FindByName<ComboBox>(host.Window, "ControlButton-leftStick"), "none");
        Press(host.Window, "AddControlInputButton");
        var inputs = FindByName<StackPanel>(host.Window, "ControlInputs");
        var row = (Control)inputs.Children[0];
        FindByName<TextBox>(row, "ControlInputId").Text = "book";
        FindByName<TextBox>(row, "ControlInputLabel").Text = "Journal";
        FindByName<TextBox>(row, "ControlInputKeys").Text = "h";
        FindByName<TextBox>(row, "ControlInputAction").Text = "toggle:journal";
        FindByName<CheckBox>(row, "ControlInputHint").IsChecked = true;
        var before = host.Workspace.Current;
        Press(host.Window, "SaveControlsButton");

        var controls = InterfaceEditing.Controls(host.Workspace.Current!);
        Assert.Equal("tab, b", InterfaceEditing.KeysOf(controls, "inventory"));
        Assert.Equal("none", InterfaceEditing.KeysOf(controls, "sleep"));
        Assert.Equal("", InterfaceEditing.KeysOf(controls, "interact"));
        Assert.Equal(("inventory", "none", ""), (InterfaceEditing.GamepadOf(controls, "west"), InterfaceEditing.GamepadOf(controls, "leftStick"), InterfaceEditing.GamepadOf(controls, "south")));
        var input = controls.Inputs.Single();
        Assert.Equal(("book", "Journal", true), (input.Id, input.Label, input.Hint));
        Assert.Equal(["h"], input.Keys);
        Assert.Equal(Json.NewJString("toggle:journal"), input.Action.OrNull());
        Assert.DoesNotContain(Problems.Collect(host.Workspace.Current!), problem => problem.Code.StartsWith("interface.", StringComparison.Ordinal));
        // The boxes show what was saved, and one undo takes it all back.
        Assert.Equal("tab, b", FindByName<TextBox>(host.Window, "ControlKeys-inventory").Text);
        host.Workspace.Undo();
        Assert.Same(before, host.Workspace.Current);
        host.Workspace.Redo();

        Press(host.Window, "ResetControlsButton");
        Assert.Equal(UiControls.Default, InterfaceEditing.Controls(host.Workspace.Current!));
        Assert.Equal("", FindByName<TextBox>(host.Window, "ControlKeys-inventory").Text ?? "");
        Assert.Empty(FindByName<StackPanel>(host.Window, "ControlInputs").Children);
        // The screens stay: only the controls went.
        Assert.Single(Screens(host));
    }

    [AvaloniaFact]
    public void WidgetsAreDraggedInTheTreeAndOnThePreview()
    {
        using var host = new GameTestHost();
        var screen = AddTemplate(host, "blank");
        var model = Panel(host).ViewModel;
        model.AddWidget("text");
        model.SelectWidget("");
        model.AddWidget("layer");
        var outline = model.Outline;
        var text = outline.First(row => row.Type == "text").Path;
        var layer = outline.First(row => row.Type == "layer").Path;

        // A row dropped on the bottom half of a layer goes inside it, in one undo step.
        model.SelectWidget(text);
        model.MoveWidgetTo(layer, inside: true);
        // Taking the text out moved the layer up a row; the text is its last child now.
        Assert.True(model.WidgetInLayer);
        Assert.Equal("text", model.WidgetType);
        layer = model.Outline.First(row => row.Type == "layer").Path;
        Assert.StartsWith(layer + "/", model.SelectedPath, StringComparison.Ordinal);

        // In a layer, a drag on the preview moves the widget by its x and y.
        model.DragBy(12.4, -8);
        Assert.Equal(("12", "-8"), (model.FieldText("x"), model.FieldText("y")));
        model.DragBy(3, 3);
        Assert.Equal(("15", "-5"), (model.FieldText("x"), model.FieldText("y")));

        // Anywhere else it moves the screen from its anchor.
        model.SelectWidget("");
        Assert.False(model.WidgetInLayer);
        model.DragBy(40, 20);
        var moved = Screens(host).Single(other => other.Id == screen.Id);
        Assert.Equal((40.0, 20.0), (moved.X.OrNullable(), moved.Y.OrNullable()));

        // The root and a widget into itself stay where they are.
        model.MoveWidgetTo(layer, inside: true);
        Assert.Equal("", model.SelectedPath);
        Assert.Contains("stays where it is", model.Message);
        host.Workspace.Undo();
        Assert.Null(Screens(host).Single(other => other.Id == screen.Id).X.OrNullable());
    }
}
