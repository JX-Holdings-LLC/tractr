using Avalonia.Controls;
using Avalonia.Headless.XUnit;
using Avalonia.Interactivity;
using FarmEngine.Authoring;
using FarmEngine.Authoring.Net;
using FarmEngine.Schemas;
using Tractr.App.Game;
using Tractr.App.Tests.ViewModels;
using Tractr.App.ViewModels.EditMode;
using static Tractr.App.Tests.Ui.UiTestHelpers;

namespace Tractr.App.Tests.Game;

/// <summary>
/// The Story window: the linked story graph (callers, unreachable places, the conditions behind
/// answers), the scene timeline with its step form, the stage drawn by the game's player and
/// the rehearsal of every branch.
/// </summary>
public sealed class StoryWindowTests
{
    /// <summary>
    /// A fair with a question: staying gives a coin every time it is played (a reward the
    /// rehearsal must catch), and a step after the end that no play reaches.
    /// </summary>
    private const string Script = """
        === cutscene fair
        @name The fair
        : Welcome to the fair. #line:welcome
        ? Will you stay? #line:ask
        * Stay -> stay #line:yes
        * Go home -> leave #line:no
        @label stay
        > {"type":"outcomes","outcomes":[{"type":"giveMoney","amount":10}]}
        @label leave
        : Good night. #line:night
        > {"type":"end"}
        : Nobody hears this. #line:lost
        """;

    private static TestWorkspace WithFair()
    {
        var test = new TestWorkspace();
        var result = AuthoringTools.ApplyScript(test.Project, Script.Replace("\r\n", "\n", StringComparison.Ordinal));
        Assert.True(result.Ok, string.Join("\n", result.Errors));
        test.Workspace.Apply(result.Edit!);
        return test;
    }

    private static void Press(Control root, string name)
    {
        FindByName<Button>(root, name).RaiseEvent(new RoutedEventArgs(Button.ClickEvent));
        Pump();
    }

    private static Cutscene Fair(TestWorkspace test) => StoryTools.Cutscene(test.Project, "fair")!;

    [Fact]
    public void TheGraphShowsCallersAndWhatNothingLeadsTo()
    {
        using var test = WithFair();
        var story = new StoryViewModel(test.Workspace);
        var npc = test.Project.Npcs.First(candidate => !candidate.Dialogue.IsEmpty);
        var first = StoryTools.DialogueNode(npc.Id, npc.Dialogue.Head.Id);
        Assert.Contains(story.Graph.Nodes, node => node.Id == first);

        // The first dialogue is called by talking to its NPC.
        story.SelectNode(first);
        Assert.Contains(story.Callers, caller => caller.How == "talk" && caller.Title == npc.Name);
        Assert.Equal(npc.Dialogue.Head.Options.Length, story.Answers.Count);

        // Nothing starts the fair: it is listed, and Problems says so too.
        Assert.Contains(story.Unreachable, node => node.Ref == "fair");
        Assert.Contains(Problems.Collect(test.Project), problem => problem.Code == "cutscene.neverStarted");

        // One NPC's part of the story is smaller than the whole and holds its dialogues.
        var whole = story.Shown.Nodes.Length;
        story.Focus = npc.Id;
        Assert.True(story.Shown.Nodes.Length < whole);
        Assert.Contains(story.Shown.Nodes, node => node.Id == first);
        story.Retire();
    }

    [Fact]
    public void StepsAreEditedOnTheTimelineOneUndoStepEach()
    {
        using var test = WithFair();
        var story = new StoryViewModel(test.Workspace);
        story.SelectCutscene("fair");
        var timeline = story.Timeline!;
        Assert.Equal(["Lines", "Logic"], timeline.Tracks.Select(track => track.Name));
        Assert.Equal([5], timeline.Unreachable);

        story.SelectStep(0);
        Assert.Contains(story.Fields, field => field.Key == "Text" && field.Value == "Welcome to the fair.");
        Assert.True(story.SetField("Text", "Welcome back."));
        Assert.Equal("Welcome back.", Fair(test).Steps[0].Text!.Value);
        Assert.False(story.SetField("Seconds", "soon"));
        Assert.Contains("not a number", story.Message);

        // A new step goes after the selected one and is selected.
        story.AddStep(CutsceneStepTypes.Wait);
        Assert.Equal(1, story.SelectedStep);
        Assert.Equal(CutsceneStepTypes.Wait, Fair(test).Steps[1].Type);
        story.MoveStep(1);
        Assert.Equal((2, CutsceneStepTypes.Wait), (story.SelectedStep, Fair(test).Steps[2].Type));
        story.RemoveStep();
        Assert.Equal(6, Fair(test).Steps.Length);

        // Each was one undo step.
        test.Workspace.Undo();
        test.Workspace.Undo();
        test.Workspace.Undo();
        test.Workspace.Undo();
        Assert.Equal("Welcome to the fair.", Fair(test).Steps[0].Text!.Value);
        Assert.Equal(6, Fair(test).Steps.Length);

        // The stage of a step behind a question is reached by the answers that lead there.
        story.SelectStep(4);
        Assert.Equal(("fair", 4), (story.Stage()!.CutsceneId, story.Stage()!.Step));
        story.SelectStep(2);
        Assert.Equal([0], story.Stage()!.Choices);
        story.Retire();
    }

    [Fact]
    public void AClipDraggedOnTheTimelineMovesItsStepOrChangesHowLongItLasts()
    {
        using var test = WithFair();
        var story = new StoryViewModel(test.Workspace);
        story.SelectCutscene("fair");
        var first = Fair(test).Steps[0].Text!.Value;

        // Dropped after two others: it is the third step, selected, in one undo step.
        story.MoveStepTo(0, 2);
        Assert.Equal((2, first), (story.SelectedStep, Fair(test).Steps[2].Text!.Value));
        test.Workspace.Undo();
        Assert.Equal(first, Fair(test).Steps[0].Text!.Value);

        // Only a step that lasts its own seconds has an end to drag.
        Assert.True(StoryViewModel.HasSeconds(CutsceneStepTypes.Wait));
        Assert.False(StoryViewModel.HasSeconds(CutsceneStepTypes.Say));
        story.SelectStep(0);
        story.AddStep(CutsceneStepTypes.Wait);
        Assert.True(story.SetSeconds(1, 2.46));
        Assert.Equal(2.5, Fair(test).Steps[1].Seconds.OrNullable());
        Assert.Equal(2.5, story.Timeline!.Clips.Single(clip => clip.Step == 1).Duration);
        story.Retire();
    }

    [Fact]
    public void ARehearsalPlaysEveryBranchAndFindsARewardGivenTwice()
    {
        using var test = WithFair();
        var story = new StoryViewModel(test.Workspace);
        story.SelectCutscene("fair");
        Assert.True(story.Rehearse(), story.Message);
        var rehearsal = story.Rehearsal!;
        Assert.Equal(["Stay", "Go home"], rehearsal.Paths.Select(path => path.Title));
        Assert.All(rehearsal.Paths, path => Assert.Equal("ended", path.Outcome));
        Assert.Equal(10, rehearsal.Paths[0].Changes.Money);
        Assert.True(rehearsal.Paths[0].Skipped!.Same);
        Assert.Contains("again", StoryViewModel.DescribePath(rehearsal.Paths[0]));
        Assert.Contains(rehearsal.Findings, finding => !finding.Error && finding.Kind == "rewardsAgain");
        Assert.Contains("1 to look at", story.Message);

        // The stage follows the selected play's answers.
        story.SelectPath(1);
        story.SelectStep(4);
        Assert.Equal([1], story.Stage()!.Choices);

        // Guarding the reward with a flag fixes it; the edit clears the old rehearsal.
        var guarded = Script
            .Replace("@label stay\n", "@label stay\n> jump leave if flag stayed\n", StringComparison.Ordinal)
            .Replace("""{"type":"giveMoney","amount":10}""", """{"type":"giveMoney","amount":10},{"type":"setFlag","flagName":"stayed"}""", StringComparison.Ordinal);
        var result = AuthoringTools.ApplyScript(test.Project, guarded.Replace("\r\n", "\n", StringComparison.Ordinal));
        Assert.True(result.Ok, string.Join("\n", result.Errors));
        test.Workspace.Apply(result.Edit!);
        Assert.Null(story.Rehearsal);
        Assert.True(story.Rehearse(), story.Message);
        Assert.Empty(story.Rehearsal!.Findings);
        Assert.Contains("gives its rewards once", story.Message);
        story.Retire();
    }

    [AvaloniaFact]
    public void TheWindowLinksTheGraphTheTimelineAndTheStage()
    {
        using var test = WithFair();
        var following = test.Workspace.ProjectChangedHandlerCount;
        var window = new StoryWindow(test.Workspace, cutsceneId: "fair");
        window.Show();
        Pump();
        try
        {
            // Opened on a cutscene: the scene tab, with its steps as clips on the timeline.
            Assert.Equal(1, FindByName<TabControl>(window, "StoryTabs").SelectedIndex);
            Assert.Equal("fair", (FindByName<ComboBox>(window, "StoryCutscene").SelectedItem as ComboBoxItem)?.Tag);
            Assert.Equal(6, FindByName<Canvas>(window, "SceneTimeline").Children.OfType<Button>().Count());
            Assert.Equal(0.45, FindByName<Button>(window, "SceneClip5").Opacity);

            // Selecting a clip shows its form; committing a field edits the project.
            Press(window, "SceneClip0");
            Assert.Equal("Welcome to the fair.", FindByName<TextBox>(window, "StepFieldText").Text);
            var label = FindByName<TextBox>(window, "StepFieldLabel");
            label.Text = "opening";
            label.RaiseEvent(new Avalonia.Input.KeyEventArgs { RoutedEvent = Avalonia.Input.InputElement.KeyDownEvent, Key = Avalonia.Input.Key.Enter });
            Pump();
            Assert.Equal("opening", Fair(test).Steps[0].Label!.Value);
            Assert.Equal("opening", FindByName<TextBox>(window, "StepFieldLabel").Text);

            // The stage is drawn by the game's player at the selected step.
            var stage = FindByName<PlayerSurface>(window, "StagePreview");
            var message = FindByName<TextBlock>(window, "StageMessage");
            Press(window, "SceneClip2");
            Press(window, "ShowStageButton");
            Assert.True(stage.FrameCount > 0, message.Text);
            Assert.StartsWith("Step 3 as the game's player draws it, after answers 1", message.Text);

            // Rehearse lists every play and what to fix.
            Press(window, "RehearseButton");
            Assert.Equal(2, FindByName<StackPanel>(window, "RehearsalPlays").Children.OfType<Button>().Count());
            Assert.Contains("1 to look at", FindByName<TextBlock>(window, "StoryMessage").Text);
            var frames = stage.FrameCount;
            Press(window, "RehearsalPlay1");
            Assert.True(stage.FrameCount > frames);
            Assert.Contains("after answers 2", message.Text);

            // The graph tab marks the cutscene nothing starts and lists it.
            FindByName<TabControl>(window, "StoryTabs").SelectedIndex = 0;
            Pump();
            var node = FindByName<Button>(window, "StoryNode_cutscene_fair");
            Assert.Equal(2, node.BorderThickness.Left);
            Assert.Contains("Nothing leads to (1)", AllVisibleText(window));
            Assert.Contains("Nothing leads here.", AllVisibleText(window));
        }
        finally
        {
            window.Close();
        }

        // A closed window lets go of the project.
        Assert.Equal(following, test.Workspace.ProjectChangedHandlerCount);
    }

    [AvaloniaFact]
    public void TheContentTabOpensTheStoryWindow()
    {
        using var host = new GameTestHost();
        FindByName<TabControl>(host.Window, "EditorTabs").SelectedIndex = 1;
        Pump();
        var button = TryFindByName<Button>(host.Window, "StoryButton");
        Assert.NotNull(button);
    }
}
