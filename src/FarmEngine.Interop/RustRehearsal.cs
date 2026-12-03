using System.Text;
using System.Text.Json;
using System.Text.Json.Nodes;

namespace FarmEngine.Interop;

/// <summary>What a play changed for the player: only what changed is listed.</summary>
public sealed record RehearsalChanges(
    double Money = 0,
    IReadOnlyDictionary<string, double>? Items = null,
    IReadOnlyDictionary<string, JsonElement>? Flags = null,
    IReadOnlyDictionary<string, string>? Quests = null,
    IReadOnlyDictionary<string, double>? Friendship = null)
{
    public bool IsEmpty => Money == 0 && Count(Items) + Count(Flags) + Count(Quests) + Count(Friendship) == 0;

    private static int Count<T>(IReadOnlyDictionary<string, T>? map) => map?.Count ?? 0;

    /// <summary>"+2 lantern, +50 money, flag festival-won" (or "nothing").</summary>
    public string Describe()
    {
        var parts = new List<string>();
        foreach (var (item, quantity) in Items ?? new Dictionary<string, double>()) parts.Add($"{quantity:+0;-0} {item}");
        if (Money != 0) parts.Add($"{Money:+0;-0} money");
        foreach (var (flag, value) in Flags ?? new Dictionary<string, JsonElement>())
        {
            parts.Add(value.ValueKind switch
            {
                JsonValueKind.True => $"flag {flag}",
                JsonValueKind.False => $"flag {flag} cleared",
                _ => $"{flag} = {value.GetRawText()}",
            });
        }

        foreach (var (quest, status) in Quests ?? new Dictionary<string, string>()) parts.Add($"quest {quest} {status}");
        foreach (var (npc, points) in Friendship ?? new Dictionary<string, double>()) parts.Add($"{points:+0;-0} friendship with {npc}");
        return parts.Count == 0 ? "nothing" : string.Join(", ", parts);
    }
}

/// <summary>Where the player is: a scene and a tile.</summary>
public sealed record RehearsalPlace(string SceneId, int X, int Y);

/// <summary>A point of a scene, in tiles.</summary>
public sealed record RehearsalPoint(double X, double Y);

/// <summary>An actor on the stage: the tile it stands on and the way it faces.</summary>
public sealed record RehearsalActor(string Actor, int X, int Y, string Direction);

/// <summary>The stage at a line: the scene, the centre of the view, the fade and the actors.</summary>
public sealed record RehearsalStage(string SceneId, RehearsalPoint Camera, double Fade, IReadOnlyList<RehearsalActor> Actors);

/// <summary>A line or question as the game showed it.</summary>
public sealed record RehearsalLine(int Step, string Text, RehearsalStage Stage, string? Speaker = null, string? SpeakerName = null, string? Expression = null, IReadOnlyList<string>? Options = null);

/// <summary>An answer a play gave.</summary>
public sealed record RehearsalChoice(int Step, string Question, int Index, string Answer, int Of);

/// <summary>The same answers with the cutscene skipped.</summary>
public sealed record RehearsalSkip(bool Same, RehearsalChanges Changes, RehearsalPlace End);

/// <summary>One way through a cutscene.</summary>
public sealed record RehearsalPath(
    IReadOnlyList<RehearsalChoice> Choices,
    IReadOnlyList<RehearsalLine> Lines,
    string Outcome,
    double Ticks,
    RehearsalChanges Changes,
    RehearsalPlace End,
    RehearsalChanges Again,
    string StateHash,
    RehearsalSkip? Skipped = null)
{
    /// <summary>The answers as text: "Yes → Stay" ("no questions" without one).</summary>
    public string Title => Choices.Count == 0 ? "no questions" : string.Join(" → ", Choices.Select(choice => choice.Answer));
}

/// <summary>Something a rehearsal found; an error makes it fail.</summary>
public sealed record RehearsalFinding(string Kind, bool Error, string Text, int? Path = null);

/// <summary>The rehearsal of one cutscene.</summary>
public sealed record RehearsalCutscene(string CutsceneId, string Name, bool Skippable, IReadOnlyList<RehearsalPath> Paths, IReadOnlyList<RehearsalFinding> Findings, bool Truncated = false);

/// <summary>The rehearsal of a game's cutscenes.</summary>
public sealed record RehearsalReport(bool Ok, IReadOnlyList<RehearsalCutscene> Cutscenes, IReadOnlyList<string>? Notes = null);

/// <summary>
/// Rehearsals (<c>farm_player::rehearsal</c> through <c>fe_rehearse</c>): a cutscene played down
/// every branch on a new game of a cartridge, skipped and played again, with what each way showed
/// and gave. The game's scripts and plugins run as they do in the game.
/// </summary>
public static class RustRehearsal
{
    /// <summary>
    /// Rehearses <paramref name="cutsceneId"/> (every cutscene when empty) of a cartridge.
    /// </summary>
    /// <param name="cartridge">The compiled game.</param>
    /// <param name="cutsceneId">The cutscene, or empty for all of them.</param>
    /// <param name="testStateJson">Where the game is when the cutscene starts (a test state as JSON); null: a new game.</param>
    /// <param name="locale">The language of the lines; null: the game's own.</param>
    /// <param name="maxPaths">The most ways through one cutscene to play; null: the engine's limit.</param>
    public static RehearsalReport Run(byte[] cartridge, string cutsceneId, string? testStateJson = null, string? locale = null, int? maxPaths = null)
    {
        var json = RunJson(cartridge, cutsceneId, testStateJson, locale, maxPaths);
        return InteropJson.Deserialize<RehearsalReport>(json) ?? throw new FarmFfiException("The rehearsal answered nothing.");
    }

    /// <summary><see cref="Run"/> with the report as the engine's JSON.</summary>
    public static string RunJson(byte[] cartridge, string cutsceneId, string? testStateJson = null, string? locale = null, int? maxPaths = null)
    {
        ArgumentNullException.ThrowIfNull(cartridge);
        ArgumentNullException.ThrowIfNull(cutsceneId);
        var request = new JsonObject { ["cutsceneId"] = cutsceneId };
        if (!string.IsNullOrWhiteSpace(testStateJson)) request["testState"] = JsonNode.Parse(testStateJson);
        if (!string.IsNullOrWhiteSpace(locale)) request["locale"] = locale;
        if (maxPaths is { } max) request["maxPaths"] = max;
        var requestBytes = Encoding.UTF8.GetBytes(request.ToJsonString());
        FarmFfi.EnsureAvailable();
        unsafe
        {
            fixed (byte* cart = cartridge)
            fixed (byte* req = requestBytes)
            {
                NativeMethods.FeBytes output = default;
                var result = NativeMethods.fe_rehearse(cart, (nuint)cartridge.Length, req, (nuint)requestBytes.Length, &output);
                var bytes = RustRender.TakeBytes(output);
                if (result != NativeMethods.FeResult.Ok)
                {
                    throw new FarmFfiException($"The rehearsal failed: {Encoding.UTF8.GetString(bytes)}");
                }

                return Encoding.UTF8.GetString(bytes);
            }
        }
    }
}
