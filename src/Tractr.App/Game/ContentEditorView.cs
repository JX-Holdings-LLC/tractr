using System.ComponentModel;
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Controls.Primitives;
using Avalonia.Data;
using Avalonia.Layout;
using Avalonia.LogicalTree;
using Avalonia.Media;
using Avalonia.Threading;
using FarmEngine.Schemas;
using Tractr.App.Projects;
using Tractr.App.ViewModels.EditMode;

namespace Tractr.App.Game;

/// <summary>
/// The Content tab, in three columns: every content type by what it is for (with how many
/// entries the project has of each), the entries of the type chosen, and the entry's fields. It
/// shows its <see cref="ContentEditorViewModel"/> (the types, the entry list,
/// the readouts) and builds the generated <see cref="ContentForm"/> for the entry it edits: nested
/// records, lists, reference pickers and the condition/outcome editors, each with an "Edit as
/// JSON" box. The lists show each entry's art (drawn by the Rust renderer); recipe and crop
/// profits and the crop and node type summary cards follow the fields while they are edited.
/// </summary>
public sealed class ContentEditorView : UserControl, IRetirable
{
    private const double ThumbnailSize = 28;

    /// <summary>The entry list's width until the creator drags the splitter.</summary>
    public const double DefaultListWidth = 230;

    /// <summary>What the view shows of its view model, in the order it is first shown.</summary>
    private static readonly string[] Shown =
    [
        nameof(ContentEditorViewModel.SelectedCategory), nameof(ContentEditorViewModel.Rows), nameof(ContentEditorViewModel.FormEntity),
        nameof(ContentEditorViewModel.Summary), nameof(ContentEditorViewModel.ProfitName), nameof(ContentEditorViewModel.ShowDuplicate),
        nameof(ContentEditorViewModel.ShowAddToInventory), nameof(ContentEditorViewModel.ShowCustomize), nameof(ContentEditorViewModel.DeleteTip),
        nameof(ContentEditorViewModel.CustomizeTip),
    ];

    private readonly ProjectWorkspace _workspace;
    /// <summary>The type list's width.</summary>
    public const double TypeListWidth = 196;

    /// <summary>The type list's width in a tab narrower than <see cref="NarrowWidth"/>: the fields keep their room.</summary>
    public const double NarrowTypeListWidth = 150;

    /// <summary>The tab width under which the type list narrows.</summary>
    public const double NarrowWidth = 980;

    private readonly ListBox _category = new() { Name = "ContentCategory" };
    /// <summary>Each type's row in the type list, to show its count.</summary>
    private readonly List<(ContentCategory Category, ListBoxItem Item, TextBlock Count)> _categoryRows = [];
    private readonly TextBlock _entriesTitle = Ui.Text("", "section");
    private readonly ListBox _entities = new() { Name = "ContentEntities", MinHeight = 120 };
    private readonly StackPanel _form = new() { Name = "ContentFields", Spacing = 10 };
    private readonly Border _summary = new() { Name = "ContentSummary", IsVisible = false };
    private readonly StackPanel _readouts = new() { Name = "ContentReadouts", Spacing = 6 };
    private readonly Button _duplicate;
    private readonly Button _addToInventory;
    private readonly Button _delete;
    private readonly Button _customize;
    private readonly Button _script;
    private readonly VisualPreview _art;
    private readonly EditorPreview? _sharedPreview;
    private readonly List<(Border Holder, VisualRef Visual)> _thumbnails = [];
    private readonly Dictionary<string, (ContentListRow Row, ListBoxItem Item)> _shownRows = [];
    private object? _shownAssets;
    private bool _refreshing;
    private bool _attached;
    private bool _readoutsQueued;
    private ContentForm? _contentForm;
    private TextBlock? _profit;
    /// <summary>Customize, Save changes and Revert fields, pinned above the form.</summary>
    private StackPanel _saveBar = null!;
    /// <summary>Save changes and Revert fields: shown only while an entry is open in the form (#287).</summary>
    private Button[] _saveButtons = [];

    private readonly Action<string, string, Action<int, int>>? _pickOnMap;

    /// <param name="workspace">The open project.</param>
    /// <param name="pickOnMap">"Pick on map" for the forms' tile coordinates (scene id, prompt, what to do with the tile); null hides it.</param>
    public ContentEditorView(ProjectWorkspace workspace, Action<string, string, Action<int, int>>? pickOnMap = null, EditorPreview? preview = null)
    {
        _workspace = workspace;
        _sharedPreview = preview;
        _art = new VisualPreview(preview);
        _pickOnMap = pickOnMap;
        ViewModel = new ContentEditorViewModel(workspace, () => IsEffectivelyVisible);
        DataContext = ViewModel;
        Name = "ContentEditorView";
        var message = Ui.Wrapped("", "muted", "small");
        message.Name = "ContentMessage";
        message.Bind(TextBlock.TextProperty, new Binding(nameof(ContentEditorViewModel.Message)));
        var filter = new TextBox { Name = "ContentFilter", PlaceholderText = "Filter by name or id" };
        filter.Bind(TextBox.TextProperty, new Binding(nameof(ContentEditorViewModel.Filter)) { Mode = BindingMode.TwoWay });
        Ui.Label((_category, "Content type"), (_entities, "Entries"));
        _category.Classes.Add("nav");
        // Every type on show, grouped by what it is for: nothing a game can hold hides in a picker.
        foreach (var group in ContentEditorViewModel.CategoryGroups)
        {
            var heading = new ListBoxItem { Content = Ui.Text(group.Title, "category"), IsEnabled = false, IsHitTestVisible = false, Focusable = false };
            heading.Classes.Add("group");
            AutomationProperties.SetAccessibilityView(heading, AccessibilityView.Raw);
            _category.Items.Add(heading);
            foreach (var category in group.Categories)
            {
                var count = Ui.Text("", "muted", "small");
                count.HorizontalAlignment = HorizontalAlignment.Right;
                var row = new Grid { ColumnDefinitions = new ColumnDefinitions("*,Auto") };
                row.Children.Add(Trimmed(Ui.Text(category.Name)));
                Grid.SetColumn(count, 1);
                row.Children.Add(count);
                var item = new ListBoxItem { Name = "ContentType_" + category.Name.Replace(" ", "", StringComparison.Ordinal), Content = row, Tag = category };
                _categoryRows.Add((category, item, count));
                _category.Items.Add(item);
            }
        }

        Ui.Label((filter, "Filter entries"));
        var draftBar = new DraftBar("Content", ViewModel.Draft);
        _category.SelectionChanged += (_, _) =>
        {
            if (_refreshing || _category.SelectedItem is not ListBoxItem { Tag: ContentCategory category } || ReferenceEquals(category, ViewModel.SelectedCategory)) return;
            // The picker shows the type the fields are about until the view model moves on.
            ShowCategory();
            ViewModel.SelectCategory(category.Name);
        };
        _entities.SelectionChanged += (_, _) =>
        {
            if (_refreshing) return;
            var id = (_entities.SelectedItem as ListBoxItem)?.Tag as string;
            if (id == ViewModel.SelectedId) return;
            ShowSelection();
            ViewModel.SelectRow(id);
        };
        // Readouts follow the fields: any edit inside the form (typing, a picker, a checkbox)
        // bubbles up here. The refresh is posted, so it runs after a rebuild the edit starts.
        _form.AddHandler(TextBox.TextChangedEvent, (_, _) => QueueReadouts(), handledEventsToo: true);
        _form.AddHandler(SelectingItemsControl.SelectionChangedEvent, (_, _) => QueueReadouts(), handledEventsToo: true);
        _form.AddHandler(ToggleButton.IsCheckedChangedEvent, (_, _) => QueueReadouts(), handledEventsToo: true);
        var add = Ui.CommandButton("New", ViewModel.AddCommand, "accent");
        add.Name = "AddContentButton";
        _delete = Ui.CommandButton("Delete", ViewModel.DeleteCommand, "tool");
        _delete.Name = "DeleteContentButton";
        _duplicate = Ui.CommandButton("Duplicate", ViewModel.DuplicateCommand, "tool");
        _duplicate.Name = "DuplicateContentButton";
        _addToInventory = Ui.CommandButton("Add to inventory", ViewModel.AddToInventoryCommand, "tool");
        _addToInventory.Name = "AddToInventoryButton";
        ToolTip.SetTip(_addToInventory, "Give the player one of this item at the start of the game");
        var save = Ui.CommandButton("Save changes", ViewModel.SaveCommand, "accent");
        save.Name = "SaveContentButton";
        var revert = Ui.CommandButton("Revert fields", ViewModel.RevertCommand, "tool");
        revert.Name = "RevertContentButton";
        _customize = Ui.CommandButton("Customize", ViewModel.CustomizeCommand, "accent");
        _customize.Name = "CustomizeBuiltinButton";
        _customize.IsVisible = false;
        // Dialogue scripts and content tables (docs/AUTHORING-AT-SCALE.md) open in their own windows.
        _script = Ui.Button("Edit as script", OpenScript, "tool");
        _script.Name = "EditAsScriptButton";
        ToolTip.SetTip(_script, "Write this NPC's dialogue and lines, or the cutscenes, as text");
        var tables = Ui.Button("Tables", () => ShowTool(new TableEditorWindow(_workspace)), "tool");
        tables.Name = "ContentTablesButton";
        ToolTip.SetTip(tables, "Edit items, crops, recipes, stock, fish and drops as tables, with CSV and bulk edits");

        var story = Ui.Button("Story", OpenStory, "tool");
        story.Name = "StoryButton";
        ToolTip.SetTip(story, "See dialogues and cutscenes as a linked graph, and stage a cutscene on a timeline");

        // Column 1: the types. Tables and Story work across types, so they sit under the list.
        var typeSide = new DockPanel { Name = "ContentTypes", Margin = new Thickness(0, 0, 14, 0) };
        var typeTitle = Ui.Text("CONTENT", "section");
        typeTitle.Margin = new Thickness(0, 0, 0, 8);
        DockPanel.SetDock(typeTitle, Dock.Top);
        typeSide.Children.Add(typeTitle);
        var typeTools = Ui.HStack(8, tables, story);
        typeTools.Margin = new Thickness(0, 10, 0, 0);
        DockPanel.SetDock(typeTools, Dock.Bottom);
        typeSide.Children.Add(typeTools);
        typeSide.Children.Add(_category);

        // Column 2: the entries of the type chosen. The list takes the height and scrolls; what
        // acts on it stays in reach under it.
        var listSide = new DockPanel { Name = "ContentEntryColumn", Margin = new Thickness(0, 0, 8, 0) };
        _entriesTitle.Name = "ContentEntriesTitle";
        _entriesTitle.Margin = new Thickness(0, 0, 0, 8);
        DockPanel.SetDock(_entriesTitle, Dock.Top);
        listSide.Children.Add(_entriesTitle);
        filter.Margin = new Thickness(0, 0, 0, 8);
        DockPanel.SetDock(filter, Dock.Top);
        listSide.Children.Add(filter);
        var help = Ui.Wrapped("Choose a type, then an entry to edit its fields. The id and the Edit as JSON boxes are under Advanced, at the bottom of the form.", "muted", "small");
        help.Margin = new Thickness(0, 8, 0, 0);
        DockPanel.SetDock(help, Dock.Bottom);
        listSide.Children.Add(help);
        var entryTools = new WrapPanel { Margin = new Thickness(0, 10, 0, 0) };
        foreach (var button in new[] { add, _delete, _duplicate, _addToInventory, _script })
        {
            button.Margin = new Thickness(0, 0, 8, 6);
            entryTools.Children.Add(button);
        }

        DockPanel.SetDock(entryTools, Dock.Bottom);
        listSide.Children.Add(entryTools);
        listSide.Children.Add(_entities);

        // The entry's name and its Save / Revert stay pinned above the form while it scrolls (#282).
        var editorHeader = new StackPanel { Name = "ContentEditorHeader", Spacing = 8, Margin = new Thickness(0, 0, 0, 12) };
        editorHeader.Children.Add(Ui.Text("DETAILS", "section"));
        editorHeader.Children.Add(draftBar);
        editorHeader.Children.Add(message);
        _saveBar = Ui.HStack(8, _customize, save, revert);
        _saveBar.Name = "ContentSaveBar";
        editorHeader.Children.Add(_saveBar);
        _saveButtons = [save, revert];
        var editor = new StackPanel { Spacing = 12 };
        editor.Children.Add(_summary);
        editor.Children.Add(_form);
        editor.Children.Add(_readouts);
        // The list is as wide as the creator dragged it last (#56); the splitter remembers it.
        var listWidth = Math.Clamp(_workspace.Settings.Load().ContentListWidth ?? DefaultListWidth, 160, 640);
        var layout = new Grid { Name = "ContentLayout", Margin = new Thickness(20, 16, 20, 16) };
        layout.ColumnDefinitions.Add(new ColumnDefinition(TypeListWidth, GridUnitType.Pixel));
        layout.ColumnDefinitions.Add(new ColumnDefinition(listWidth, GridUnitType.Pixel) { MinWidth = 160, MaxWidth = 640 });
        layout.ColumnDefinitions.Add(new ColumnDefinition(GridLength.Auto));
        layout.ColumnDefinitions.Add(new ColumnDefinition(1, GridUnitType.Star));
        layout.Children.Add(typeSide);
        Grid.SetColumn(listSide, 1);
        layout.Children.Add(listSide);
        var splitter = new GridSplitter { Name = "ContentSplitter", Width = 6, ResizeDirection = GridResizeDirection.Columns, Background = Brushes.Transparent, Margin = new Thickness(0, 0, 10, 0) };
        AutomationProperties.SetName(splitter, "Resize the entry list");
        splitter.DragCompleted += (_, _) =>
        {
            var width = layout.ColumnDefinitions[1].ActualWidth;
            if (width > 0) _workspace.Settings.TryUpdate(settings => settings with { ContentListWidth = Math.Round(width) });
        };
        Grid.SetColumn(splitter, 2);
        layout.Children.Add(splitter);
        var formScroll = new ScrollViewer { Content = editor, HorizontalScrollBarVisibility = ScrollBarVisibility.Disabled };
        var editorColumn = new DockPanel();
        DockPanel.SetDock(editorHeader, Dock.Top);
        editorColumn.Children.Add(editorHeader);
        editorColumn.Children.Add(formScroll);
        Grid.SetColumn(editorColumn, 3);
        layout.Children.Add(editorColumn);
        Content = layout;
        SizeChanged += (_, e) => layout.ColumnDefinitions[0].Width = new GridLength(e.NewSize.Width < NarrowWidth ? NarrowTypeListWidth : TypeListWidth);
        ViewModel.PropertyChanged += OnViewModelChanged;
        foreach (var property in Shown) OnViewModelChanged(ViewModel, new PropertyChangedEventArgs(property));
    }

    public ContentEditorViewModel ViewModel { get; }

    private void ShowScriptButton() =>
        _script.IsVisible = ViewModel.SelectedCategory.Name == "Cutscenes" || (ViewModel.SelectedCategory.Name == "NPCs" && ViewModel.SelectedId is not null);

    private void OpenScript()
    {
        var npc = ViewModel.SelectedCategory.Name == "NPCs" ? ViewModel.SelectedId : null;
        if (npc is null && ViewModel.SelectedCategory.Name != "Cutscenes") return;
        ShowTool(new ScriptEditorWindow(_workspace, npc));
    }

    /// <summary>Opens the Story window on the selected cutscene or NPC (the whole story otherwise).</summary>
    private void OpenStory()
    {
        var selected = ViewModel.SelectedId;
        ShowTool(new StoryWindow(
            _workspace,
            cutsceneId: ViewModel.SelectedCategory.Name == "Cutscenes" ? selected : null,
            npcId: ViewModel.SelectedCategory.Name == "NPCs" ? selected : null));
    }

    private void ShowTool(Window window)
    {
        if (TopLevel.GetTopLevel(this) is Window owner) window.Show(owner);
        else window.Show();
    }

    /// <summary>Stops following the project (the editor that built this view was replaced).</summary>
    public void Retire() => ViewModel.Retire();

    public void Refresh() => ViewModel.Refresh();

    protected override void OnAttachedToVisualTree(VisualTreeAttachmentEventArgs e)
    {
        base.OnAttachedToVisualTree(e);
        _attached = true;
        DrawThumbnails();
    }

    protected override void OnDetachedFromVisualTree(VisualTreeAttachmentEventArgs e)
    {
        _attached = false;
        _art.Dispose();
        base.OnDetachedFromVisualTree(e);
    }

    private void OnViewModelChanged(object? sender, PropertyChangedEventArgs e)
    {
        switch (e.PropertyName)
        {
            case nameof(ContentEditorViewModel.SelectedCategory):
                ShowCategory();
                ShowScriptButton();
                break;
            case nameof(ContentEditorViewModel.SelectedId):
                ShowSelection();
                ShowScriptButton();
                break;
            case nameof(ContentEditorViewModel.Rows):
                ShowRows();
                ShowCounts();
                break;
            case nameof(ContentEditorViewModel.FormEntity):
                ShowForm();
                foreach (var button in _saveButtons) button.IsVisible = ViewModel.FormEntity is not null;
                break;
            case nameof(ContentEditorViewModel.Summary): ShowSummary(); break;
            case nameof(ContentEditorViewModel.ProfitName): ShowProfit(); break;
            case nameof(ContentEditorViewModel.ProfitText) when _profit is not null: _profit.Text = ViewModel.ProfitText; break;
            case nameof(ContentEditorViewModel.ShowDuplicate): _duplicate.IsVisible = ViewModel.ShowDuplicate; break;
            case nameof(ContentEditorViewModel.ShowAddToInventory): _addToInventory.IsVisible = ViewModel.ShowAddToInventory; break;
            case nameof(ContentEditorViewModel.ShowCustomize): _customize.IsVisible = ViewModel.ShowCustomize; break;
            case nameof(ContentEditorViewModel.DeleteTip): ToolTip.SetTip(_delete, ViewModel.DeleteTip); break;
            case nameof(ContentEditorViewModel.CustomizeTip): ToolTip.SetTip(_customize, ViewModel.CustomizeTip); break;
        }
    }

    /// <summary>Shows the view model's type in the type list (and over the entries) without reacting to it.</summary>
    private void ShowCategory()
    {
        _refreshing = true;
        try
        {
            _category.SelectedItem = _category.Items.OfType<ListBoxItem>().FirstOrDefault(item => ReferenceEquals(item.Tag, ViewModel.SelectedCategory));
            _entriesTitle.Text = ViewModel.SelectedCategory.Name;
        }
        finally
        {
            _refreshing = false;
        }
    }

    /// <summary>Beside each type, how many entries the project has of it (nothing for none).</summary>
    private void ShowCounts()
    {
        foreach (var (category, item, count) in _categoryRows)
        {
            var entries = ViewModel.CountOf(category);
            count.Text = entries > 0 ? entries.ToString(System.Globalization.CultureInfo.CurrentCulture) : "";
            AutomationProperties.SetName(item, entries == 1 ? $"{category.Name}, 1 entry" : $"{category.Name}, {entries} entries");
        }
    }

    /// <summary>Shows the selected entry in the list without reacting to it.</summary>
    private void ShowSelection()
    {
        _refreshing = true;
        try
        {
            _entities.SelectedItem = _entities.Items.OfType<ListBoxItem>().FirstOrDefault(item => Equals(item.Tag, ViewModel.SelectedId));
        }
        finally
        {
            _refreshing = false;
        }
    }

    /// <summary>The entry list, with the selected entry selected.</summary>
    private void ShowRows()
    {
        _refreshing = true;
        try
        {
            var assets = _workspace.Current?.CustomAssets;
            var sameAssets = ReferenceEquals(_shownAssets, assets);
            _shownAssets = assets;
            var next = new Dictionary<string, (ContentListRow Row, ListBoxItem Item)>();
            var items = new List<ListBoxItem>();
            foreach (var row in ViewModel.Rows)
            {
                var item = sameAssets && _shownRows.TryGetValue(row.Id, out var shown) && shown.Row == row
                    ? shown.Item : ListRow(row);
                next[row.Id] = (row, item);
                items.Add(item);
            }

            foreach (var old in _shownRows.Values)
            {
                if (next.TryGetValue(old.Row.Id, out var kept) && ReferenceEquals(kept.Item, old.Item)) continue;
                foreach (var image in old.Item.GetLogicalDescendants().OfType<Image>()) VisualPreview.Release(image);
            }

            _entities.SelectedItem = null;
            _entities.Items.Clear();
            foreach (var item in items) _entities.Items.Add(item);
            _shownRows.Clear();
            foreach (var pair in next) _shownRows.Add(pair.Key, pair.Value);
            var holders = items.SelectMany(item => item.GetLogicalDescendants().OfType<Border>()).ToHashSet();
            _thumbnails.RemoveAll(thumbnail => !holders.Contains(thumbnail.Holder));
            _entities.SelectedItem = _entities.Items.OfType<ListBoxItem>().FirstOrDefault(item => Equals(item.Tag, ViewModel.SelectedId));
        }
        finally
        {
            _refreshing = false;
        }

        DrawThumbnails();
    }

    /// <summary>
    /// One list entry: its art (or an empty slot, so names line up), its name and the muted
    /// line. <c>Tag</c> is the id; the tooltip and screen readers have "Name · id", and the line as help.
    /// </summary>
    private ListBoxItem ListRow(ContentListRow entry)
    {
        var text = Ui.VStack(1, Trimmed(Ui.Text(entry.DisplayName)));
        text.VerticalAlignment = VerticalAlignment.Center;
        if (!string.IsNullOrEmpty(entry.Note)) text.Children.Add(Trimmed(Ui.Text(entry.Note, "muted", "small")));
        var row = new Grid { ColumnDefinitions = new ColumnDefinitions("Auto,*") };
        if (entry.HasArtSlot)
        {
            var holder = new Border
            {
                Name = $"ContentThumb_{entry.Id}",
                Width = ThumbnailSize,
                Height = ThumbnailSize,
                Margin = new Thickness(0, 0, 8, 0),
                VerticalAlignment = VerticalAlignment.Center,
            };
            if (entry.Art is { } visual) _thumbnails.Add((holder, visual));
            row.Children.Add(holder);
        }

        Grid.SetColumn(text, 1);
        row.Children.Add(text);
        var item = new ListBoxItem { Content = row, Tag = entry.Id };
        AutomationProperties.SetName(item, entry.Label);
        if (!string.IsNullOrEmpty(entry.Note)) AutomationProperties.SetHelpText(item, entry.Note);
        // The narrow list trims long lines; the tooltip has them whole.
        ToolTip.SetTip(item, string.IsNullOrEmpty(entry.Note) ? entry.Label : $"{entry.Label}\n{entry.Note}");
        return item;
    }

    private static TextBlock Trimmed(TextBlock block)
    {
        block.TextTrimming = TextTrimming.CharacterEllipsis;
        return block;
    }

    /// <summary>Draws the listed entries' art with the Rust renderer, once the view is on screen.</summary>
    private void DrawThumbnails()
    {
        if (!_attached || _workspace.Current is not { } project) return;
        foreach (var (holder, visual) in _thumbnails)
        {
            holder.Child ??= _art.Render(project, visual, 0, ThumbnailSize);
        }
    }

    /// <summary>Builds the form again for the entry the view model edits (none: the form is empty).</summary>
    private void ShowForm()
    {
        _form.Children.Clear();
        _contentForm = null;
        var entity = ViewModel.FormEntity;
        _form.IsVisible = entity is not null;
        if (entity is null || _workspace.Current is not { } project) return;
        _contentForm = new ContentForm(project, entity, ViewModel.SelectedCategory.EntityType, _form, ViewModel.Report, _pickOnMap, _sharedPreview);
        ViewModel.AttachDraft(_contentForm);
    }

    private void ShowSummary()
    {
        _summary.Child = ViewModel.Summary is { } summary ? ContentReadoutCard.Card(summary.Name, summary.Lines) : null;
        _summary.IsVisible = ViewModel.Summary is not null;
    }

    private void ShowProfit()
    {
        _readouts.Children.Clear();
        _profit = null;
        if (ViewModel.ProfitName is { } name)
        {
            var (box, text) = ContentReadoutCard.Line(name);
            text.Text = ViewModel.ProfitText;
            _profit = text;
            _readouts.Children.Add(box);
        }

        _readouts.IsVisible = _profit is not null;
    }

    /// <summary>
    /// Recomputes the readouts from the fields after the current input settles. While a field
    /// holds something invalid the last readout stays.
    /// </summary>
    private void QueueReadouts()
    {
        if (_readoutsQueued || !ViewModel.FollowsFields) return;
        _readoutsQueued = true;
        Dispatcher.UIThread.Post(() =>
        {
            _readoutsQueued = false;
            ViewModel.PreviewReadouts();
        });
    }
}
