using System.Globalization;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Controls.Primitives;
using Avalonia.Layout;
using FarmEngine.Interop;

namespace Tractr.App.Game;

/// <summary>
/// Playtest debug drawer: money, energy, skip day, +1 hour, season, items, teleport, flags, and
/// "Why": the rule trace and script errors.
/// These bypass the command log ON PURPOSE (creator tooling, not gameplay) through
/// <see cref="RustPlayer.Debug"/>.
/// </summary>
internal static class DebugDrawer
{
    public static Control Build(PlayModeView view, PlayerSummary summary, Action onClose)
    {
        void Act(object action, string message)
        {
            try
            {
                view.Use(player => player.Debug(action));
                view.ShowToast(new ToastMessage(message, ToastKind.Success));
            }
            catch (FarmFfiException ex)
            {
                view.ShowToast(new ToastMessage(ex.Message, ToastKind.Error));
            }

            view.RebuildDebug();
        }

        var stack = new StackPanel { Spacing = 10 };
        var header = new Grid { ColumnDefinitions = new ColumnDefinitions("*,Auto") };
        header.Children.Add(Ui.Text("Playtest Debug", "h2"));
        var close = Ui.Button(Ui.Icon("IconClose", 12), onClose, "subtle");
        close.Name = "DebugCloseButton";
        Avalonia.Automation.AutomationProperties.SetName(close, "Close debug panel");
        ToolTip.SetTip(close, "Close debug panel");
        close.Padding = new Thickness(6);
        Grid.SetColumn(close, 1);
        header.Children.Add(close);
        if (!string.IsNullOrEmpty(summary.WeekdayName)) stack.Children.Add(Ui.Text(summary.WeekdayName, "muted"));

        var quick = new UniformGrid { Columns = 2 };
        void Quick(string name, string label, object action, string message)
        {
            var button = Ui.Button(label, () => Act(action, message), "tool");
            button.Name = name;
            button.HorizontalAlignment = HorizontalAlignment.Stretch;
            button.Margin = new Thickness(0, 0, 4, 4);
            quick.Children.Add(button);
        }

        Quick("DebugAddMoney", "+$500", new { type = "addMoney", amount = 500 }, "+$500");
        Quick("DebugFullEnergy", "Full energy", new { type = "fullEnergy" }, "Energy restored");
        Quick("DebugSkipDay", "Skip day", new { type = "skipDay" }, "Advanced one day");
        Quick("DebugAddHour", "+1 hour", new { type = "addMinutes", minutes = 60 }, "+1 hour");
        stack.Children.Add(quick);

        stack.Children.Add(Ui.Text("SEASON", "section"));
        var seasons = new WrapPanel { Name = "DebugSeasons" };
        foreach (var season in summary.Seasons)
        {
            var button = Ui.Button(season.Name.Length > 3 ? season.Name[..3] : season.Name, () => Act(new { type = "setSeason", season = season.Id }, $"Season: {season.Name}"), "tool", "small");
            button.Margin = new Thickness(0, 0, 4, 4);
            if (summary.Season == season.Id)
            {
                button.Classes.Add("accent");
            }

            seasons.Children.Add(button);
        }

        stack.Children.Add(seasons);

        stack.Children.Add(Ui.Text("GIVE 5 OF FIRST SEED / MATERIAL", "section"));
        var give = new UniformGrid { Columns = 2 };
        void Give(string name, string label, string type, string message)
        {
            var button = Ui.Button(label, () => Act(new { type = "giveFirst", itemType = type }, message), "tool");
            button.Name = name;
            button.HorizontalAlignment = HorizontalAlignment.Stretch;
            button.Margin = new Thickness(0, 0, 4, 0);
            give.Children.Add(button);
        }

        Give("DebugGiveSeeds", "Seeds ×5", "seed", "Seeds granted");
        Give("DebugGiveMaterials", "Materials ×5", "material", "Materials granted");
        stack.Children.Add(give);

        stack.Children.Add(Ui.Text("TELEPORT", "section"));
        var scenes = new WrapPanel { Name = "DebugScenes" };
        foreach (var scene in summary.Scenes)
        {
            var button = Ui.Button(scene.Name, () => Act(new { type = "teleport", sceneId = scene.Id }, $"Teleported to {scene.Name}"), "tool", "small");
            button.Margin = new Thickness(0, 0, 4, 4);
            if (summary.SceneId == scene.Id)
            {
                button.Classes.Add("accent");
            }

            scenes.Children.Add(button);
        }

        stack.Children.Add(scenes);

        stack.Children.Add(Ui.Text("SET FLAG", "section"));
        var flagBox = new TextBox { Name = "DebugFlagName", PlaceholderText = "flag-name", MinWidth = 150, FontSize = 12.5 };
        var set = Ui.Button("Set", () =>
        {
            var flag = flagBox.Text?.Trim();
            if (string.IsNullOrEmpty(flag))
            {
                return;
            }

            Act(new { type = "setFlag", flag }, $"Flag \"{flag}\" set");
        }, "accent", "small");
        set.Name = "DebugSetFlag";
        var flagRow = new Grid { ColumnDefinitions = new ColumnDefinitions("*,Auto") };
        flagRow.Children.Add(flagBox);
        set.Margin = new Thickness(6, 0, 0, 0);
        Grid.SetColumn(set, 1);
        flagRow.Children.Add(set);
        stack.Children.Add(flagRow);

        AddWhy(stack, view, Act);

        var status = Ui.Wrapped(
            string.Create(CultureInfo.InvariantCulture, $"Day {summary.Day:0} · {summary.TimeText} · tick {summary.Tick:0} · {summary.SceneId} ({summary.X:0.00}, {summary.Y:0.00}) · ${summary.Money:0} · seed {summary.Seed}"),
            "muted", "small");
        status.Name = "DebugStatus";
        stack.Children.Add(status);

        // The title and its close button stay put while the rest scrolls.
        var panel = new DockPanel();
        header.Margin = new Thickness(0, 0, 0, 10);
        DockPanel.SetDock(header, Dock.Top);
        panel.Children.Add(header);
        panel.Children.Add(new ScrollViewer { Content = stack, MaxHeight = 490 });

        return new Border
        {
            Name = "DebugDrawer",
            Width = 300,
            Child = panel,
            HorizontalAlignment = HorizontalAlignment.Right,
            VerticalAlignment = VerticalAlignment.Bottom,
            Margin = new Thickness(12),
        }.WithClasses("debug");
    }

    private const int ShownTraceEntries = 40;

    /// <summary>
    /// "Why": the rule trace (why an event fired or did not, what changed a variable, what a
    /// script decided) and the errors of the game's scripts and packs, newest first.
    /// </summary>
    private static void AddWhy(StackPanel stack, PlayModeView view, Action<object, string> act)
    {
        PlayerTrace trace;
        IReadOnlyList<string> errors;
        try
        {
            trace = view.Use(player => player.Trace());
            errors = view.Use(player => player.PluginErrors());
        }
        catch (FarmFfiException)
        {
            return;
        }

        stack.Children.Add(Ui.Text("WHY", "section"));
        var buttons = new WrapPanel();
        var toggle = Ui.Button(
            trace.On ? "Stop tracing" : "Trace rules",
            () => act(new { type = "trace", on = !trace.On }, trace.On ? "Tracing stopped" : "Tracing rules: play, then Refresh"),
            "tool",
            "small");
        toggle.Name = "DebugTraceToggle";
        toggle.Margin = new Thickness(0, 0, 4, 4);
        if (trace.On)
        {
            toggle.Classes.Add("accent");
        }

        buttons.Children.Add(toggle);
        var refresh = Ui.Button("Refresh", view.RebuildDebug, "tool", "small");
        refresh.Name = "DebugTraceRefresh";
        refresh.Margin = new Thickness(0, 0, 4, 4);
        buttons.Children.Add(refresh);
        if (trace.Entries.Count > 0)
        {
            var clear = Ui.Button("Clear", () => act(new { type = "clearTrace" }, "Trace cleared"), "tool", "small");
            clear.Name = "DebugTraceClear";
            clear.Margin = new Thickness(0, 0, 4, 4);
            buttons.Children.Add(clear);
        }

        stack.Children.Add(buttons);

        var list = new StackPanel { Name = "DebugTrace", Spacing = 6 };
        if (!trace.On && trace.Entries.Count == 0)
        {
            list.Children.Add(Ui.Wrapped("Turn tracing on to see why events fire or stay quiet, what changes a variable and what scripts decide. It does not change the game.", "muted", "small"));
        }
        else if (trace.Entries.Count == 0)
        {
            list.Children.Add(Ui.Wrapped("Nothing yet. Play on, then Refresh.", "muted", "small"));
        }

        foreach (var entry in trace.Entries.Reverse().Take(ShownTraceEntries))
        {
            list.Children.Add(Ui.Wrapped(TraceLine(entry), "small"));
            foreach (var detail in entry.Details ?? [])
            {
                var mark = detail.Ok switch { true => "✓ ", false => "✗ ", null => "· " };
                var line = Ui.Wrapped(mark + detail.Text, "muted", "small");
                line.Margin = new Thickness(10, -4, 0, 0);
                list.Children.Add(line);
            }
        }

        stack.Children.Add(list);

        if (errors.Count > 0)
        {
            stack.Children.Add(Ui.Text("SCRIPT ERRORS", "section"));
            var problems = new StackPanel { Name = "DebugScriptErrors", Spacing = 6 };
            foreach (var error in errors.Reverse().Take(10))
            {
                problems.Children.Add(Ui.Wrapped(error, "small"));
            }

            stack.Children.Add(problems);
        }
    }

    /// <summary>"Day 2 7:30 · vane-raised changed from not set to true (by action raise-vane) ×3".</summary>
    internal static string TraceLine(PlayerTraceEntry entry)
    {
        var text = string.Create(
            CultureInfo.InvariantCulture,
            $"Day {entry.Day} {entry.Minute / 60}:{entry.Minute % 60:00} · {entry.Summary}");
        if (!string.IsNullOrEmpty(entry.Cause))
        {
            text += $" (by {entry.Cause})";
        }

        return entry.Count > 1 ? string.Create(CultureInfo.InvariantCulture, $"{text} ×{entry.Count}") : text;
    }
}
