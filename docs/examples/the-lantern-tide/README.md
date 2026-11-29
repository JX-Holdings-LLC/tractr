# The Lantern Tide

The lighthouse has gone dark, and the tide is coming in backwards. Rook
inherits a coastal farm and a clue from their grandmother. To find out what
happened, grow three strange crops and follow the shore from Stillwater Farm
to Brine Quay, Whisperwood, and the Lantern Vault.

The story takes four nights of growing, with time to explore between harvests.
Listen for the optional mystery at the edge of the water. The maps, crop
sprites, character art, title illustration, and two music tracks were made
for this game.

## Play in Tractr

1. In Tractr, choose **File → Import Project JSON** and select `project.json`
   from this folder. Keep the adjoining asset and content folders with it.
2. Press **F5** to start Play Mode. Talk to Mara beside the first farm bed.
3. Open the journal with **J** whenever you need the next step.

| Key | Action |
| --- | --- |
| WASD or arrow keys | Move and face what you want to use |
| E | Talk, inspect, plant, or harvest |
| Q | Water the tile you face |
| T | Till a new bed |
| Z | Sleep and advance to the next day |
| I / J | Open inventory / journal |
| Esc | Close a panel or open the menu |

You can sleep anywhere. The first seed is already planted. Use the seed tin
by the farmhouse if you need a spare.

## Export a standalone game

Use **File → Export Game** in the editor. From a Tractr checkout, the command
line can also check the project and export a web build with the matching
[web player template](../../EXPORT.md#export-from-the-command-line).

```sh
dotnet run --project src/FarmEngine.Cli -- check docs/examples/the-lantern-tide
dotnet run --project src/FarmEngine.Cli -- export docs/examples/the-lantern-tide --target web --out dist --templates path/to/players
```
