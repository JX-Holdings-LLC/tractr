# Creator guide: build a farm game without code

This guide walks through Tractr on the desktop: start a project, build the
world in **Edit Mode**, playtest in **Play Mode**, and export a game that
anyone can play. Everything happens in the editor; you never need to write
code. The editor shows this guide under **Help → Creator Guide** (F1).

![Five steps from a new project to a shipped game: New Project, Edit Mode, Play Mode, Problems and Export Game, with Play Mode and Problems leading back to Edit Mode.](media/guide/workflow.png)

New to Tractr? Read sections 1, 3 and 4 first, then come back to section 2
for the part of your game you are working on. For installing Tractr see
[Install and update](INSTALL.md); when something does not work, see
[Troubleshooting](TROUBLESHOOTING.md).

Contents:

- [1. Start a project](#1-start-a-project)
- [2. Build the world in Edit Mode](#2-build-the-world-in-edit-mode): the
  [map](#map), [content](#content), [your game's world](#your-games-world),
  [people](#people-and-relationships), [events](#event-logic),
  [cutscenes](#cutscenes), [quests](#quests-request-boards-and-mines),
  [the farm](#building-the-farm), [gathering and fishing](#gathering-forage-and-fishing),
  [progression](#player-progression-skills-and-food-buffs),
  [the calendar](#weekdays-routines-and-shop-calendars), [festivals](#festivals),
  [goals](#long-term-goals), [combat](#combat-and-adventure),
  [sound](#sound-and-music), [art](#art), [Workshop](#workshop),
  [Interface](#interface), [Mods](#mods), [Settings](#settings) and
  [Problems](#problems)
- [3. Playtest in Play Mode](#3-playtest-in-play-mode)
- [4. Share your game](#4-share-your-game)
- [Player controls](#player-controls-default)

## 1. Start a project

**File → New Project** (Ctrl+N) asks for a name and a template:

- **Starter Farm**: the full farming loop, with crops, a shop, quests and crafting.
- **Cozy Garden**: a cottage garden with a pond, beds already growing (one
  ready to pick), a merchant's stall and two hens; no energy or collapse,
  and slow days.
- **Quest RPG**: a story quest chain, gated dialogue and an elder NPC to
  remix; the farm's south gate leads to a village square with a fountain,
  where the elder and the lantern keeper wait.
- **Blank**: an empty scene and the default item catalog.

**File → Open Project** (Ctrl+O) lists your projects. Tractr saves them
automatically in its data folder:

| System | Projects folder |
|---|---|
| Windows | `%APPDATA%\Tractr\projects\` |
| Linux | `~/.config/Tractr/projects/` |
| macOS | `~/Library/Application Support/Tractr/projects/` |

Each project is a folder of ordinary files:

```text
WillowCreek/
  project.json      settings, content lists and everything else
  scenes/           one file per scene; a map's tiles are one line per row
  npcs/             one file per NPC
  dialogue/         one file per dialogue
  items/            one file per item
  assets/           your art and sounds as image and sound files
```

A big game opens quickly, and a team can keep the folder in git and review
and merge each other's changes. A save writes only the files that changed
and leaves anything else you keep in the folder (a README, `.git`) alone. An
older single-file project opens as it is and becomes a folder the next time
it is saved.

**File → Export Project JSON** writes the whole project as one file you can
keep anywhere or send to someone, and **Import Project JSON** brings one back
as a new project; it also takes the `project.json` of a project folder (a
teammate's checkout, say) and imports the whole folder. A project folder
copied into `projects/` shows up in Open Project by itself.

## 2. Build the world in Edit Mode

Press **F6** (or the mode button in the header) for Edit Mode. Undo and redo
work everywhere: **Ctrl+Z** and **Ctrl+Y**.

![The eight tabs of Edit Mode: Map, Content, Problems, Settings, Mods, Art, Workshop and Interface, each with what it holds.](media/guide/edit-mode-tabs.png)

The filter box above each list narrows it by name or id, and **Ctrl+K** (or
`Ctrl+P`) finds any entry, scene or art in the whole project.

### Map

Pick a scene in the **Scene** list above the map; zoom with **−**, **+** and
**Fit**. Hover a tile to inspect it. Tiles are named the same way everywhere
in the editor (the hover readout, the line under the map, X and Y fields,
the Workshop): (x, y), counted from (0, 0) at the top-left tile.

The side panel holds the tools (drag its edge to make it wider). Each group
folds away with its heading and stays as you left it; the project's counts
are in the last group, **Project**. **Undo** and **Redo** are in the header
and the **Edit** menu on every tab, and their tooltips say which step they
take back.

- **Tile brush**: the terrain to paint (grass, soil, water, path, wall, door,
  floor, and your own terrains).
- **Map tools**: **Brush** paints one tile at a time (click and drag),
  **Rectangle** fills a rectangle, **Fill area** floods connected tiles,
  **Pick** takes the terrain under the cursor as the brush, **Select** marks
  an area for **Copy selection** and **Paste on map**, and **Erase layer**
  clears the chosen layer (Background, Overlay or Object, or one of the
  scene's extra layers, see [Bigger maps, layers and
  lights](#bigger-maps-layers-and-lights)). Choose the brush first: a brush
  picks its terrain's own layer, and the **Layer** list then switches it.
- **Block** and **Unblock** set where the player can walk. **Player start**
  moves the player's starting tile.
- **Place**: put an **NPC**, a gathering **Node** (trees, rocks, weeds), an
  **Item**, a **Machine** or an **Animal** on the map, and **Remove** things
  placed there.
- **Scene**: add a scene, rename, resize, duplicate or delete it, **Set as
  start**, **Fill scene** with one tile, **Clear crops/items** and **Reset soil**.
  **Indoor (no weather)** marks a greenhouse or interior: rain doesn't water its
  soil, storms don't damage its crops, and no rain or snow falls on screen.
  Under the size boxes, the calculator shows the tile count and aspect ratio,
  and warns when a resize would cut tiles off. Shrinking moves the player
  start, NPCs (with their schedules and waypoints), animals, door arrivals,
  event tiles and the mine entrance that stood on the cut tiles inside, and
  removes doors leaving from them; the note lists each one first.
- **Transitions**: choose **Door**, click the departure tile, then pick the
  destination scene and tile. **Return door** adds the way back. The list
  below shows every door of the scene; **Duplicate** starts a copy of a door
  on the next free tile, ready to adjust and save.

#### Importing maps from Tiled and LDtk

**Import map** in the scene panel turns a Tiled map (`.tmx`, `.tmj`, with
its tilesets) or an LDtk level (choose it and **Import level** when the
project has several) into a scene of up to 512 tiles a side. Tile layers fill
the background, overlay, object and extra layers; each tile becomes a terrain
(matched by a `terrain` property such as `terrain=soil`, else made with the
tile's art), with `walkable`, `plantable` and `water` from its properties.
Objects become doors, the player start, characters and their schedule
stops, nodes, machines, lights and event tiles by their type. The message
lists what didn't map, with the file and the tile; Problems opens the scene
there. **Re-import map** reads the file again: tiles and markers follow the
file, crops and soil stay. [Importing art and maps](IMPORTING.md) lists every
property.

#### Working from the keyboard

Click the map or Tab to it, move the gold editing cursor with the **arrow
keys**, and press **Enter** or **Space** to use the current tool there
(Rectangle and Select take two presses, one per corner; **Esc** cancels).
While the map has focus, letter keys pick the tools: `V` Inspect, `B` Brush,
`R` Rectangle, `G` Fill area, `I` Pick, `M` Select, `E` Erase layer, `X`
Block, `U` Unblock, `D` Door and `P` Player start. Screen readers announce
the tile under the cursor. Picking a brush is not an undo step.

#### Markers and Pick on map

Markers on the map show doors (`D`), where doors from other scenes arrive
(`A`), event triggers (`!`, with their region outlined), the mine entrance
(`M`) and the player start (`S`); the **Markers** box above the map hides
them. With **Inspect**, click a marker to open it: the door form, the event in
Content, the door an arrival comes from, or the mine settings. Wherever a form
asks for a tile (a door's arrival, the Workshop's tile, an event's tile, an NPC
schedule stop or waypoint, the mine entrance), **Pick on map** lets you click
it instead: the map shows the right scene, and **Esc** cancels.

#### Previewing the sky

The **Sky** box above the map previews the scene as the game draws it: tick
it, pick a time of day (**Morning**, **Noon**, **Evening** or **Night**), a
season and a weather, and the map shows the day/night tint, the foliage tint,
the lights and the weather overlay for them (the scene's own look first, then
the season's and the game's; an indoor scene has no weather). The rain and
snow stand still. It starts off so the map stays easy to read, and it is only
a view: it isn't saved and isn't an undo step.

### Bigger maps, layers and lights

- *Size*: a scene can be up to 512 tiles a side. The game only draws and
  builds what the camera shows, so a big map costs little more than a small
  one to play.
- *Extra layers*: besides background, overlay and object, a scene can have
  its own layers. List them in the scene panel's **Extra layers (one per line)** box, one
  per line: an id (`rugs`), or an id and `above` (`treetops above`) for a
  layer drawn over the player and everything standing on the map (roofs, the
  tops of trees, the railings of a bridge you walk under). **Save
  surroundings** adds them to the map tools' **Layer** list, where you paint
  them with any terrain like the fixed layers. They are scenery: they never
  block the player and never hold crops. Removing a layer from the list
  removes what was painted on it (one undo step).
- *Autotiling*: tick a terrain's **Autotile** and it joins up with its
  neighbours of the same terrain. Without art, the game draws its edges
  where it meets another terrain, so a pond or a path has a shore or a
  border. With art, give the terrain's asset an animation clip named
  `autotile` with 16 frames, in the order below. Off the map counts as the
  same terrain, so a field that reaches the edge has no seam.

  ![How autotile frames are numbered: the tile above adds 1, the right 2, below 4 and the left 8; frame 0 stands alone and frame 15 is surrounded.](media/guide/autotile.png)

- *Tall objects*: an object-layer terrain's **Tall** (0 to 8) is how many
  tiles it rises above its own tile: a tree, a lamp post, a high fence. It is
  drawn standing, in front of what is behind it and behind what is in front,
  so the player walks behind a tree's crown and in front of its trunk. Its
  tile still blocks the way its terrain says.
- *Lights*: terrains, node types, machine types, crops and building types
  can have a **Light**: a radius in tiles (1 to 16), a colour (empty is a
  warm lamp) and a brightness (1 to 100). At night the light lights the
  darkened scene back up, in its colour, so the grass under a lamp shows as
  it does by day: lamps and braziers (machines), glowing mushrooms (a crop,
  once grown), glowing crystals (a node, until broken), lava (a terrain,
  even on an extra layer) and a building's lit windows (once it stands). The
  darker the day/night tint, the more a light stands out; at noon it adds
  nothing. The Sky box above the map shows them at **Night**.

Problems lists a tile painted on a layer its scene doesn't have, a light
outside its ranges and two extra layers with one id.

### Content

The Content tab edits everything the game is made of, in three columns. The
first lists every category by what it is for (people and story, farm and
items, world, goals, systems), with how many entries your game has of each.
Pick a category, select an entry in the second column (or click **New** to
start one), change its fields in the third and click **Save changes**; Play
Mode applies fields you have not saved yet, too. Lists show each entry's art,
and forms preview the art they point to. The entry's id and an **Edit as JSON** box for each nested field (for
pasting or bulk changes) wait in the **Advanced** section at the bottom of the
form. Any record with an X and a Y, such as where an NPC stands, has **Pick on
map** under them: click it, then click the tile.

| Category | What it holds | More |
|---|---|---|
| **NPCs**, **Dialogue** | Characters, where they stand, schedules, gift tastes, daily lines, portraits; dialogue trees whose options open shops, offer quests or depend on friendship, items and flags | [People and relationships](#people-and-relationships) |
| **Items**, **Crops** | The item catalog (tools and their tiers, seeds, materials, gifts, food) and crops with growth days, seasons, regrowth and yields, on **Basic**, **Growth** and **Asset** tabs. A crop shows its profit per harvest | [Your game's world](#your-games-world) |
| **Quests**, **Request boards**, **Mines** | Objectives, rewards and deadlines; boards of rotating requests; extra mines | [Quests, request boards and mines](#quests-request-boards-and-mines) |
| **Events** | Triggers, conditions and outcomes, for story beats, flags and variables | [Event logic](#event-logic) |
| **Shops** | Stock (a card per item with its price override, daily limit and the seasons it's sold in), prices, opening hours and tool repair | [Weekdays, routines and shop calendars](#weekdays-routines-and-shop-calendars) |
| **Recipes**, **Node types**, **Machine types** | Hand crafting, the resources trees and rocks drop, and machines that process ingredients. A recipe's category groups it in the game's crafting menu, and the editor shows its profit per craft and per hour of machine time | [Building the farm](#building-the-farm) |
| **Animal species**, **Fish tables** | What animals produce, and which fish bite where and when | [Gathering, forage and fishing](#gathering-forage-and-fishing) |
| **Actions**, **Minigames** | Named bundles of effects, and short challenges whose score picks a reward | [Actions and minigames](#actions-and-minigames) |
| **Terrains**, **Tools**, **Item kinds**, **Crop qualities**, **Crop mutations** | The vocabulary of your game's world | [Your game's world](#your-games-world) |
| **Cutscenes**, **Heart events** | Scenes that play out over time | [Cutscenes](#cutscenes) |
| **Buildings** | Barns, coops, sheds, greenhouses and house upgrades a builder puts up | [Building the farm](#building-the-farm) |
| **Collections**, **Bundles**, **Achievements**, **Mail** | Goals that last a whole game, and letters | [Long-term goals](#long-term-goals) |
| **Monsters** | What the player fights when combat is on | [Combat and adventure](#combat-and-adventure) |

The built-in crops, node types, terrains, tools, item kinds, crop qualities
and mutations are listed too: **Customize** one to change it (deleting your
version brings the built-in back). Players can pick an idle machine back up
from the crafting menu; doors, door arrivals and the mine entrance stay clear
of machines.

Fields you haven't saved stay as typed when you switch tabs or undo something
elsewhere; choosing another entry asks whether to save them first, and they
are saved before another project opens or the editor closes. A number
outside its range is reported by name instead of being changed for you.

### Your game's world

A game doesn't have to be a farm on Earth. The ground, the tools, the kinds of
item, the crop quality tiers and the sky are all content, so a game on an
alien planet can have regolith instead of grass, a plasma cutter instead of an
axe, and twin suns instead of one. A new project starts with the classic
vocabulary; change any of it in the Content tab.

- **Terrains** are what a tile can be. Each one is painted on a layer (ground,
  path or object) and has its rules: whether the player can **walk** on it,
  whether crops can be **planted** on it (soil), whether it counts as water
  for crops that need water nearby, whether the fishing rod works on it,
  whether it **blocks light**, the energy a player loses stepping onto it
  (lava, acid), and whether it keeps the weather off like a greenhouse floor.
  Its transforms say which tool action turns it into what: the built-in
  grass and floor become soil when tilled. A transform can name one tool, or
  apply to every tool with that action. The map's palette lists your
  terrains with their colour (or their art, when you give them some).
- **Tools** have an action: water, till, harvest, fish, break, transform
  (apply a terrain's transform: a plasma cutter turning rock walls into
  floor), place (put down a terrain: a terraformer laying water), plant (a
  seed drone sowing the seeds you hold) or attack (a weapon, see [Combat and
  adventure](#combat-and-adventure)). Every tool still strikes the gathering
  node it faces. A tool has its key in play, its energy cost (15% less per
  tier above the first), the area it covers at each tier (a row across the
  player's facing, and rows ahead) and the skill its node breaks train. An
  item is a tool when its kind is equippable and its **tool type** names the
  tool.
- **Item kinds** (the item's type) say what items of the kind do: planted
  (seeds), fertilize, equipped as a tool, **eaten** for energy (the item's own
  energy, or the kind's), placed, given as gifts, sold to shops. The built-in
  `food` kind is for cooked dishes: eaten for the item's own energy (give
  each dish its energy), and it can be given and sold. The templates' cooked
  dishes (Veggie Soup, Fruit Tart) are food.
- **Crop qualities** are the tiers a harvest comes out at, ranked in list
  order: each has its price, yield and mutation-chance multipliers, its stars
  and colour. Fertilized soil plants at the second tier, and every three
  farming levels raise a harvest one tier. **Crop mutations** are rare
  harvests that yield more; each takes its share of a crop's mutation
  chance, checked in list order (shares above a total of 1 never happen).
- **Growth requirements** (a crop's **Requirements**): the terrains it can be
  planted on, the scene tags it needs (`greenhouse`, `cave`), fertilizers it
  must be planted with, light or dark, a temperature range, and neighbours (a
  number of crops of a type, of a terrain, or of water within a radius). A
  crop whose light, temperature or neighbours aren't right on a night doesn't
  grow that night. Scenes have dark, temperature and tags; seasons have a
  temperature too (a scene's own wins). A place with no temperature suits
  every crop.
- **The sky**: in **Settings**, the day/night tint is a list of keyframes
  (a minute of the day and a colour the scene is multiplied by), with a
  foliage tint, for the whole game and per season; a scene can have its own.
  The length of a day (1440 minutes is 24 hours) sets the clock, and
  time-of-day conditions, machines and the tint follow it. Weather types pick
  an overlay: the built-in rain and snow, or your own (rain streaks, snow
  flakes, drifting dust, or just a tint) with its colour, density, speed and
  screen tint. Acid rain is a green rain overlay with a tint.
- **Words**: in **Settings**, how money is written (`{0} credits`), what
  energy is called (`Oxygen`) and the skills' names, with translations per
  language. The game's HUD, shops, inventory and quest log use them.

Problems lists a tile, item, node type or event that names a terrain, tool,
kind or tier the game doesn't have, a tool whose key moves the player or
opens a menu, and requirements that name what doesn't exist.

### People and relationships

An NPC has a place to stand, a daily **Schedule** (a row per stop: the time
of day, the scene and the tile), patrol waypoints, gift tastes, a birthday
and dialogue. In the game the dialogue box shows the NPC's art.

An NPC without art of its own is drawn with a built-in look its appearance
names: `farmer`, `merchant` or `villager`. Another name is guessed from its
words (one with "farm" or "elder" in it looks like the farmer, "shop",
"vendor" or "merchant" like the merchant, anything else like the villager),
and Problems adds a tip that names the look the NPC falls back to.

#### Daily lines

An NPC's **Lines** are what it says when the player talks to it, without a
dialogue tree for each day. A line has the events' conditions (the day, the
season, the weather, the scene, hearts, flags; an empty NPC in hearts or
relationship means the NPC itself) and a weight. Each day the NPC picks one
of the lines whose conditions hold, by weight, and says it in place of its
first dialogue's text, with that dialogue's options. An NPC with lines and no
dialogue just says the line.

#### Text substitution

Any dialogue, cutscene line, event or action message, quest and game panel
can name things that change: `{player}`, `{farm}`, `{spouse}`, `{npc:ID}`,
`{item:ID}`, `{var:NAME}`, `{season}`, `{day}`, `{weekday}`, `{year}`,
`{date}`, `{time}` and `{money}`. Anything else in braces stays as written.

#### Portraits

An NPC's **Portraits** give art per expression (`happy`, `sad`, any name). A
line, a dialogue or a cutscene line picks one by its **Expression**; without
one the dialogue box shows the NPC's own art.

#### Heart events

A heart event plays its cutscene once, when the player has the hearts with
the NPC and its conditions hold: on entering the event's scene, or,
without a scene, when the player talks to the NPC.

#### Relationships

Relationships are off until you tick **Relationships** in **Settings →
People** and save their rules:

- Friendship decay: points an NPC loses on a day the player neither
  talked to it nor gave it a gift.
- **Dating**: a romanceable NPC at the dating hearts accepts the dating
  gift (or, without one, starts dating by itself the next morning).
- **Marriage**: a dated NPC at the proposal hearts accepts the proposal
  gift; the wedding is some days later, with its own cutscene if you pick
  one. One partner at a time.
- The spouse moves to the home tile you choose and, if it helps, does
  one chore each morning: waters the farm's crops, feeds the animals or
  brings a gift.
- **Children** arrive every so many days of marriage, up to a number, with
  the names you list.

The setRelationship outcome sets a stage directly, and the relationship
condition checks one.

#### The player character

With **New games open the character creator (name, farm name, colours)**
ticked (Settings → People), a new game opens a screen where the player picks
a name, a farm name and the colours of skin, hair, shirt, trousers and an
accent, or **Random**. Items with a **Wear** slot (hat, shirt, trousers) are
clothes: the inventory's **Wear** button puts one on, and the player is drawn
with its colour or, for a hat, its art.

### Event logic

![An event: WHEN its trigger happens, IF all its conditions hold, THEN its outcomes run in order.](media/guide/event-logic.png)

An event runs its outcomes when its trigger happens and all its conditions
hold. An event with a scene only fires while the player is in that scene.

The triggers: entering a tile, interacting with one, time passing (`tick`),
the start of a day, a time of day (`time`, at the event's **Minute**), and
harvesting, selling, crafting, catching a fish, picking up an item, a
friendship change, a quest changing, a building finished (`build`), a bundle
completed, an achievement unlocked and a monster slain (`slay`). All but the
first five can name a subject (the crop or item, the NPC, the quest, the
building kind, the bundle, the achievement or the monster); without one the
event fires for any.

An event that is not repeatable fires once in a game: the engine remembers
that it ran (the `event:<id>:fired` flag). A repeatable event fires every
time its trigger happens and its conditions hold.

#### The first time the player enters a scene

To greet the player the first time they walk into a scene, give an event the
scene, the `enter` trigger, no tile condition, and leave it not repeatable: it
fires on the first step in the scene and never again. If it has to stay
repeatable (say, so a later outcome can arm it again), give it a `flag`
condition that needs a flag of your own to be false, and an outcome that sets
that flag: the first run sets it, and the condition stops every run after.
Problems only warns that an `enter` event "fires on every step" when it is
repeatable and nothing stops it like this. An `enter` event with a tile or
region condition fires when the player steps there instead.

**Conditions** check tiles, items, flags, the day, the season, the year, the
time, quests, friendship and the weather, and also:

- **variable**: compares a variable (`eq`, `ne`, `lt`, `le`, `gt`, `ge`)
  with a number, or with a text for `eq` and `ne`.
- **all**, **any** and **not**: groups of conditions, nested as deep as you
  like.
- **chance**: holds with a probability (0 to 1). The roll comes from the
  game's seed and the moment, so a replay rolls the same.
- **scene**, **hearts** (at least and at most), `dayOfSeason`, **weekday**
  and **relationship** (single, dating, engaged, married).
- **money** (at least), **skillLevel**, **mineFloor** (the deepest floor
  reached), **building** (standing buildings of a kind, its upgrades
  counting), **collection** (items it holds, or all of them), **bundle**
  (complete), **achievement** (unlocked), **shipped** (units shipped of an
  item, or of everything), **slain** (monsters of a kind, or of any),
  **birthday** (today is an NPC's birthday, or anyone's), **perk** and
  **buff** (see [Player progression](#player-progression-skills-and-food-buffs)).

Variables are flags that hold a number or a text as well as true or false:
**setVariable** sets one, **addVariable** adds to a number (a missing one
counts as 0), and `{var:NAME}` shows one in any text.

**Outcomes** give and take items and money, set flags, change friendship and
energy, start quests, dialogues, cutscenes, minigames and actions, play
sounds and music, change tiles and warp the player, and also: **moveNpc**
(to a scene and tile), **setWeather**, **giveExperience** (in a skill),
**addShopStock** and **removeShopStock** (a shop keeps the change for the
rest of the game), **placeNode** and **removeNode**, **placeMachine** and
**removeMachine**, **setRelationship**, **sendMail** (a letter that arrives
the next morning), **modifyHealth** (with combat on), the player upgrades and
**applyBuff** ([Player progression](#player-progression-skills-and-food-buffs)).
An outcome that triggers events of its own (a harvest, a sale) runs them
too, four levels deep at most.

#### Actions and minigames

An **action** is a named bundle of effects (give an item, set a flag, show a
message, start a minigame) that an item's **Use** button, a dialogue option,
an event or a hotkey can run.

A **minigame** is a short challenge whose score picks the reward. Its
**Kind** is one of the games built into the player: **Timing bar**, **Hold
to catch**, **Simple battle**, **Rhythm tap**, **Moving target** and
**Memory sequence**, or a kind an enabled content pack defines (listed as
`pack:name (from Pack Name)`; its plugin runs and draws the game, see
[Pack plugins](PLUGINS.md#minigames)). Each built-in kind's settings show as
fields with their defaults (clear one to play the default); a pack kind's
settings are passed to its plugin as written. A kind the game doesn't have
plays as a single "Go!" button that scores 0.5. Problems warns about that
(also when the pack of a pack kind is missing, turned off or lacks the
permission), about settings a built-in kind doesn't read, and about numbers
outside their range.

### Cutscenes

A cutscene is a list of steps that run one after another, over time. Start
one from an event, an action or a dialogue option with the `startCutscene`
outcome. While it plays the player watches: movement and other commands wait
until it ends, and the clock follows the pause in modals setting.

- **say**: a line, by an NPC, the player or a narrator; the player advances it.
- **choice**: a question with answers, each going to a step label.
- **jump**: goes to a label, when its conditions hold (flags, items,
  friendship, the same conditions events use).
- **move**: walks the player or an NPC to a tile (waiting for them to arrive,
  unless told not to); **face** turns them; **emote** shows a bubble over them
  (`exclaim`, `question`, `heart`, `music`, `anger`, `sweat`, `sleep`,
  `idea`); **animate** plays a named clip of their art (an action clip
  such as `hold-up`, or any clip) for some seconds (1 by default), waiting
  for it unless told not to.
- **wait**: pauses for some seconds.
- **camera**: pans to a tile or follows a character; a camera step with
  neither returns to the player. **fade**: fades the screen out to a colour,
  or back in.
- **scene**: cuts to another map. The player lands on the tile the step
  names (the middle of the map without one), facing the way it says; walks
  still going on the map left behind finish where they were headed, and the
  camera starts on the player again. Put it between a fade out and a fade in.
- **place**: makes the player or an NPC appear on a tile at once, without a
  walk. An NPC can be given a scene, so it is waiting on the map the
  cutscene cuts to; the player appears within the map it is on.
- **music** changes the music; **sound** plays a sound.
- **outcomes** runs outcomes (give items, set flags, start quests).
- **end** stops the cutscene.

A cutscene that cuts to another map leaves the player there when it ends:
cut back before the end if the story goes on where it started.

A skippable cutscene skips ahead when the player presses Escape: the
outcomes steps it passes still run, music and face steps apply, and moved
characters arrive where they were going. Skipping stops at a choice, so the
player still picks the branch; scene and place steps it passes still
apply. In play, Interact, Enter or Space advances a line, the number keys
pick an answer, and a click works too.

### The Story window

**Story**, beside **Tables** on the Content tab, opens the story of the game
in a window of its own, with two tabs. The forms and the dialogue script
keep working as before; every change made here is one undo step.

**Graph** draws every dialogue and cutscene with what leads to it and what
it leads to: talking to an NPC opens its first dialogue, answers go on to
other dialogues, offer quests, open shops and run actions, and events,
actions, festivals, heart events, letters, minigame results, the wedding and
project scripts start dialogues and cutscenes. A dashed line is a link with
conditions; rest the pointer on it to read them. A place with a red border is
one nothing in the game leads to. Select a place to see its **Callers** (who
leads here, under which conditions, and whether only once) and, for a
dialogue, its **Answers**: when each is shown, what it gives, takes and
sets, and where it leads. **Show** narrows the graph to one NPC or to what
surrounds the selected place. Problems reports a cutscene nothing starts
and cutscene steps no play can reach.

**Scene** shows one cutscene as a timeline. Its steps sit on tracks: the
lines, one track for each actor's blocking (walks, places, turns, emotes and
clips), the camera, the screen (fades and cuts to other maps), audio and
logic (jumps, outcomes and the end). A step is as wide as the time it takes,
with lines timed at an even reading pace; a faded step is one no play
reaches. Select a step to edit its fields; **Add step**, **Remove step**,
**Earlier** and **Later** change the list. Drag a step along the timeline to
move it among the others, or drag the right edge of a wait, camera move,
fade, emote or clip to change how many seconds it lasts.

**Show on stage** plays the cutscene up to the selected step in the game's
own player and draws that moment: the map, where everyone stands, the
camera and the line box. Two pickers above it set where the game is and how
it reads: a [test state](#test-states) (so a scene that depends on a quest
or on hearts can be looked at both ways without playing up to it) and a
language the game is translated into, which shows every line as that
language will show it, long ones included. **Lines** lists the cutscene's
lines in that language and says which are not translated.

**Rehearse** plays every branch of the cutscene from that test state: each
set of answers once, the same again with the cutscene skipped, and a second
time in the same game. It lists each play with what it changed for the
player, and says what to fix: a play that never ends, and a skip that
leaves the player with something else or somewhere else. It also notes a
reward that is given again on a second play, which is a mistake unless the
scene is meant to give every time. Select a play to see the stage follow its
answers. A reward that must be given once needs a flag: set it with the
reward and jump over the reward when it is set.

The [Harvest Fair example](examples/harvest-fair/README.md) is a festival
staged this way across two maps.

### Quests, request boards and mines

- **Quests** have objectives (harvest, collect, talk, visit, craft, gift,
  ship, slay, catch, hearts, bundle and mineFloor), rewards, prerequisites
  and availability. A deadline can be relative or absolute: `deadlineDays`
  counts playable days including the day the quest is accepted, and
  `deadlineDay` is an inclusive date. When both are set, the earlier date
  wins. A quest that runs out of time is **failed**: it runs `onFail` once
  and shows in the quest log as failed, and the quest-status condition can
  check for it. Only repeatable quests can be started again after failing.
- **Request boards** are notice boards of rotating requests. Place a board
  at a scene tile, paint an object there so players can see it, and add
  weighted quest templates. `intervalDays` is 1 for daily requests or 7 for
  weekly ones, and interacting with the board accepts the current request
  once. Optional item lists, quantity ranges and money ranges vary each
  request's objectives and rewards, rolled from the game's seed, and an
  accepted request keeps its values through rotation and saving. Give board
  templates auto-start off: their requests are repeatable.
- **Mines**: besides the original mine in **Settings** (id `mine`), add
  mines of your own, each with a name, an entrance, floor dimensions, depth
  bands, an elevator interval and optional music. Their entrances appear on
  the map and work like the original's, and each mine keeps its own progress
  and elevator checkpoints. The `mineFloor` condition and quest objective
  take a mine id; empty means the original mine.

### Building the farm

#### Placed objects

A **machine type** is anything the player places on a tile, picks back up
and walks around (or through, without **Blocks movement**). Beside machines
that process recipes it can be:

- **Storage**: a chest with that many slots. Interacting opens it; items go in
  and out, and it can't be picked up until it is empty.
- **Shipping**: a shipping bin. What it holds is sold overnight at the item's
  value for its quality (see [Long-term goals](#long-term-goals)); only
  items of a sellable kind go in.
- **Gate**: interacting opens and closes it; an open gate never blocks. A
  fence is just a machine type that blocks movement.
- `areaEffects`: what it does to the square of tiles **radius** around
  it. **water** (a sprinkler) waters the soil there each morning; **protect**
  (a scarecrow) keeps storms and pests off the crops there overnight. Pests
  are off until the pest chance in **Settings → Farm** is above 0: each night an
  outdoor crop no object protects is eaten with that chance.
- **Fish production**: a trap or a pond, see [Gathering, forage and
  fishing](#gathering-forage-and-fishing).
- Furniture and decoration: a machine type with none of these.

Placeable objects appear in the game's crafting menu with **Place** (an item
the type names is used up, as for machines).

#### Recipes and production

A **recipe** turns its **Inputs** into its **Outputs**: by hand at once, or
in a machine of its **Machine type** after **Processing minutes**. Beside an
exact item and a quantity, a recipe can ask for more:

- **Tag**: an input with `tag` (`"tag": "ore"`, no item id)
  takes any item whose tags include it, so one recipe smelts copper or iron.
  **Any of** (`anyOf`) lists alternative items instead. Tags are the labels of the
  content tables; the game now reads them for recipes.
- **Min quality**: `minQuality` turns away units below a crop quality tier.
- **Catalysts**: items the player must hold that are not used up, such as
  tongs or a mould. They follow the same rules as inputs.
- **Fuel**: items used up besides the inputs, such as coal for a furnace.
  Fuel never decides the outputs' quality.
- **Output quality**: `outputQuality` gives the outputs the `lowest`,
  `highest` or `average` quality of the input units used, or always one tier.
  An output with its own `quality` keeps it.
- **Conditions**: besides a skill level, a quest and seasons, the unlock's
  `conditions` take the conditions events use (a flag, a variable or
  property, hearts, the time).

The game takes a flexible input from the first matching stack in the
backpack, so arranging the backpack chooses; a `craft` or `machineLoad`
command can also name items to use first in `prefer` (`ore-iron`, or
`ore-iron@gold` for one quality). The crafting menu lists every input, fuel
and kept item with how many the player holds, and says what is still
missing ("Needs 1 more: any ore."). A `craft` command with a `count` makes
the recipe that many times and stops when the ingredients run out.

A machine type with a **Queue** holds that many jobs waiting behind the one
it runs (up to 99). Each job's inputs and fuel are used when it is loaded,
and the next job starts when the last one finishes, also overnight. Its
finished goods pile up, merged by item and quality; with an **Output
capacity**, a finished job whose goods would not fit waits, finished, until
the player collects, and the queue goes on from then. The crafting menu
shows the queue and the goods waiting, and **Fill queue** loads as many jobs
as fit. A machine type without a queue works as before: one job, collected
before the next.

#### Buildings

A **building** has a footprint (**Width** × **Height** tiles, up to 16), a
`door` in it (the middle of the bottom row by default) and an interior
scene (`interiorSceneId`): each building of the kind gets its own copy of that scene, entered
through the door; the interior's `interiorDoor` (the middle of its bottom
row by default) leads back out. It costs **Cost** money and its
**Materials**, takes `buildDays` nights to stand, may only go in its
**Scenes** (empty: the farm scene of **Settings → Farm**, else the start
scene), and houses **Capacity** animals.

A shop whose **Buildings** list names it is a builder: its **Build** tab
places a new building on a free spot (no blocked tile, crop, node, object,
item, door, NPC, animal or player under it) and shows each upgrade of a
standing building. A building with `upgradeOf` set is never built new: it
is what that building becomes, with its own interior, cost and nights; what
stood inside stays where the new floor has room. The player's house
upgrades the same way: add it under **Content → Placed buildings** (its kind,
scene, top-left tile, with **Pick on map**, and its authored interior
scene), and its upgrade replaces that scene's floor. Buildings a new game
starts with are drawn on the map in Edit Mode on the tiles they stand on in
play, so you can lay out paths and fields around their footprints.

Tick **All seasons (greenhouse)** in a scene's panel (a greenhouse's
interior) and crops are planted and grow there in any season.

#### Animals and their buildings

An animal species lists the buildings that house it (an upgrade of one
of them counts too). A shop whose **Animals** list names it sells it into a
standing building that houses it and has room; the animal lives inside.
Beside its product, a species can have more **Products**, each on its
own interval and needing a mood. `moodQualities` give a product's quality
by the animal's mood (the best one it reaches: 90 for gold, say), and
**Breeding** gives adults in a building with room a chance each night of
young.

#### Farm layouts

**Settings → Farm** names the farm scene and lists **Layouts**: farm maps a
new game picks from. With two or more, a new game asks the player to choose
(with the character creator, or on its own screen), and the chosen layout's
scene takes the farm scene's place; doors and events that lead to the farm
lead to the chosen map.

### Gathering, forage and fishing

#### Seasonal nodes and morning forage

In **Node types**, set **Seasons** to hide a node outside those seasons;
leave it empty for year-round gathering. Each drop can have its own seasons
too: only the current season's drops take part in the weighted roll. A
seasonal node keeps its remaining health while it is out of season.

In the map's surroundings, **Morning forage** edits a list of spawn tables.
Give each a unique id, a maximum number of new nodes per morning, weighted
node types and the background terrains they may grow on. Scene tags,
seasons and rectangular regions can narrow where a table applies, and
**Preview eligible tiles** lists the coordinates before you save. Forage
never grows on paths, doors and their arrival tiles, blocked tiles, crops,
items, machines, existing nodes, or where the player or an NPC stands. The
first tick of a game and each morning roll from the game's seed, so the same
game always grows the same forage. **Lifetime days** removes forage nobody
collected after that many days, and all spawned forage clears when the
season changes. The Workshop's **Forage** pattern creates a spawn table and
its resource node together. Problems warns when no tile qualifies.

#### Fish tables

A fish table's **Filter** limits it to a range of minutes (inclusive), a
weather, a season and an event condition, and each entry's **Rules →
Filter** can narrow that entry further. The first table that fits the place
and moment is used; tick **Layered** on that table to combine the entries of
every fitting table into one weighted roll (the first table still decides
the chance of junk). An entry's **Rules** also set the experience it gives
(8 by default), whether the catch has a quality, and an optional size range.
Quality uses the game's crop-quality tiers, the fishing skill and the
minigame score. The **Catch log** remembers the biggest of each species.

An item's **Fishing gear** makes it `bait` or `tackle`. The first stack of
each in the inventory is used automatically: bait adds weight to the fish it
names (empty means all), and tackle lowers the chance a fish escapes by a
percentage and can raise the quality. One of each is used up only when a fish
lands in the inventory, never for junk, an escaped fish or a full bag.

A machine type's **Fish production** makes a trap or a pond. Give it exactly
one **Table id** (a trap) or **Species item id** (a pond), an interval in
days and a quantity. On those days an empty trap or pond fills with fish the
player collects like any machine output. A trap's table follows its season,
time, weather, scene and entry filters, and output waiting to be collected is
never replaced.

### Player progression, skills and food buffs

#### Upgrades

In **Settings → Player progression**, set limits for permanent backpack,
energy and health upgrades. The `setInventorySize`, `addInventorySize`,
`addMaxEnergy` and `addMaxHealth` outcomes take an `amount` in slots or
whole points, stay within those limits, and never take away an occupied
backpack slot. Health upgrades need combat on. An upgrade raises the maximum;
it does not heal the player.

A shop stock line can sell an **Upgrade** instead of its item: give it a
stable id, one of those outcome kinds and its amount. The line's item gives
it a name, art and base price, and buying it applies the upgrade once. Keep
the upgrade id the same after you ship a game: saves remember it.

A shop's **Tool upgrades** list turns a tool into the next tier of the same
kind for a price in gold, materials and a number of nights. Players hand the
tool in on the shop's Repair tab and collect it there when it is ready; with
a full backpack it waits safely at the shop, and it goes back to its old slot
when it can. A closed shop takes and returns nothing.

#### Skills

The progression form also holds **Skills**. Without any, the built-in skills
and their bonuses apply. **Classic skills** writes them out as definitions
you can edit: the farming yield and quality and combat bonuses of the current
curve, the classic experience, and training rows for the project's nodes and
monsters.

A skill's training rows say which actions earn its experience: `harvest`,
`gather`, `catch`, `gift`, `talk`, `craft`, `slay` or `ship`, each with an
amount. A row's **Subject** limits it to one crop, fish, gift or shipped
item, node type, NPC, monster type or recipe; collecting a machine's output
counts as crafting its first output item. Without a subject the row counts
every successful action of its kind. Levels follow the game's level curve.

Level rewards give stat bonuses, and can run outcomes once when the level is
reached. Perks offer a named choice at a level; choosing is permanent and
saved, and the `perk` condition checks a skill, perk and choice. The
inventory's skills section shows the experience, the next reward and the
choices waiting.

Rewards can raise `yield`, `quality` (in quality tiers), `attack`,
`defense`, `maxEnergy`, `maxHealth`, `moveSpeed`, `toolEnergyCost`,
`fishingEscape`, `craftingSpeed` and `sellPrice`. Speed, cost, escape,
crafting speed and sale bonuses are percentages, the rest whole points;
positive tool cost, escape and crafting-speed bonuses lower the cost, the
escape chance and the time. `sellPrice:crop` limits a sale bonus to one item
category (`crop`).

#### Food buffs

Edible items can carry **Buffs**: an id, a stat, an amount and a duration in
game minutes, and optionally an icon (an asset id, an item id or a symbol).
The `applyBuff` outcome gives the same kind of buff. Eating the same buff
again restarts its time; buffs with different ids on the same stat don't add
up (the strongest counts) unless they are marked additive. Buffs are saved,
run on the game clock, show on the HUD with the minutes left, and end when
the player sleeps unless marked **Persists after sleep**. The `buff`
condition checks for one. A temporary `skillLevel` bonus counts for skill
checks and harvest quality, and `luck` improves weighted fishing, forage,
node and monster rewards.

Skills travel with **Export selection as pack** (on the Mods tab): their ids
and the events that name them get the pack's prefix when installed, and
importing the pack adds them to the progression settings.

### Weekdays, routines and shop calendars

New projects have a seven-day week, Monday to Sunday. **Settings →
Weekdays** edits it: add, remove or reorder the rows to make your own week,
or choose **Classic week**. Each row has an id, a name and a name per
language. The zero-based **Weekday offset** picks which weekday day 1 of the
game falls on, and the week runs on across seasons and years. Remove every
row to have no week at all.

The **weekday** condition takes one or more weekday ids and works wherever
conditions do, and `{weekday}` shows today's name in game text. The HUD's
date, the Sky preview and the playtest debug drawer show it too.

An NPC's **Schedules** list holds named variants of its route, each with
conditions and stops (with **Pick on map**, like the main schedule). Each
morning the first variant whose conditions hold is chosen, and saved; when
none does, the NPC follows its **Schedule**. A change of weather picks again
at the next in-game minute, while flags and hearts that change during the day
count from the next morning. A chosen variant with no stops keeps the NPC
where it is all day. Problems reports missing scenes, blocked or off-map
stops, two routes with one id, unknown weekdays and variants that can never
be chosen because an unconditional one comes first.

Shops can have opening **Hours**, be **Closed on** weekdays, seasons or
festivals, and have a **Keeper NPC id**: the keeper must be in the same scene
as the player for the shop to open. Hours include the opening minute and
exclude the closing one; opening later than closing makes a night shop, and
equal times mean always closed. Every purchase, sale and service checks
again, so a shop that closes mid-visit stops trading.

**Price modifiers** multiply buying and selling prices, in list order, when
their seasons, weekdays, item and conditions match. With **Saturation**, each
**Quantity per step** a player sells lowers the next sale's price, down to
the **Minimum multiplier**, and sales stop counting after **Recovery days**.
One sale gets one price for its whole quantity; the next sale sees the new
demand. Demand is saved, and **Keep changes** carries it out of a playtest.

### Festivals

Festivals are days on the calendar (**Settings → Festivals**) with their own
music. A festival's **Festival program** turns it into a place to go: a
grounds scene, an entrance tile on the map and an arrival tile inside, the
opening and closing minutes, and conditions for getting in. On the festival
day, while it is open, interacting with the entrance takes the player in;
interacting with the arrival tile leaves, and leaving moves the clock to
closing time (**End day** then sleeps). Closing time ends a visit too.

- **Attendance** brings NPCs to the grounds and holds their schedules until
  the visit ends. A guest can have a festival dialogue; otherwise its usual
  lines and conversation apply. Everyone goes back to their places and routes
  when the player leaves, sleeps or is moved elsewhere by an event. A visit
  survives saving and loading.
- A **Shop id** and **Shop tile** open a shop only during the visit.
- An **Activity** is a tile with an action, a cutscene or a minigame (whose
  result tiers give the prizes). An optional **Contest** checks the player
  has an item of at least a quality, takes the best one (and can use it up),
  then gives its rewards. A successful activity can be done once per festival
  day, even after leaving and coming back; a failed item check leaves it
  open.
- **On miss** outcomes run overnight when the player did not go.

The Workshop's **Town festival** pattern creates the grounds, an entrance on
the tile you choose and a once-a-day prize activity in one step. Problems
checks a program's places, hours, guests, dialogues, shop and activity.

### Long-term goals

- Shipping log: the game counts every unit its shipping bins sold, and
  shows last night's shipment.
- **Collections**: lists of items to find (the first time the player
  holds one), to ship, or to **donate** (handed in from the Goals screen,
  in the collection's **Scene** when it names one: a museum). **Rewards**
  are given once each, when the collection holds their **count** of items: a
  message and outcomes.
- **Bundles**: lines of items to hand in, a **quantity** of each, of a
  **quality** or better, in the bundle's **Scene** when it names one. A
  bundle is complete when **Required** lines are full (all of them by
  default); then it shows its message and runs its outcomes (unlock a door,
  set a flag, place nodes: the world fixed). The game lists bundles by their
  **Group** (a room or a board).
- **Achievements** unlock the moment their conditions hold (the same
  conditions as events; an achievement without any never unlocks). A
  **hidden** one shows as ??? until then. `steamId` is reserved for a future
  Steamworks export.
- **Mail**: a letter has a subject, a sender (an NPC), a text (with
  [text substitution](#text-substitution)), attachments, money and outcomes
  that run when it is first read. It arrives in the morning: after a
  **sendMail** outcome (from an event, an action, a dialogue option or a
  cutscene), after a quest whose rewards name it (**Mail**), or by itself on
  a morning its **conditions** hold (an NPC at some hearts, a
  **birthday**). Without **Repeat** a letter comes once; with it, every
  morning its conditions hold. The player reads letters on the Mail screen,
  taking what they hold.

### Combat and adventure

Combat is off until you tick **Combat** in **Settings → Combat**. Then:

- The player has health beside energy (`maxHealth`). Monsters that
  touch them and terrain with **Damage** take it (a hit leaves the player
  unharmed for `hurtTicks`); food with **Health** and a night's sleep
  restore it. At 0 the player faints and comes to at the faint scene and
  tile (the start scene's middle by default) with half their health, paying
  the faint penalty.
- **Monsters** have health, the damage they do, defense, speed, how they
  move (**chase** a player within **Sight**, **wander**, or stay **still**),
  drops and the combat experience they give. A scene's **Monsters** (in the
  scene panel, one spawn per line: `slime 3`, `bat 2 at 4,4`,
  `slime 3 in 2,2-10,8`) spawns them each morning; a mine depth band's
  **Monsters** and `monsterCount` (Settings → Mine, a form per band) put
  them on its floors.
- A weapon is a tool whose action is attack (Content → Tools): it hits the
  monsters on the tiles it covers for its item's `toolPower`, plus the
  player's combat level, less the monster's defense.
- Mine depth bands also scatter **Hazards** (a terrain with damage or
  hazard energy, on the overlay layer, by density) and leave **Treasure**
  (weighted items, `treasureCount` of them) on their floors.

### Sound and music

Import sound effects and music as **OGG** or **WAV** files in the Art tab
(as **Sound** or **Music** assets); they ship inside the exported game. The
`playSound` outcome plays a sound asset (or a built-in sound by name), and a
sound asset named like a built-in sound (`coin`, `harvest`) replaces it
everywhere. Music can be set per scene, season, weather (outdoors) and
festival, and the `playMusic` outcome (or a cutscene's music step) plays a
music asset until the player changes scene, however they get there (a door, a
warp, a mine ladder, a debug teleport).

![Which music plays: event or cutscene music first, then today's festival, the weather, the scene, the season, and finally the built-in music.](media/guide/music-priority.png)

In the Art tab's sound list, **Play** plays the selected sound or music once
(press it again to stop), through the same decoder the game uses. **Rename**
changes the name the editor shows; the asset's id stays, so everything that
plays it still does. Problems lists a file the game can't play (cut short,
damaged, Ogg Opus instead of Ogg Vorbis, a compressed WAV, longer than 10
minutes) as an error: the game would leave it out and play the built-in sound
or music in its place.

### Art

**Import images** takes PNG, JPEG, WebP, GIF, BMP and SVG files, up to 8192
pixels a side and 16 megapixels; the list shows a thumbnail of each. Make **animation clips** by slicing a whole sheet, by
clicking cells of the sheet (each click adds that cell as the next frame), or
from separate images (**Add image frame** adds another picture as a frame, so
one animation can use several files). The preview plays the clip; **Pause
preview** holds a frame. Then **Assign artwork** to the player, a map brush
(with its tile behavior), an NPC, an item, a crop, a node, an animal or a
machine. Mark pixel art as **Crisp pixel art** so it stays sharp.

**Import Aseprite** takes a `.aseprite` file, or the JSON (and PNG) of an
Aseprite sprite sheet export: each tag becomes a clip with its frame
durations, each slice a single frame (icons, portraits), and tag names become
clip names (`walk_down` is `walk-down`). Check the names in the preview, pick
the asset's type and **Import**. When the file changes, the editor imports it
again into the same asset, so whatever uses it keeps it; clips you added by
hand stay ([Importing art and maps](IMPORTING.md)).

Art for the player or an NPC turns and walks when its clips are named by
direction (`idle-down`, `idle-left`, `walk-up`, `walk-right`…, with `idle`
and `walk` for any direction): walking, a schedule and a cutscene's **face**
and **move** steps pick the clip. A game without art of its own still looks
like a game: Tractr's built-in pixel-art pack draws tiles, crops, trees,
machines, animals and walking characters, and any art you assign wins.

#### Art sizes

The built-in pack is drawn at 32 pixels per tile, and creator art that
stands on the map follows the same rule, so a frame drawn at the same pixel
size as the built-in art comes out the same size:

- Art for something standing on a tile (the player, NPCs, animals,
  monsters, crops, dropped items, nodes and machines): a frame up to 32×32
  pixels is scaled to fill the tile. A larger frame is drawn at 32 pixels
  per tile, centred on the tile and standing on its bottom edge: a 32×48
  character stands a tile and a half tall, like the built-in ones, and a
  64×64 frame covers 2×2 tiles. For high-resolution art set the asset's
  **pixels per tile** (`pixelsPerTile`, for example 64 for art drawn at
  twice the size): every frame of that asset is then drawn at that scale.
- Ground tiles, overlays and extra layers fill their tile. Buildings fit
  their footprint plus one tile above it.

| What | Size | Notes |
|---|---|---|
| Ground tile, overlay | 32×32 | Scaled to fill the tile. Terrains that join up use an `autotile` clip of 16 frames. |
| Player, NPC | 32×48 | The built-in characters' size: 1.5 tiles tall. Clips by direction: `idle-down`, `idle-left`, `idle-right`, `idle-up`, `walk-down`, … (`idle` and `walk` for any direction). |
| Crop | 32×48 (up to 32×32 fills the tile) | A clip named `growth` with one frame per growth stage, in order: a newly planted crop shows the first frame, and the last frame stays for any later stage. |
| Item, node, machine, animal, monster | 32×32 (larger: 32 pixels per tile) | Built-in crops, machines and animals are 32×48, trees 32×64. |
| Tall object (a terrain with **Tall**) | 32 × (32 + 32 × tall) | Tall is a whole number of tiles, 0 to 8. The art fits a box one tile wide and 1 + tall tiles high, standing on the tile's bottom edge, so a 1.5-tile prop (32×48) uses tall 1; pad it to 32×64 only if you want it to fill the box when the art is resized. |
| Dialogue portrait | square, 48×48 | The portrait (or, without one, the NPC's art) is fitted into 48×48 inside a circle of 25 pixels radius: keep the face in the centre. Whole-number scales keep pixel art crisp. |
| Export icon | PNG, at least 256×256 | Settings → Export. |

#### Character looks and layers

An NPC without art of its own uses the built-in art of its **Appearance**:
the hand-drawn `farmer`, `merchant` and `villager`, or one of the base
characters in built-in colours, `fisher`, `miner`, `baker`, `doctor`,
`blacksmith`, `noble`, `gardener` and `sailor` (an appearance that contains
one of these names picks it). An NPC's **Look** (`look`: `skin`, `hair`,
`shirt`, `pants` and `accent`, each `#rrggbb`) draws it as the base
character in those colours, the same colours the player's character
creator picks, over its appearance's colours: so two NPCs with the same
appearance can still look different.

A *layered character* is a stack of layer sheets drawn in order, for
example body, eyes, hair, top, bottom, shoes, hat and accessory. Every layer
is an artwork with the same clip names and frame layout (all `walk-left`
clips have the same frames), and each layer can have a colour it is
multiplied with: draw a layer in light greys and colour it per character.
An NPC's `layers` and the project's `playerLayers` replace their art when
not empty. A piece of clothing's **Wear → Layer** (`wear.layer`, an artwork
id) is drawn over the player while worn, trousers first, then the shirt,
then the hat, tinted with the item's wear colour; it works over the
built-in player too when it has the built-in sheet's layout (32×48 frames).
Layers of different sizes stand on the same bottom edge, centred. The game
composes each frame of a character once and reuses it, so a character with
many layers costs no more to draw than one with a single sprite.

#### Action animations

The player's art (its first layer, for a layered player) can have *action
clips* the game plays by itself:

- Using a tool plays `use-<action>-<direction>` (`use-till-down`,
  `use-water-left`, `use-break-up`…, the action being the tool's), else
  `use-<action>`, else `use-<direction>` or `use`. A fishing rod tries
  `fish-cast-<direction>` and `fish-cast` first.
- Eating or using an item plays `eat-<direction>`, `eat`, then the `use`
  clips.
- A cutscene's **animate** step plays any named clip on the player or an
  NPC.

Without a matching clip the character keeps its walk frame and nothing
changes. A clip's options:

- **Lock movement** (`lockMovement`): the player stays in place, and further
  tool presses wait, until the clip ends.
- **Impact frame** (`impactFrame`, 0 for the first frame): the tool's effect
  (tilled soil, a watered tile, a broken rock) happens when this frame
  shows; without one it happens at once.
- **Effect** (`effect`): `flash` (blinks), `shake` (a pixel left and right)
  or `squash` (squashed down for a moment at the impact frame).
- **Hold item** (`holdItem`): the item eaten is drawn over the character's
  head.

All timing comes from the frames' ticks, not from the frame rate, so a
recorded playthrough plays back the same. The built-in characters have no
action clips.

### Workshop

The Workshop creates working interactions in one step (and one undo):
a branching story, a romance milestone, a letter and mailbox, a building with
an interior, a watering spell, a combat encounter, a fishing challenge, a
catchable insect, forageables, trees, rocks, weeds, a town festival and a
crafting discipline. Fill in the name and text, **Create pattern**, then
**Open its editor** to fine-tune what it made. **Build your game** links jump
straight to each part of the editor: art, scenes, crops, animals, items,
recipes, characters, quests, events, actions and the Problems check.

### Interface

Game panels appear on the game screen: live counters, story status or action
buttons. Give a panel a title, optionally a story flag that must be set before
it shows, and entries: a label, what it shows (text, money, energy, day, an
item count, a flag or an action button), and for items and actions a pick
from your game's list. Installed packs with the UI panels permission add
theirs after yours (see [Mods](#mods)).

A game that sets no skin gets the built-in farm look in every menu, the
HUD, dialogue and the title screen: parchment boards in wooden frames with
nails, buttons that stand on a lip and press down, sunken slots and bars,
hard pixel shadows, leaf green and harvest gold, Lilita One headings and
Sniglet body text, and the game's name as an outlined gold logo. The
player's text size and readable font still apply on top.

The interface skin gives the game its own look. **Import font** adds a
TrueType or OpenType file; pick it as the heading, body or number font
(numbers: money, the clock, quantities). Colours replace the theme's (text,
accent, warning, panel and the rest), as `#rrggbb` or `#rrggbbaa`. Panel art
is an image drawn in nine parts, its corners kept at their size and its edges
stretched: one for panels, the HUD, buttons (and their hover, pressed and
disabled looks), slots, tooltips, the dialogue box and the portrait frame,
with the edge width in the image's pixels and a scale. Icons replace the
HUD's money, energy, season, weather and time labels and the toolbar's
buttons. Layout puts the HUD at the top or bottom, hides the toolbar or the
clock (or shows a 24-hour one), moves the dialogue box to the top and sets
the portrait size. The title screen can have background art or a scene of
the game behind it, a logo in place of the name, and its menu on the left,
right or at the bottom. **Save skin** applies it; **Reset to built-in look**
removes it. The player's text size and readable font still apply on top.
Problems lists a skin part that would keep the built-in look (missing art, a
file that is not a font, a colour that doesn't read), and checks the game's
text against the skin's fonts.

#### Screens

The game's own screens are built from widgets: the backpack, the shop, the
HUD, the pause menu, the title screen, or a screen no farming game has had
yet. Choose a template and **Add screen**. The templates are the menus of
the genre, written in the same widgets you edit: a backpack as a grid with a
detail pane or as a list, the crafting book, the quest log, the shop
counter, a chest, the dialogue box, a HUD bar or corner card, a seed bar,
the mailbox, the pause menu, the title menu and a journal, plus a blank
screen and a blank overlay.

A screen is a *modal* (a card over the game that holds the keys, like the
inventory) or an *overlay* (drawn over the game while it is played, like
the HUD). **In place of** makes it stand in for a built-in screen: the
inventory, quests, crafting, goals, mail, the shop, a chest, the dialogue
box, the HUD, the pause menu or the title screen. The game then shows yours
wherever it showed the built-in one, with the same keys, and **Remove
screen** gives the built-in one back. A screen that replaces nothing opens
with its **Key** or **Gamepad button**, or from another screen. **Anchor**,
**Offset** and **Size** place it; **Frame** draws a part of the interface
skin, an image of your own in nine parts, or nothing behind it.

The widgets of a screen form a tree. Select one to see its fields, **Add
widget** to put a new one inside the selected container (or after the
selected widget), and **Up**, **Down** and **Remove** to arrange them, or
drag a widget in the tree: onto the top half of another to put it before
that one, onto the bottom half to put it inside. Dragging on the preview
moves the selected widget inside a layer, or else the whole screen. A
field applies when you press Enter or leave it, each change is one undo
step, and the preview shows the screen as the game's own player draws it.

| Widget | What it shows |
|---|---|
| `text`, `heading` | Text; a text may be bold, muted, coloured and sized |
| `column`, `row`, `grid` | Children stacked, side by side, or in cells |
| `box` | A framed panel around a column: a skin part, your own art, or colours |
| `layer` | Children placed freely by anchor and offset |
| `spacer`, `divider` | Room, and a thin line |
| `image`, `icon` | A picture of your art (optionally a button); a skin or built-in icon |
| `button` | A button; **Image as its face** draws your art in place of the themed one |
| `slots` | A grid of item slots |
| `list` | Rows with a title, a detail line and an item's icon |
| `tabs` | A tab strip; choosing a tab sets `local.tab` |
| `item`, `portrait` | An item's icon and name; a character's portrait and name |
| `progress` | A bar from 0 to 1 |
| `repeat` | Its template once for every row of a source |

Every widget also takes a width, a height, **Grow** (its share of the room
left over), **Fit its content**, a **Tooltip** (shown under the pointer or
the focus), **Starts focused** and **Show when**.

Texts fill in names in braces: `{player.name} has {money}`. The names
read the running game: `player.*`, `clock.*`, `inventory.*`, `shop.*`,
`storage.*`, `dialogue.*`, `game.*`, a flag as `flag.<name>`, a count as
`count.<item id>`, one of the game's properties as `property.<id>`, a
control's key as `key.<control>`, a word of the built-in interface in the
player's language as `tr.<key>` (`{tr.common.close}`), and the screen's own
variables as `local.<name>`. **What a screen can name** under the editor
lists them all.

Sources give lists. A `repeat`, `slots` or `list` with a **Source**
shows one row for each item of `inventory`, `worn`, `recipes`, `quests`,
`shopStock`, `shopSell`, `storage`, `dialogueOptions`, `skills`,
`properties`, `mail`, `relationships` or `tools`, and inside it the row's
fields are names too (`{name}`, `{quantity}`, `{price}`, `index`).
**Only rows where** keeps the rows an expression holds for.

Expressions are what **Show when**, **Enabled**, **Value** and the like
take: names, numbers, `'texts'`, `!`, `* / %`, `+ -`, the comparisons,
`&&` and `||`, with brackets (`quantity > 1 && local.tab == 'tools'`). A
minus needs spaces around it, because ids such as `county-fair:ribbon`
contain hyphens.

Actions are what choosing a button, a slot, a row or an image does:

| Action | What it does |
|---|---|
| `close`, `menu` | Closes the screen (leaves the shop, the chest or the conversation it stands in for); opens the pause menu |
| `open:<screen>`, `toggle:<screen>` | Opens one of your screens by id, or `inventory`, `quests`, `crafting`, `goals`, `mail` |
| `action:<id>` | Runs one of your actions (Content → Actions): conditions, outcomes, minigames |
| `set:<name>=<value>` | Sets the screen's own `local.<name>`: a chosen slot, a page |
| `hold:<item id>` | Holds a seed or fertilizer for planting, or puts it away |
| `sound:<id>` | Plays one of your sounds, or a built-in one |
| `shell:<action>` | `newGame`, `continue`, `load`, `save`, `settings`, `credits`, `resume`, `title`, `quit` |
| `script:<screen>:<action>` | Sends an action to a project script's screen |
| `{ "type": "useItem", "itemId": "{id}" }` | An engine command, written as JSON: everything the built-in screens do (`buyItem`, `sellItem`, `craft`, `machineLoad`, `storeItem`, `takeStoredItem`, `giveGift`, `wearItem`, `chooseDialogueOption`, `readMail`, `sleep`…) |

A list of actions runs in order: `[{ "type": "useItem", "itemId": "{id}" }, "close"]`.

**Source** shows the whole screen as JSON, for what the fields have no box
for (a slot's own fields, the tabs of a tab strip); **Apply source** replaces
the screen with what is written there. A project script can draw a screen
instead of widgets: name its `api.screen` in **Drawn by script**
([Pack plugins](PLUGINS.md#screens)).

The title screen and the pause menu are shown outside a running game, so a
screen in their place reads only `game.*`, `tr.*` and its own `local.*`
names and uses `shell:` actions. A template shows the common part of the
screen it stands in for. The built-in shop also repairs and upgrades tools
and sells buildings and animals, the built-in crafting menu also shows a
machine's queue and places machines, and the built-in inventory also lists
skills and perks: screens have no source for those yet, nor for collections,
bundles and achievements (so the goals panel has no template). Keep the
built-in screen where your game needs them. Problems lists
a widget the game cannot draw, a name or source it cannot read, an action it
cannot run, art it does not have and a key that does two things.

#### Controls

**Controls** sets the keys and gamepad buttons your game starts with: key
names separated by commas for each built-in action (empty keeps the built-in
key, `none` leaves the action without one), and the action of each gamepad
button. **Inputs of your own** are keys and buttons that do something of
your game's: `toggle:<screen>` opens one of your screens, `action:<id>` runs
one of your actions, and an engine command is written as JSON. **Hint**
shows an input in the controls hint row, where your screens' keys appear
too. **Save controls** applies them and **Reset to built-in controls**
removes them. A key or button you give to a screen or an input is taken from
the built-in action that had it, and players can still rebind the built-in
actions in the game's Settings.

### Mods

Content packs add content (and sometimes small programs, *plugins*) made by
you or someone else. **Choose a pack file** opens a pack file; the editor shows
what it adds, overrides and needs, which hooks its plugins hear and what they
may do, before **Install reviewed pack**. The **Registry** lists the packs
that ship with the editor, including a starter template. Installed packs can
be turned on and off (**Enabled**), reordered with the arrows, removed, or
copied into the project as ordinary content (**Import into project**).
**Export selection as pack** saves content you made as a pack of your own.

A pack's ids are namespaced (`my-pack:cave`), and a pack's scenes join the
game world the first time a door or a warp leads there. A pack's plugins
only change your game in the ways its manifest declares: by default they can
show messages, play sounds and touch the pack's own flags and items, nothing
else.

[Content packs](PACKS.md) explains the pack format, namespacing and
overrides, and [Pack plugins](PLUGINS.md) explains how to write plugins.

### Settings

The Settings tab holds what applies to the whole game. A bar at the top of
the tab says whether anything here is unsaved, beside **Save settings** and
**Revert**: one saves every section you changed, as one undo step, and the
other puts them all back. Settings you typed but did not save are in the game
all the same when you press Play Mode, which saves them first. The list on the
left jumps to a section:

- **Project**: the name, version and the game's language, picked by name.
- **Gameplay**: energy, skills and the experience each skill level needs,
  player speed, collapse penalties.
- **Words**: what the game calls money, energy and the skills.
- **Time**: day start and end (in minutes after midnight, with the clock time
  beside them), game minutes per real second, and whether the
  clock **pauses** while a dialogue, shop, minigame or menu is open (on by
  default). The day must end at least an hour after it starts and by minute
  4294; the clock can run at most 1440 game minutes per real second.
- **Seasons**, **Weekdays** and **Festivals**: the calendar (add, rename,
  reorder and change the length of seasons; their temperature and music).
- **Weather odds per season**, weather looks and the sky.
- **Mine**: the original mine and its depth bands.
- **People**, **Farm** and **Combat**: relationships and the character
  creator, the farm scene and layouts, and combat.
- **Rules**: whether the game has sleep and farming, and what the end of a
  day and of the player's energy do ([Rules](#rules-games-that-are-not-farms)).
- **Properties**: numbers the game keeps and shows, such as a player's
  oxygen or a greenhouse's pressure ([Properties](#properties)).
- **Player progression**: upgrade limits and skills.
- **Opening**: what New Game starts with, and the playtest kept beside it
  ([Playtest in Play Mode](#3-playtest-in-play-mode)).
- **Export**: what the exported game shows: its title, executable name,
  version, author, company, game id (made once and read-only: it keeps
  players' save folders stable), icon, window size, pixel scale, fullscreen and credits
  ([Export Game](EXPORT.md#export-settings)).

The project's language is also the one the game's own interface uses when the
player hasn't chosen one: English and Spanish are built in. Players can
change it in the game's **Settings → Accessibility → Language**. The engine's
own messages follow it too ("Not enough money!", the built-in minigames'
prompts and buttons, save-load notices); what you write (names, dialogue,
event messages, a minigame's own prompt) shows as you wrote it.

### Rules: games that are not farms

A classic farming day does four things at once when it ends: the date rolls
over and the night's work is done (crops grow, machines finish, animals age,
shops restock, schedules pick their day), the player recovers, a player who
stayed up too long pays the collapse penalty, and the morning starts at the
day's start. Tick **This game has its own rules: sleep, the day's end,
exhaustion, farming** under **Rules** and each of those is its own choice.
A project that leaves the switch off plays exactly as before.

- **Sleep**. *Required* is the classic day: it ends in bed or in a collapse.
  *Optional* keeps sleeping (a night's sleep still restores everything), but a
  day nobody slept through just rolls over at the day's end: no penalty, and
  the player carries on where they stand. *None* is a game without sleep: the
  clock runs round the whole day, the date rolls over at midnight, the Sleep
  button and its key are gone, and what the player had open stays open.
- **Day End** and **Exhaustion** override what the sleep choice implies:
  the day's end can collapse the player or only roll the date, and an empty
  energy bar can collapse the player or leave them worn out. A worn-out
  player keeps walking and talking, but tools and actions that cost energy
  do nothing until some energy returns (food, an outcome, the next rollover).
- **Rollover Energy Fraction** is the share of the player's energy a rollover
  nobody slept through gives back, from 0 to 1. Left empty it is nothing
  where the player may sleep and all of it where nobody sleeps.
- **Farming** off removes tilling, watering, planting and harvesting, their
  key hints, and crop growth: crops painted on a map are scenery.
- **Collapse Wake** is where a collapse puts the player (a scene and tile);
  without one they come to where they fell.

**Workshop: no sleep, no farming** fills the form for a crafting game that
runs round the clock. Stamina is **Energy enabled** in Gameplay, and combat
has its own section, so farming, stamina, sleep and combat are each on or
off by themselves. Machines keep working through a midnight nobody slept:
their jobs finish by the clock, whatever rolls the date.

### Properties

A property is a number the game keeps for you and can show on the HUD: the
player's oxygen, a greenhouse's pressure, a tank's charge. Add them under
**Properties** in Settings (**Add property**, then **Save settings**).
Each has:

- an **id** and a name, and a **Scope**: the player has one value, every
  scene has its own, or every placed machine has its own (**Scenes** and
  **Objects** limit a scene's or a machine's property to some of them);
- a least and a most (**Min**, **Max**) no change can pass, what it starts
  at (**Initial**), and a **Unit** written after the number;
- **Rates**: a change per in-game hour (negative drains, positive
  recovers) while the rate's conditions hold. The rates that hold add up, and
  a night's sleep counts the hours it skips;
- **Thresholds**: outcomes (and a message) that run once each time the value
  crosses a line, such as oxygen reaching 0 or pressure falling below 50;
- **Hud**: a meter or a number beside energy. The HUD shows the player's
  properties and those of the scene the player is in.

A property is a variable with rules, so everything that works with
variables works with it: the **Variable compares** condition reads it, and
the **Set variable** and **Add to variable** outcomes change it (within its
bounds, with its thresholds). Use the property's id as the variable's name.
For a scene's property the id alone means the scene the player is in, and
`pressure@scene-greenhouse-b` names another scene's; for a machine's it means
the machine the player faces. A scene that lacks the property reads 0.
Inside a property's own rates and thresholds, another property's id means
the same scene or machine, so "oxygen drains while `pressure` is below 50"
follows the player from room to room.

Two scenes can start the same property at different values: type them in the
scene panel's **Properties start at** box (`pressure 40, power 10`) and
**Save surroundings**. A crop can need a property in a range to grow
(`requirements.properties`, with a `property` id and `min` or `max`): a crop
in a greenhouse that lost its pressure waits, like one that is too cold.
Values are saved with the game's other variables, so they survive saving and
loading, and scripts read and write them as variables.

### Problems

The Problems tab checks the whole project: missing references, unreachable
content and settings that would break the game. **Errors block export**;
warnings and tips help you improve the game. **Go to** jumps to the entry or
scene that needs a fix. `farmc check` lists the same problems from the
command line ([Export from the command line](EXPORT.md#export-from-the-command-line)).

It also follows the whole game, from what gives each item, flag, quest and
building to what uses it (shops, crops and their seeds, recipes, drops, fish,
animals, rewards, events, conversations; ingredients, quest objectives,
gifts, collections, bundles, building materials):

- an item nothing gives, as a warning when something needs it (a recipe, a
  quest, a bundle, a building), and recipes and quests that can never be
  finished because of it;
- quest prerequisites that go round in a circle, or wait for a quest that
  nothing starts;
- as tips: items nothing uses and that sell for nothing, items every way to
  get needs something the game never gives, quests nothing starts, and
  recipes or seasonal quests whose ingredient only comes in another season.

With pack plugins installed these are tips only: a plugin can give items and
start quests in ways the checks cannot see.

### Updates and old saves

Players keep their saves when you ship an update. Export Game remembers which
items and places the version it exported had; when one of them is gone from
the project, Problems warns that saves from that version still hold it, until
a save migration says what becomes of it. A migration renames an old id to a
new one (an item or a scene), replaces each old item with a number of another,
or removes it and pays the player for it. Deleting an item the last export
shipped records a migration that pays its value; you can change it to a
rename. The player applies the migrations when it loads an older save and
tells the player once what changed.

The project's `saveMigrations` list holds the rules:

```json
"saveMigrations": [
  { "kind": "item", "from": "copper-can", "to": "watering-can" },
  { "kind": "item", "from": "berry", "to": "blueberry", "quantity": 2 },
  { "kind": "item", "from": "moon-dust", "money": 10, "name": "Moon Dust" },
  { "kind": "scene", "from": "scene-old-mill", "to": "scene-mill", "x": 4, "y": 6 }
]
```

A rule only applies while the game has nothing under its old id.

### If something goes wrong

If the editor hits an unexpected error, it shows what happened instead of
closing: **Try Again** reopens the editor on the same project, and **Undo last
change and try again** helps when the error came right after an edit. Your
project is saved up to the error. If the project can't be saved (a full disk,
a folder you can't write to), a red banner above the editor says why and keeps
your changes open; **Retry save** tries again, and File → Export Project JSON…
keeps a copy anywhere. [Troubleshooting](TROUBLESHOOTING.md) has more.

## 3. Playtest in Play Mode

Press **F5** (or the mode button) to play the project with the same player an
exported game uses; it starts straight in the game, without the title screen,
and the game has the keyboard. **Esc** opens the game's own pause menu and
settings; **F6** returns to the editor.

You play the game as it is on screen: fields you typed into the Content,
Settings or Interface tab and did not save are saved first. When one of them
can't be applied (a word where a number goes), the editor stays open on that
tab, which says what to fix.

The game fills the window with the whole scene in view, whatever the scene's
size and the window's shape, fitted between the game's own HUD bars, so no
part of a map is out of sight while you test it. Turn **Whole scene** off in
the toolbar to see the game the way an exported game shows it: at its own
zoom, with the camera following the player
([Export Game](EXPORT.md#export-settings) has the pixel scale). The
editor remembers which you chose. On a very large map the player and what is
around them move at once, and the rest of the scene follows within about half
a second.

![Playtests are safe: F5 starts the game, and F6 returns to the world as it was, unless Keep changes is on.](media/guide/playtest.png)

Playtests are safe: returning to Edit Mode restores the world to the moment
you started, so your farm isn't trampled by testing. The Play Mode toolbar, in
the window's header, has:

- **Restart**: start the playtest over from that moment.
- **Keep changes**: keep what happened in the playtest when you return: the
  world, the player, flags, the date, and what was open or under way (a
  dialogue or shop, a cutscene that was playing, today's purchases, walking
  NPCs, the mine floor), so the next playtest goes on right there.
- **Debug**: add money, restore energy, skip a day or an hour, change the
  season, give seeds or materials, teleport to a scene and set flags.
- **States**: **Play from the opening** starts a new game the way an
  exported game does; below it, play from one of the project's test states,
  or save the running game as one.
- **Whole scene**: on, the whole scene is in view; off, the game's own zoom
  and following camera.

Plugins that fail show their errors as toasts and under **Script errors**
in the debug drawer, with the file and line of a project script.

### Why did that not happen?

The debug drawer's **Why** section answers it. Press **Trace rules**, play
until the thing you expected should have happened, and press **Refresh**.
The newest entries are on top:

- Events and actions: `Event "The vane hums at dawn" did not fire: a
  condition does not hold`, with every condition under it marked ✓ or ✗ and
  what the game found (`✗ flag vane-raised is set: it is not set`). An event
  that ran says `fired`; one that is switched off, already ran or belongs to
  another map says so.
- Variables and flags: what changed, from what to what, and what changed
  it (`vane-raised changed from not set to true (by action raise-vane)`).
- Recipes and machines: why a craft was refused (a missing input, fuel
  or tool, a full output) and what a machine is waiting for.
- Decisions: what a script or pack answered before a rule took effect
  ([Decisions](PLUGINS.md#decisions)), and whose answer was left out.

A line that repeats is counted (`×12`) instead of listed again. The trace
keeps the last 500 entries and is not part of the game: saves, replays and
exported games are the same with it on or off. **Clear** empties it. A
headless run prints the same entries with `--trace`
([Checking a game](PLAYER.md#checking-a-game-with---headless)).

### The opening and a kept playtest

What you author in Edit Mode is the **opening**: the map, the player's
starting kit and place, the date. New Game starts from it, in Play Mode and
in every exported game. A kept playtest is stored beside the opening, never
over it: a late-game playtest you kept to go on testing does not become the
first day of the game you ship. Maps you edit after keeping a playtest show
as edited when it goes on (what was played on those maps is dropped), and
maps you left alone keep what the playtest did to them.

**Settings → Opening** lists what a new game starts with, and, when a
playtest is kept, where it left off and what would change if it became the
opening. **Make the kept playtest the opening** does that on purpose (shaping
the first day by playing it, say); **Discard the kept playtest** forgets it.
Both are one undo step. Export Game and `farmc export` say what New Game
starts with, so progress in the opening is seen before a build is shared.

### Test states

A test state is a named moment of the game to test from: a date and time,
a scene and tile, flags and variables, quest statuses, friendship, the
inventory and money. Save one from a playtest with **States**, then play from
it whenever you need that moment again: it starts a new game of the project
as it is now and puts it there, so the state keeps working while you edit the
content. Test states stay in the project; they are never part of an exported
game. Problems warns about a state that names a scene, item, quest or NPC the
game no longer has. The same states run outside the editor with
`--test-state` ([the game player](PLAYER.md#test-states)), so a build server can
start a replay or a screenshot from them.

## 4. Share your game

**File → Export Game** (Ctrl+Shift+E, or Cmd+Shift+E on macOS) builds real
games: a Windows x64 folder with the game's `.exe`, a Linux x64 folder that
also runs on the Steam Deck, and a **Web (browser demo)** page for itch.io,
each with an optional zip or tar.gz archive. Players unzip and play; no
editor or install is needed.

![What Export Game builds: your project goes through Problems and the compiler into game.cart, which is put beside a player for Windows, Linux and the web.](media/guide/export-targets.png)

The exported game has a title screen, three save slots with autosave each
morning, a pause menu, settings (display, audio, rebindable controls,
language, text size, a readable font and reduced motion) and gamepad support.
On phones and tablets the web demo shows touch controls (a D-pad, Interact,
Sleep, Inventory and Menu).

Before you share:

- Fix everything the Problems tab lists as an error: export stops on errors.
- Check the warnings about text the game's font can't draw. The bundled font
  covers Latin, Greek and Cyrillic; other characters show as boxes, and
  right-to-left text is not supported.
- Bump the version in Settings when you ship an update: saves from the older
  version keep loading.

[Export Game](EXPORT.md) covers the settings, what goes in each folder,
putting a game on Steam or itch.io, and exporting from the command line.
[The game player](PLAYER.md) describes what your players get.

## Player controls (default)

WASD or the arrow keys move (hold to walk, diagonals too) · E, Space or Enter
interact · Q watering can · T hoe · R axe · F pickaxe · C scythe · X crafting ·
Z sleep · I inventory · J quests · G goals · M mail · Esc closes a panel or opens the pause menu ·
1–9 pick a dialogue option. Gamepads work everywhere, menus included. Players
can rebind keys in the game's **Settings → Controls**; **Help → Keyboard
Shortcuts** lists the editor's shortcuts too.

## More

- [Authoring at scale](AUTHORING-AT-SCALE.md): dialogue scripts, content
  tables and CSV, bulk edits, templates and translating your game.
- [Export Game](EXPORT.md): settings, what an exported game contains and how
  to ship it on Steam or itch.io.
- [The game player](PLAYER.md): the player's screens, settings, saves and
  command-line options.
- [Project files](PROJECT-FILES.md): the two file layouts of a project, its
  JSON Schema and a worked example, for editing projects by hand or with
  other tools.
- [Content packs](PACKS.md) and [Pack plugins](PLUGINS.md): extend a game
  with packs and small JavaScript programs.
- [Troubleshooting](TROUBLESHOOTING.md): when something doesn't work.
