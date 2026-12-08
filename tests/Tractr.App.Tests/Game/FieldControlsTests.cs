using Avalonia;
using Avalonia.Controls;
using Avalonia.Headless;
using Avalonia.Headless.XUnit;
using Avalonia.Input;
using Avalonia.Interactivity;
using Avalonia.Media;
using FarmEngine.Authoring.Net;
using FarmEngine.Schemas;
using Tractr.App.Game;
using static Tractr.App.Tests.Ui.UiTestHelpers;

namespace Tractr.App.Tests.Game;

/// <summary>
/// The friendlier controls over the editor's boxes: a colour swatch, a percent slider, a clock
/// picker, a range slider, a location chip, the NPC's day bar and the weather odds bar. Each
/// writes the box it wraps, and typing in the box moves it.
/// </summary>
public sealed class FieldControlsTests
{
    /// <summary>Shows <paramref name="content"/> in a window of its own so the pointer can reach it.</summary>
    private static Window Show(Control content, double width = 500, double height = 120)
    {
        var window = new Window { Width = width, Height = height, Content = content };
        window.Show();
        Pump();
        return window;
    }

    private static Point At(Window window, Control control, double x, double y) =>
        control.TranslatePoint(new Point(x, y), window) ?? throw new InvalidOperationException("Not in the window.");

    private static void Drag(Window window, Control control, double fromX, double toX, double y)
    {
        window.MouseDown(At(window, control, fromX, y), MouseButton.Left);
        window.MouseMove(At(window, control, (fromX + toX) / 2, y));
        window.MouseMove(At(window, control, toX, y));
        window.MouseUp(At(window, control, toX, y), MouseButton.Left);
        Pump();
    }

    [AvaloniaFact]
    public void AColourSwatchShowsTheBoxAndItsPickerWritesHex()
    {
        Assert.Equal(Color.Parse("#b5332a"), FieldControls.ParseHex("#B5332A"));
        Assert.Null(FieldControls.ParseHex("accent"));
        Assert.Null(FieldControls.ParseHex(""));
        Assert.Equal("#0a0b0c", FieldControls.Hex(Color.FromRgb(10, 11, 12)));

        var box = new TextBox { Name = "Tint", Text = "#ff0000" };
        var row = (StackPanel)FieldControls.Colour(box, "Tint");
        var swatch = Assert.IsType<Button>(row.Children[0]);
        Assert.Equal("Tint_Swatch", swatch.Name);
        var chip = Assert.IsType<Border>(swatch.Content);
        Assert.Equal(Colors.Red, ((ISolidColorBrush)chip.Background!).Color);
        box.Text = "accent";
        Pump();
        Assert.Null(chip.Background);

        Color? picked = null;
        var picker = (StackPanel)FieldControls.ColourPicker(Colors.Gray, "Tint", colour => picked = colour);
        var palette = picker.Children.OfType<WrapPanel>().Single();
        Assert.Equal(FieldControls.Palette.Length, palette.Children.Count);
        palette.Children.OfType<Button>().First().RaiseEvent(new RoutedEventArgs(Button.ClickEvent));
        Assert.Equal(Color.Parse(FieldControls.Palette[0]), picked);
    }

    [AvaloniaFact]
    public void AChanceSliderWritesTheShareAndShowsThePercent()
    {
        var box = new TextBox { Name = "Ladder", Text = "0.25" };
        var row = (StackPanel)FieldControls.Chance(box, "Ladder chance", 0.02, 1);
        var slider = row.Children.OfType<Slider>().Single();
        Assert.Equal((2.0, 100.0, 25.0), (slider.Minimum, slider.Maximum, slider.Value));
        Assert.Equal("25%", row.Children.OfType<TextBlock>().Single().Text);
        slider.Value = 40;
        Pump();
        Assert.Equal("0.4", box.Text);
        box.Text = "0.075";
        Pump();
        Assert.Equal("7.5%", row.Children.OfType<TextBlock>().Single().Text);
    }

    [AvaloniaFact]
    public void AClockPickerChoosesAMinuteAndReadsOneItHasNoEntryFor()
    {
        Assert.Equal(105, FieldControls.ClockMinutes().Count());
        var box = new TextBox { Name = "Opens", Text = "480" };
        var row = (StackPanel)FieldControls.Clock(box, "Opens");
        var picker = row.Children.OfType<ComboBox>().Single();
        Assert.Equal("Opens_Clock", picker.Name);
        Assert.Equal("8:00 AM", (picker.SelectedItem as ComboBoxItem)?.Content);
        picker.SelectedItem = picker.Items.OfType<ComboBoxItem>().Single(item => (int)item.Tag! == 1500);
        Assert.Equal("1500", box.Text);
        box.Text = "487";
        Pump();
        Assert.Null(picker.SelectedItem);
        Assert.Equal("8:07 AM", picker.PlaceholderText);
    }

    [AvaloniaFact]
    public void ARangeSliderMovesBothEndsAndKeepsThemInOrder()
    {
        var from = new TextBox { Name = "YieldMin", Text = "1" };
        var to = new TextBox { Name = "YieldMax", Text = "3" };
        var range = (StackPanel)FieldControls.Range(from, to, "Yield", 0, null, integer: true);
        var slider = range.Children.OfType<RangeSlider>().Single();
        Assert.Equal((1.0, 3.0, 10.0), (slider.Lower, slider.Upper, slider.Maximum));

        // Typing past the slider's end stretches it.
        to.Text = "40";
        Pump();
        Assert.Equal((40.0, 60.0), (slider.Upper, slider.Maximum));
        to.Text = "3";
        Pump();

        var window = Show(range);
        slider.Focus();
        slider.RaiseEvent(new KeyEventArgs { RoutedEvent = InputElement.KeyDownEvent, Key = Key.Right });
        Assert.Equal(("1", "4"), (from.Text, to.Text));
        slider.RaiseEvent(new KeyEventArgs { RoutedEvent = InputElement.KeyDownEvent, Key = Key.Left, KeyModifiers = KeyModifiers.Shift });
        Assert.Equal("0", from.Text);

        // Dragging the low thumb past the high one stops at it.
        var track = slider.Bounds.Width - 14;
        Drag(window, slider, 7, 7 + track, slider.Bounds.Height / 2);
        Assert.Equal(from.Text, to.Text);
        window.Close();
    }

    [AvaloniaFact]
    public void ALocationIsAChipWithTheExactTileFoldedAway()
    {
        var x = new TextBox { Name = "X", Text = "3" };
        var y = new TextBox { Name = "Y", Text = "4" };
        var scene = "Farm";
        Action? redraw = null;
        var pick = new Button { Content = "Pick on map" };
        var location = (StackPanel)FieldControls.Location("Spot", () => scene, x, y, pick, show => redraw = show);
        var chip = FindByName<TextBlock>(Show(location), "Spot_Chip");
        Assert.Equal("Farm · tile 3, 4", chip.Text);
        Assert.False(FindByName<Expander>(location, "Spot_Exact").IsExpanded);
        x.Text = "7";
        Pump();
        Assert.Equal("Farm · tile 7, 4", chip.Text);
        scene = "Town";
        redraw!();
        Pump();
        Assert.Equal("Town · tile 7, 4", chip.Text);
        y.Text = "";
        Pump();
        Assert.Equal("Town · no tile yet", chip.Text);

        // With nothing to pick from, the exact tile is open.
        var open = (StackPanel)FieldControls.Location("Open", () => "", new TextBox { Text = "1" }, new TextBox { Text = "2" }, pick: null);
        Assert.True(FindByName<Expander>(open, "Open_Exact").IsExpanded);
    }

    [AvaloniaFact]
    public void DraggingADayBlockMovesItsTimeBetweenItsNeighbours()
    {
        var morning = new TextBox { Text = "480" };
        var noon = new TextBox { Text = "720" };
        var evening = new TextBox { Text = "1080" };
        var day = new DayTimeline { Width = 1200 };
        day.Add(morning, () => "Farm");
        day.Add(noon, () => "Town");
        day.Add(evening, () => "Home");
        var picked = -1;
        day.EntryPicked += (_, index) => picked = index;
        var window = Show(day, 1240);

        // 1200 px for 1200 minutes from 6:00 AM: a pixel is a minute.
        Drag(window, day, (720 - 360) + 5, (900 - 360) + 5, 30);
        Assert.Equal((1, "900"), (picked, noon.Text));
        // It cannot pass the entry after it.
        Drag(window, day, (900 - 360) + 5, (1300 - 360) + 5, 30);
        Assert.Equal("1080", noon.Text);
        window.Close();
    }

    [AvaloniaFact]
    public void DraggingTheLineBetweenTwoWeathersTradesTheirOdds()
    {
        var sun = new TextBox { Text = "6" };
        var rain = new TextBox { Text = "3" };
        var storm = new TextBox { Text = "1" };
        var bar = new OddsBar([("Sun", sun), ("Rain", rain), ("Storm", storm)]) { Width = 400 };
        var window = Show(bar);

        // Sun ends at 60%; moving that line to 30% gives rain what sun lost, and storm keeps its 1.
        Drag(window, bar, 240, 120, 10);
        Assert.Equal(("3", "6", "1"), (sun.Text, rain.Text, storm.Text));
        window.Close();
    }

    // ---- In the editor ----

    private static void OpenEntry(GameTestHost host, string category, string id)
    {
        FindByName<TabControl>(host.Window, "EditorTabs").SelectedIndex = 1;
        Pump();
        FindByName<ContentEditorView>(host.Window, "ContentEditorView").ViewModel.SelectEntry(category, id);
        Pump();
    }

    private static void Press(GameTestHost host, string name)
    {
        FindByName<Button>(host.Window, name).RaiseEvent(new RoutedEventArgs(Button.ClickEvent));
        Pump();
    }

    [AvaloniaFact]
    public void AnNpcFormHasTabsAPlaceChipAndADayBar()
    {
        using var host = new GameTestHost();
        var npc = host.Workspace.Current!.Npcs[0];
        OpenEntry(host, "NPCs", npc.Id);
        var tabs = FindByName<TabControl>(host.Window, "ContentTabs");
        Assert.Equal(["Basic", "Looks", "Movement", "Talk"], tabs.Items.OfType<TabItem>().Select(tab => (string)tab.Header!));
        Assert.Contains($"tile {npc.X}, {npc.Y}", FindByName<TextBlock>(host.Window, "ContentLocation_X_Chip").Text, StringComparison.Ordinal);

        Press(host, "ContentAdd_Schedule");
        Assert.NotNull(FindByName<DayTimeline>(host.Window, "ContentDay_Schedule"));
        var clock = FindByName<ComboBox>(host.Window, "ContentField_Schedule_0_Minute_Clock");
        clock.SelectedItem = clock.Items.OfType<ComboBoxItem>().Single(item => (int)item.Tag! == 540);
        Pump();
        Assert.Equal("540", FindByName<TextBox>(host.Window, "ContentField_Schedule_0_Minute").Text);
        FindByName<TextBox>(host.Window, "ContentField_X").Text = "9";
        Press(host, "SaveContentButton");
        var saved = host.Workspace.Current!.Npcs.Single(existing => existing.Id == npc.Id);
        Assert.Equal((540.0, 9.0), (saved.Schedule.OrEmpty()[0].Minute, saved.X));
    }

    [AvaloniaFact]
    public void ACropsYieldIsOneRangeAndItsMutationChanceASlider()
    {
        using var host = new GameTestHost();
        FindByName<TabControl>(host.Window, "EditorTabs").SelectedIndex = 1;
        Pump();
        FindByName<ContentEditorView>(host.Window, "ContentEditorView").ViewModel.SelectCategory("Crops");
        Pump();
        Press(host, "AddContentButton");
        var range = FindByName<RangeSlider>(host.Window, "ContentField_YieldMin_Range");
        Assert.Equal("Yield", Avalonia.Automation.AutomationProperties.GetName(range));
        FindByName<TextBox>(host.Window, "ContentField_YieldMin").Text = "2";
        FindByName<TextBox>(host.Window, "ContentField_YieldMax").Text = "5";
        FindByName<Slider>(host.Window, "ContentField_MutationChance_Slider").Value = 12;
        Pump();
        Assert.Equal("0.12", FindByName<TextBox>(host.Window, "ContentField_MutationChance").Text);
        Press(host, "SaveContentButton");
        var crop = host.Workspace.Current!.CustomCrops.OrEmpty()[^1];
        Assert.Equal((2.0, 5.0, 0.12), (crop.YieldMin, crop.YieldMax, crop.MutationChance.OrNullable()));
    }

    [AvaloniaFact]
    public void SettingsShowsOneSectionAtATimeAndWhichSystemsAreOff()
    {
        using var host = new GameTestHost();
        FindByName<TabControl>(host.Window, "EditorTabs").SelectedIndex = 3;
        Pump();
        var sections = FindByName<ListBox>(host.Window, "SettingsSections");
        var items = sections.Items.OfType<ListBoxItem>().ToList();
        Assert.Equal("All settings", items[0].Content);
        var mine = items.Single(item => ((string)item.Content!).StartsWith("Mine", StringComparison.Ordinal));
        Assert.Matches("^Mine · (on|off)$", (string)mine.Content!);

        // Every section shows until one is chosen; then that one alone.
        var groups = Enumerable.Range(0, items.Count - 1).Select(index => FindByName<StackPanel>(host.Window, $"SettingsGroup_{index}")).ToList();
        Assert.All(groups, group => Assert.True(group.IsVisible));
        sections.SelectedItem = mine;
        Pump();
        Assert.Single(groups, group => group.IsVisible);
        Assert.True(FindByName<TextBox>(host.Window, "Mine_EntranceX").FindAncestorOfType<StackPanel>(name: "SettingsGroup_" + groups.FindIndex(group => group.IsVisible)) is not null);
        sections.SelectedItem = items[0];
        Pump();
        Assert.All(groups, group => Assert.True(group.IsVisible));

        // The weather of each season is a bar beside its weights.
        Assert.NotNull(FindByName<OddsBar>(host.Window, "WeatherOdds_spring"));
    }
}

internal static class AncestorExtensions
{
    /// <summary>The nearest ancestor of type <typeparamref name="T"/> named <paramref name="name"/>.</summary>
    public static T? FindAncestorOfType<T>(this Control control, string name)
        where T : Control
    {
        for (var parent = control.Parent; parent is not null; parent = parent.Parent)
        {
            if (parent is T found && found.Name == name) return found;
        }

        return null;
    }
}
