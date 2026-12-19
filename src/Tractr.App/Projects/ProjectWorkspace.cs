using Avalonia.Threading;
using FarmEngine.Authoring;
using FarmEngine.Authoring.Net;
using FarmEngine.Schemas;

namespace Tractr.App.Projects;

/// <summary>Why <see cref="ProjectWorkspace.Current"/> changed.</summary>
public enum ProjectChangeKind
{
    /// <summary>A different project was opened (new/open/import/first launch).</summary>
    Opened,

    /// <summary>An editor edit (tile paint, undo/redo) — same project.</summary>
    Edited,

    /// <summary>Playtest results were kept (keep-changes exit).</summary>
    PlaytestKept,
}

public sealed class ProjectChangedEventArgs(ProjectChangeKind kind) : EventArgs
{
    public ProjectChangeKind Kind { get; } = kind;
}

/// <summary>
/// The open project and its persistence (web <c>useLocalKV</c> + projects.ts +
/// App.tsx history): opening/creating projects, editor edits with undo/redo, and debounced
/// autosave to the <see cref="ProjectStore"/>. Shared by the game surface (views) and the
/// File-menu project commands. UI-thread only.
/// </summary>
/// <remarks>
/// The project and its history live in an F# <see cref="Document"/> (docs/dev/ARCHITECTURE.md: "F#
/// understands the project"). Every change is an <see cref="Edit"/> applied through
/// <see cref="Documents"/>; this class only holds the current document, fires events and saves.
/// </remarks>
public sealed class ProjectWorkspace
{
    private readonly TimeSpan _autosaveDelay;
    private readonly TimeProvider _time;
    private DebounceTimer? _autosaveTimer;
    private Document? _document;
    private bool _dirty;
    private ProjectLock? _lock;
    private sealed record SaveResult(FileStamp? Stamp, string? Error, bool Conflict);
    private sealed record PendingSave(GameProject Project, Task<SaveResult> Write);
    private PendingSave? _saving;

    /// <summary>True while the immutable autosave snapshot is being written on a worker.</summary>
    public bool IsSaving => _saving is not null;

    /// <summary>The open project file as this editor last read or wrote it (<see cref="SaveConflict"/>).</summary>
    private FileStamp? _diskStamp;

    /// <param name="store">Where projects are saved.</param>
    /// <param name="settings">The app settings (last project).</param>
    /// <param name="autosaveDelay">How long edits wait for more edits before they are saved (1 s; zero saves every edit at once).</param>
    /// <param name="time">The clock the autosave delay runs on (tests pass a fake one).</param>
    public ProjectWorkspace(ProjectStore store, AppSettingsStore settings, TimeSpan? autosaveDelay = null, TimeProvider? time = null)
    {
        Store = store ?? throw new ArgumentNullException(nameof(store));
        Settings = settings ?? throw new ArgumentNullException(nameof(settings));
        _autosaveDelay = autosaveDelay ?? TimeSpan.FromSeconds(1);
        _time = time ?? TimeProvider.System;
    }

    /// <summary>Undo depth (web <c>UNDO_LIMIT</c>), owned by the F# document.</summary>
    public static int UndoLimit => Documents.UndoLimit;

    /// <summary>Workspace over the default app-data folder (<see cref="AppDataPaths.DefaultRoot"/>).</summary>
    public static ProjectWorkspace CreateDefault(string? rootDirectory = null)
    {
        var root = rootDirectory ?? AppDataPaths.DefaultRoot;
        return new ProjectWorkspace(new ProjectStore(root), new AppSettingsStore(AppDataPaths.SettingsFile(root)));
    }

    public ProjectStore Store { get; }

    public AppSettingsStore Settings { get; }

    public GameProject? Current => _document?.Project;

    /// <summary>The open document (project + history); null before the first <see cref="Open"/>.</summary>
    public Document? Document => _document;

    public bool CanUndo => _document is { } document && Documents.CanUndo(document);

    public bool CanRedo => _document is { } document && Documents.CanRedo(document);

    /// <summary>What Undo would take back ("paint tiles"), or null when there is nothing to undo.</summary>
    public string? UndoLabel => _document is { } document ? Documents.UndoLabel(document) : null;

    /// <summary>What Redo would do again, or null when there is nothing to redo.</summary>
    public string? RedoLabel => _document is { } document ? Documents.RedoLabel(document) : null;

    /// <summary>True when edits are waiting for the debounced autosave.</summary>
    public bool HasPendingSave => _dirty;

    /// <summary>
    /// True when the last save was refused because the project file changed on disk since this
    /// editor read or wrote it (a text editor, a sync client, git, another window). Nothing is
    /// overwritten until the creator chooses: <see cref="OverwriteDiskVersion"/> (keep the
    /// editor's version) or <see cref="ReloadFromDisk"/> (take the file's).
    /// </summary>
    public bool SaveConflict { get; private set; }

    /// <summary>
    /// After <see cref="FlushPendingSave"/>: edits that exist only in memory because saving
    /// failed (<see cref="SaveError"/> says why). Closing, installing an update or opening
    /// another project would lose them.
    /// </summary>
    public bool HasUnsavedChanges => _dirty && _document is not null && SaveError is not null;

    /// <summary>
    /// Why the last save failed (disk full, no permission…), or null while saving works. The
    /// edits stay open and pending; the next edit or <see cref="RetrySave"/> tries again.
    /// </summary>
    public string? SaveError { get; private set; }

    /// <summary>
    /// A form's confirmation: "<paramref name="subject"/> saved<paramref name="detail"/>." while
    /// saving works, "… applied … (not yet saved to disk)." while it fails, so a form never says
    /// "saved" under the banner that says nothing can be saved.
    /// </summary>
    public string SavedText(string subject, string detail = "") => SaveError is null
        ? $"{subject} saved{detail}."
        : $"{subject} applied{detail} (not yet saved to disk).";

    public event EventHandler<ProjectChangedEventArgs>? ProjectChanged;

    /// <summary>
    /// Raised before the open project is left (another one opens, the editor closes): forms
    /// apply the fields the creator typed but did not save yet, so they are not lost (#87). A
    /// form whose fields cannot be applied (text in a number field) says so through
    /// <see cref="LeavingEventArgs.DraftsRefused"/>.
    /// </summary>
    public event EventHandler<LeavingEventArgs>? Leaving;

    /// <summary>
    /// Lets the forms apply their unsaved fields (<see cref="Leaving"/>); call before the project
    /// is left. False when some could not be applied: leaving now would lose them.
    /// </summary>
    public bool ApplyDrafts()
    {
        if (_document is null)
        {
            return true;
        }

        var args = new LeavingEventArgs();
        Leaving?.Invoke(this, args);
        return !args.DraftsRefused;
    }

    /// <summary>How many handlers follow <see cref="ProjectChanged"/> (tests check that replaced editors let go).</summary>
    internal int ProjectChangedHandlerCount => ProjectChanged?.GetInvocationList().Length ?? 0;

    /// <summary>
    /// Shows an error a <see cref="ProjectChanged"/> handler (a view refreshing) threw, and
    /// returns true when it was shown (the editor's error screen); unhandled errors propagate.
    /// </summary>
    public Func<Exception, bool>? ViewErrorHandler { get; set; }

    /// <summary>
    /// Raised when saving starts failing and when it works again (web <c>useLocalKV</c>: the
    /// first failure is announced loudly, then nothing until a save succeeds). Read
    /// <see cref="SaveError"/> for the state.
    /// </summary>
    public event EventHandler? SaveStatusChanged;

    /// <summary>
    /// First launch / startup: reopen the last project; else the most recent one; else create
    /// the Starter Farm sample. Projects that fail to load are skipped (the error is returned).
    /// </summary>
    public IReadOnlyList<string> OpenStartupProject()
    {
        // Half-written temp files of an editor that was killed mid-save.
        Store.DeleteStaleTempFiles();
        if (Path.GetDirectoryName(Path.GetFullPath(Settings.FilePath)) is { } settingsDirectory)
        {
            Tractr.Updates.AtomicFile.DeleteStaleTempFiles(settingsDirectory, TimeSpan.FromMinutes(10));
        }

        var errors = new List<string>();
        var candidates = new List<string>();
        if (Settings.Load().LastProjectId is { } last)
        {
            candidates.Add(last);
        }

        candidates.AddRange(Store.List().Select(p => p.Id).Where(id => !candidates.Contains(id)));
        foreach (var id in candidates)
        {
            if (!Store.Exists(id))
            {
                continue;
            }

            if (_lock?.Id != id && ProjectLock.IsHeldElsewhere(Store, id))
            {
                errors.Add($"{StoredName(id) ?? id}: {OpenElsewhere}");
                continue;
            }

            var loaded = Store.Load(id);
            if (loaded.Ok)
            {
                Open(loaded.Project!, save: false);
                return errors;
            }

            errors.Add($"{id}: {string.Join("; ", loaded.Errors)}");
        }

        Open(CreateProject("starter", "Starter Farm"));
        return errors;
    }

    /// <summary>A new project from a template with a fresh id (not yet opened).</summary>
    public GameProject CreateProject(string template, string name)
    {
        var id = Store.NewId();
        return ProjectCatalog.CreateNewProject(template, string.IsNullOrWhiteSpace(name) ? "Untitled Game" : name.Trim(), id, DateTimeOffset.UtcNow.ToUnixTimeMilliseconds());
    }

    /// <summary>Makes <paramref name="project"/> current (saving it) and remembers it for next launch.</summary>
    public void Open(GameProject project, bool save = true)
    {
        ArgumentNullException.ThrowIfNull(project);
        ApplyDrafts();
        FlushPendingSave();
        TakeLock(project.Id);
        var opened = project.WithMode(project.Mode == "play" ? "tiles" : project.Mode);
        _document = Documents.Create(opened);
        // The previous project's state ends here (its unsaved edits were dealt with by the caller).
        _dirty = false;
        SaveConflict = false;
        _diskStamp = Store.Stamp(project.Id);
        if (save || !Store.Exists(project.Id))
        {
            _dirty = !TrySave(opened);
        }
        else
        {
            SetSaveError(null);
        }

        // Best effort: an unwritable settings.json must not leave the views on the old project.
        Settings.TryUpdate(s => s with
        {
            LastProjectId = project.Id,
            RecentProjectIds = [project.Id, .. (s.RecentProjectIds ?? []).Where(id => id != project.Id).Take(RecentLimit - 1)],
        });
        RaiseProjectChanged(ProjectChangeKind.Opened);
    }

    /// <summary>How many projects File → Recent Projects lists.</summary>
    public const int RecentLimit = 8;

    /// <summary>
    /// The projects opened most recently that are still stored, newest first, with the names the
    /// project list shows (the open project included).
    /// </summary>
    public IReadOnlyList<ProjectSummary> RecentProjects()
    {
        var stored = Store.List().ToDictionary(summary => summary.Id, StringComparer.Ordinal);
        return (Settings.Load().RecentProjectIds ?? [])
            .Where(stored.ContainsKey)
            .Select(id => stored[id])
            .Take(RecentLimit)
            .ToList();
    }

    /// <summary>Why a project can't be opened while another window has it.</summary>
    public const string OpenElsewhere = "It is open in another Tractr window. Close it there first, or open a copy (Duplicate in the project list).";

    /// <summary>Loads project <paramref name="id"/> from the store and opens it (refused while another window has it open).</summary>
    public ProjectLoadResult OpenById(string id)
    {
        if (_lock?.Id != id && ProjectLock.IsHeldElsewhere(Store, id))
        {
            return ProjectLoadResult.Fail(OpenElsewhere);
        }

        var loaded = Store.Load(id);
        if (loaded.Ok)
        {
            Open(loaded.Project!, save: false);
        }

        return loaded;
    }

    /// <summary>The name the project list shows for <paramref name="id"/>, or null when it is not stored.</summary>
    public string? StoredName(string id) => Store.List().FirstOrDefault(summary => summary.Id == id)?.Name;

    /// <summary>
    /// After the project list renamed the open project on disk: takes the stored name as an
    /// undoable edit, so the open document and the next autosave keep it. False when the names
    /// already agree (or nothing is open). <paramref name="storedName"/> is the name read before
    /// something else rewrote the file (a kept playtest saves the pre-play name); null reads it now.
    /// </summary>
    public bool AdoptStoredName(string? storedName = null)
    {
        if (Current is not { } project)
        {
            return false;
        }

        var stored = storedName ?? StoredName(project.Id);
        return stored is not null && stored != project.Name && !string.IsNullOrWhiteSpace(project.Name)
            && Apply(Edits.SetProjectInfo(stored, project.Version));
    }

    /// <summary>
    /// Editor mutation with undo capture (web <c>editProject</c>): applies an F# <see cref="Edit"/>.
    /// No-ops are not recorded and return false. Schedules an autosave.
    /// </summary>
    public bool Apply(Edit edit)
    {
        ArgumentNullException.ThrowIfNull(edit);
        if (_document is null)
        {
            return false;
        }

        return _group is { } group
            ? Commit(Documents.ApplyInStroke(_document, group, edit), ProjectChangeKind.Edited)
            : Commit(Documents.Apply(_document, edit), ProjectChangeKind.Edited);
    }

    /// <summary>The stroke id every <see cref="Apply"/> joins while a <see cref="Group"/> is open.</summary>
    private string? _group;

    /// <summary>
    /// Until the returned scope is disposed, every <see cref="Apply"/> lands in ONE undo entry
    /// (Settings' "Save settings" saves several sections as one step). Nested groups join the
    /// outer one.
    /// </summary>
    public IDisposable Group()
    {
        if (_group is not null)
        {
            return new GroupScope(null);
        }

        _group = "group-" + Guid.NewGuid().ToString("N");
        EndStroke();
        return new GroupScope(this);
    }

    private sealed class GroupScope(ProjectWorkspace? owner) : IDisposable
    {
        private ProjectWorkspace? _owner = owner;

        public void Dispose()
        {
            if (_owner is { } workspace)
            {
                workspace._group = null;
                workspace.EndStroke();
            }

            _owner = null;
        }
    }

    /// <summary>
    /// An edit to editor state kept in the project that is not content (the tile brush): no
    /// undo entry, so picking a brush never uses up undo depth or answers Ctrl+Z (#45). Still
    /// autosaved. False when nothing changed.
    /// </summary>
    public bool ApplyWithoutHistory(Edit edit)
    {
        ArgumentNullException.ThrowIfNull(edit);
        if (_document is null)
        {
            return false;
        }

        return Commit(Documents.ApplyWithoutHistory(_document, edit), ProjectChangeKind.Edited);
    }

    /// <summary>
    /// A drag-stroke edit (web <c>beginPaintStroke</c>/<c>endPaintStroke</c>): every edit with the
    /// same <paramref name="strokeId"/> lands in ONE undo entry. Use a fresh id per pointer press.
    /// </summary>
    public bool ApplyInStroke(string strokeId, Edit edit)
    {
        ArgumentNullException.ThrowIfNull(strokeId);
        ArgumentNullException.ThrowIfNull(edit);
        if (_document is null)
        {
            return false;
        }

        return Commit(Documents.ApplyInStroke(_document, strokeId, edit), ProjectChangeKind.Edited);
    }

    /// <summary>Ends the current drag stroke, so the next stroke edit starts a new undo entry.</summary>
    public void EndStroke()
    {
        if (_document is { } document)
        {
            _document = Documents.EndStroke(document);
        }
    }

    public bool Undo()
    {
        if (_document is null || !Documents.CanUndo(_document))
        {
            return false;
        }

        return Commit(Documents.Undo(_document), ProjectChangeKind.Edited);
    }

    public bool Redo()
    {
        if (_document is null || !Documents.CanRedo(_document))
        {
            return false;
        }

        return Commit(Documents.Redo(_document), ProjectChangeKind.Edited);
    }

    /// <summary>Keep-changes playtest exit: the synced project replaces the current one (saved), as one undo step.</summary>
    public void KeepPlaytestResult(GameProject project)
    {
        ArgumentNullException.ThrowIfNull(project);
        var kept = project.WithMode("tiles");
        _document = _document is { } document
            ? Documents.Apply(document, Edits.ReplaceProject(kept))
            : Documents.Create(kept);
        SetCurrent(ProjectChangeKind.PlaytestKept);
        FlushPendingSave();
    }

    /// <summary>
    /// Writes pending edits now (exit, project switch). A failed write never throws: the edits
    /// stay pending and <see cref="SaveError"/> says why.
    /// </summary>
    public void FlushPendingSave()
    {
        _autosaveTimer?.Stop();
        FinishAutosave();
        if (_dirty && _document is { } document)
        {
            _dirty = !TrySave(document.Project);
        }
    }

    /// <summary>"Retry save": writes the open project now, pending edits or not. False when it failed again.</summary>
    public bool RetrySave()
    {
        _autosaveTimer?.Stop();
        if (_document is not { } document)
        {
            return false;
        }

        _dirty = !TrySave(document.Project);
        return !_dirty;
    }

    /// <summary>
    /// The project file changed on disk (<see cref="SaveConflict"/>) and the creator keeps the
    /// editor's version: writes it over the file. False when the write fails.
    /// </summary>
    public bool OverwriteDiskVersion()
    {
        _autosaveTimer?.Stop();
        if (_document is not { } document)
        {
            return false;
        }

        _dirty = !TrySave(document.Project, overwriteChanges: true);
        return !_dirty;
    }

    /// <summary>
    /// The project file changed on disk (<see cref="SaveConflict"/>) and the creator takes the
    /// file's version: the editor's unsaved edits are dropped and the file is opened again.
    /// </summary>
    public ProjectLoadResult ReloadFromDisk()
    {
        if (Current is not { } project)
        {
            return ProjectLoadResult.Fail("No project is open.");
        }

        _autosaveTimer?.Stop();
        FinishAutosave();
        // The editor's version is dropped only once the file's version is open: when the file
        // cannot be read (invalid JSON from another program), the edits on screen are still the
        // only good copy, and closing must still offer to keep them.
        var wasDirty = _dirty;
        _dirty = false;
        ProjectLoadResult loaded;
        try
        {
            loaded = OpenById(project.Id);
        }
        catch
        {
            _dirty = wasDirty;
            throw;
        }

        if (!loaded.Ok)
        {
            _dirty = wasDirty;
        }

        return loaded;
    }

    /// <summary>
    /// The project list rewrote the open project's file (a rename): that version is this
    /// editor's own, not an outside change, so the next save may replace it.
    /// </summary>
    public void AcceptStoreChange()
    {
        FinishAutosave();
        if (Current is { } project)
        {
            _diskStamp = Store.Stamp(project.Id);
        }
    }

    /// <summary>
    /// Lets go of the open project's lock file (the window closed), so another window or the
    /// next launch can open it. Pending edits are written first.
    /// </summary>
    public void ReleaseLock()
    {
        FlushPendingSave();
        _lock?.Dispose();
        _lock = null;
    }

    private void TakeLock(string id)
    {
        if (_lock?.Id == id)
        {
            return;
        }

        // The new lock first: when it is busy, the open project keeps its own.
        var (result, taken) = ProjectLock.TryAcquire(Store, id);
        if (result == LockResult.Busy)
        {
            throw new InvalidOperationException(OpenElsewhere);
        }

        _lock?.Dispose();
        _lock = taken;
    }

    private bool TrySave(GameProject project, bool overwriteChanges = false)
    {
        FinishAutosave();
        var result = WriteProject(project, _diskStamp, overwriteChanges);
        PublishSave(result);
        return result.Error is null;
    }

    /// <summary>Disk-only work: never touches the document, view state or UI events.</summary>
    private SaveResult WriteProject(GameProject project, FileStamp? expected, bool overwriteChanges = false)
    {
        try
        {
            if (!overwriteChanges && expected is { } previous && Store.Stamp(project.Id) is { } actual && actual != previous)
            {
                System.Diagnostics.Trace.TraceWarning($"Not saving project {project.Id}: {Store.PathFor(project.Id)} changed on disk ({previous} → {actual}).");
                return new SaveResult(null, "The project file was changed outside this editor (by another program or window).", true);
            }
            Store.Save(project);
            return new SaveResult(Store.Stamp(project.Id), null, false);
        }
#pragma warning disable CA1031 // Autosave failures must preserve the draft and report SaveError, including worker serialization failures.
        catch (Exception error)
#pragma warning restore CA1031
        {
            System.Diagnostics.Trace.TraceError($"Saving project {project.Id} failed: {error}");
            return new SaveResult(null, error.Message, false);
        }
    }

    private void PublishSave(SaveResult result)
    {
        if (result.Error is null) _diskStamp = result.Stamp;
        var conflictChanged = result.Conflict != SaveConflict;
        SaveConflict = result.Conflict;
        SetSaveError(result.Error, conflictChanged);
    }

    private void StartAutosave()
    {
        if (_saving is { } previous)
        {
            if (!previous.Write.IsCompleted) return;
            CompleteAutosave(previous, reschedule: false);
        }
        if (!_dirty || Current is not { } project) return;
        var expected = _diskStamp;
        var pending = new PendingSave(project, Task.Run(() => WriteProject(project, expected)));
        _saving = pending;
        _ = ObserveAutosave(pending);
    }

    private async Task ObserveAutosave(PendingSave pending)
    {
        await pending.Write.ConfigureAwait(false);
        Dispatcher.UIThread.Post(() => CompleteAutosave(pending, reschedule: true));
    }

    private void CompleteAutosave(PendingSave pending, bool reschedule)
    {
        // An explicit flush may already have consumed this completion before its UI callback.
        if (!ReferenceEquals(_saving, pending)) return;
        var result = pending.Write.GetAwaiter().GetResult();
        _saving = null;
        _dirty = result.Error is not null || !ReferenceEquals(Current, pending.Project);
        PublishSave(result);
        if (reschedule && _dirty && result.Error is null) ScheduleSave();
    }

    private void FinishAutosave()
    {
        if (_saving is { } pending) CompleteAutosave(pending, reschedule: false);
    }

    private void SetSaveError(string? error, bool forceNotify = false)
    {
        var changed = forceNotify || (error is null) != (SaveError is null);
        SaveError = error;
        if (changed)
        {
            SaveStatusChanged?.Invoke(this, EventArgs.Empty);
        }
    }

    private bool Commit(Document next, ProjectChangeKind kind)
    {
        // A no-op may still hand back a new document (a stroke ended); only a project change counts.
        var changed = !ReferenceEquals(next.Project, _document?.Project);
        _document = next;
        if (!changed)
        {
            return false;
        }

        SetCurrent(kind);
        return true;
    }

    private void SetCurrent(ProjectChangeKind kind)
    {
        ScheduleSave();
        RaiseProjectChanged(kind);
    }

    /// <summary>
    /// Tells every view, one at a time: a view that throws goes to <see cref="ViewErrorHandler"/>
    /// and the others still hear about the change.
    /// </summary>
    private void RaiseProjectChanged(ProjectChangeKind kind)
    {
        var args = new ProjectChangedEventArgs(kind);
        foreach (var handler in ProjectChanged?.GetInvocationList() ?? [])
        {
            try
            {
                ((EventHandler<ProjectChangedEventArgs>)handler)(this, args);
            }
#pragma warning disable CA1031 // Handed to the error screen, or rethrown.
            catch (Exception ex)
#pragma warning restore CA1031
            {
                if (ViewErrorHandler?.Invoke(ex) != true)
                {
                    throw;
                }
            }
        }
    }

    private void ScheduleSave()
    {
        _dirty = true;
        if (_autosaveDelay <= TimeSpan.Zero)
        {
            FlushPendingSave();
            return;
        }

        // Debounced: every edit restarts the delay, so a burst of edits is written once.
        _autosaveTimer ??= new DebounceTimer(_time, _autosaveDelay, StartAutosave);
        _autosaveTimer.Start();
    }
}

/// <summary>What the forms said when the project was about to be left (<see cref="ProjectWorkspace.Leaving"/>).</summary>
public sealed class LeavingEventArgs : EventArgs
{
    /// <summary>Some typed fields could not be applied; their forms say why.</summary>
    public bool DraftsRefused { get; set; }
}
