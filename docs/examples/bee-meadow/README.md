# Bee Meadow

The starter farm with two pieces of game code, made to show how an unusual
mechanic is added, bound and explained ([Plugins](../../PLUGINS.md)):

- **A pollination minigame from a pack.** The installed pack **Pollination**
  ([pollination-mod.json](../../../fixtures/projects/pollination-mod.json))
  brings one minigame kind, `pollination:pollinate`: fly a bee to every
  flower of a meadow before the time runs out. The plugin draws the meadow,
  the flowers and the bee itself, shows the game's honey item over a visited
  flower, and scores the share of flowers visited. The pack owns no content;
  the game binds the kind:
  - the minigame **Meadow Rounds** uses the kind, tunes it (`flowers`,
    `seconds`) and pays by score: nothing, one jar of honey, or three;
  - the item **Meadow Honey** has its own art
    ([assets/asset-honey.png](assets/asset-honey.png));
  - the action **Help the bees** (B) starts a round.
- **A weather vane from a project script.**
  [scripts/storm-vane.js](scripts/storm-vane.js) answers the `weather`
  [decision](../../PLUGINS.md#decisions): once the flag `vane-raised` is set,
  a hailstorm the night rolls becomes rain before the night uses it, so the
  beds are watered and nothing is damaged. The game binds it too: the action
  **Raise the weather vane** (V) sets the flag, and the event **The vane hums
  at dawn** runs each morning the vane is up.

Open the folder in Tractr, or check and play it from the command line:

```sh
dotnet run --project src/FarmEngine.Cli -- check docs/examples/bee-meadow
dotnet run --project src/FarmEngine.Cli -- compile docs/examples/bee-meadow --out bee-meadow.cart
cargo run -p farm-player -- --cart bee-meadow.cart
```

## Seeing why

In Play Mode, open the debug drawer, press **Trace rules**, sleep (Z) and
press **Refresh**. Before the vane is raised, the trace says why the dawn
event stayed quiet (`✗ flag vane-raised is set: it is not set`). Press V,
sleep again, and it lists the event as fired and, on a stormy night, the
decision: `script/storm-vane answered weatherId = "rain"`.

The replays in [replays](replays) do the same without a window:

```sh
cargo run -p farm-player -- --headless --cart bee-meadow.cart --replay docs/examples/bee-meadow/replays/storm.json
cargo run -p farm-player -- --headless --cart bee-meadow.cart --replay docs/examples/bee-meadow/replays/storm-with-vane.json
cargo run -p farm-player -- --headless --cart bee-meadow.cart --trace --replay docs/examples/bee-meadow/replays/why-no-hum.json
```

| Replay | Shows |
|---|---|
| `storm.json` | The first night of this seed is a hailstorm. |
| `storm-with-vane.json` | With the vane raised, the same night is rain; the trace names the script that decided it. |
| `why-no-hum.json` | Without the vane, the trace says which condition kept the dawn event from running. |

The player's tests ([bee_meadow.rs](../../../crates/farm-player/tests/bee_meadow.rs))
run them on every change, play a round of the minigame from the game's keys,
and check that a game saved between raising the vane and the stormy night
ends exactly like one played without stopping.
