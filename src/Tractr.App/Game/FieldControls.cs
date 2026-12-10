using System.Globalization;
using Avalonia;
using Avalonia.Automation;
using Avalonia.Controls;
using Avalonia.Controls.Primitives;
using Avalonia.Input;
using Avalonia.Layout;
using Avalonia.Media;
using FarmEngine.Authoring;

namespace Tractr.App.Game;

/// <summary>
/// Friendlier controls laid over the editor's plain boxes: a colour swatch with a picker, a
/// chance as a percent slider, a minute of day as a clock time, the two ends of a range on one
/// slider and a tile as a location chip. Each one drives the box it wraps (the box keeps its
/// name, its writer or binding and its validation), so what is saved is still what the box holds
/// and the exact value stays one click away.
/// </summary>
internal static class FieldControls
{
    private static IBrush? Brush(string key) => Application.Current?.FindResource(key) as IBrush;

    // ── Colour ──

    /// <summary>Colours offered in the picker: the editor's inks first, then a plain spread.</summary>
    internal static readonly string[] Palette =
    [
        "#3a2a1e", "#6d5a40", "#8b5a2b", "#b5651d", "#c9b48a", "#e9dab6", "#f2e5c6", "#ffffff",
        "#8f2a22", "#b5332a", "#e05a47", "#e3a83a", "#f4d35e", "#6a8f3a", "#4f6b3a", "#2e4a2a",
        "#2a3f6b", "#3a6ea5", "#5fa8d3", "#7b5ea7", "#c86fa0", "#bfbfbf", "#8a8a8a", "#000000",
    ];

    /// <summary><c>#rrggbb</c> (or <c>#rgb</c>) as a colour; null for anything else (a palette role, an empty box).</summary>
    internal static Color? ParseHex(string? text)
    {
        var value = (text ?? "").Trim();
        if (value.Length is not (4 or 7) || value[0] != '#' || !value[1..].All(Uri.IsHexDigit)) return null;
        return Color.TryParse(value, out var colour) ? colour : null;
    }

    internal static string Hex(Color colour) => $"#{colour.R:x2}{colour.G:x2}{colour.B:x2}";

    /// <summary>
    /// <paramref name="box"/> with a swatch before it: the swatch shows the colour the box holds
    /// and opens a picker (a palette and red, green and blue sliders) that writes <c>#rrggbb</c>
    /// into the box. <paramref name="committed"/> runs after a pick, for boxes that apply on commit.
    /// </summary>
    internal static Control Colour(TextBox box, string label, Action? committed = null)
    {
        ArgumentNullException.ThrowIfNull(box);
        if (string.IsNullOrEmpty(box.PlaceholderText)) box.PlaceholderText = "#rrggbb";
        var chip = new Border
        {
            Width = 22,
            Height = 22,
            CornerRadius = new CornerRadius(3),
            BorderThickness = new Thickness(1),
            BorderBrush = Brush("FarmBorderBrush") ?? Brushes.Gray,
        };
        var swatch = new Button
        {
            Name = string.IsNullOrEmpty(box.Name) ? null : box.Name + "_Swatch",
            Content = chip,
            Padding = new Thickness(3),
            VerticalAlignment = VerticalAlignment.Center,
        };
        swatch.Classes.Add("tool");
        AutomationProperties.SetName(swatch, $"Pick {label.ToLowerInvariant()}");
        ToolTip.SetTip(swatch, $"Pick {label.ToLowerInvariant()}");

        void ShowSwatch()
        {
            var colour = ParseHex(box.Text);
            chip.Background = colour is { } c ? new SolidColorBrush(c) : null;
            // An empty or non-hex value (a palette role, no tint) shows a crossed-out chip.
            chip.Child = colour is null
                ? new TextBlock { Text = "∅", FontSize = 11, HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center }
                : null;
        }

        var picked = false;
        void Pick(Color colour)
        {
            box.Text = Hex(colour);
            picked = true;
        }

        box.TextChanged += (_, _) => ShowSwatch();
        ShowSwatch();
        swatch.Click += (_, _) =>
        {
            picked = false;
            var flyout = new Flyout { Content = ColourPicker(ParseHex(box.Text) ?? Color.Parse("#808080"), label, Pick), Placement = PlacementMode.BottomEdgeAlignedLeft };
            // A box that applies on commit takes the colour once, when the picker closes.
            flyout.Closed += (_, _) =>
            {
                if (picked) committed?.Invoke();
            };
            flyout.ShowAt(swatch);
        };
        var row = Ui.HStack(6, swatch, box);
        row.VerticalAlignment = VerticalAlignment.Center;
        return row;
    }

    /// <summary>The picker a swatch opens: a palette, then red, green and blue sliders with the hex.</summary>
    internal static Control ColourPicker(Color start, string label, Action<Color> pick)
    {
        var panel = new StackPanel { Spacing = 8, Width = 236 };
        panel.Children.Add(Ui.Text(label, "muted", "small"));
        var palette = new WrapPanel { Name = "ColourPalette" };
        foreach (var hex in Palette)
        {
            var colour = Color.Parse(hex);
            var cell = new Button
            {
                Width = 26,
                Height = 26,
                Margin = new Thickness(0, 0, 3, 3),
                Padding = new Thickness(0),
                Background = new SolidColorBrush(colour),
                BorderBrush = Brush("FarmBorderBrush") ?? Brushes.Gray,
                BorderThickness = new Thickness(1),
            };
            AutomationProperties.SetName(cell, hex);
            ToolTip.SetTip(cell, hex);
            cell.Click += (_, _) => pick(colour);
            palette.Children.Add(cell);
        }

        panel.Children.Add(palette);
        var preview = new Border { Height = 18, CornerRadius = new CornerRadius(3), Background = new SolidColorBrush(start) };
        var hexText = Ui.Text(Hex(start), "small");
        var channels = new byte[] { start.R, start.G, start.B };
        var syncing = false;
        Color Current() => Color.FromRgb(channels[0], channels[1], channels[2]);
        foreach (var (name, index) in new[] { ("Red", 0), ("Green", 1), ("Blue", 2) })
        {
            var slider = new Slider { Minimum = 0, Maximum = 255, Value = channels[index], Width = 180, TickFrequency = 1, IsSnapToTickEnabled = true };
            AutomationProperties.SetName(slider, name);
            slider.ValueChanged += (_, e) =>
            {
                if (syncing) return;
                channels[index] = (byte)Math.Clamp(Math.Round(e.NewValue), 0, 255);
                var colour = Current();
                preview.Background = new SolidColorBrush(colour);
                hexText.Text = Hex(colour);
                pick(colour);
            };
            var caption = Ui.Text(name, "muted", "small");
            caption.Width = 44;
            panel.Children.Add(Ui.HStack(6, caption, slider));
        }

        panel.Children.Add(Ui.HStack(8, preview, hexText));
        preview.Width = 60;
        return panel;
    }

    // ── Chance ──

    private static double? Parse(string? text) =>
        double.TryParse((text ?? "").Trim(), NumberStyles.Float, CultureInfo.InvariantCulture, out var value) && double.IsFinite(value) ? value : null;

    private static string Format(double value) => value.ToString("0.####", CultureInfo.InvariantCulture);

    /// <summary>
    /// <paramref name="box"/> (a share from <paramref name="min"/> to <paramref name="max"/>) with a
    /// percent slider and the percent it holds beside it; moving the slider writes the share.
    /// </summary>
    internal static Control Chance(TextBox box, string label, double min = 0, double max = 1)
    {
        ArgumentNullException.ThrowIfNull(box);
        box.MinWidth = 0;
        box.Width = 70;
        var slider = new Slider
        {
            Name = string.IsNullOrEmpty(box.Name) ? null : box.Name + "_Slider",
            Minimum = min * 100,
            Maximum = max * 100,
            Width = 180,
            TickFrequency = 1,
            IsSnapToTickEnabled = true,
            VerticalAlignment = VerticalAlignment.Center,
        };
        AutomationProperties.SetName(slider, $"{label} in percent");
        var percent = Ui.Text("", "muted", "small");
        percent.MinWidth = 48;
        var syncing = false;

        void ShowBox()
        {
            var value = Parse(box.Text);
            percent.Text = value is { } share ? $"{share * 100:0.#}%" : "";
            if (value is not { } v) return;
            syncing = true;
            try { slider.Value = Math.Clamp(v * 100, slider.Minimum, slider.Maximum); }
            finally { syncing = false; }
        }

        slider.ValueChanged += (_, e) =>
        {
            if (syncing) return;
            box.Text = Format(Math.Round(e.NewValue) / 100);
        };
        box.TextChanged += (_, _) => ShowBox();
        ShowBox();
        var row = Ui.HStack(8, slider, percent, box);
        row.VerticalAlignment = VerticalAlignment.Center;
        return row;
    }

    // ── Minute of day ──

    /// <summary>The times a clock picker offers: every quarter hour from midnight to 2:00 AM the next day.</summary>
    internal static IEnumerable<int> ClockMinutes(int step = 15, int last = 1560)
    {
        for (var minute = 0; minute <= last; minute += step) yield return minute;
    }

    /// <summary>
    /// <paramref name="box"/> (a minute of day) behind a picker of clock times: choosing a time
    /// writes its minute, and a minute typed in the box selects its time when the picker has it.
    /// </summary>
    internal static Control Clock(TextBox box, string label, int last = 1560, Action? committed = null)
    {
        ArgumentNullException.ThrowIfNull(box);
        var picker = new ComboBox
        {
            Name = string.IsNullOrEmpty(box.Name) ? null : box.Name + "_Clock",
            MinWidth = 150,
            MaxDropDownHeight = 320,
            PlaceholderText = "Pick a time",
            VerticalAlignment = VerticalAlignment.Center,
        };
        AutomationProperties.SetName(picker, $"{label} as a time");
        foreach (var minute in ClockMinutes(15, last))
        {
            var text = ContentReadouts.Clock(minute);
            var item = new ComboBoxItem { Content = text, Tag = minute };
            TextSearch.SetText(item, text);
            picker.Items.Add(item);
        }

        box.MinWidth = 0;
        box.Width = 64;
        if (ToolTip.GetTip(box) is null) ToolTip.SetTip(box, "Minutes after midnight (480 is 8:00 AM)");
        var syncing = false;

        void ShowBox()
        {
            syncing = true;
            try
            {
                var minute = Parse(box.Text);
                picker.SelectedItem = picker.Items.OfType<ComboBoxItem>().FirstOrDefault(item => minute is { } m && (int)item.Tag! == m);
                // A minute between the picker's times still reads as a time.
                picker.PlaceholderText = minute is { } other && picker.SelectedItem is null ? ContentReadouts.Clock(Math.Clamp(other, 0, 1560)) : "Pick a time";
            }
            finally { syncing = false; }
        }

        picker.SelectionChanged += (_, _) =>
        {
            if (syncing || picker.SelectedItem is not ComboBoxItem { Tag: int minute }) return;
            box.Text = minute.ToString(CultureInfo.InvariantCulture);
            committed?.Invoke();
        };
        box.TextChanged += (_, _) => ShowBox();
        ShowBox();
        var row = Ui.HStack(6, picker, box);
        row.VerticalAlignment = VerticalAlignment.Center;
        return row;
    }

    // ── Range ──

    /// <summary>
    /// <paramref name="from"/> and <paramref name="to"/> side by side over one slider with a thumb
    /// for each end. <paramref name="max"/> null fits the slider to the values it starts with.
    /// </summary>
    internal static Control Range(TextBox from, TextBox to, string label, double min, double? max, bool integer)
    {
        ArgumentNullException.ThrowIfNull(from);
        ArgumentNullException.ThrowIfNull(to);
        from.MinWidth = 0;
        from.Width = 80;
        to.MinWidth = 0;
        to.Width = 80;
        var top = Math.Max(Parse(from.Text) ?? min, Parse(to.Text) ?? min);
        var slider = new RangeSlider
        {
            Name = string.IsNullOrEmpty(from.Name) ? null : from.Name + "_Range",
            Minimum = min,
            Maximum = max ?? Math.Max(min + 10, Math.Ceiling(Math.Max(top, 1) * 2)),
            Step = integer ? 1 : 0.01,
            Width = 260,
            Height = 26,
            HorizontalAlignment = HorizontalAlignment.Left,
        };
        AutomationProperties.SetName(slider, label);
        var syncing = false;

        void ShowBoxes()
        {
            syncing = true;
            try
            {
                var low = Parse(from.Text);
                var high = Parse(to.Text);
                if (high is { } h && h > slider.Maximum && max is null) slider.Maximum = Math.Ceiling(h * 1.5);
                slider.SetValues(low ?? slider.Minimum, high ?? low ?? slider.Minimum);
            }
            finally { syncing = false; }
        }

        slider.ValuesChanged += (_, _) =>
        {
            if (syncing) return;
            from.Text = Format(slider.Lower);
            to.Text = Format(slider.Upper);
        };
        from.TextChanged += (_, _) => ShowBoxes();
        to.TextChanged += (_, _) => ShowBoxes();
        ShowBoxes();
        var boxes = Ui.HStack(8, from, Ui.Text("to", "muted", "small"), to);
        return Ui.VStack(4, boxes, slider);
    }

    // ── Location ──

    /// <summary>
    /// A tile as a chip ("Farm · tile 12, 8") beside its Pick on map button, with the exact
    /// <paramref name="x"/> and <paramref name="y"/> boxes folded under "Exact tile" (open while
    /// there is no tile yet, or no map to pick from).
    /// </summary>
    /// <param name="sceneChanged">Given the chip's redraw, to call when the scene changes outside the boxes.</param>
    internal static Control Location(string name, Func<string> scene, TextBox x, TextBox y, Button? pick, Action<Action>? sceneChanged = null)
    {
        ArgumentNullException.ThrowIfNull(scene);
        ArgumentNullException.ThrowIfNull(x);
        ArgumentNullException.ThrowIfNull(y);
        x.MinWidth = 0;
        x.Width = 64;
        y.MinWidth = 0;
        y.Width = 64;
        var text = Ui.Text("", "small");
        text.Name = name + "_Chip";
        var chip = new Border { Child = Ui.HStack(6, Ui.Icon("IconMap", 12), text) }.WithClasses("chip");
        chip.VerticalAlignment = VerticalAlignment.Center;
        string Describe()
        {
            var place = scene();
            var hasX = Parse(x.Text) is { } tileX;
            var hasY = Parse(y.Text) is { } tileY;
            var tile = hasX && hasY ? $"tile {x.Text!.Trim()}, {y.Text!.Trim()}" : "no tile yet";
            return place.Length > 0 ? $"{place} · {tile}" : tile;
        }

        void Show() => text.Text = Describe();
        x.TextChanged += (_, _) => Show();
        y.TextChanged += (_, _) => Show();
        sceneChanged?.Invoke(Show);
        Show();
        var exact = new Expander
        {
            Name = name + "_Exact",
            Header = "Exact tile",
            IsExpanded = pick is null || Parse(x.Text) is null || Parse(y.Text) is null,
            Content = Ui.HStack(6, Ui.Text("X", "muted", "small"), x, Ui.Text("Y", "muted", "small"), y),
            Padding = new Thickness(6, 2),
        };
        var top = pick is null ? Ui.HStack(8, chip) : Ui.HStack(8, chip, pick);
        var stack = Ui.VStack(4, top, exact);
        stack.Name = name;
        return stack;
    }
}

/// <summary>
/// A slider with two thumbs, the low and the high end of a range. Drag a thumb, click the track
/// to move the nearer thumb there, or use the arrow keys (Left/Right move the high end, with
/// Shift the low end).
/// </summary>
internal sealed class RangeSlider : Control
{
    private const double ThumbRadius = 7;
    private int _dragging = -1;

    public RangeSlider()
    {
        Focusable = true;
        Cursor = new Cursor(StandardCursorType.Hand);
    }

    public double Minimum { get; set; }

    public double Maximum { get; set; } = 10;

    /// <summary>The smallest change (1 for whole numbers).</summary>
    public double Step { get; set; } = 1;

    public double Lower { get; private set; }

    public double Upper { get; private set; }

    /// <summary>Raised when a drag, a click or a key moves an end (not by <see cref="SetValues"/>).</summary>
    public event EventHandler? ValuesChanged;

    public void SetValues(double lower, double upper)
    {
        Lower = Math.Clamp(Math.Min(lower, upper), Minimum, Maximum);
        Upper = Math.Clamp(Math.Max(lower, upper), Minimum, Maximum);
        InvalidateVisual();
    }

    private double Snap(double value)
    {
        var snapped = Step > 0 ? Math.Round((value - Minimum) / Step) * Step + Minimum : value;
        return Math.Clamp(Math.Round(snapped, 4), Minimum, Maximum);
    }

    private double Track => Math.Max(1, Bounds.Width - (2 * ThumbRadius));

    private double XOf(double value) => ThumbRadius + ((Maximum > Minimum ? (value - Minimum) / (Maximum - Minimum) : 0) * Track);

    private double ValueAt(double x) => Snap(Minimum + (Math.Clamp((x - ThumbRadius) / Track, 0, 1) * (Maximum - Minimum)));

    private void Move(int thumb, double value)
    {
        var (lower, upper) = thumb == 0 ? (Math.Min(value, Upper), Upper) : (Lower, Math.Max(value, Lower));
        if (lower == Lower && upper == Upper) return;
        Lower = lower;
        Upper = upper;
        InvalidateVisual();
        ValuesChanged?.Invoke(this, EventArgs.Empty);
    }

    protected override void OnPointerPressed(PointerPressedEventArgs e)
    {
        base.OnPointerPressed(e);
        var x = e.GetPosition(this).X;
        _dragging = Math.Abs(x - XOf(Lower)) < Math.Abs(x - XOf(Upper)) || (x < XOf(Lower) && Lower == Upper) ? 0 : 1;
        Move(_dragging, ValueAt(x));
        e.Pointer.Capture(this);
        Focus();
        e.Handled = true;
    }

    protected override void OnPointerMoved(PointerEventArgs e)
    {
        base.OnPointerMoved(e);
        if (_dragging < 0) return;
        Move(_dragging, ValueAt(e.GetPosition(this).X));
    }

    protected override void OnPointerReleased(PointerReleasedEventArgs e)
    {
        base.OnPointerReleased(e);
        _dragging = -1;
        e.Pointer.Capture(null);
    }

    protected override void OnKeyDown(KeyEventArgs e)
    {
        base.OnKeyDown(e);
        var delta = e.Key switch
        {
            Key.Left or Key.Down => -1,
            Key.Right or Key.Up => 1,
            _ => 0,
        };
        if (delta == 0) return;
        var thumb = e.KeyModifiers.HasFlag(KeyModifiers.Shift) ? 0 : 1;
        var step = Step > 0 ? Step : (Maximum - Minimum) / 100;
        Move(thumb, Snap((thumb == 0 ? Lower : Upper) + (delta * step)));
        e.Handled = true;
    }

    public override void Render(DrawingContext context)
    {
        base.Render(context);
        var middle = Bounds.Height / 2;
        var border = Application.Current?.FindResource("FarmBorderBrush") as IBrush ?? Brushes.Gray;
        var fill = Application.Current?.FindResource("FarmSecondaryBrush") as IBrush ?? Brushes.Green;
        var thumb = Application.Current?.FindResource("FarmSurfaceBrush") as IBrush ?? Brushes.Beige;
        var ink = Application.Current?.FindResource("FarmForegroundBrush") as IBrush ?? Brushes.Black;
        context.FillRectangle(border, new Rect(ThumbRadius, middle - 2, Track, 4), 2);
        var low = XOf(Lower);
        var high = XOf(Upper);
        context.FillRectangle(fill, new Rect(low, middle - 2, Math.Max(0, high - low), 4), 2);
        var pen = new Pen(IsFocused ? (Application.Current?.FindResource("FarmPrimaryBrush") as IBrush ?? ink) : ink, IsFocused ? 2 : 1.25);
        context.DrawEllipse(thumb, pen, new Point(low, middle), ThumbRadius, ThumbRadius);
        context.DrawEllipse(thumb, pen, new Point(high, middle), ThumbRadius, ThumbRadius);
    }

    protected override Size MeasureOverride(Size availableSize) => new(Math.Min(availableSize.Width, 260), 26);
}

/// <summary>
/// A day as a bar from 6:00 AM to 2:00 AM with a block per schedule entry, from its time to the
/// next entry's: drag a block to move its entry's time (in 10-minute steps, between the entries
/// before and after it), click one to pick its row. Each entry's time lives in its row's minute
/// box, which this writes; typing in a box moves the block.
/// </summary>
internal sealed class DayTimeline : Control
{
    private const double First = 360;
    private const double Last = 1560;
    private const double Snap = 10;
    private const double HourBand = 14;
    private readonly List<(TextBox Minute, Func<string> Label)> _entries = [];
    private int _dragging = -1;
    private double _grab;

    public DayTimeline()
    {
        Height = 50;
        MinWidth = 240;
        HorizontalAlignment = HorizontalAlignment.Stretch;
        Focusable = true;
        Cursor = new Cursor(StandardCursorType.SizeWestEast);
    }

    /// <summary>The entry a click picked (its index in the rows).</summary>
    public event EventHandler<int>? EntryPicked;

    /// <summary>Adds an entry: its minute box and what its block says (the scene).</summary>
    public void Add(TextBox minute, Func<string> label)
    {
        ArgumentNullException.ThrowIfNull(minute);
        _entries.Add((minute, label));
        minute.TextChanged += (_, _) => InvalidateVisual();
        InvalidateVisual();
    }

    private static double? MinuteOf(TextBox box) =>
        double.TryParse((box.Text ?? "").Trim(), NumberStyles.Float, CultureInfo.InvariantCulture, out var minute) && double.IsFinite(minute) ? minute : null;

    private double XOf(double minute) => (Math.Clamp(minute, First, Last) - First) / (Last - First) * Bounds.Width;

    private double MinuteAt(double x) => First + (Math.Clamp(x / Math.Max(1, Bounds.Width), 0, 1) * (Last - First));

    /// <summary>The entries with a time, earliest first: (row index, minute).</summary>
    private List<(int Index, double Minute)> Ordered() =>
        [.. _entries.Select((entry, index) => (index, MinuteOf(entry.Minute))).Where(pair => pair.Item2 is not null).Select(pair => (pair.index, pair.Item2!.Value)).OrderBy(pair => pair.Item2).ThenBy(pair => pair.index)];

    protected override void OnPointerPressed(PointerPressedEventArgs e)
    {
        base.OnPointerPressed(e);
        var x = e.GetPosition(this).X;
        var ordered = Ordered();
        // The block under the pointer: the last entry that starts at or before it.
        var hit = ordered.LastOrDefault(pair => XOf(pair.Minute) <= x + 4);
        if (ordered.Count == 0 || (hit == default && XOf(ordered[0].Minute) > x + 4)) return;
        _dragging = hit.Index;
        _grab = x - XOf(hit.Minute);
        EntryPicked?.Invoke(this, _dragging);
        e.Pointer.Capture(this);
        Focus();
        e.Handled = true;
    }

    protected override void OnPointerMoved(PointerEventArgs e)
    {
        base.OnPointerMoved(e);
        if (_dragging < 0) return;
        var ordered = Ordered();
        var at = ordered.FindIndex(pair => pair.Index == _dragging);
        if (at < 0) return;
        var low = at > 0 ? ordered[at - 1].Minute : 0;
        var high = at < ordered.Count - 1 ? ordered[at + 1].Minute : Last;
        var minute = Math.Round(MinuteAt(e.GetPosition(this).X - _grab) / Snap) * Snap;
        minute = Math.Clamp(minute, low, high);
        var text = minute.ToString(CultureInfo.InvariantCulture);
        if (_entries[_dragging].Minute.Text != text) _entries[_dragging].Minute.Text = text;
    }

    protected override void OnPointerReleased(PointerReleasedEventArgs e)
    {
        base.OnPointerReleased(e);
        _dragging = -1;
        e.Pointer.Capture(null);
    }

    public override void Render(DrawingContext context)
    {
        base.Render(context);
        IBrush Find(string key, IBrush fallback) => Application.Current?.FindResource(key) as IBrush ?? fallback;
        var surface = Find("FarmSurfaceBrush", Brushes.Beige);
        var border = Find("FarmBorderBrush", Brushes.Gray);
        var ink = Find("FarmForegroundBrush", Brushes.Black);
        var muted = Find("FarmMutedForegroundBrush", Brushes.Gray);
        var fills = new[] { Find("FarmSuccessTintBrush", Brushes.LightGreen), Find("FarmUpdateTintBrush", Brushes.LightYellow), Find("FarmInfoTintBrush", Brushes.LightBlue), Find("FarmWarningTintBrush", Brushes.Wheat) };
        var width = Bounds.Width;
        var bar = new Rect(0, HourBand, width, Bounds.Height - HourBand);
        context.FillRectangle(surface, bar);
        var hairline = new Pen(border, 1);
        context.DrawRectangle(hairline, bar);
        var typeface = new Typeface(FontFamily.Default);
        for (var hour = 6; hour <= 26; hour += 3)
        {
            var x = XOf(hour * 60);
            context.DrawLine(hairline, new Point(x, HourBand - 3), new Point(x, Bounds.Height));
            var label = new FormattedText(ContentReadouts.Clock(hour * 60).Replace(":00", "", StringComparison.Ordinal).Replace(" (next day)", "", StringComparison.Ordinal),
                CultureInfo.InvariantCulture, FlowDirection.LeftToRight, typeface, 9, muted);
            context.DrawText(label, new Point(Math.Clamp(x - (label.Width / 2), 0, Math.Max(0, width - label.Width)), 0));
        }

        var ordered = Ordered();
        for (var i = 0; i < ordered.Count; i++)
        {
            var (index, minute) = ordered[i];
            var left = XOf(minute);
            var right = i < ordered.Count - 1 ? XOf(ordered[i + 1].Minute) : width;
            var block = new Rect(left, HourBand + 3, Math.Max(3, right - left - 1), Bounds.Height - HourBand - 6);
            context.FillRectangle(fills[index % fills.Length], block, 3);
            context.DrawRectangle(new Pen(index == _dragging ? Find("FarmPrimaryBrush", Brushes.Red) : ink, index == _dragging ? 2 : 1), block, 3);
            var text = new FormattedText($"{index + 1}. {_entries[index].Label()}", CultureInfo.InvariantCulture, FlowDirection.LeftToRight, typeface, 10, ink)
            {
                MaxTextWidth = Math.Max(1, block.Width - 6),
                MaxLineCount = 1,
                Trimming = TextTrimming.CharacterEllipsis,
            };
            context.DrawText(text, new Point(block.X + 4, block.Y + ((block.Height - text.Height) / 2)));
        }
    }
}

/// <summary>
/// Weights as one bar of shares ("Sun 60% · Rain 30% · Storm 10%"). Drag the line between two
/// segments to trade share between those two: their weights change, keeping their sum, and every
/// other weight stays. The weights live in their boxes, which this writes; typing redraws it.
/// </summary>
internal sealed class OddsBar : Control
{
    private readonly IReadOnlyList<(string Name, TextBox Box)> _parts;
    private int _dragging = -1;

    public OddsBar(IReadOnlyList<(string Name, TextBox Box)> parts)
    {
        _parts = parts ?? throw new ArgumentNullException(nameof(parts));
        Height = 26;
        MinWidth = 200;
        Cursor = new Cursor(StandardCursorType.SizeWestEast);
        foreach (var (_, box) in _parts) box.TextChanged += (_, _) => InvalidateVisual();
    }

    private static double WeightOf(TextBox box) =>
        double.TryParse((box.Text ?? "").Trim(), NumberStyles.Float, CultureInfo.InvariantCulture, out var weight) && double.IsFinite(weight) && weight > 0 ? weight : 0;

    private double[] Weights() => [.. _parts.Select(part => WeightOf(part.Box))];

    /// <summary>Where each line between segments i and i+1 is, in pixels.</summary>
    private double[] Lines(double[] weights)
    {
        var total = weights.Sum();
        var lines = new double[Math.Max(0, weights.Length - 1)];
        var run = 0.0;
        for (var i = 0; i < lines.Length; i++)
        {
            run += weights[i];
            lines[i] = total > 0 ? run / total * Bounds.Width : 0;
        }

        return lines;
    }

    protected override void OnPointerPressed(PointerPressedEventArgs e)
    {
        base.OnPointerPressed(e);
        var weights = Weights();
        if (weights.Sum() <= 0) return;
        var x = e.GetPosition(this).X;
        var lines = Lines(weights);
        var nearest = -1;
        var best = 8.0;
        for (var i = 0; i < lines.Length; i++)
        {
            if (Math.Abs(lines[i] - x) < best)
            {
                best = Math.Abs(lines[i] - x);
                nearest = i;
            }
        }

        if (nearest < 0) return;
        _dragging = nearest;
        e.Pointer.Capture(this);
        e.Handled = true;
    }

    protected override void OnPointerMoved(PointerEventArgs e)
    {
        base.OnPointerMoved(e);
        if (_dragging < 0) return;
        var weights = Weights();
        var total = weights.Sum();
        if (total <= 0) return;
        // The pair's span on the bar, and where the line between them now is within it.
        var before = weights.Take(_dragging).Sum() / total * Bounds.Width;
        var pair = weights[_dragging] + weights[_dragging + 1];
        var span = pair / total * Bounds.Width;
        if (span <= 0) return;
        var share = Math.Clamp((e.GetPosition(this).X - before) / span, 0, 1);
        var left = Math.Round(pair * share, 2);
        var right = Math.Round(pair - left, 2);
        _parts[_dragging].Box.Text = left.ToString("0.##", CultureInfo.InvariantCulture);
        _parts[_dragging + 1].Box.Text = right.ToString("0.##", CultureInfo.InvariantCulture);
    }

    protected override void OnPointerReleased(PointerReleasedEventArgs e)
    {
        base.OnPointerReleased(e);
        _dragging = -1;
        e.Pointer.Capture(null);
    }

    public override void Render(DrawingContext context)
    {
        base.Render(context);
        IBrush Find(string key, IBrush fallback) => Application.Current?.FindResource(key) as IBrush ?? fallback;
        var fills = new[] { Find("FarmUpdateTintBrush", Brushes.LightYellow), Find("FarmInfoTintBrush", Brushes.LightBlue), Find("FarmWarningTintBrush", Brushes.Wheat), Find("FarmSuccessTintBrush", Brushes.LightGreen), Find("FarmErrorTintBrush", Brushes.MistyRose) };
        var ink = Find("FarmForegroundBrush", Brushes.Black);
        var border = new Pen(Find("FarmBorderBrush", Brushes.Gray), 1);
        var bounds = new Rect(Bounds.Size);
        var weights = Weights();
        var total = weights.Sum();
        var typeface = new Typeface(FontFamily.Default);
        if (total <= 0)
        {
            context.DrawRectangle(Find("FarmSurfaceBrush", Brushes.Beige), border, bounds);
            context.DrawText(new FormattedText("Every weight is 0", CultureInfo.InvariantCulture, FlowDirection.LeftToRight, typeface, 10, ink), new Point(6, 6));
            return;
        }

        var left = 0.0;
        for (var i = 0; i < weights.Length; i++)
        {
            var width = weights[i] / total * Bounds.Width;
            if (width <= 0) continue;
            var segment = new Rect(left, 0, width, Bounds.Height);
            context.FillRectangle(fills[i % fills.Length], segment);
            context.DrawRectangle(border, segment);
            var text = new FormattedText($"{_parts[i].Name} {weights[i] / total * 100:0}%", CultureInfo.InvariantCulture, FlowDirection.LeftToRight, typeface, 10, ink)
            {
                MaxTextWidth = Math.Max(1, width - 6),
                MaxLineCount = 1,
                Trimming = TextTrimming.CharacterEllipsis,
            };
            if (width > 14) context.DrawText(text, new Point(left + 3, (Bounds.Height - text.Height) / 2));
            left += width;
        }

        context.DrawRectangle(border, bounds);
    }
}
