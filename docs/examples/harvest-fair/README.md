# Harvest Fair

A festival staged across two maps, whose dialogue and ending change with a
relationship and a quest. It is the worked example for the
[Story window](../../CREATOR-GUIDE.md#the-story-window): the story graph, the
scene timeline, test states, a translation in context and the rehearsal.

- **The festival.** The Harvest Fair is on the first day of fall, the day a
  new game starts. Its program takes the player from the Market Square to
  the Fairground, puts Odile and Bram there, gives Odile a festival dialogue
  (one answer needs two hearts) and makes the judging table the festival's
  activity (`settings.calendar.festivals` in [project.json](project.json)).
- **The scene.** The activity plays the cutscene `cutscene-fair`. It opens on
  the Fairground, where two `place` steps put Odile and Bram on their marks
  (so the scene is blocked the same from a test state as from a festival
  visit), cuts to Orchard Hill for the bonfire with a `scene` step
  (Odile is put there with a `place` step, and the camera pans to the fire)
  and cuts back before it ends.
- **A relationship changes the dialogue.** With 250 friendship points (two
  hearts) Odile kept the place beside her; without, she barely looks up.
- **A quest changes the ending.** With the quest *Windfalls for Odile*
  completed her cider takes the blue ribbon, and staying for the bonfire
  ends with a jug of cider; without it there is no ribbon and another line
  by the fire.
- **Rewards once.** The cutscene sets `fair-judged` when it closes and jumps
  over everything when the flag is set, so playing it again gives nothing.
- **Test states.** Four named states put the game at the fair with and
  without the friendship and the quest, so every version of the scene can be
  looked at without playing up to it.
- **A translation.** The game is translated into German (`de`), with one
  line long enough to wrap over several rows of the line box.

Open the folder in Tractr and press **Story** on the Content tab, or check
and rehearse it from the command line:

```sh
dotnet run --project src/FarmEngine.Cli -- check docs/examples/harvest-fair
dotnet run --project src/FarmEngine.Cli -- compile docs/examples/harvest-fair --out harvest-fair.cart
cargo run -p farm-player -- --cart harvest-fair.cart --headless --rehearse cutscene-fair
cargo run -p farm-player -- --cart harvest-fair.cart --headless --rehearse cutscene-fair --locale de
```

The rehearsal plays both answers, skips each and plays each a second time
([Rehearsing cutscenes](../../PLAYER.md#rehearsing-cutscenes-with---rehearse)).
The player's tests
([harvest_fair.rs](../../../crates/farm-player/tests/harvest_fair.rs)) run it
from all four test states and check what must hold:

| What | How it is checked |
|---|---|
| Every branch plays, skips and replays | Four states and two answers make eight plays; each ends back on the Fairground, the skipped play leaves the same items, flags and place, and a second play changes nothing. |
| The relationship and the quest change the scene | The lines of the eight plays all differ; the ribbon comes only with the quest, the cider only for who stays with a ribbon. |
| Actors and camera across two maps | At the judging the player stands at (6, 5) facing up and the festival's guests are on the grounds; at the bonfire the scene is Orchard Hill, the player is at (5, 6), Odile at (6, 6), the camera is centred on tile (5, 3) and the fade has cleared. |
| Portraits | Odile's warm welcome shows her `happy` portrait and her last line by the fire the `moved` one. |
| The translation in context | In German every line and answer is the translated text, on the same stage, with the same results. |
