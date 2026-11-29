using Avalonia.Automation;
using Avalonia.Controls;
using FarmEngine.Authoring;
using FarmEngine.Authoring.Net;
using FarmEngine.Schemas;
using Tractr.App.Projects;

namespace Tractr.App.Game;

/// <summary>
/// The Interface tab's controls section: the keys and gamepad buttons the game starts with, and
/// inputs of the game's own (a key or button that opens a screen, runs a creator action or
/// sends an engine command). <see cref="InterfaceEditing"/> builds the controls; Save controls
/// applies them as one undo step and Reset to built-in controls removes them. The player can
/// still rebind the built-in actions in the game's Settings.
/// </summary>
public sealed class ControlsEditorPanel : StackPanel
{
    private sealed record InputRow(TextBox Id, TextBox Label, TextBox Keys, ComboBox Button, TextBox Action, CheckBox Hint, Control Control);

    private readonly ProjectWorkspace _workspace;
    private readonly Dictionary<string, TextBox> _keys = [];
    private readonly Dictionary<string, ComboBox> _buttons = [];
    private readonly StackPanel _inputs = new() { Name = "ControlInputs", Spacing = 6 };
    private readonly List<InputRow> _rows = [];
    private readonly TextBlock _message = Ui.Wrapped("", "muted", "small");

    public ControlsEditorPanel(ProjectWorkspace workspace)
    {
        _workspace = workspace ?? throw new ArgumentNullException(nameof(workspace));
        Name = "ControlsEditor";
        Spacing = 8;
        _message.Name = "ControlsMessage";
        Children.Add(Ui.Text("CONTROLS", "section"));
        Children.Add(Ui.Wrapped("The keys and buttons your game starts with. Leave a box empty to keep the built-in key; write none to leave an action without one. Players can still change the built-in actions in the game's Settings.", "muted", "small"));

        Children.Add(Ui.Text("Keyboard (key names separated by commas: e, space, tab, arrowup, f1)", "muted", "small"));
        var keys = new WrapPanel();
        foreach (var action in UiControlActions.All)
        {
            var box = new TextBox { Name = "ControlKeys-" + action, Width = 120, PlaceholderText = InterfaceEditing.BuiltinKeys(action) };
            AutomationProperties.SetName(box, $"Keys for {action}");
            _keys[action] = box;
            var label = Ui.Text(action, "small");
            label.Width = 76;
            keys.Children.Add(Ui.HStack(4, label, box));
        }

        Children.Add(keys);

        Children.Add(Ui.Text("Gamepad", "muted", "small"));
        var buttons = new WrapPanel();
        foreach (var button in UiGamepadButtons.All)
        {
            var box = new ComboBox { Name = "ControlButton-" + button, MinWidth = 120 };
            AutomationProperties.SetName(box, $"Action of the {button} button");
            box.Items.Add(new ComboBoxItem { Content = "(built-in)", Tag = "" });
            box.Items.Add(new ComboBoxItem { Content = "none", Tag = "none" });
            foreach (var action in UiControlActions.All) box.Items.Add(new ComboBoxItem { Content = action, Tag = action });
            _buttons[button] = box;
            var label = Ui.Text(button, "small");
            label.Width = 96;
            buttons.Children.Add(Ui.HStack(4, label, box));
        }

        Children.Add(buttons);

        Children.Add(Ui.Text("Inputs of your own", "muted", "small"));
        Children.Add(Ui.Wrapped("A key or button that does something of your game's own while it is played: toggle:<screen> opens one of your screens, action:<id> runs one of your actions, and an engine command is written as JSON ({ \"type\": \"sleep\" }).", "muted", "small"));
        Children.Add(_inputs);
        var add = Ui.Button("Add input", () => AddRow(UiInputAction.Default), "tool");
        add.Name = "AddControlInputButton";
        Children.Add(add);

        var save = Ui.Button("Save controls", Save, "accent");
        save.Name = "SaveControlsButton";
        var reset = Ui.Button("Reset to built-in controls", Reset, "tool");
        reset.Name = "ResetControlsButton";
        Children.Add(Ui.HStack(8, save, reset));
        Children.Add(_message);
        Load();
    }

    private static string TagOf(ComboBox box) => (box.SelectedItem as ComboBoxItem)?.Tag as string ?? "";

    private static void Pick(ComboBox box, string value) =>
        box.SelectedItem = box.Items.OfType<ComboBoxItem>().FirstOrDefault(item => Equals(item.Tag, value)) ?? box.Items[0];

    /// <summary>Shows the project's controls in the boxes.</summary>
    public void Load()
    {
        if (_workspace.Current is not { } project) return;
        var controls = InterfaceEditing.Controls(project);
        foreach (var (action, box) in _keys) box.Text = InterfaceEditing.KeysOf(controls, action);
        foreach (var (button, box) in _buttons) Pick(box, InterfaceEditing.GamepadOf(controls, button));
        _rows.Clear();
        _inputs.Children.Clear();
        foreach (var input in controls.Inputs) AddRow(input);
    }

    private void AddRow(UiInputAction input)
    {
        var id = new TextBox { Name = "ControlInputId", Width = 90, PlaceholderText = "id", Text = input.Id };
        var label = new TextBox { Name = "ControlInputLabel", Width = 110, PlaceholderText = "Label", Text = input.Label };
        var keys = new TextBox { Name = "ControlInputKeys", Width = 80, PlaceholderText = "keys", Text = InterfaceEditing.KeysText(input.Keys) };
        var button = new ComboBox { Name = "ControlInputButton", MinWidth = 110 };
        button.Items.Add(new ComboBoxItem { Content = "(no button)", Tag = "" });
        foreach (var name in UiGamepadButtons.All) button.Items.Add(new ComboBoxItem { Content = name, Tag = name });
        Pick(button, input.Button.OrNull() ?? "");
        var actionText = input.Action.OrNull() is { } action
            ? InterfaceEditing.FieldText(Json.NewJObject(Microsoft.FSharp.Collections.ListModule.OfSeq([Tuple.Create("action", action)])), "action")
            : "";
        var actionBox = new TextBox { Name = "ControlInputAction", Width = 220, PlaceholderText = "toggle:my-screen", Text = actionText };
        var hint = new CheckBox { Name = "ControlInputHint", Content = "Hint", IsChecked = input.Hint };
        ToolTip.SetTip(hint, "Show it in the controls hint row.");
        InputRow? row = null;
        var remove = Ui.Button("×", () =>
        {
            if (row is null) return;
            _rows.Remove(row);
            _inputs.Children.Remove(row.Control);
            Renumber();
        }, "tool", "small");
        remove.Name = "ControlInputRemove";
        row = new InputRow(id, label, keys, button, actionBox, hint, Ui.HStack(6, id, label, keys, button, actionBox, hint, remove));
        _rows.Add(row);
        _inputs.Children.Add(row.Control);
        Renumber();
    }

    private void Renumber()
    {
        for (var index = 0; index < _rows.Count; index++)
        {
            var number = index + 1;
            AutomationProperties.SetName(_rows[index].Id, $"Input {number} id");
            AutomationProperties.SetName(_rows[index].Label, $"Input {number} label");
            AutomationProperties.SetName(_rows[index].Keys, $"Input {number} keys");
            AutomationProperties.SetName(_rows[index].Button, $"Input {number} gamepad button");
            AutomationProperties.SetName(_rows[index].Action, $"Input {number} action");
        }
    }

    /// <summary>The controls as the boxes describe them.</summary>
    private UiControls FromBoxes()
    {
        var controls = UiControls.Default;
        foreach (var (action, box) in _keys) controls = InterfaceEditing.WithKeys(controls, action, box.Text);
        foreach (var (button, box) in _buttons) controls = InterfaceEditing.WithGamepad(controls, button, TagOf(box));
        foreach (var row in _rows)
        {
            var id = (row.Id.Text ?? "").Trim();
            if (id.Length == 0) continue;
            var action = InterfaceEditing.FieldValue("action", row.Action.Text);
            var input = UiInputAction.Default
                .WithId(id)
                .WithLabel((row.Label.Text ?? "").Trim())
                .WithKeys(InterfaceEditing.ParseKeys(row.Keys.Text))
                .WithButton(TagOf(row.Button) is { Length: > 0 } button ? button : null)
                .WithAction(action.IsJNull ? null : action)
                .WithHint(row.Hint.IsChecked == true);
            controls = InterfaceEditing.WithInput(controls, id, input);
        }

        return controls;
    }

    /// <summary>Applies the controls (one undo step).</summary>
    public void Save()
    {
        if (_workspace.Current is not { } project) return;
        var changed = _workspace.Apply(InterfaceEditing.SetControls(project, FromBoxes()));
        _message.Text = changed
            ? "Controls saved. A new game starts with them; Problems lists a key that does two things."
            : "No changes to save.";
        Load();
    }

    /// <summary>Removes the game's own controls: the built-in keys and buttons again.</summary>
    public void Reset()
    {
        if (_workspace.Current is not { } project) return;
        _message.Text = _workspace.Apply(InterfaceEditing.SetControls(project, UiControls.Default))
            ? "Back to the built-in controls."
            : "The game already has the built-in controls.";
        Load();
    }
}
