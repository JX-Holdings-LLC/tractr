using System.Runtime.InteropServices;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Controls.Primitives;
using Avalonia.Headless.XUnit;
using Avalonia.Media.Imaging;
using Avalonia.VisualTree;
using Tractr.App.Game;
using Tractr.App.Hosting;
using Tractr.App.Localization;
using Tractr.App.Views;
using static Tractr.App.Tests.Ui.UiTestHelpers;

namespace Tractr.App.Tests.Game;

/// <summary>
/// What a creator meets when they press Play: the game they see in the editor. Whatever they
/// typed into a form is in it, saved or not; the whole scene is in view; and the playtest's
/// tools are in the window's header, so the game has the rest of the window.
/// </summary>
public sealed class PlayExperienceTests
{
    private static void OpenTab(GameTestHost host, EditorTab tab)
    {
        host.Surface.EditView.SelectedTab = tab;
        Pump();
    }

    private static string? TabHeader(GameTestHost host, EditorTab tab) =>
        (FindByName<TabControl>(host.Window, "EditorTabs").Items[(int)tab] as TabItem)?.Header as string;

    private static double MaxEnergy(GameTestHost host) => host.Workspace.Current!.Settings.MaxEnergy;

    /// <summary>The share of the two pictures' pixels that differ (they are the same size).</summary>
    private static double Difference(WriteableBitmap a, WriteableBitmap b)
    {
        Assert.Equal(a.PixelSize, b.PixelSize);
        using var first = a.Lock();
        using var second = b.Lock();
        var length = first.RowBytes * first.Size.Height;
        var (left, right) = (new byte[length], new byte[length]);
        Marshal.Copy(first.Address, left, 0, length);
        Marshal.Copy(second.Address, right, 0, length);
        var different = 0;
        for (var i = 0; i < length; i += 4)
        {
            if (left[i] != right[i] || left[i + 1] != right[i + 1] || left[i + 2] != right[i + 2]) different++;
        }

        return different / (length / 4.0);
    }

    [AvaloniaFact]
    public void SettingsTypedButNotSavedAreInTheGameWhenPlayIsPressed()
    {
        using var host = new GameTestHost();
        OpenTab(host, EditorTab.Settings);
        var state = FindByName<TextBlock>(host.Window, "SettingsSaveState");
        Assert.Equal(EditorStrings.Get("settings.allSaved"), state.Text);
        Assert.Equal(100, MaxEnergy(host));

        FindByName<TextBox>(host.Window, "Setting_MaxEnergy").Text = "50";
        Pump();
        // The tab and its bar say so, in words: nothing has reached the project yet.
        Assert.Equal("Settings" + EditModeView.UnsavedMark, TabHeader(host, EditorTab.Settings));
        Assert.Equal(EditorStrings.Get("settings.unsaved"), state.Text);
        Assert.Contains("notice", FindByName<Border>(host.Window, "SettingsSaveBar").Classes);
        Assert.Equal(100, MaxEnergy(host));

        // Play applies it: the game the creator plays is the one on screen.
        host.EnterPlay();
        host.Frames(2);
        Assert.Equal(EditorMode.Play, host.ViewModel.Mode);
        Assert.Equal(50, MaxEnergy(host));
        var player = host.Play.Use(game => game.State())["player"]!;
        Assert.Equal(50, player["energy"]!.GetValue<double>());

        host.ViewModel.Mode = EditorMode.Edit;
        Pump();
        Assert.Equal("Settings", TabHeader(host, EditorTab.Settings));
        Assert.Equal(EditorStrings.Get("settings.allSaved"), state.Text);
        Assert.DoesNotContain("notice", FindByName<Border>(host.Window, "SettingsSaveBar").Classes);
        // One undo step takes it back, like a Save.
        host.Workspace.Undo();
        Assert.Equal(100, MaxEnergy(host));
    }

    [AvaloniaFact]
    public void ASettingThatCannotBeAppliedKeepsTheEditorOpenOnItsTab()
    {
        using var host = new GameTestHost();
        OpenTab(host, EditorTab.Settings);
        FindByName<TextBox>(host.Window, "Setting_MaxEnergy").Text = "plenty";
        OpenTab(host, EditorTab.Map);

        host.EnterPlay();
        Assert.Equal(EditorMode.Edit, host.ViewModel.Mode);
        Assert.Null(host.Surface.PlayView);
        Assert.Equal(EditorTab.Settings, host.Surface.EditView.SelectedTab);
        Assert.Equal(EditorStrings.Format("status.fixBeforePlay", "Settings"), host.ViewModel.StatusMessage);
        Assert.Contains(Tractr.App.ViewModels.EditMode.SettingsViewModel.MaxEnergyLabel, FindByName<TextBlock>(host.Window, "SettingsMessage").Text, StringComparison.Ordinal);
        Assert.Equal(100, MaxEnergy(host));

        // Fixed, it plays.
        FindByName<TextBox>(host.Window, "Setting_MaxEnergy").Text = "80";
        host.EnterPlay();
        Assert.Equal(EditorMode.Play, host.ViewModel.Mode);
        Assert.Equal(80, MaxEnergy(host));
    }

    [AvaloniaFact]
    public void ContentTypedButNotSavedIsInTheGameWhenPlayIsPressed()
    {
        using var host = new GameTestHost();
        OpenTab(host, EditorTab.Content);
        var content = host.Surface.EditView.FindDescendantOfType<ContentEditorView>()!;
        var npc = host.Workspace.Current!.Npcs[0];
        content.ViewModel.SelectEntry("NPCs", npc.Id);
        Pump();
        FindByName<TextBox>(host.Window, "ContentField_Name").Text = "Farmer Quill";
        Pump();
        Assert.True(content.ViewModel.HasUnsavedChanges);
        Assert.Equal(npc.Name, host.Workspace.Current!.Npcs[0].Name);

        host.EnterPlay();
        Assert.Equal(EditorMode.Play, host.ViewModel.Mode);
        Assert.Equal("Farmer Quill", host.Workspace.Current!.Npcs[0].Name);
        Assert.False(content.ViewModel.HasUnsavedChanges);
    }

    [AvaloniaFact]
    public void PlayModeShowsTheWholeSceneAndRemembersTheGamesOwnView()
    {
        using var host = new GameTestHost(seed: "whole-scene");
        host.EnterPlay();
        host.Frames(3);
        var toggle = FindByName<ToggleButton>(host.Window, "WholeSceneButton");
        Assert.True(host.Play.WholeScene);
        Assert.True(toggle.IsChecked);
        Assert.Contains(EditorStrings.Get("toolbar.wholeScene"), AllVisibleText(toggle), StringComparison.Ordinal);
        Assert.Null(host.Workspace.Settings.Load().PlayGameView);
        var whole = GameTestHost.Capture(host.Window);

        // Off: the game's own zoom and camera, a different picture of the same moment.
        host.Play.WholeScene = false;
        host.Frames(2);
        Assert.False(toggle.IsChecked);
        Assert.True(host.Workspace.Settings.Load().PlayGameView);
        var game = GameTestHost.Capture(host.Window);
        Assert.True(Difference(whole, game) > 0.2, $"the two views differ ({Difference(whole, game):P0})");

        // The choice holds for the next playtest, and on again it is the whole scene again.
        host.ViewModel.Mode = EditorMode.Edit;
        Pump();
        host.EnterPlay();
        host.Frames(3);
        Assert.False(host.Play.WholeScene);
        Assert.True(Difference(game, GameTestHost.Capture(host.Window)) < 0.02);
        host.Play.WholeScene = true;
        host.Frames(2);
        Assert.Null(host.Workspace.Settings.Load().PlayGameView);
        Assert.True(Difference(whole, GameTestHost.Capture(host.Window)) < 0.02);
    }

    [AvaloniaFact]
    public void ThePlaytestsToolsAreInTheHeaderAndTheGameFillsTheWindow()
    {
        using var host = new GameTestHost();
        var presenter = FindByName<ContentControl>(host.Window, "GameHostPresenter");
        Assert.Null(host.ViewModel.HeaderTools);
        Assert.Equal(new Thickness(MainWindow.EditMargin), presenter.Margin);
        Assert.False(host.Window.IsHeaderCompact);
        Assert.Contains("F5", host.ViewModel.ModeToggleTip, StringComparison.Ordinal);

        host.EnterPlay();
        host.Frames(1);
        var toolbar = Assert.IsAssignableFrom<Control>(host.ViewModel.HeaderTools);
        Assert.Same(host.Play.Toolbar, toolbar);
        var header = FindByName<Border>(host.Window, "Header");
        foreach (var name in new[] { "RestartButton", "KeepChangesButton", "TestStatesButton", "WholeSceneButton", "DebugButton" })
        {
            var tool = FindByName<Control>(host.Window, name);
            Assert.True(tool.IsEffectivelyVisible, name);
            Assert.True(header.IsVisualAncestorOf(tool), $"{name} is in the header");
        }

        // Nothing stands between the header and the game: no toolbar row, no margin.
        Assert.Equal(default, presenter.Margin);
        Assert.True(host.Window.IsHeaderCompact);
        var surface = host.Play.Surface;
        Assert.True(surface.Bounds.Width >= host.Window.Bounds.Width - 1, $"the game is as wide as the window ({surface.Bounds.Width})");
        Assert.True(surface.Bounds.Height > host.Window.Bounds.Height - 140, $"the game has the window's height ({surface.Bounds.Height} of {host.Window.Bounds.Height})");
        Assert.Equal(1, surface.Density(surface.FrameSize()));
        Assert.Contains("F6", host.ViewModel.ModeToggleTip, StringComparison.Ordinal);
        Assert.Equal(EditorStrings.Format("status.playing", "Starter Farm"), host.ViewModel.StatusMessage);
        // The hint sits beside the buttons only where there is room for it.
        Assert.False(FindByName<TextBlock>(host.Window, "PlayHint").IsVisible);

        host.ViewModel.Mode = EditorMode.Edit;
        Pump();
        Assert.Null(host.ViewModel.HeaderTools);
        Assert.Equal(new Thickness(MainWindow.EditMargin), presenter.Margin);
        Assert.False(host.Window.IsHeaderCompact);
    }

    [AvaloniaFact]
    public void ANarrowWindowKeepsThePlaytestsToolsWhole()
    {
        using var host = new GameTestHost(760, 520);
        var logo = FindByName<Image>(host.Window, "HeaderLogo");
        Assert.True(logo.IsVisible);
        host.EnterPlay();
        host.Frames(2);
        // The ribbon makes room: every tool and the way back are inside the window.
        Assert.False(logo.IsVisible);
        foreach (var name in new[] { "RestartButton", "KeepChangesButton", "TestStatesButton", "WholeSceneButton", "DebugButton", "ModeToggle" })
        {
            var tool = FindByName<Control>(host.Window, name);
            var right = tool.TranslatePoint(new Point(tool.Bounds.Width, 0), host.Window)!.Value.X;
            Assert.True(tool.IsEffectivelyVisible && right <= host.Window.Bounds.Width, $"{name} ends at {right} of {host.Window.Bounds.Width}");
        }

        // The game still shows the whole scene in what is left.
        Assert.True(host.Play.WholeScene);
        host.ViewModel.Mode = EditorMode.Edit;
        Pump();
        Assert.True(logo.IsVisible);
    }

    [AvaloniaFact]
    public void AWideWindowShowsThePlayHintBesideTheTools()
    {
        using var host = new GameTestHost((int)PlayModeView.HintMinWindowWidth + 100, 900);
        host.EnterPlay();
        host.Frames(1);
        var hint = FindByName<TextBlock>(host.Window, "PlayHint");
        Assert.True(hint.IsEffectivelyVisible);
        Assert.Equal(EditorStrings.Get("toolbar.playHint"), hint.Text);
    }

    [AvaloniaFact]
    public void TheWelcomeToursPlayButtonGoesStraightIntoTheGame()
    {
        using var host = new GameTestHost();
        Assert.True(host.Window.ShowWelcomeIfFirstRun());
        Pump();
        var welcome = Assert.IsType<WelcomeWindow>(host.Window.OpenWelcome);
        var play = FindByName<Button>(welcome, "WelcomePlayButton");
        Assert.Contains(EditorStrings.Get("welcome.playNow"), AllVisibleText(play), StringComparison.Ordinal);

        Click(welcome, play);
        PumpUntil(() => host.Window.OpenWelcome is null, "the welcome tour closed");
        Assert.Equal(EditorMode.Play, host.ViewModel.Mode);
        Assert.NotNull(host.Surface.PlayView);
        Assert.False(host.ViewModel.ShouldShowWelcome);
    }
}
