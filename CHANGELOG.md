# Changelog

## 0.19.0

Play Mode shows the game you are making, all of it, and the editor is easier
to find your way around.

- **The whole scene in Play Mode.** A playtest fits the whole scene in the
  window, whatever the scene's size and the window's shape, between the
  game's HUD bars. It used to zoom the way an exported game does, which in
  the editor's wide, short play area cut rows off even the Starter Farm.
  **Whole scene** in the toolbar (Ctrl+Shift+W) switches to the game's own
  zoom and following camera, and the editor remembers which you chose.
  Exported games draw as before. The largest map (512×512) plays smoothly
  this way too: the player and what is around them are drawn every frame,
  the rest of the scene within about half a second.
- **Play plays what is on screen.** Fields typed into the Settings, Content
  or Interface tab and not saved are saved when you press Play Mode. A
  playtest used to run the game as last saved, so a changed setting seemed
  to do nothing. A field that can't be applied keeps the editor open on its
  tab, which says what is wrong. The generated forms of Settings (rules,
  farm, combat, relationships, progression, mine bands, properties) now mark
  the tab unsaved, and are saved on Play and when a project is left, like
  its other sections.
- **More room for the game.** The playtest's tools (Restart, Keep changes,
  States, Whole scene, Debug) are in the window's header; the header is
  compact while playing and the game has no margin around it. On a dense
  screen the game's interface keeps its size in Play Mode.
- **Settings.** A bar at the top of the tab says whether anything is
  unsaved, and that Play Mode applies it too; Save settings is the tab's
  main button only then. The form sits beside its section list.
- **Content.** Every content type is on show in a list, grouped by what it
  is for (people and story, farm and items, world, goals, systems) with the
  number of entries your game has of each, in place of a picker of thirty
  names. The entry list takes the tab's height and scrolls.
- **Finding your way.** Each tab's tooltip says what it holds, the mode
  button's says what it does, the Map tab's first hint explains painting and
  playing, and the welcome tour has **Play it now**, straight into the game.
- **Player.** `--whole-scene` fits the whole scene in a `--screenshot`
  picture; frame requests of the embedded and web players take `fitView`.
  A frame on a wide scene no longer reads a whole row of tiles for the
  lights near the camera (a 1080p frame on a 512×512 map: 4.2 ms to 3.6 ms).
- **Toasts.** A toast's text no longer drops its last word under the box
  at interface sizes between the whole ones, as in the editor's Play Mode
  ("Planted Wheat! Water it so it grows.").
- **Plugin sandbox.** The sandbox's JavaScript engine is now quickjs-ng
  0.18.0 (`rquickjs-sys` 0.15.0; it was 0.16.2 and 0.14.0), which fixes
  memory-safety bugs in the engine (RUSTSEC-2026-0709). The engine runs as
  WebAssembly, so those bugs stayed inside a plugin's own sandbox. The
  plugin API is unchanged.

## 0.18.1

Fixes from an audit of the engine, player, plugins, importers and editor.

- **Plugins.** A pack's screen answer is checked with that pack's own
  capabilities, also beside a project script (which is granted every hook).
- **Bad input no longer stops the game or the editor**: deeply nested screen
  expressions and conditions (64 levels at most), `repeat` inside `repeat`
  (stops at the screen's widget limit), Aseprite, Tiled and LDtk files that
  declare huge layers or unpack to too much, saves that declare enormous maps
  or inventories, and numbers that overflowed (monster sight, day length,
  timers, money, energy costs).
- **Events.** A fire-once event fires once even when it sets off its own
  trigger; a `time` event at the day's start minute fires each morning.
- **Saves.** A damaged save no longer replaces the slot's backup; a save
  migration keeps every unit an item on the ground becomes; settings files
  from older versions get keys for the newer actions, and `nan` or `inf`
  values are repaired. The web demo stops saving rather than overwrite saves
  it could not read and has no room to set aside.
- **Editor.** Closing, updating or opening another project waits for fields
  that can't be applied; a failed reload keeps the unsaved changes; one
  unreadable editor preference no longer resets the others; tool windows and
  Aseprite watching stay with their project. A locked export archive is a
  warning, and the Stable channel never installs a pending pre-release.

## 0.18.0

Games look like games from the first run, and the editor's forms have
controls in place of bare numbers.

- **The built-in farm look.** A game with no interface skin draws every
  menu, the HUD, dialogue, toasts and the title screen as game pieces:
  parchment boards in wooden frames with nails, buttons on a lip that press
  down, sunken slots, bars and switches, notched pixel corners and hard
  shadows in place of soft ones, leaf green and harvest gold. Headings,
  buttons and numbers are in Lilita One and body text in Sniglet (both SIL
  Open Font License); the readable-font setting still switches to Atkinson
  Hyperlegible. The title screen shows the game's name as an outlined gold
  logo over its menu on a wooden board. A skin's colours, fonts and panel art
  still replace the built-in ones. The earlier dark and cream palettes stay
  available to hosts as `Theme::cozy` and `Theme::light`.
- **Colours** have a swatch that opens a palette and red/green/blue sliders.
- **Chances** are percent sliders; each season's weather odds are a bar whose
  dividers you drag to trade odds between kinds of weather.
- **Min/max pairs** (yield, days, hearts, floors, prices) share one slider
  with two handles.
- **NPC schedules** have a day bar with draggable entries and a time picker
  for each row.
- **Tiles** read as one line ("scene-farm · tile 3, 6") with **Pick on map**;
  the exact numbers wait under **Exact tile**.
- **Tabs** split the forms of NPCs, items, quests, events, recipes, machines,
  buildings, animals, monsters and terrains.
- **Settings** shows one section at a time, and Mine, People, Farm, Combat and
  Rules say whether they are on.
- **Dragging.** Cutscene steps drag along the timeline to reorder, and steps
  with a length resize from their right edge. Widgets drag in the screen
  tree, and on the preview to move them.

## 0.17.1

The editor is easier to find your way around: one way to save, undo you can
see, and friendlier forms (from an ease-of-use review, #282–#291).

- **Undo and Redo where you can see them.** An **Edit** menu (Undo, Redo,
  Find…) and Undo / Redo buttons in the header. Each names the step it
  undoes ("Undo paint tiles"), and Ctrl+Z, Ctrl+Y (Shift+Cmd+Z on macOS) and
  Ctrl+K work from every tab.
- **File → Recent Projects** reopens one of the last eight projects without
  the Open dialog.
- **Settings has one Save.** **Save settings** and **Revert**, pinned at the
  top of the tab, save or revert every section at once, as one undo step. A
  list of the sections beside the page jumps to each one. The project
  language is a list of language names, collapse energy and money have a line
  of help, and day start and end show their clock time.
- **Content forms.** The header reads "Editing NPC: Old Farmer", the list
  shows names (the id is in the tooltip), the Save / Revert bar stays pinned
  while the form scrolls, and the entry's id and the **Edit as JSON** boxes
  wait in one **Advanced** section at the bottom. Any record with an X and a
  Y gets **Pick on map**.
- **Tabs say what needs attention.** The Problems tab counts errors and
  warnings ("Problems (2)"), Content and Settings show a dot while they hold
  unsaved edits, and Problems names where each problem is ("Item: Flower")
  with the JSON path in its tooltip. Info rows are called tips everywhere.
- **The Map side panel** folds its groups and remembers which are open, the
  keyboard tip can be dismissed, Inspect is a map tool only, and every tile
  is written (x, y) from (0, 0). The header shrinks on short windows.
- **Empty Art and Interface tabs** say what to do first, with a button for
  it.
- **The Starter Farm opens with no problems**: Flowers are sold in the shop
  and the Enchanter's Altar has a recipe.
- **Mods** talk about pack files ("Choose a pack file…"), and the dashboard
  shows the project's version, with the file format in its tooltip.
- **Español (parcial).** The language menu says the Spanish editor is still
  partial; the unsaved-changes bar and the Settings save bar are translated,
  and a test stops new untranslated button labels.
- The nightly fuzzing runs again: `cargo fuzz` now names the gnu target, as
  the sanitizers cannot link the static musl C library.

## 0.17.0

Unusual mechanics that can be added and explained (roadmap milestone E):
game code is asked before a rule takes effect, and the game says why a rule
ran or did not.

- **Decisions.** `api.decide(name, (proposal, state) => answer)` answers a
  rule before it takes effect: `weather` (before the night waters or damages
  anything), `growth` (whether a crop type grows or withers tonight),
  `price` (a shop's quote) and `depletion` (what running out of energy
  does). Packs are asked in load order, then the game's own scripts; the
  last valid answer wins, and an answer that fails or is not valid keeps the
  game's own. A pack lists them in `permissions.decisions`; the install
  review and Problems show them. `onWeatherRoll` stays a notification after
  the night, and its Problems warning points at the `weather` decision.
- **The rule trace.** **Trace rules** in the Play Mode debug drawer lists
  why each event fired or did not, with every condition it checked, what
  changed a variable or a flag and what caused it, why a craft was refused,
  what a machine waits for and what a script decided. `farm-player
  --headless --trace` (or `"trace": true` in a replay) puts the same entries
  in the report. The trace is not part of the game: state hashes, saves and
  replays are the same with it on or off.
- **Errors say where.** An error thrown by a project script or a pack plugin
  ends with the function, file, line and column it came from
  (`at boom (scripts/rules.js:3:12)`), for hooks, conditions, decisions,
  minigames and code that does not parse. The debug drawer lists them under
  **Script errors**, and its title and close button stay in place while the
  rest scrolls.
- **`farmc script <template> <id> <project>`** adds a project script from a
  template that runs as it is: `hook`, `decision` or `condition`.
- **Bee Meadow** ([docs/examples/bee-meadow](docs/examples/bee-meadow/README.md))
  is the worked example: a pack's pollination minigame bound to the game's
  own minigame, action and honey, and a weather vane script that turns a
  storm into rain before the night. Its replays run on every change.
- The TypeScript typings cover `api.decide` and each decision's proposal and
  answer.

Not in this release: a decision for crafting results, minigame kinds defined
by project scripts, and the trace inside the editor's event forms.

## 0.16.1

- Split the automated checks into three tiers so that each test runs once:
  on every pull request (Linux and Windows), at night when `main` has
  changed (macOS, benchmarks, fuzzing and the dependency audit of `main`)
  and in a release (only the files it ships). A failed nightly check opens a
  GitHub issue. No engine or editor behavior changes.

## 0.16.0

Stories and scenes at scale (roadmap milestone D): a linked story graph, a
scene timeline with a stage drawn by the game, and a rehearsal that plays
every branch of a cutscene.

- **The Story window.** **Story** on the Content tab opens the game's story
  in a window with two tabs. The forms and the dialogue script work as
  before, and every change in the window is one undo step.
- **The story graph.** Every dialogue and cutscene is drawn with what leads
  to it and what it leads to: talks, answers, events, actions, festivals,
  heart events, letters, minigame results, the wedding and project scripts.
  Selecting a place lists its callers with their conditions, and a
  dialogue's answers with when each is shown, what it gives and where it
  leads. Dialogues and cutscenes nothing leads to are marked and listed.
- **The scene timeline.** A cutscene's steps sit on tracks over time: lines,
  one track for each actor's blocking, the camera, the screen, audio and
  logic. Steps are added, removed, reordered and edited there.
- **The stage.** The game's own player plays the cutscene to the selected
  step and draws that moment, from a named test state and in any language
  the game is translated into, so a scene that depends on a quest or on
  hearts, and a long translated line, can be looked at without playing up
  to them.
- **Rehearsals.** **Rehearse** plays every branch of a cutscene, plays it
  again skipped and plays it a second time. It reports a play that never
  ends and a skip that leaves the player with something else, and notes a
  reward given twice. `--headless --rehearse <cutscene>|all` (with `--test-state`
  and `--locale`) prints the same report as JSON, with every line shown and
  where the actors and the camera were.
- **Scenes across maps.** Two new cutscene steps: **scene** cuts to another
  map and lands the player on a tile, and **place** makes the player or an
  NPC appear on a tile at once, an NPC also on another map.
- **Problems.** A cutscene nothing starts (`cutscene.neverStarted`) and a
  cutscene step no play reaches (`cutscene.unreachableStep`) are reported.
  A festival's grounds and a map a cutscene cuts to are no longer called
  unreachable, and neither is a dialogue a festival gives its guest or one a
  letter or a cutscene starts.
- **An example.** [Harvest Fair](docs/examples/harvest-fair/README.md) stages
  a festival across two maps; a friendship and a quest change its dialogue
  and its ending. The player's tests rehearse all eight plays of it.
- Not yet: steps are placed with fields, not by dragging on the stage or the
  timeline; the graph is laid out for reading and its places cannot be
  moved; the timeline's times are an estimate (lines at a reading pace) and
  not a recording; cutscene tracks do not run side by side beyond a move or
  a clip that is not waited for.
- The rehearsal is `fe_rehearse` in the engine's C interface (version 5).
  Cutscenes without the new steps play exactly as before; saves and replays
  keep their state hashes.

## 0.15.0

A game's own interface (roadmap milestone C): every screen of a game can be
replaced or added to, with tools in the editor and room for code and art.

- **Screens.** A game's screens are built from widgets and bound to the
  running game: texts fill in names in braces (`{player.name} has {money}`),
  `repeat`, `slots` and `list` show a row for each item of a source (the
  inventory, recipes, quests, a shop's stock, a chest, dialogue options,
  skills, properties, mail, relationships, tools), and `when`, `enabled` and
  the like take expressions. A screen is a modal or an overlay, opens with a
  key or a gamepad button of its own, and keeps variables of its own
  (`local.picked`, `local.tab`).
- **In place of the built-in screens.** A screen can stand in for the
  inventory, quests, crafting, goals, mail, the shop, a chest, the dialogue
  box, the HUD, the pause menu or the title screen. The game shows it
  wherever it showed the built-in one, with the same keys; removing it gives
  the built-in one back.
- **The genre's menus as templates.** The Interface tab adds an editable
  copy of a backpack grid with a detail pane, a backpack list, the crafting
  book, the quest log, the shop counter, a chest, the dialogue box, a HUD
  bar, a corner HUD, a seed bar, the mailbox, the pause menu, the title menu
  and a journal. They are written in the widgets a creator edits and follow
  the player's language (`{tr.inventory.use}`).
- **Widgets.** Beside text, headings, columns, rows, lists, slots, tabs,
  buttons, items, portraits and progress bars: `grid`, `box` (a frame from
  the interface skin or from a creator's own art in nine parts), `layer`
  (free placement by anchor and offset), `image`, `icon`, `spacer` and
  `divider`. Every widget takes a width, a height, a share of the room left
  over, an alignment, a tooltip and the starting focus. A button can have a
  creator's art as its face. Portraits draw the character's portrait.
- **Actions.** Choosing a widget closes or opens a screen, runs a creator
  action, sets a screen variable, holds a seed, plays a sound, asks the game
  shell (`shell:save`), sends a script an action, or sends any engine command
  the built-in screens send, written as JSON
  (`{ "type": "buyItem", "itemId": "{id}", "quantity": 1 }`). A list of
  actions runs in order.
- **Tools.** The Interface tab's **Screens** section lists a game's screens,
  shows the selected one as a tree of widgets with the fields of the
  selected widget, edits the whole screen as JSON, and previews it with the
  game's own player. Each change is one undo step. Problems checks widgets,
  names, sources, expressions, actions, art and keys (`interface.*`).
- **Controls.** A game sets the keys and gamepad buttons it starts with and
  adds inputs of its own (a key or button that opens a screen, runs an
  action or sends a command). The controls hint row names them, "Reset
  controls" in the game goes back to the game's own controls, and players
  can still rebind the built-in actions.
- **Code.** A project script can draw a screen of the interface in place of
  widgets (`"script": "bag"`), also in place of a built-in screen, and
  script screens take the new widgets (images, boxes, grids, layers, icons,
  tooltips). The spacing between a script screen's widgets is now the
  column's `gap` (8 by default) in place of a margin under each widget.
- Not yet: screens have no source for collections, bundles and achievements,
  so the goals panel has no template; the game's Settings screen and save
  slot lists stay built in; players cannot rebind a game's own inputs.
- Projects without an interface play exactly as before; their saves and
  replays keep their state hashes.

## 0.14.0

Crafting with the depth farming has (roadmap milestone B, issue #246):

- Recipe ingredients can be flexible. An input with a `tag` takes any item
  whose tags include it ("any ore"), `anyOf` lists alternative items, and
  `minQuality` turns away units below a crop quality tier. Item tags, until
  now labels for the content tables only, are read by the game for this.
- Recipes gain `catalysts`, items the player must hold that are not used up
  (tongs, a mould), and `fuel`, items used up besides the inputs that never
  set the outputs' quality.
- `outputQuality` gives the outputs the `lowest`, `highest` or `average`
  quality of the input units used, or always one tier; an output can also
  name its own `quality`.
- `unlock.conditions` takes the conditions events use (flags, variables and
  properties, hearts, time), beside the skill, quest and seasons.
- The game takes a flexible input from the first matching stack in the
  backpack. `craft` and `machineLoad` commands take an optional `count` (a
  batch, stopping when the ingredients run out) and `prefer` (items to use
  first, `itemId` or `itemId@quality`).
- Machine types gain a `queue` (jobs waiting behind the running one, up to
  99) and an `outputCapacity` (finished units held before a finished job
  waits for the player to collect). Each job's inputs are used as it is
  loaded, the next job starts when the last finishes, also overnight, and
  finished goods pile up by item and quality. Queues and job qualities are
  saved with the game.
- The crafting menu lists inputs, fuel and kept items with how many the
  player holds, says what is still missing ("Needs 1 more: any ore."), and
  for a queueing machine shows its queue, its finished goods and **Fill
  queue**.
- Pressure Works gains a forge: any two ore, coal and kept tongs make a hull
  plate of the best ore's quality, four jobs at a time, with a replay that
  is saved and loaded halfway.
- Recipes and machine types without the new fields behave exactly as
  before; their projects, saves and replays keep their state hashes.

## 0.13.0

Fixes to what creators could not trust (roadmap section 1):

- A scripted morning reward is no longer lost by continuing from the day's
  autosave. What project scripts and plugins answer to a new day is applied
  as that day starts, and anything still queued is applied before a save is
  written, so each reward arrives exactly once however often a save is
  loaded.
- `farm-player --headless` runs the game's project scripts and pack plugins,
  through the same session as the window and Play Mode, so a scripted game's
  replay tests the rules it ships with. The report lists `pluginErrors`. A
  game without plugins replays as before, hash for hash.
- Problems no longer says a recipe "can never be made" when a project script
  gives its ingredient: a script that names an item or quest id counts as its
  source, reported once as code Problems cannot follow
  (`graph.itemScriptSource`). A data-only game keeps its warnings.
- **Keep changes** keeps a playtest beside the game's opening instead of
  over it. New Game, `farmc` and Export Game start from what was authored;
  the next playtest goes on from the kept one, **States → Play from the
  opening** starts a new game, and **Settings → Opening** previews and
  applies **Make the kept playtest the opening**. Export Game and
  `farmc export` say what New Game starts with.
- Buildings a new game starts with are drawn in Edit Mode on the tiles they
  stand on in play.
- The game's top bar keeps its stats and whole toolbar on one row at 1280×800
  with Goals and Mail (icon buttons when labels do not fit; larger text keeps
  the labels and wraps), and the pause menu has Goals and Mail, so a gamepad
  reaches them.

Rules that belong to the project (roadmap milestone A):

- **Settings → Rules** separates what a classic night does at once: the date
  rolling over with the night's work, recovery, the collapse penalty and
  where the player wakes. Sleep can be required, optional (a day nobody slept
  through rolls over without a collapse) or absent (the clock runs round the
  whole day and the date rolls at midnight). Running out of energy can leave
  the player worn out instead of ending the day, a collapse can wake them at
  a chosen tile, and farming can be turned off. With stamina and combat,
  which already had switches, farming, stamina, sleep and combat are each
  selectable; **Workshop: no sleep, no farming** sets up a crafting game.
  Projects without rules play exactly as before.
- **Settings → Properties**: typed numbers for the player, for each scene or
  for each placed machine, with a unit, bounds, a start value (a scene can
  have its own), hourly rates that apply while their conditions hold, and
  thresholds that run outcomes when crossed. They are variables, so the
  variable condition and the set and add variable outcomes work with them,
  they are saved with the game, and scripts read and write them. The HUD
  shows them as meters or numbers beside energy, and a crop can need one
  within a range to grow.
- Project files gain `settings.rules`, `properties`, a scene's `properties`
  and `keptPlaytest`; games that use none of them keep their state hashes.

## 0.12.2

- Rewrite the roadmap around customizable farming and crafting games: three
  reproduced problems to fix first, six milestones with acceptance checks for
  two reference games, and a comparison with other engines. No engine or
  editor behavior changes.

## 0.12.1

- Fix the Mac editor, which macOS refused to open with *"Tractr is damaged
  and can't be opened"*. The app had no code signature at all; without Apple
  credentials a release now signs it ad-hoc, so macOS blocks only the first
  launch and **System Settings → Privacy & Security → Open Anyway** allows
  it. Every Mac package's signature is checked before it is published.

## 0.12.0

Authoring without the editor:

- `farmc new <template> <folder>`, `farmc check <project> [--json]` and
  `farmc convert <project> --out <path>` create projects from templates, run
  Problems (exit 1 on errors) and convert between a project folder and a
  single file.
- `FarmEngine.Authoring.Net` gains `ProjectFiles` to read and write project
  folders and files; `ProjectFolder` gains `ofList`, `loadList`,
  `joinListText` and `toSingleFileText`.
- A JSON Schema of project files (`schemas/project.schema.json`), a worked
  example project (`docs/examples/willow-lane`) and a Project files page.

Authoring at scale:

- Dialogue scripts: write an NPC's dialogue and lines, or cutscenes, as text
  (**Edit as script**). Project folders keep them as
  `scripts/<npc>.dialogue`, and mistakes and Problems are reported by line.
  One condition text (`flag x, season spring, morning, hearts bram 2..`)
  serves lines, answers, cutscene jumps, events and quests.
- Content tables for items, crops, recipes, shop stock, fish tables and node
  drops, with profit columns, inline edits, pastes, and CSV export and import
  that shows a diff before applying.
- Bulk edits (`= 50`, `× 1.1`, `+ 1`, `+ summer`) over a selection, tags on
  content entries, and templates that make many entries or groups at once.
- Translations of a game's own text: one table per language, CSV and PO
  export and import, and Problems for missing, stale, undrawable and
  substitution mistakes. Players pick the language in Settings →
  Accessibility → Language.

Bringing your own art:

- Creator art larger than a tile (characters, crops, items, nodes, machines,
  monsters) is drawn at the built-in pack's 32 px per tile instead of being
  squeezed into one tile; an asset's `pixelsPerTile` sets the scale for
  high-resolution art. The Creator Guide has an Art sizes table.
- NPCs can have a `look` (skin, hair, shirt, trousers, accent) that recolours
  the base character, and there are eight new built-in appearances: fisher,
  miner, baker, doctor, blacksmith, noble, gardener and sailor.
- Layered characters: `Npc.layers`, `playerLayers` and the clothing option
  `wear.layer`, each layer optionally tinted, composed once per frame and
  cached.
- Action animations: tool, eat and fishing clips with lock movement, an
  impact frame, effects and a held item; a tool's effect applies at the
  impact frame. Cutscenes gain an `animate` step.
- Import Aseprite sprite sheets (`.aseprite`, or the sheet JSON and PNG):
  tags become clips with their frame durations, slices become single frames,
  and a changed file re-imports into the same asset.
- Import Tiled (`.tmx`/`.tmj`, with external tilesets) and LDtk levels as
  scenes: tiles map to terrains by property, objects become doors, the
  player start, NPCs and schedule stops, nodes, machines, lights and event
  tiles, and re-import keeps crops and soil.
- Interface skins: the game's own fonts, colours, 9-slice panel and button
  art, HUD and toolbar icons, layout options and title screen, checked in
  Problems; the readable font and text size still apply.

Bringing your own code:

- Plugins can read the game while their handlers run (`api.state`), within
  the manifest's new `permissions.read`.
- Packs can add conditions and outcomes that events, dialogue, quests, mail
  and actions use like built-ins (`api.condition`, `api.outcome`, type
  `plugin`); Problems checks their arguments.
- Plugins can put entities in the world, run timers and handle item use
  (`spawnEntity`, `updateEntity`, `removeEntity`, `startTimer`,
  `cancelTimer`, `useActionId: "plugin:…"`), and add game screens built from
  the game's own widgets (`api.screen`).
- Projects can hold trusted scripts (`scripts`, `settings.scripts`) with the
  game's own ids and their own budgets; an overrun is an error, not a strike.
  TypeScript typings for the plugin API are in
  `docs/plugin-api/tractr-plugins.d.ts`.
- The plugin guest is ABI 2 (host calls); the plugin API is compiled into
  the sandbox image once.

Testing, balancing and shipping:

- `farm-player` takes `--test-state`, `--start-scene`, `--start-at`,
  `--facing`, `--time` and `--day` for headless and screenshot runs; the
  headless report lists quests, flags, variables and money, and replays can
  take debug shortcuts and `expect` entries that fail the run.
- Play Mode has a **States** menu to save the running game as a test state
  and play from one later. Test states stay in the project, are never
  exported, and Problems flags states that name missing content.
- `farm-bench lab`: a balancing lab that runs scripted strategies on the
  real engine over many seeds, with CSV export and findings (dominant crops,
  recipes that lose money, items nobody buys).
- Problems follows the whole game's content graph: items nothing gives,
  recipes and quests gated behind them, circular or dead-end quest
  prerequisites, plus tips for unused or unobtainable items, quests nothing
  starts and season mismatches.
- Save migrations: rename, replace or remove items and move scenes for saves
  from earlier versions; the player says once what changed. Export Game
  remembers what it shipped, Problems warns about removed ids without a rule,
  and deleting a shipped item records a migration that pays its value.

Fixes and smaller changes:

- A built-in `food` item kind; the templates' Veggie Soup and Fruit Tart are
  food and restore 40 and 60 energy.
- Problems counts flags set in cutscene outcome steps, quest `onFail`,
  festival `onMiss` and other outcome lists as set.
- An `enter` event that can fire only once no longer gets "fires on every
  step".
- The fishing minigame no longer warns about missing result tiers, so the
  templates start with no warnings.
- New tip when an NPC's appearance names no built-in look.

## 0.11.2

- Publish fewer release files, and say which one to download. Releases no
  longer carry Velopack's legacy `RELEASES` feeds (read only by apps migrating
  from Squirrel, which Tractr never used), the three player template archives
  (every editor package already ships them in `players/`) or
  `build-info.txt`. The release notes end with a "Download" table: one file
  per computer, with links and sizes, what the other files are for, and the
  build info. The README and install guide link straight to each installer of
  the latest release.
- Fix a game whose player starts with a maximum energy of 0: sleeping
  refilled energy to 1, above that maximum. A new game now starts the
  maximum at 1 or more, as settings and level-ups already require.

## 0.11.1

- Reorganize the documentation by reader. Creators get an install guide, a
  restructured Creator Guide (the gameplay features of 0.11 now sit with
  the topics they belong to), a user-facing Export Game page, a page about
  what players get, and troubleshooting. Pack authors get a new content pack
  guide and a plugin guide with a first-plugin tutorial and the full
  mutation reference. Contributor docs move to `docs/dev/`: the language
  plan becomes an architecture reference, the Skia migration notes an image
  safety reference, and export, player and plugin sandbox internals get
  pages of their own. The README and roadmap now describe Tractr as it is
  and what comes next.
- Add figures drawn with Vixl in the Seed Catalog style
  (`docs/brand/vixl/kit/build_diagrams.py`): the creator workflow, Edit
  Mode's tabs, event logic, autotile frames, music priority, playtests,
  export targets, pack anatomy, the plugin flow, the minigame canvas and the
  architecture.
- The in-app Creator Guide shows pictures and tables, and its links to its
  own headings scroll there instead of opening the browser.

## 0.11.0

- Add optional weekday calendars, conditional NPC schedules, shop hours and
  keeper checks, deterministic price modifiers and market saturation. New projects
  start with seven weekdays; existing calendars retain their behavior.
- Add festival places, attendance, shops, contests and activities, with entry
  hours, missed-festival outcomes and saved participation.
- Add seasonal forage spawn tables and fishing filters, layered catches,
  quality, size, bait, tackle, traps and ponds.
- Add configurable skill training and rewards, perk choices, timed food buffs,
  permanent player upgrades and a delayed blacksmith service.
- Add quest deadlines, failure outcomes, request boards, additional objectives
  and independently saved mines.
- Keep classic projects at schema version 2 and promote projects using the new
  features to version 3 when saving or exporting; accept both versions.
- Bound plugin errors before they cross the guest boundary, ship a silent
  Linux engine fallback, improve mobile controls and warn about game text
  outside the bundled font's coverage.
- Localize the remaining editor tabs, enforce F# formatting, improve action-cycle
  diagnostics, and move editor interaction state into testable view models.
- Cull editor previews to the viewport, share preview caches and retain content
  rows and drafts across unrelated project edits.

## 0.10.3

- Fix the release workflow, which stopped at the Mac editor because Apple
  signing credentials are not provisioned, so no Windows, Linux or macOS
  release was published. Without any Apple credentials, a release now warns
  and ships the Mac editor unsigned, as Windows does without its certificate.
  With all of them it signs and notarizes as before. A partial set fails.

## 0.10.2

- Gate Mac release publication on launching the packaged
  app, checking its offline templates, and verifying signatures, notarization
  and Gatekeeper acceptance for live releases. Share the startup check with CI.
- Upload unsigned Mac PR builds for manual testing and retain completed release
  packages when a smoke check fails, while continuing to block publication.

## 0.10.1

- Prepare Linux x64 and macOS (Apple Silicon and Intel) editor packages,
  separate update feeds, and native CI builds. Release packaging verifies
  all three offline export templates and blocks live unsigned Mac releases.
- Include macOS Rust dependency notices and give web exports their own
  notices generated from the browser player dependency graph (#60).
- Enforce the remaining editor, interop and CLI coverage floors and a Rust
  workspace total minimum, based on measured coverage (#66).
- Use Command shortcuts on macOS and keep editor and updater data together
  in `~/Library/Application Support/Tractr` (or `TRACTR_DATA_DIR`).

## 0.10.0

Roadmap milestones M8 (projects at full size) and M9 (more power for content
packs). See the Creator Guide's [Start a project](docs/CREATOR-GUIDE.md#1-start-a-project),
[Bigger maps, layers and lights](docs/CREATOR-GUIDE.md#bigger-maps-layers-and-lights)
and [Mods](docs/CREATOR-GUIDE.md#mods), and [PLUGINS.md](docs/PLUGINS.md).
Every new field is optional: games made before play as they did.

- **Projects as folders.** The editor keeps each project in a folder:
  `project.json`, a file per scene, NPC, dialogue and item, and every art
  and sound asset as its own image or sound file instead of base64 text in
  the project. A scene's tiles are a palette and one line per map row, so a
  big map stays small and a change to it reviews and merges by row in git.
  A save writes only the files that changed and leaves other files in the
  folder alone; the version it replaces is kept as one importable file.
  Projects from before 0.10 open as they are and move into a folder on
  their next save. Export and Import Project JSON stay for sharing, Import
  also takes the `project.json` of a project folder, a folder copied into
  the projects folder is picked up, and `farmc` compiles and exports a
  folder.
- **Bigger and richer maps.**
  - Scenes can be up to 512×512 tiles (256 before). `farm-bench` times
    them: the overnight pass on a 512×512 farm full of crops (budget
    120 ms) and 1080p frames on a 512×512 map and at night under 64 lights
    (one 60 Hz frame on the CPU rasterizer), checked in CI.
  - **Extra layers**: a scene lists its own layers beyond background,
    overlay and object, painted with terrains from the map's Layer list; a
    layer marked `above` is drawn over the player (roofs, treetops). They
    are scenery and never block.
  - **Autotiling**: an autotile terrain joins up with its neighbours: with
    art, the frame of its `autotile` clip for its four neighbours; without,
    its edges where it meets another terrain.
  - **Tall objects**: an object terrain can rise up to 8 tiles above its
    tile and is drawn y-sorted with the player, NPCs and nodes.
- **Lights at night**: terrains, node types, machine types, crops and
  building types can give light (a radius, a colour and a brightness): it
  lights the scene back up through the day/night tint, in the game and in
  Edit Mode's Sky preview at night. Lamps, braziers, glowing crops (once
  grown), crystals (until broken), lava and lit windows. The tint and the
  lights are one light map that multiplies the scene, so a lamp shows the
  grass under it in its own colours rather than a glow painted over it.
  The CPU rasterizer and the wgpu renderer compute the same map (a
  `LightRect` draw command, a pass of `farm-gpu`'s shader) and match pixel
  for pixel in the parity tests.
- **More power for content packs.**
  - Packs add **building types, collections, bundles, achievements, letters
    and monsters**, namespaced with every reference between them, and an
    event's trigger subject is namespaced too. Importing a pack writes them
    into the project.
  - **Game panels from packs**: `permissions.uiPanels` now lets a pack add
    `content.gamePanels`, shown after the game's own.
  - **Hooks**: `onItemSell` (shops and shipping bins), `onFishCatch`,
    `onSceneEnter`, `onTimeOfDay` (each full hour), `onBuild`,
    `onBundleComplete`, `onAchievementUnlock`, `onMonsterSlay` and
    `onLoad`.
  - **Mutations for the event outcomes**: `moveNpc`, `startCutscene`,
    `setVariable`, `addVariable`, `addShopStock`, `removeShopStock`,
    `placeNode`, `removeNode`, `placeMachine`, `removeMachine`,
    `setRelationship`, `sendMail` and `modifyHealth`, each a capability in
    `permissions.mutations` and scoped to the pack's own content unless
    granted with `:any`.
  - **Saved data**: `saveData` keeps up to 16 KiB of a plugin's own JSON in
    the save, and each plugin hears it back in `onLoad`, so a plugin can run
    a system of its own across saves. Keep changes carries it into the next
    playtest, and a plugin rebuilt after a strike hears it again.
  - The county fair example pack (`fixtures/projects/county-fair-mod.json`)
    shows the new content and a pack panel.
- **Fuzzing** covers the new plugin mutations.

## 0.9.1

The project moved to `JX-Holdings-LLC/tractr` and the repository was renamed. No
engine or game behaviour changed; this release checks the move: updater source,
release workflows, links and the full test suite.

## 0.9.0

Roadmap milestones M5 (building the farm), M6 (long-term goals) and M7
(combat and adventure, optional per game). See the Creator Guide's
[Building the farm](docs/CREATOR-GUIDE.md#building-the-farm),
[Long-term goals](docs/CREATOR-GUIDE.md#long-term-goals) and
[Combat and adventure](docs/CREATOR-GUIDE.md#combat-and-adventure).
Everything is off or absent until a game uses it: recorded games play as
before.

- **Building the farm.**
  - **Placed objects**: machine types can be chests (storage, opened in the
    game like a shop, picked up only when empty), shipping bins, gates that
    open and close, and objects with area effects: sprinklers water their
    square each morning, scarecrows keep storms and pests off theirs. Pests
    are a new farm setting (a chance per night for an unprotected crop).
  - **Buildings**, a new Content category: a footprint, a door, an interior
    template, cost, materials, nights of building, where it may go and how
    many animals it houses. A shop that lists buildings is a builder: the
    player places a building on a free spot of the farm, and it stands after
    its nights with its own interior. **Upgrades** (a building that is an
    upgrade of another) rebuild a standing one, keeping what stood inside;
    the player's house upgrades the same way (**Placed buildings**).
  - **Greenhouses**: a scene can grow every season's crops.
  - **Animals with housing**: species name the buildings that house them,
    shops sell them into a building with room, and they can have more than
    one product, product quality by mood, and young born overnight.
  - **Farm layouts**: Settings → Farm lists farm maps a new game picks from.
- **Long-term goals.**
  - **Shipping**: bins sell what they hold overnight, with a log of what was
    shipped.
  - **Collections**, **Bundles**, **Achievements** and **Mail**, new Content
    categories: items found, shipped or donated (a museum) with rewards;
    Community Center-style hand-ins that run outcomes when complete;
    achievements unlocked by conditions (an `achievementUnlocked` effect for
    platform hosts later); letters that arrive in the morning from the new
    `sendMail` outcome, quest rewards or their own conditions, with items and
    money attached.
  - New conditions `money`, `skillLevel`, `mineFloor`, `building`,
    `collection`, `bundle`, `achievement`, `shipped`, `slain` and
    `birthday`, and triggers `build`, `bundle`, `achievement` and `slay`.
- **Combat and adventure**, off until Settings → Combat turns it on.
  - Player **health** beside energy, hurt by monsters and by terrain with
    damage, healed by food, the `modifyHealth` outcome and sleep; fainting
    carries the player to the faint spot for a money penalty.
  - **Monsters**, a new Content category: health, damage, defense, speed,
    chasing, wandering or standing still, drops and combat experience;
    spawned by a scene each morning and by the mine's depth bands.
  - **Weapons**: a tool whose action is `attack`. Combat is a skill name.
  - Mine depth bands scatter **hazards** and leave **treasure**; the editor
    edits depth bands for the first time.
- **In the game**: a chest and shipping bin screen; Build and Animals tabs
  in builder shops with a placement map (green or red footprint, the
  reason it can't go); a Goals panel (G) with Donate and Hand in; a Mail
  panel (M) with an unread badge; health on the HUD; the farm layout choice
  in the character creator; buildings, scaffolds, monsters and open gates
  drawn in the world.
- **Editor**: the new Content categories, Farm and Combat settings, a scene's
  every-season flag and monster spawns, and Problems checks for all of it.
  Keep changes carries the buildings, health and goals into the next
  playtest.
- **Fuzzing** covers the new commands and content; it found and fixed a
  farm layout chosen mid-game leaving monsters on a dropped map, and a chest
  removed while open.

## 0.8.0

Roadmap milestones M3 (event logic), M4 (dialogue and relationships) and M11
(finishing M1 and M2). See the Creator Guide's
[Event logic](docs/CREATOR-GUIDE.md#event-logic) and
[People and relationships](docs/CREATOR-GUIDE.md#people-and-relationships).

- **Event logic without code.**
  - **Variables**: flags hold numbers and texts too. The `variable`
    condition compares one, `setVariable` and `addVariable` change one.
  - **Logic**: `all`, `any` and `not` groups of conditions, nested, and a
    `chance` condition that rolls the same in a replay. New `scene`,
    `hearts`, `dayOfSeason` and `relationship` conditions.
  - **Triggers**: day start, a time of day, harvesting, selling, crafting,
    catching a fish, picking up an item, a friendship change and a quest
    changing, each optionally about one crop, item, NPC or quest.
  - **Outcomes**: move an NPC, change the weather, give experience, add to
    or take from a shop's stock (kept in the save), place or remove a node
    or a machine, and set a relationship. Events an outcome triggers run
    too, four levels deep at most.
  - The Events form edits nested conditions, and offers a trigger's subject
    and minute only for the triggers that use them.
- **Dialogue and relationships.**
  - **Daily lines**: an NPC picks a line each day from the ones whose
    conditions hold (day, season, weather, scene, hearts, flags), by weight.
  - **Text substitution**: `{player}`, `{farm}`, `{spouse}`, `{npc:ID}`,
    `{item:ID}`, `{var:NAME}`, `{season}`, `{day}`, `{year}`, `{date}`,
    `{time}` and `{money}` in dialogue, cutscene lines, messages, quests and
    game panels.
  - **Portraits** per expression, chosen by a line, a dialogue or a cutscene
    line.
  - **Heart events**, a new Content category: a cutscene that plays once at
    a number of hearts, on entering a scene or talking to the NPC.
  - **Relationships**, off until a game turns them on in the new **People**
    section of Settings: friendship decay, dating and marriage by gifts at
    given hearts, a wedding cutscene, a spouse who moves home and waters,
    feeds or brings a gift each morning, and children.
  - **The player character**: an optional character creator for a new game
    (name, farm name, skin, hair, shirt, trousers and accent colours,
    Random), and hats, shirts and trousers worn from the inventory.
  - Problems checks variables, nested conditions, heart events, lines,
    portraits and the relationship settings; removing an NPC removes its
    heart events and the outcomes that move it.
  - Keep changes carries chosen music, children and changed shop stock, and
    the player's name, farm name, look and clothes.
- **Packs add vocabulary.** Content packs can add terrains, tools, item
  kinds, crop qualities, crop mutations, cutscenes and heart events.
  Vocabulary keeps its ids and replaces a built-in only when the manifest
  lists it in `overrides`; cutscenes and heart events are namespaced, with
  their `cutsceneId` references. Importing a pack writes them into the
  project.
- **Audio.**
  - Music and sounds longer than five seconds are decoded and resampled
    while they play, a little ahead of the output, instead of being decoded
    whole when the game loads. Their decoded samples are never all in
    memory, and their files stay shared with the cartridge rather than
    copied. Looped music runs from its end straight into its start.
  - The player keeps at most 16 MB of resampled short sounds, letting go of
    the ones played longest ago (never one that is playing).
  - The web demo's `audioClip` decodes music on request instead of keeping
    it decoded.
  - The Art tab's sound list has a Play button that plays a sound or music
    asset once through the game's own decoder (press it again to stop).
    Without sound output it is disabled and says why.
  - Sound and music assets can be renamed. The id stays, so everything that
    plays them still does, and undo brings the old name back.
  - Problems reports a sound or music file the game can't play (cut short,
    damaged, Ogg Opus, a compressed WAV, longer than 10 minutes, not base64)
    as an error: the player would skip it silently and play the built-in
    sound instead.
  - farm-ffi C ABI version 4: `fe_audio_output`, `fe_audio_probe`,
    `fe_audio_preview_play/stop/playing`.
  - `deny.toml` records why the audio crates need no advisory exceptions,
    and when lewton gets replaced.
- **Music and cutscenes.**
  - Music an event or cutscene chose now ends on every change of scene: a
    door, a warp, a mine ladder, leaving the mine and the debug drawer's
    teleport. A door back into the same scene keeps it.
  - A cutscene's camera pan moves smoothly between ticks, like the camera
    following the player.
  - A cutscene step's actor and speaker are pickers: the player or an NPC, a
    narrator for a line, a tile for a camera step. An id the project no
    longer has stays visible.
  - Creator art for NPCs turns and walks like the player's: direction clips
    (`idle-left`, `walk-up`…) and directional sheets follow walks and the
    cutscene `face` and `move` steps.
  - Keep changes carries a cutscene that is playing into the next playtest.
  - The fuzz generator sends the cutscene commands and plays games with
    cutscenes.
- **Edit Mode.**
  - Edit Mode previews the sky: a **Sky** box above the map draws the scene
    at a time of day, season and weather with the day/night tint, foliage
    tint and weather overlay the game draws. It is off by default and not
    saved.
  - Indoor scenes no longer show rain or snow (or the weather's tint) in
    play.
  - A new scene filled with a game's own terrain puts it on that terrain's
    layer.
  - A weather overlay added in Settings is offered to the weather types
    right away, before Save weather.
  - Removing a season removes its sky look. Problems warns about a sky look
    for a season the calendar doesn't have.
  - The Edit Mode controls added for terrains, sounds, words, weather
    overlays and the sky are translated (English and Spanish).
- Saves and replays record the new state (variables, children, shop
  changes, the player character), so state hashes differ from 0.7.1; every
  recorded replay keeps its states and effects.

## 0.7.1

- **Releases publish again.** The release workflow uses release
  infrastructure `d7f42f9`, whose publish step waits for a draft it has just
  created to appear in GitHub's release list. Before, the lookup ran at once,
  found nothing, and stopped the 0.3.2, 0.4.0, 0.6.0 and 0.7.0 releases with
  "No release found" after their drafts were made.

## 0.7.0

Roadmap milestones M1 (a data-driven world vocabulary) and M2 (sound and
cutscenes). See the [Creator Guide](docs/CREATOR-GUIDE.md#your-games-world).

- **Your game's world is content.** Terrains, tools, item kinds, crop quality
  tiers and crop mutations are definitions a game can add to or replace, in
  new Content categories. The classic seven tile types, six tools, eight item
  types, four tiers and three mutations are the built-in definitions and play
  exactly as before.
  - **Terrains** carry their rules: the layer they paint on, colour and art,
    walkable, plantable, water source, fishable, blocks light, hazard energy,
    sheltered from the weather, and which tool action turns them into what.
  - **Tools** have an action (water, till, harvest, fish, break, transform,
    place, plant), a play-mode key, an energy cost, an area per tier and the
    skill they train.
  - **Item kinds** say what their items do: plant, fertilize, equip as a
    tool, be eaten for energy (new: eating), be placed, gifted or sold.
  - **Crop qualities and mutations** have their own price, yield and chance
    multipliers, stars and colours.
  - **Growth requirements**: crops can need terrains, scene tags,
    fertilizers, light or dark, a temperature range (scenes and seasons have
    temperatures) and neighbouring crops, terrain or water.
  - **Atmosphere**: the day/night tint and foliage tint per game, season and
    scene; weather overlays as definitions (rain, snow, dust or a tint); the
    length of a day.
  - **Words**: the game's money format, energy word and skill names, per
    language, in the HUD, shops, inventory and quests.
  - Problems reports anything that names a terrain, tool, kind or tier the
    game doesn't have, tool keys that clash with movement or menus, and
    requirements that can't be met.
- **Custom sound and music.** Import OGG and WAV files as sound or music
  assets; they ship in the exported game. `playSound` plays a sound asset;
  music is chosen by the new `playMusic` outcome or a cutscene, then the
  day's festival, the weather, the scene and the season, else the built-in
  music plays. The web demo plays them too.
- **Cutscenes.** A new content type: steps that run over time (say, choice,
  jump, move, face, emote, wait, camera, fade, music, sound, outcomes, end),
  started by the `startCutscene` outcome. The player advances lines, picks
  answers and can skip a skippable cutscene.
- **Pack minigames** get pointer input (`input.pointer`) and can play sounds
  (`sounds` in the `update` answer); see [docs/PLUGINS.md](docs/PLUGINS.md#minigames).
- **Projects are schema version 2.** Breaking: only version 2 loads; version 1
  projects (0.5–0.6) are refused with "Project schema version 1 is not
  supported". Saves stay version 5.
- **For contributors:** `farm_sim::vocabulary` and the `EngineContext`
  lookups (`terrain`, `tool`, `item_category`, `crop_qualities`, …) replace
  the fixed tables; `content_builtin::{tool_definitions, quality_multipliers,
  mutation_multipliers}` and `crops::calculate_harvest_value` are gone.
  New crates in the player: lewton, ogg and hound. Goldens, parity fixtures,
  cartridges and snapshots are re-recorded: replays keep their effects and
  states, and every state hash moves (two new optional state fields).

## 0.6.1

- **New license: the Business Source License 1.1.** Tractr is now licensed by
  JX Holdings, LLC and is free to use and ship until a game made with it earns
  US$1,000,000 (the limit is per game, and a commercial license is a flat fee
  per game). Players need no license to run an exported game, plugins and
  packs are their authors' own works, and every version becomes MIT four years
  after it is published. The plugin sandbox guest stays MIT. Releases
  published before 2026-10-23 stay under the MIT License. See
  [LICENSING.md](LICENSING.md).

## 0.6.0

- **Projects are schema version 1.** Breaking: the version numbering starts
  over (nothing was ever saved at a later version), the fields Tractr kept
  only so older project files would load are gone, and a file of any other
  version is refused with "Project schema version N is not supported".
  Nothing else about a project changes:
  - crops: the millisecond `growthTime`, `regrowthTime` and `plantedAt` (crops
    grow by `growthDays` and `regrowthDays`; an absent or 0 value counts as one
    day);
  - the `customImage` field of items, tiles and NPCs, the project's
    `playerCustomImage` and the custom crop `customAsset` (art binds through
    `visual`; the editor's thumbnail for those fields goes with them);
  - the `unlockScene` event outcome (use `unlockTransition`);
  - the player's `pixelX`, `pixelY`, `targetX` and `targetY`, and the
    project's `currentTime`, which nothing read.
- **Import Project JSON reads whole projects only.** The fallback that layered
  a web "exported game" file over a blank project is gone.
- **Cartridges are format 3.** The slot format 1 used for the whole project is
  gone; export games again with this version. JSON saves need their
  `{"header", "state"}` envelope (a bare `GameState`, as the web version
  wrote, is refused).
- **The Quest RPG sample asks for what it says.** "Rebuild the Square" needs 5
  wood and 3 stone; it stored the amounts under a key the engine never read,
  so one of each finished it.
- **For contributors:**
  - `farm-wasm` is now just the web demo's player. It keeps `Player`,
    `hashState`, the sound and music samples, `version` and `lastPanic`;
    `Session`, `Preview`, `renderJson` and `hashText`, which only the web
    editor used, are removed. The wasm smoke test no longer replays the
    goldens (they still run natively in `cargo test`).
  - The old FNV text hash is gone (`farm_sim::hash_text`, `fe_hash_text`,
    `FarmFfi.HashText`; C ABI version 3), and so are the unused JavaScript
    helpers of `Json.fs` (`index`, `toJsString`, `toNumber`, `add`,
    `propertyKey`, `withDefault`, `keys`, `JsNumber.round`).
  - The renderer drops the snapshot `imageUrl` fields and `SharedUrls`
    (`shell_snapshot_shared` is `shell_snapshot`).
  - `packs-project.ts-reference.json` and the tests that compared against it
    are deleted; the built-in catalog test moved to `builtin_and_packs.rs`.
    The golden projects `fixture-v1`, `fixture-v8` and the replay
    `legacy-v1-fixture-play` are `small-farm`, `fixture-farm` and
    `small-farm-play`, and the Cozy Garden and Quest RPG content goldens hold
    the samples as the editor makes them. Goldens, snapshots, parity fixtures
    and the fixture cartridges are re-recorded.
  - `docs/PORTING.md` is `docs/CONVENTIONS.md`, with only the conventions that
    still apply; comments and docs no longer describe compatibility with the
    web version.

## 0.5.0

- **Tractr and the web version are separate projects now.** Tractr reads and
  writes schema v9 projects and version 5 saves, and nothing older. Breaking:
  a project file from an earlier schema (an early web or native build) is
  refused with "Project schema version N is not supported" instead of being
  upgraded, and so is an older save. Projects made with 0.4.0 are already
  v9 and open as before.
- **For contributors:** the compatibility code is gone. The F# project
  migrations (`Migrations.fs`) became a version check in `ProjectLoad`
  (`loadProject`, `loadProjectText`; the .NET edge is `ProjectJson`, formerly
  `ProjectMigrations`), and the Rust save migrations became
  `farm_cart::load_game_state`. Save reports no longer carry `fromVersion` or
  `migrated`. The Fable build of the authoring core (`tools/fable`,
  `WebApi.fs`, `dotnet-tools.json`), the TypeScript golden generator
  (`tools/golden`) and the TypeScript-recorded goldens (`fixtures/golden/v8`,
  the migration goldens, `fixtures/projects/migrated`, `project-v1`…`v7`) are
  deleted; the golden guard moved to `tools/ci/golden-guard.sh`, the fixture
  project is `fixtures/projects/fixture-project.json` (and its cartridge
  `fixture-project.cart`), the fuzz target `save_migration` is `save_state`,
  and the RNG and stable-JSON vectors live in `fixtures/golden/vectors`. Every
  golden replay, content golden and state hash is unchanged.

## 0.4.1

- **A new roadmap.** [ROADMAP.md](ROADMAP.md) is up to date for Tractr and
  0.4.0, lists what has shipped since the port, and plans what creators need
  for games the size of Stardew Valley or Story of Seasons, in any setting:
  terrain, tools and items defined by the game, custom sound and music,
  cutscenes, event variables and more triggers, deeper dialogue and
  relationships, buildings and placeable objects, collections and bundles,
  optional combat, projects with assets as files, more power for content
  packs, and co-op. No changes to the app or to games.

## 0.4.0

- **Farming RPG Maker is now Tractr, all the way down.** The app, its windows,
  the Update Center, the README and the docs use the new name, and so do the
  things underneath. Breaking, with no migration: the executable is
  `Tractr.exe` and the installer `Tractr-win-Setup.exe`; your projects and
  settings live in `%APPDATA%\Tractr` (`~/.config/Tractr`), so projects made
  with an earlier version must be brought in with **File → Import Project
  JSON** from a backup; the data folder variable is `TRACTR_DATA_DIR` and the
  Update Center demo switch `TRACTR_FAKE_UPDATES`; the Velopack package id is
  `Tractr`, so earlier installs do not update into this one (install it fresh);
  the C# projects, namespaces and the assembly are `Tractr.*`; and games can
  show "Made with Tractr" (it was "Made with Farming RPG Maker").
- **A new look for the editor: the Seed Catalog.** Warm paper, a few flat
  printing inks (Barn Red, Field Green, Mustard), a red-ribbon wordmark in the
  header, Alfa Slab One titles, Oswald labels and buttons and Courier Prime
  text. Barn Red marks the one primary action and the tab you are on, Field
  Green confirms, Mustard marks a selection, and errors use a deeper Hub Red
  with an icon or a label. Soft shadows are gone. The map tools panel is a
  little wider (340 px) to fit the new type, and its width is still yours to
  drag.
- **A new app icon:** the Tractr seal. Games you export keep the wheat-and-field
  icon as their default (`default-game-icon-256.png`); pick your own in the
  export settings as before.
- **Games are untouched.** Play Mode, the in-game HUD, dialogue, shops and
  toasts, the map's tiles and the Starter Farm look exactly as they did.
- **Docs and marketing.** A new README with a hero banner, four seed packets
  and catalog plates of Edit Mode, Play Mode and the content forms, all made
  with Vixl ([docs/brand](docs/brand/README.md)). The brand guide
  ([STYLE.md](docs/brand/STYLE.md)) and a note on how the editor builds it
  ([APP-UI.md](docs/brand/APP-UI.md)) are in the repository, with the Vixl
  scripts that rebuild every picture, and there is a docs index
  ([docs/README.md](docs/README.md)).
- **For contributors:** the editor ships Alfa Slab One, Lobster, Oswald and
  Courier Prime (SIL Open Font License; notices in `THIRD-PARTY-dotnet.txt`).
  The Welcome window has a new reference screenshot (`fixtures/editor/welcome.png`),
  as does the Content tab; `scripts/generate-app-icon.py` now cuts the app icon
  from the brand art and `scripts/generate-game-icon.py` draws the games' icon.

## 0.3.2

- **Windows release builds need no Visual C++ runtime.** The release workflow's
  path-mapping flags replaced the static C runtime setting, so the release build
  of the player template linked the Visual C++ redistributable and stopped at
  its check. It links the runtime statically again, like CI builds.
- **Releases start right away.** The release workflow no longer waits for a
  separate CI run on the commit; CI runs on pull requests, which branch
  protection requires to pass, and the release builds and tests what it ships.

## 0.3.1

### Release infrastructure migration — 2026-10-20

- Adopt the unified release manifest, version-advance validation, manual main-only planning, complete artifact staging, and verified draft publisher. Preserve local packaging, existing updater trust, and distribution identities.
- Validation: shared engine tests, workflow lint, and prepared manifest/version checks. Native/hosted consumer release dry runs and publication remain unverified until the migration is merged and credentials/settings are checked.

- **Quality of life in exported games.**
  - **The game pauses in the background.** Switching to another window (or
    another browser tab in the web demo) during a game opens the pause menu
    instead of letting the day run on. **Settings → Display → Pause when the
    game is in the background** turns it off; the editor's Play Mode keeps
    running either way.
  - **F12 takes a screenshot.** The frame on screen is saved as a PNG in the
    game's `screenshots` folder beside its saves, and a toast says where
    ([docs/PLAYER.md](docs/PLAYER.md#screenshots)).

- **Exported games draw on the GPU.** The desktop player has a wgpu renderer
  (Vulkan, DirectX 12, Metal) that draws the same frames as the CPU one at
  the window's resolution, with the same crisp nearest-neighbour scaling and
  letterboxing, and leaves room for lighting and particle passes later. It
  is used when a hardware GPU works; otherwise, and whenever the GPU fails
  or its device is lost, the game switches to the CPU renderer without
  stopping. `--renderer auto|gpu|cpu`, `FARM_RENDERER` or `renderer` in the
  settings file pick one, and the game logs which it uses. Screenshots,
  headless runs, the editor's Play Mode and the web demo keep the CPU
  renderer, and tests check the two against each other
  ([docs/PLAYER.md](docs/dev/PLAYER-INTERNALS.md#renderers)).

- **Music, more minigames, and the game in one language.**
  - **Music and ambience.** Games have a soundtrack out of the box: day and
    night music, birdsong, crickets and rain, composed and synthesized by the
    engine itself (no audio files to license or ship). The music follows the
    clock, the weather and indoor scenes, fades between loops, and the Music
    volume now controls it, in exported games, Play Mode and the web demo.
  - **The samples look different.** Cozy Garden is a cottage garden with a
    pond, growing beds and hens; Quest RPG's farm opens onto a village square
    with a fountain, the elder and a lantern keeper.
  - **Three more minigames**: Rhythm tap, Moving target and Memory sequence.
    A minigame's kind is picked from the built-in kinds, each with its own
    settings as fields, and Problems warns about a kind the game doesn't have
    (it used to become a silent 0.5 "Go!" button), unused settings and
    numbers out of range.
  - **Minigames from content packs.** A pack's plugin can define its own
    minigame kind (`api.minigame`, allowed by the manifest's new
    `minigames` permission): the game runs it frame by frame with the
    player's keys and draws its rectangles, text and item art in the
    minigame window, and its score picks the reward tier like any minigame.
    A plugin that throws or goes over its limits ends the minigame as failed
    with an error the creator sees, never stalling the game. The editor's
    kind list offers the enabled packs' kinds, Problems says when a kind's
    pack is missing, turned off or lacks the permission, and the example pack
    Lantern Night shows how (docs/PLUGINS.md "Minigames").
  - **Spanish all the way.** The engine's own messages ("Not enough money!"),
    the built-in minigames' texts and save-load notices follow the game's
    language, and the editor's whole menu bar is translated. Replays and
    logs keep the English text.

- **Calendar, clock and save fixes.**
  - **Games can start in any season.** The clock keeps its own day of season,
    so every season lasts its configured length and festivals, birthdays and
    the HUD date follow it, also after season lengths change under a save.
    Problems says which day a start that doesn't line up with the calendar
    becomes.
  - **Day window checks.** A day that ends before it starts (or within an
    hour of it), ends after minute 4294, or a clock faster than 1440 minutes
    per second is an error; the engine no longer collapses the player on
    every tick when one slips through. One invalid setting now replaces only
    itself instead of every setting.
  - **Indoor scenes.** Mark a scene **Indoor (no weather)** and rain and storms
    leave it alone; mine floors are indoor.
  - **The clock pauses in dialogue, shops, minigames and menus** (Project
    Settings, on by default). Sleeping closes an open minigame, time-of-day
    conditions work after midnight and may wrap past it, and NPCs keep up at
    fast clock rates.
  - **Keep changes keeps everything.** Number and text flags, the tick, an
    open dialogue, shop or minigame, today's purchases, walking NPCs and the
    mine floor carry into the next playtest, and project keys keep their
    order.
  - **Game updates reach old saves.** A save from another version of the game
    takes its fixed maps, new doors and scenes while keeping the player's
    crops, soil, nodes and machines, and NPCs added in the update join the
    world. A save without a random state gets a new one, and a save/load round
    trip no longer changes which NPC you talk to or the state hash.

- **Saving and nights are faster.** Save slots and JSON saves (the editor's
  and the web version's) are written straight from the game state instead of
  through a JSON tree, with byte-for-byte the same text: the state of a
  mid-size farm takes about 2.5 ms instead of 14 ms to write, and a
  compressed save slot about 7 ms instead of 21 ms. The night on a 256×256
  farm full of crops takes about a third less time.

- **Authoring core hardening.**
  - **Hostile project files are refused, not crashes.** Deeply nested JSON is
    an error instead of a stack overflow that killed `farmc` and the editor,
    and a number like `1e400` is refused when the project loads instead of
    being saved as `null` (after which the project no longer opened). Loaders,
    the cartridge reader and the web API report every failure in their
    results.
  - **Deleting things no longer unlocks what they gated.** Removing an item,
    NPC, quest or season keeps the conditions, required items, prerequisites,
    unlocks and season lists that named it: the gated content stays locked and
    Problems lists each reference to fix. Before, winter-only stock became
    available all year when "winter" was deleted.
  - **Dialogue copies are reconciled.** Projects whose NPC dialogue and project
    dialogue list differ (the web Romance pattern) load with the NPC's copy,
    the one the game plays, and saving in the Dialogue editor no longer drops
    options that only the NPC's copy had.
  - **Problems** also lists empty ids, inverted regions and day or year
    ranges as warnings, reports each dangling dialogue link once, and gives
    numeric weather-table seasons readable paths. Reordering content packs
    with a duplicated id no longer throws or loses a pack.
  - **`farmc`** takes options in any order, has `--help` and `--version`,
    exits 2 with a specific message for a wrong command line and 1 (never a
    stack trace) for any failure.
  - **F# and Rust stay in step.** New parity tests check that the Rust engine
    reads every field the F# records write and that the editor's previews and
    exported cartridges compile the same content; they found and fixed pack
    scenes whose grids only Rust repaired.

- **A world that can't be broken from outside.** Doors and warps land on the
  nearest walkable tile, tile grids that don't match their scene are repaired
  when a game or save loads, action chains stop after 256 actions, mine floors
  are at most 256 tiles a side, fast players no longer pass through walls, and
  a full inventory no longer swallows a door. Players can pick machines back
  up, and machines stay off doors and the mine entrance. Commands apply only
  where a player could give them (hosts and scripts can opt out), and scenes
  of enabled content packs join the world. Problems reports the grids, loops,
  blocked landings and sizes the game would have to fix.

- **Fuzz targets and invariant tests, from the 2026-09-30 audit.** The new
  `farm-fuzz` crate feeds arbitrary and edited bytes to every place where
  outside input reaches the engine (cartridges, saves, save migrations,
  images, project JSON, render, preview and session requests, plugin
  mutations) and checks after every command and tick that money stays
  non-negative, energy in range, stacks and slots within their caps and the
  player on the grid, under generated content. `cargo test` runs it on
  stable; `fuzz/` runs the same targets under cargo-fuzz (an optional weekly
  workflow). What it found is fixed: a new game whose project starts the
  player beside the scene (or with a collision box over its edge) could walk
  off the map, so the player now starts on the nearest tile; a starting
  inventory over its stack sizes or slot count goes to quarantine and comes
  back when there is room; negative starting money and energy above the
  maximum are clamped; and an item stack held from before its stack size
  shrank no longer grows past the new size.
- **Exported games, from the 2026-09-30 audit:**
  - Windows games open no console window: Export marks the executable as a
    GUI program (the template stays a console program for `--headless`).
    Windows builds link the C runtime statically, so games and the editor's
    engine library start without the VC++ redistributable; CI checks both.
  - Saves are flushed to disk before they replace the old file, use a
    temporary file of their own per running copy, and keep the previous save
    as `slot<N>.bak`, which loads (with a message) when a save is damaged.
  - Closing the window during a game asks first, like Quit. When the game
    stops with an error or its cartridge doesn't load, the window shows what
    happened and where the crash log is instead of vanishing.
  - Crash logs are never written through an existing file or link, get their
    own name per run, say how old their game report is, and only the newest
    ten are kept.
  - Sound comes back after headphones are unplugged or the default output
    device changes, the audio callback no longer allocates, and every sample
    format a device offers works.
  - A gamepad can cancel the key-rebind prompt (B or Start), and the game
    ignores the gamepad while its window is in the background.
  - Toasts stay long enough to read (longer for long text and errors; point
    at one to hold it, click to dismiss), a long dialogue scrolls inside its
    card, and Play Mode warns when the game's text has characters the fonts
    can't draw.
  - A frame builds only the tiles the camera shows (a 256×256 farm costs
    about what the starter farm does), text that fades no longer re-renders
    its glyphs every frame, and clips no longer rebuild a full-screen mask.
  - Smaller fixes: a NaN frame time can't stall the simulation, save folders
    avoid Windows device names (`Con`) and overlong names, and scripted input
    at the last frame index no longer overflows.

- **Safer pack plugins** ([docs/PLUGINS.md](docs/PLUGINS.md)):
  - **Mutation capabilities.** A pack manifest declares what its plugins may
    do (`permissions.mutations`: `message`, `giveItem`, `giveItem:any`, `*`,
    …), and the install review shows it. Plugins name only their own pack's
    items, quests, flags and so on unless a capability says `:any`; plain ids
    resolve to the pack (`setFlag` `met` sets `pack:met`). No plugin may
    write `event:` flags. Packs that declare nothing can show messages, play
    sounds and use their own flags and items, and their answers to
    `onEffect`/`onCommand` are ignored.
  - **No feedback loops.** Steps caused by plugin mutations no longer fire
    `onCommand` or `onEffect`, chains of plugin reactions stop after three
    links, and an answer keeps at most 64 mutations. A plugin that echoed its
    own effects could freeze the game and the editor.
  - **Frame-rate independent.** Play advances one tick at a time and plugin
    answers apply right before the next tick, so the same input gives the
    same game at any frame rate.
  - **Budgets.** Each plugin has a fuel budget per second of game time;
    strikes no longer reset on a success (three within 100 calls disable a
    plugin), restarts are capped and cheaper, and a game runs at most 32
    plugins within a startup fuel and memory budget. Ids, flag values, new
    flags and skills, answers and error messages have size limits.
  - **Pack permissions that work.** `contentInject: false` now keeps a pack's
    content out (with a Problems warning); `uiPanels` is marked as reserved.
    The Problems panel warns about unknown capabilities and about plugins
    listening to `onWeatherRoll`, which they cannot answer in time.
- **NPC birthdays follow the calendar.** A birthday in a custom season no
  longer stops the project from loading; the Problems panel warns when the
  season is not in the calendar or the day is past its end.
- **Export Game and imports, from the 2026-09-30 audit:**
  - Export never throws: every failure, expected or not, is a sentence in the
    report for the target it hit, the dialog shows it, and `farmc export`
    prints it. Executable names are at most 64 characters and can't be
    `licenses`; a name made from the title avoids reserved names (`con-game`).
  - Each target is written under temporary names and renamed into place, so
    a failed or cancelled export leaves the previous one intact. Export never
    writes through a link in the output folder, and `.DS_Store`, `Thumbs.db`,
    `desktop.ini` and `.directory` no longer block a re-export.
  - Closing the Export Game window during an export cancels it and closes
    once it has stopped; the result is never lost.
  - A signed Windows template has its signature removed rather than shipping a
    broken one. Patching only ever rewrites the resource section, and every
    template file (the web page files too) is checked against `template.json`
    and exported from the checked bytes.
  - Content packs exported from the Mods view carry the art their entries use,
    and installing a pack adds it to the project's art.
  - Images inside imported projects and packs, and the export icon, are
    checked against the art import limits from their header before they are
    decoded; content form thumbnails decode small, once per image, and are
    freed. Picked project files over 256 MB and packs over 64 MB are refused,
    and Export Project JSON replaces the file atomically.
  - The Art tab's preview redraws only while an animation plays, into the same
    bitmap.
  - Shared save files can't exhaust memory: a save's state may be at most
    64 MiB (it was 256 MiB), slot files are read only that far, and loading
    no longer copies the state several times. Save-slot thumbnails larger
    than 512 pixels aren't decoded, and refreshing the slots no longer adds a
    thumbnail to the image cache every time.
- **The editor's engine library, from the 2026-09-30 audit:**
  - The editor loads `farm_ffi` from its own folder only, refuses a library
    built from other sources (it checks the library's ABI version), and says
    why the engine isn't available (a missing system library, for example)
    instead of "not available in this build". On Linux, `dotnet build
    -p:FarmFfiAudio=false` builds an engine library that runs without ALSA
    (Play Mode is then silent).
  - Play Mode copies each frame once, straight into the screen bitmap (it was
    copied three times). Painting the map sends only the changed scene to the
    renderer, and only when the map is on screen; scrolling reuses the drawn
    scene.
  - Every engine handle reports errors the same way, freeing one can't crash
    the editor, and using one after it was closed throws a clear error.
  - Tests that need the Rust library fail when it's missing (also with
    `-p:CargoProfile=dev`); `FARM_ALLOW_MISSING_NATIVE=1` skips them instead.
- **Image and SVG import, from the 2026-09-30 audit:**
  - Importing an SVG can no longer make the editor fetch anything. An SVG
    image inside the SVG (a `data:image/svg+xml` link) is checked like the
    file itself, at most two levels deep, and so are CSS escapes, DTD
    declarations and `xml:base`; embedded images must be base64 PNG, JPEG,
    GIF, WebP, BMP or SVG within the import limits. Even an SVG that got past
    the check could not load a web address or a local file: the SVG renderer
    has external loading switched off.
  - Art import, project and pack art, and images inside SVGs are read only
    as PNG, JPEG, GIF, WebP or BMP, and their size is checked from the header
    before the graphics library sees them; the Export Game icon must be a
    PNG.
  - **A supported graphics library.** The editor moved to Avalonia 12 and
    SkiaSharp 3 (from Avalonia 11 and SkiaSharp 2.88, which no longer gets
    fixes for its image decoders, fonts and text shaping), and SVG import to
    Svg.Skia 5 with its scripting and SVG fonts switched off. The editor
    looks and works as before, and so do Export Game's icons
    ([docs/SKIA-MIGRATION.md](docs/dev/IMAGE-SAFETY.md)).
- **License, notices and contributor docs.** The repository has an MIT
  `LICENSE`. The app ships it in its `licenses` folder with notices for its
  .NET packages, the runtime, icons and fonts (`THIRD-PARTY-dotnet.txt`), and
  About links to it. Exported games' `THIRD-PARTY.txt` now also covers the
  plugin sandbox (QuickJS, wasi-libc) and ends with the engine's own license.
  The in-app guide opens the docs of the installed version. New:
  CONTRIBUTING.md (fixture switches, generated files), SECURITY.md, a README
  Troubleshooting section, and CI checks for C# style, text files, Markdown
  and the editor's notices.
- **The last web editor features, ported.** Everything the web editor did that
  the native one didn't:
  - **Keyboard map editing and screen readers.** The map takes the keyboard:
    arrow keys move a gold editing cursor, Enter or Space uses the current tool
    there (Rectangle and Select take a press per corner, Esc cancels), and a
    live status line announces the tile. Editor controls have screen-reader
    names, and a test walks every tab and content form to keep it that way.
  - **Touch controls in the web demo.** On phones and tablets the page shows a
    D-pad with Interact, Sleep, Inventory and Menu. They send the new `action`
    input event (a game action held or let go), so they keep working when a
    player rebinds keys.
  - **Profit readouts.** Recipes show their profit per craft and per hour of
    machine time (in the list too); crops show their profit per harvest and a
    summary card. They update as you type. The numbers come from F#
    (`Readouts`).
  - **Errors while editing.** An unexpected error shows an error screen with
    **Try Again** and **Undo last change and try again** instead of closing the
    app, and a playtest running at the time is discarded. A save that fails
    (full disk, no permission) no longer crashes the autosave: a banner says
    why and offers **Retry save**, and the changes stay open.
  - **Art studio.** Click cells of the sprite sheet to add frames, see
    thumbnails in the asset list, pause and play the preview, and build one
    animation from frames of several images.
  - **NPC portraits.** The game's dialogue box shows the NPC's art (its visual,
    custom image or built-in look) instead of a generic icon.
  - **Friendlier content forms.** NPC schedules, patrol waypoints and shop
    stock have their own row layouts; crops have Basic, Growth and Asset tabs;
    the skill level curve is a list of levels instead of a JSON box. The crop
    and node type lists include the built-in ones (read-only, with
    **Customize**), and every list and art field shows thumbnails. Deleting a
    crop or node type that replaced a built-in one now brings the built-in back
    with its seeds, planted crops and placed nodes, instead of clearing them.
  - **Interface panels** pick items and actions from dropdowns.
  - **Smaller things:** the Workshop's "Build your game" links, duplicating a
    single door, dialogue and asset counts in the project stats, and the scene
    size calculator.
- **Editor data safety.** Edits that exist only in memory are no longer lost:
  - Closing the window, **Restart & install** or opening another project while
    saving fails asks first: **Export Project JSON…**, **Retry save**, or go on
    without the edits.
  - Project and settings files are flushed to disk before they replace the old
    file, the previous version is kept (`projects/backups/`,
    `settings.json.bak`), opening an older project keeps the original file
    (`backups/<id>.v<from>.json`), and leftover temp files are cleaned up.
  - A project file changed outside the editor is never overwritten silently:
    the banner offers **Keep my version** or **Load the file's version**. A
    project open in one editor window can't be opened (or deleted) in another.
  - Hand-copied project files keep saving to their own file, whatever id the
    JSON inside says (web exports all say `project-1`); ids map one-to-one to
    file names on every platform.
  - A settings.json that can't be read is never rewritten (so the Update
    Center's and the editor's settings can't wipe each other), and both live in
    the data folder `FARMING_RPG_MAKER_DATA_DIR` points to.
  - Renaming the open project during a playtest with **Keep changes** keeps the
    new name; "Created"/"Imported" and form confirmations no longer claim a
    save that failed.
  - **Try Again** on the error screen can no longer close the app, and replaced
    editors stop following the project. Errors go to a rolling log
    (`logs/editor-*.log`, Help → About → Log files), unhandled errors on other
    threads are logged, and projects that fail to load at startup are listed
    once the window has opened.
- **Editor workflow, from the 2026-09-30 audit and the web cross-check:**
  - **Unsaved form fields are kept.** The Content, Interface and Settings tabs
    keep what was typed across tab switches, undo and edits elsewhere; another
    entry or panel asks **Save and continue / Discard changes / Keep editing**
    first, saving one Settings section no longer reverts the others, and
    fields still unsaved are applied before another project opens or the
    editor closes. Season moves and removals are saved with the project
    settings.
  - **Errors name the field** ("Day end minute must be a whole number"), and
    content forms no longer clamp an out-of-range number or reset an emptied
    one on save.
  - **Shrinking a scene moves what stood on the cut tiles** (the player start,
    NPCs with their schedules and waypoints, animals, door arrivals, event
    tiles and the mine entrance) inside, removes doors leaving from them, and
    the size note lists all of it first.
  - **The map shows doors, arrivals, event triggers, the mine entrance and
    the player start** (with a **Markers** toggle), Inspect on a marker opens
    it, and **Pick on map** fills door arrivals, Workshop tiles, event tiles,
    NPC schedules and waypoints and the mine entrance. Workshop patterns use
    the scene the Map tab shows.
  - **Find with Ctrl+K**: every content type, scene and art; the Content list
    has a filter and both side panels a splitter that remembers its width.
  - **Picking a brush is no longer an undo step**, and undo keeps the brush's
    art.
  - **Keyboard and screen readers.** Tab reaches every tool button, letter
    keys pick the map tools, Play Mode's toolbar has Ctrl+R, Ctrl+Shift+K and
    Ctrl+D, the map's focus ring has 3:1 contrast, toasts and the status bar
    are announced, and playtests follow the system's reduced-motion setting.
  - **Undo history shares untouched tile rows**, so a tile edit on a large
    scene no longer copies the whole scene into every undo step.
  - **Editor structure.** Edit Mode's tabs have names instead of numbers,
    sizes and "minutes ago" read the same in every window (Open Project now
    says "5 minutes ago" and "1.5 KB" like the Update Center and Export Game),
    art studio errors name the field instead of the control, and test-only
    placeholders no longer ship in the app.
    [docs/EDITOR-ARCHITECTURE.md](docs/dev/EDITOR-ARCHITECTURE.md) describes the
    editor's views and the steps towards view models. The Content, Problems,
    Settings, Mods, Workshop and Interface tabs now keep their state and
    unsaved fields in view models that are tested without building the
    editor.
- **One engine for the web and native editors.** The web editor
  (`jxburros/farm-game-engine`, private)
  now runs this repository's engine: its Play Mode plays through `farm-wasm`,
  and opening older projects, importing, the Problems panel and a new
  "Download cartridge (.farmcart)" export run the F# authoring core compiled to
  JavaScript. Both builds are vendored in the web repo's `packages/engine-native`
  with the native commit they came from.
- **Schema records in F#.** The project, content and save records moved from
  C# to F# (`Schema.fs`, with explicit JSON codecs in `SchemaJson.fs`), and the
  C# `FarmEngine.Schemas` project, its migrations, validation and generated
  FlatBuffers readers are gone. The authoring core has no .NET-only code left:
  JSON, UTF-8, base64, SHA-256 and the FlatBuffers builder are plain F#, and
  cartridges come out byte-identical. The whole core compiles with Fable, and
  CI checks the JavaScript against the .NET cartridges and every migration
  golden. The desktop app builds records through generated `WithField`
  extensions (`RecordWith`). Behaviour snapshots of every golden, fixture,
  broken and sample project (`fixtures/authoring/snapshots.json`) pinned the
  move.
- **WebAssembly player (`farm-wasm`).** Web pages can run the same game player
  as the editor's Play Mode. `farm-wasm` is a wasm-bindgen package that mirrors
  `farm-ffi`: `Player` (frames with RGBA pixels for `ImageData`, sound cues,
  debug actions, keep changes, queries), `Session` (headless replays),
  `Preview` and `renderJson`, `hashState` (the state hash of a state as JSON),
  and `sfxSamples` to play the synthesized sound effects with WebAudio. Save slots and settings are kept in
  memory and move to browser storage through `exportStorage`/`importStorage`.
  Pack plugins run inside the module. The player, session and preview protocol
  now lives in the new `farm-host` crate, shared by `farm-ffi` (unchanged C ABI)
  and `farm-wasm`. `tools/wasm/build.sh` builds the package and
  `tools/wasm/smoke.mjs` checks it in Node, including every golden replay; CI
  runs both.
- **Web demo export.** Export Game has a third target, **Web (browser demo)**:
  a folder and a flat zip ready for an itch.io page, with `index.html`, the
  `farm-wasm` player and the game's cartridge and icon. It runs the same title
  screen, save slots, settings and game UI as the desktop game, keeps saves in
  the browser's storage, and plays sounds through WebAudio. The page sets a
  Content-Security-Policy (nothing inline, only its own files), lays the game
  interface out in CSS pixels on high-density phones, keeps the HUD, panels and
  dialogue above its touch controls (which show no keyboard hints), and says
  when the browser's storage is full instead of losing saves quietly.
  `farmc export --target web` does the same, and releases ship the web
  template with the app.
- **Play Mode runs the exported cartridge.** A playtest now runs the cartridge
  the F# compiler makes, exactly what Export Game ships (it still starts while
  Problems lists errors). Keep changes writes the final game state back
  through F#, checked against the Rust write-back for every template.
- **Native numerics (schema v9, save version 5).** The Rust simulation no
  longer copies JavaScript number semantics: every quantity is an integer in a
  fixed unit (whole gold, 1/1000 energy point, micro-minutes for the time of
  day, 1/8192 tile for positions, thresholds out of 2³² for probabilities), and
  `farm-sim` forbids float arithmetic outside `farm_sim::units`, whose serde
  adapters convert at the JSON boundary. Project, content, state and save JSON
  stay in authoring units; a value off the grid is rounded once when read. The
  state hash is xxh3-64 over a canonical binary encoding (still 16 hex digits,
  different values). Saves move to version 5 and projects to schema 9; both
  migrate on load, and Problems warns when a price or quantity has a fraction
  the game will round (`numbers.offGrid`). The TypeScript goldens moved to
  `fixtures/golden/v8/` as migration inputs and Rust is the reference. Before
  re-recording, every v8 golden replay was checked to give the same
  player-visible outcome at every step; the only differences are player
  positions within a tile, under 1/1000 tile, because the default speed of 4.5
  tiles per second is now exactly 1843/8192 tile per tick. Keep changes writes
  the state into the project JSON as the editor sent it, so content values
  keep what the creator typed.
- **Game interface in Spanish, and a readable font.** Every string the engine
  draws is in English and Spanish tables: the HUD, toolbar, panels, title
  screen, pause menu, settings, save slots, dialogs and messages. Players pick
  a language in Settings → Accessibility, or it follows the system language,
  then the game's locale. A "Readable font" setting switches the interface to
  Atkinson Hyperlegible (SIL OFL 1.1).
- **Welcome tour and in-app help.** The editor has a first-run welcome tour,
  and a Help menu with the Welcome Tour, a built-in Creator Guide (F1,
  docs/CREATOR-GUIDE.md), Keyboard Shortcuts and Language. Help → Language
  translates the editor's mode names, Play Mode toolbar and help into Spanish,
  and Play Mode passes that language on to the game.
- **Map placement tools.** Edit Mode places items, gathering nodes, machines,
  NPCs and animals on the map and removes them, picks a brush from a tile
  (eyedropper), lists a scene's transitions with Clear all, and lets a new
  scene start from any tile type. Problems entries about art jump to the
  asset.
- **More of the web editor.** Project Settings edits the weather odds per
  season, the mine (entrance scene and tile, floors, ladder chance; switching
  it on fills in sensible defaults) and the order of the seasons, each as one
  undo step. Actions, minigames and crops can be duplicated, and items added to
  the player's starting inventory. The art studio imports several images at
  once and removes all unused art after listing what goes. The project list
  renames and duplicates projects; a duplicate is a separate game with its own
  save folder id. The Mods view lists the curated packs that ship with the
  editor (the Glow Farm demo and the My First Mod template) and exports chosen
  content types or entries as a validated content pack JSON.
- **Benchmarks and property tests.** The new `farm-bench` crate measures the
  runtime against the LANGUAGES.md budgets: the overnight pass on a 64×64 and a
  256×256 farm, saving, loading the sample games, and a gameplay frame on the
  CPU rasterizer at 1280×800 and 1920×1080. It runs under criterion with
  `cargo bench -p farm-bench`, and CI runs its budget check in release. The
  overnight, cartridge and frame budgets are met with room to spare; saving is
  about ten times over its 1 ms target and is held to a regression ceiling
  until the stable-JSON serializer is rewritten. Property tests now cover
  replay determinism and save round trips (proptest), and project migration
  and compiling (FsCheck). The sample games also ship as test cartridges.
- **Safer releases and builds.** A release must come from a commit on `main`
  that passed CI and carries the release version, and a published version is
  never overwritten. Only the final publish step can write to the repository,
  after a reviewer approves it; it attaches `SHA256SUMS` and a build
  provenance attestation. Before publishing, a sample game is exported and
  replayed with the very Windows and Linux templates the release ships.
  Actions, the Steam Runtime image, rustup, the Rust toolchain and the .NET
  SDK are pinned; shipped binaries are built from `Cargo.lock` and contain no
  build machine paths; the checked-in plugin sandbox builds byte-identically
  anywhere and CI rebuilds it. CI also runs the .NET tests on Windows,
  measures coverage, checks generated code and dependency advisories, and
  Dependabot keeps dependencies current. Golden re-records can no longer pass
  as test runs (docs/NUMERICS.md "Goldens").

## 0.2.0

- **Play Mode is the real game.** The editor's Play Mode now runs the same Rust
  player as exported games: the world, HUD, dialogue, shops, crafting,
  inventory, quests, minigames, toasts and pause menu look and behave exactly
  as they will for players, including pointer clicks on the HUD. Frames run on
  a worker thread, so a slow plugin no longer stalls the editor. Restart, Keep
  changes and the debug drawer (money, energy, skip day, +1 hour, season,
  items, teleport, flags) work as before. Game sounds now play in Play Mode.
- **One engine.** The C# simulation, runtime, renderer and content projects,
  and the Jint plugin host, are gone: the game runs in Rust (`farm-sim`,
  `farm-runtime`, `farm-render`, `farm-plugins`, `farm-player`) everywhere,
  and templates come from F#. Their tests moved to the Rust and F# suites or
  to `FarmEngine.Schemas.Tests` (since folded into the F# tests with the
  records); shared fixtures live in `fixtures/projects`. The editor ships the Rust license notices.
- **Graphical player.** Exported games now open a window with a title screen,
  three save slots with previews, a pause menu, settings and credits. The game
  autosaves each morning. Keyboard, mouse and gamepads work everywhere,
  including menus, and keys are rebindable. Settings cover display, audio,
  controls and accessibility, and are kept apart from the saves. The world
  renders at its pixel-art size and scales up crisply; the UI draws at full
  resolution, and 16:10 screens such as the Steam Deck lay out cleanly. A
  crash writes a log with the recent commands. `farm-player --screenshot`
  renders frames to a PNG without a window.
- **Rust game UI.** The new `farm-ui` crate draws the HUD, dialogue, shop,
  crafting, inventory, quest log, creator panels, minigames and toasts on
  `farm-render` draw lists. Every button runs an engine command. The player
  is also a library, `farm_player::Player`, that the editor embeds for
  Play Mode.
- **Nested content forms.** Content entries now edit nested records, lists and
  references with native controls. Lists add, remove and move rows. Reference
  fields are searchable pickers that keep a missing id visible as
  "(missing: id)". Reference lists such as seasons and gift tastes are chips.
  Event, action and minigame conditions and outcomes pick a type and show
  only that type's fields, like the web editor. Quest objectives show the
  targets of their type. Each nested field has a collapsed Edit as JSON box.
  One save is still one undo step.
- **F# field metadata.** `References` declares what every schema field holds
  and lists picker options from the content compiler, built-in items, crops
  and node types included. `Vocabulary` ports `event-vocabulary.ts` and the
  per-type fields of `event-forms.tsx`. A test fails when an id-like schema
  field has no declaration.
- **More reference checks.** Problems now also reports missing ids in action
  and minigame conditions and outcomes, inventory-space conditions, transition
  and tile outcomes, dialogue option items and actions, gift tastes, item
  crops, placed machines, scene NPC and event lists, the player's quests and
  recipe skills. Each has a JSON path.
- **Export settings.** Project Settings edits the export title, executable
  name, version, author, company, icon (large PNG art only), window size,
  fullscreen, pixel scale and credits, and shows export problems inline.
- **SVG import.** The art studio imports SVG files as PNG art at their own
  size or a chosen size, within the raster limits. Files with scripts,
  embedded HTML or external links are refused.
- **Animation tools.** Frames can be duplicated, and durations set for one
  frame or every frame of a clip, as undoable F# edits.
- **Export Game.** File → Export Game… builds standalone Windows x64 and Linux
  x64 games from the open project, with an optional `.zip` or `.tar.gz` for
  each. The Windows executable gets the game's icon and version info, written
  from .NET into placeholder resources, with no external tools. Linux games get
  a `.png` icon and a `.desktop` file. Every game ships the player's license
  notices. Problems errors stop the export, warnings and unused assets are
  listed, and two exports of the same project are byte-identical.
  `farmc export` does the same from the command line. Releases build the
  player templates (Linux in the Steam Runtime sniper SDK) and ship them with
  the app. Exported games run the graphical player.
- **Rust plugin sandbox.** The new `farm-plugins` crate runs content-pack
  plugins in QuickJS compiled to WebAssembly, one isolated instance per
  plugin, in the wasmi interpreter (no JIT). Budgets are deterministic fuel
  instead of wall-clock time, so the same plugins give the same results on
  every machine. Hardening, strikes, error kinds, mutation validation and the
  mutation queue match the Jint host it replaces.
- **Rust Play Mode runtime.** Frame timing, gameplay input bindings, minigame
  scoring, creator-panel values, calendar displays and sound-cue mapping now
  execute in Rust. Minigame views use mount
  tokens to reject stale input, and results pass through the command pipeline
  once.
- **Rust world snapshots.** The new `farm-render` crate builds read-only play
  snapshots from Rust state. Differential tests cover all templates, crop
  maturity/withered state, soil, machines, missing definitions/tiles, moving
  NPCs and animals. A GPU renderer is not included yet.
- **Rust renderer.** `farm-render` now holds the whole world renderer: Edit
  Mode snapshots, art decoration, the built-in art pack (moved to
  `assets/builtin-art/`), draw lists and a CPU rasterizer with embedded Inter
  fonts. `RustRender` and `RustPreview` expose it to C#; Edit Mode and Play
  Mode draw with it.
- **F# project templates.** The starter pack and all four project templates now
  originate in F#. New Project, first launch and game import use the new catalog,
  with the clock supplied by the desktop host. The app no longer depends on
  `FarmEngine.Content`. Full project and cartridge comparisons preserve the
  existing samples, and fresh projects have independent maps and defaults.
- **F# content compiler.** Cartridge exports and editor content previews now
  use the F# built-in catalog, pack namespacing, compatibility checks and locale
  resolution. F# authoring no longer references the C# simulation assembly;
  tile construction and layer edits also live in F#. Parity tests compare the
  compiled content with TypeScript goldens and the C# compatibility engine,
  and run compiled sample cartridges through Rust.
- **F# pack authoring progress.** Dependency ordering, conflict-aware content
  merging, and importing a pack into editable project content now run through
  F#. Differential tests compare the results with the C# compatibility engine.
- **Rust play queries.** Dialogue gates, shop stock limits, crafting
  availability and facing tiles now come from the Rust play session in one
  batched read. The debug drawer's Skip day action runs Rust's overnight pass
  during Rust playtests. Both paths are checked against the C# engine.
- **Creator content workspace.** Edit Mode now includes native forms for
  NPCs, dialogue, items, crops, quests, events, shops, recipes, nodes,
  machines, wildlife, actions and minigames. Creators can add, edit and delete
  entries through the F# undoable document. Project settings and the calendar
  have their own controls, and the
  Problems tab links issues to affected entries.
- **Pack manager.** Creators can review a pack's manifest, dependencies,
  requested permissions and plugin source before installing it. The Mods tab
  supports enable/disable, load order, removal and importing content into
  the project, all through undoable F# edits.
- **Art studio.** Import raster artwork into portable project assets, slice
  sprite sheets into animation clips, append/reorder/remove frames, and bind
  visuals to the player, map brush or content definitions. Removing an asset
  clears its bindings.
- **Workshop and interface.** The 13 F# creator patterns can now be used from
  Edit Mode, each as one undo step. Creators can add in-game panels and edit
  their titles, visibility flags and live entries.
- **Export groundwork.** Projects can store desktop export identity, window,
  icon and target settings without changing the web-compatible schema version.
  F# supplies a stable game id and reports invalid settings in Problems.
- **Cartridge groundwork.** `farmc compile` now writes a deterministic
  FlatBuffers `game.cart` with game identity and compiled compatibility
  content. Rust verifies and loads it; cartridge sessions use the persistent
  game id in saves.
- **Headless player.** A standalone Rust executable loads cartridges, runs
  scripted replays, checks deterministic state hashes, and loads/writes saves.
- **Native map editor.** Edit Mode now exposes layered brush, rectangle and
  area fill, erase, collision, selection and copy/paste tools. Creators can add,
  rename, resize, duplicate and delete scenes, set the start scene and player
  start, and create one-way or return doors. Map changes use the F# document's
  undo/redo and autosave.
- **Built-in pixel art.** Sample games (and any project without its own art)
  now render with a bundled pixel-art pack instead of colored rectangles:
  textured grass, tilled/watered/fertilized soil, animated water, stone walls,
  doors and wood floors; trees (three kinds, two tiles tall), stumps, rocks,
  boulders and ore nodes; every built-in crop drawn through five growth stages
  (plus a withered look); furnace, preserves jar, kitchen, workbench and altar
  with a "working" state and an output-ready bubble; chickens and cows; and a
  player, farmer, merchant and villager with four-direction walk cycles.
  Creator-bound art always takes precedence; unknown mod ids fall back to
  generic sprites.
- **Atmosphere.** Play mode tints the world by the game clock (warm dawn and
  dusk, cool blue nights, untouched at midday), colors grass and foliage by
  season (autumn ochre, winter frost) and overlays rain streaks or snow
  flakes for rainy, stormy and snowy weather. All of it is read from the
  simulation state; rendering never writes back.
- **Depth.** Entities and objects cast soft drop shadows and are drawn in
  y-order, so you walk behind trees and in front of them.
- Edit Mode uses the same art at its 28-px grid, so both modes look alike.
- `tools/art`: the reproducible art pipeline (Blender-as-a-module renders of
  procedural low-poly models, pixelated and quantized to one 48-color
  palette; procedural tiles; sprite sheets + `manifest.json`). The generated
  PNGs are committed, so building never needs Python or Blender.
- **The engine now runs in Rust too.** The simulation is ported to the Rust
  `farm-sim` crate. It replays all 23 recorded sessions from the web version
  with byte-identical state hashes, and a random 400-command session gives
  the same hash after every step in the Rust and C# engines. The app ships
  the Rust library (`farm_ffi`).
- **Language migration, phase 1.** A Cargo workspace (`farm-sim`,
  `farm-cart`, `farm-runtime`, `farm-ffi`) with determinism lints, the
  `FarmEngine.Interop` bindings built by `dotnet build`, and the F#
  `FarmEngine.Authoring` project with the `Document`/`Edit` undo model. CI
  runs rustfmt, clippy, the Rust tests and a WebAssembly build check.
- **Fixes from an audit:**
  - Projects the web editor saves now import. Checks that the web version
    does not enforce (empty ids, inverted regions, a deleted start scene) are
    reported instead of rejected.
  - Completing a quest that had no progress entry now hashes like the web
    version.
  - An error during a playtest ends the playtest instead of closing the
    editor.
  - Unsaved edits are written before the app exits, before Restart &
    install, and when the app crashes.
  - Project files can't be named after Windows device names (`CON`, `NUL`…).
  - Files with `NaN` or `Infinity` numbers are refused, as on the web.
  - Links in release notes open in the browser.
  - The golden generator writes where the tests read (`fixtures/golden`).
- **Project edits live in F#.** Every change the editor can make is an `Edit`
  (`FarmEngine.Authoring`): tile painting, rectangle and flood fill, paste,
  scene add/resize/duplicate/delete, transitions, NPCs and dialogues, items,
  crops (with their seed and crop items), quests, events, shops, recipes,
  machines, gathering nodes, animals, fish tables, actions, minigames,
  weather, mine, settings, art bindings and assets, content packs. Removing
  something also cleans up what pointed at it. Undo/redo, drag strokes as one
  undo step and autosave come from the F# `Document`; `ProjectWorkspace`
  only holds it.
- **Defaults and ids.** "Add" buttons get the web editor's default values
  from `Defaults`, with deterministic ids instead of the wall clock.
- **Problems pipeline.** `Problems.collect` runs the schema and content
  validators and adds editor checks (unreachable dialogue, unknown flags,
  out-of-bounds doors and starts, duplicate ids, recipe and machine links,
  artwork, packs), each with a JSON path and an editor to jump to.
- **Workshop patterns** (`Patterns`) build their content as one batch edit.
- **Language migration, phase 2 done.** The Rust core now also has:
  - save migrations (`farm-cart::save`), matching the web version on every
    save golden;
  - the runtime logic (`farm-runtime`): keyboard bindings, minigames,
    creator panels and the audio model.
- **Saves survive game updates.** Save files carry a header (game id, game
  version, content hash). A save from another game is refused, a save from a
  newer version of the game loads with a warning, and items the game no
  longer has are set aside instead of breaking the load. They come back if
  a later version brings them back. Web saves still load.
- **Project migrations in F#.** Opening and importing projects runs the new
  F# migrations, which match the web version on every migration golden.
- **Validation in F#.** The Problems panel's schema checks and content
  lints now run in F# too.
- **Play Mode runs on the Rust engine.** Playtests use the Rust simulation
  when its library is present (every build from source with a Rust
  toolchain, and every release). Games play exactly as before.
- **Fixes:**
  - Hand-written packs whose node types leave out `respawnDays` now hash
    like the web version.
  - Saving the last-opened project no longer rewrites the Update Center's
    settings.
- **Gameplay fixes (inventory, crafting, farming, quests, dialogue):**
  - Stacks respect `maxStack` everywhere (0 means no cap): adds top up every
    slot of the item, then open capped slots while there is room, and say how
    much fit. Selling, pack starting items, restored save items and the
    debug drawer's "give" buttons follow the same rules.
  - Crafting is all or nothing: a craft whose outputs don't fit uses no
    ingredients and counts for nothing. Craft objectives count the items made,
    by hand or collected from a machine.
  - Planting: the inventory's **Hold** button picks the seed and fertilizer
    to plant with (`interactWith`); fertilizer is no longer used unasked.
  - Multi-tile crops (pumpkin, cauliflower) are one crop: one harvest, one
    watering, fertilizer under every tile, cleared and storm-damaged whole,
    and they no longer fit over machines, items or rocks.
  - Harvest quality rises with farming skill and stays on the items: a
    silver, gold or iridium stack sells at its quality's price, which the
    harvest message now shows. Crops can name their harvest item
    (`harvestItemId`); Problems reports a crop without one.
  - Dialogue options can be once-only (`once`) or hidden by a flag
    (`hiddenIfFlag`); `eventFlag` and `takeMoney` now work, the editor makes
    new reward options once-only, and Problems warns about repeatable
    rewards. An option's action can open another conversation.
  - Quests: `rewards.experience` grants skill XP (to `rewards.skill`,
    farming by default), repeatable quests can be started again (auto-start
    ones restart the next morning), and a partly lost reward says how much.
  - Saves keep tool wear across game updates and refresh items lying on the
    ground; `waterArea` waters like the watering can; `modifyEnergy`
    saturates.

## 0.1.0

The first native Windows release of Farming RPG Maker: no browser inside,
and updates arrive through the built-in Update Center.

### What's in it

- **Play your games natively.** Walk around and farm (till, plant, water,
  harvest), gather resources, talk to NPCs, shop, craft with machines, give
  gifts, follow quests, fish, explore the mines and play minigames. Weather,
  seasons, festivals and the day/night clock all run too.
- **Same engine as the web version.** Recorded play sessions from the web
  version replay here with byte-identical results, so a game plays exactly
  the same in both.
- **Your projects.** Start from Starter Farm, Cozy Garden, Quest RPG or a
  blank project. Import and export project JSON that works with the web
  version, and projects autosave.
- **Playtesting.** Restart a playtest, keep or discard its changes when you
  leave, and open a debug drawer.
- **Edit Mode (preview).** Browse scenes, inspect tiles, and paint tiles with
  undo/redo.
- **Content packs and plugins.** Mods run in a sandbox.
- **Update Center** (Help → Update Center):
  - Stable and Pre-release channels
  - release notes
  - background download, then Restart & install
  - check-on-startup and auto-download options

### Not yet

- The full visual editor (NPCs, items, quests, events, art, workshop) is
  still being ported. Build games in the web version for now, then use
  File → Import Project JSON.
- No sound output yet, and no Export Game to HTML.

### Installing

Run `FarmingRpgMaker-win-Setup.exe`. It installs for your user account and
needs no admin rights. The build isn't code-signed yet, so Windows SmartScreen
may warn you: choose **More info → Run anyway**.
