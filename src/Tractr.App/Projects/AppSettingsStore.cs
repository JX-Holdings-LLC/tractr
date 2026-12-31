using System.Text.Json;
using Tractr.Updates;

namespace Tractr.App.Projects;

/// <summary>App-level preferences persisted between sessions.</summary>
public sealed record WorkspaceSettings
{
    /// <summary>Project reopened on launch.</summary>
    public string? LastProjectId { get; init; }

    /// <summary>The projects opened most recently, newest first (File → Recent Projects).</summary>
    public IReadOnlyList<string>? RecentProjectIds { get; init; }

    /// <summary>Output folder of the last Export Game.</summary>
    public string? LastExportFolder { get; init; }

    /// <summary>Whether Export Game last wrote zip / tar.gz archives (default on).</summary>
    public bool? ExportArchives { get; init; }

    /// <summary>The editor's language (Help → Language); null follows the system.</summary>
    public string? EditorLanguage { get; init; }

    /// <summary>The first-run welcome tour was dismissed (Help → Welcome Tour reopens it).</summary>
    public bool? WelcomeSeen { get; init; }

    /// <summary>Width of the Map tab's tool panel, as its splitter left it; null is the default.</summary>
    public double? MapPanelWidth { get; init; }

    /// <summary>The Map tab's tool groups the creator folded away ("scene", "project"…).</summary>
    public IReadOnlyList<string>? CollapsedMapSections { get; init; }

    /// <summary>The Map tab's keyboard tip was dismissed.</summary>
    public bool? MapTipDismissed { get; init; }

    /// <summary>Width of the Content tab's entry list, as its splitter left it; null is the default.</summary>
    public double? ContentListWidth { get; init; }

    /// <summary>
    /// Play Mode shows the game's own view (its zoom, the camera following the player) instead
    /// of the whole scene: the toolbar's Whole scene was turned off. Null is the default, the whole scene.
    /// </summary>
    public bool? PlayGameView { get; init; }
}

/// <summary>
/// Reads/writes the <c>"workspace"</c> section of the shared <c>settings.json</c> (the same file
/// the Update Center stores its <c>"updates"</c> section in). Both stores go through
/// <see cref="SettingsFile"/>: other sections are preserved, writes are atomic with a
/// <c>.bak</c>, and a file that can't be read is never overwritten. Never throws on read.
/// </summary>
public sealed class AppSettingsStore
{
    public const string SectionName = "workspace";

    /// <summary>Shared with the Update Center's store, which writes the same file.</summary>
    private static JsonSerializerOptions Options => JsonSettingsStore.JsonOptions;

    private readonly SettingsFile _file;

    public AppSettingsStore(string filePath)
    {
        _file = new SettingsFile(filePath);
    }

    public string FilePath => _file.FilePath;

    public WorkspaceSettings Load()
    {
        try
        {
            return Read();
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException or JsonException or InvalidOperationException or NotSupportedException)
        {
            return new WorkspaceSettings();
        }
    }

    /// <summary>
    /// Reads the section. A value that can't be read (a hand-edited value of the wrong type) is
    /// left out, and the other preferences are kept: one bad value never resets them all, and
    /// the next save repairs the section.
    /// </summary>
    private WorkspaceSettings Read()
    {
        var node = _file.ReadSection(SectionName);
        if (node is null)
        {
            return new WorkspaceSettings();
        }

        try
        {
            return node.Deserialize<WorkspaceSettings>(Options) ?? new WorkspaceSettings();
        }
        catch (Exception ex) when (ex is JsonException or InvalidOperationException or NotSupportedException)
        {
            if (node is not System.Text.Json.Nodes.JsonObject section)
            {
                return new WorkspaceSettings();
            }

            var readable = new System.Text.Json.Nodes.JsonObject();
            foreach (var (name, value) in section)
            {
                var one = new System.Text.Json.Nodes.JsonObject { [name] = value?.DeepClone() };
                try
                {
                    _ = one.Deserialize<WorkspaceSettings>(Options);
                    readable[name] = value?.DeepClone();
                }
                catch (Exception inner) when (inner is JsonException or InvalidOperationException or NotSupportedException)
                {
                    System.Diagnostics.Trace.TraceWarning($"Ignored the unreadable editor setting \"{name}\" in {FilePath}: {inner.Message}");
                }
            }

            return readable.Deserialize<WorkspaceSettings>(Options) ?? new WorkspaceSettings();
        }
    }

    /// <summary>
    /// Saves the section. Throws <see cref="IOException"/> or <see cref="UnauthorizedAccessException"/>
    /// when the file can't be read or written (nothing is written then).
    /// </summary>
    public void Save(WorkspaceSettings settings)
    {
        ArgumentNullException.ThrowIfNull(settings);
        _file.WriteSection(SectionName, JsonSerializer.SerializeToNode(settings, Options));
    }

    /// <summary>
    /// Changes the section: the preferences read (see <see cref="Read"/>), changed, saved.
    /// </summary>
    public void Update(Func<WorkspaceSettings, WorkspaceSettings> change)
    {
        ArgumentNullException.ThrowIfNull(change);
        Save(change(Read()));
    }

    /// <summary>
    /// <see cref="Update"/> for preferences that are nice to keep but must never stop what the
    /// creator is doing (the last project, the export folder, the language, the welcome tour):
    /// a failed write is logged and returns false.
    /// </summary>
    public bool TryUpdate(Func<WorkspaceSettings, WorkspaceSettings> change)
    {
        try
        {
            Update(change);
            return true;
        }
        catch (Exception ex) when (ex is IOException or UnauthorizedAccessException)
        {
            System.Diagnostics.Trace.TraceWarning($"Could not save the editor settings to {FilePath}: {ex.Message}");
            return false;
        }
    }
}
