using System.Text.RegularExpressions;

namespace Tractr.App.Tests.Ui;

/// <summary>
/// The editor's button labels move into <see cref="Tractr.App.Localization.EditorStrings"/>
/// a view at a time (#289). Until they all have, this keeps new views from adding more
/// hard-coded labels: the count may only go down.
/// </summary>
public sealed class HardCodedLabelTests
{
    /// <summary>Lower this as labels move into EditorStrings; never raise it.</summary>
    private const int MostHardCodedButtonLabels = 114;

    [Fact]
    public void NoNewHardCodedButtonLabels()
    {
        var source = Path.Combine(ScreenshotGoldens.RepositoryRoot(), "src", "Tractr.App");
        var label = new Regex("""Ui\.(Button|CommandButton)\("[^"]""");
        var found = Directory.EnumerateFiles(source, "*.cs", SearchOption.AllDirectories)
            .SelectMany(file => File.ReadLines(file)
                .Where(line => label.IsMatch(line))
                .Select(line => $"{Path.GetRelativePath(source, file)}: {line.Trim()}"))
            .ToList();
        Assert.True(found.Count <= MostHardCodedButtonLabels,
            $"{found.Count} hard-coded button labels (at most {MostHardCodedButtonLabels}). Put new labels in EditorStrings, with a Spanish translation:\n"
            + string.Join("\n", found));
    }
}
