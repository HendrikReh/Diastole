# Changelog

What changed in Diastole, newest first. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and
version numbers follow [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- Contributors get [generated tests](docs/testing.md#generated-sequences) for trades, shield heat, scoring rights and damaged or old saves. A failure is shrunk to its shortest case and kept for later runs. The game itself has no new library.
- Contributors can [compare pictures of two builds](docs/testing.md#comparing-pictures). The tool takes every region, guardian, boss, ship and screen at the same moments, in high and fast graphics and in the shape of an iPhone, and makes a page of what differs, of texts that are cut off and of shots that are hard to see. Test runs have `--steady` and `--graphics` for that.
- Privacy Policy in About opens the whole policy in your browser. The game itself still never goes online.

### Changed

- The options for test runs are checked before the game starts or opens a save. A wrong one ends the start with a line that names the option and what it takes, such as `--kit 2.7: expected a whole number from 0 to 4`. That goes for fractions of levels, negative times, `nan`, a region the world does not have, a missing value and an unknown press, which all used to be bent into something else or ignored. `--help` counts as a success.
- The iPhone version is made for iPhones only. An iPad runs it as an iPhone app.

### Fixed

- Bursts that overlap, such as a bomb and what it hits, no longer change places for single frames.
- Announcements in flight, such as BEHIND YOU and OUT OF STEP, no longer print across each other. A new one takes the first free line, on an iPhone with its larger letters, too.

## [0.4.2] - 2026-12-31

### Fixed

- When graphics went from High to Fast during play, by themselves or with F2, the graphics chip kept repeating work for effects that were gone and wrote into memory it should not touch. In rare cases that ended the game with an error. It no longer does.
- Test runs with `--shots` finish writing their pictures before the game ends. The last ones used to be lost. A picture that never arrives holds the end back for five seconds at most.

## [0.4.1] - 2026-12-31

### Fixed

- Uncapped Mac flights now draw the world before borrowing the window image. This keeps Auto from dropping to Fast during the High Ridge benchmark on the M4 Pro. The timing tool rejects runs if another window hides the game.

## [0.4.0] - 2026-12-31

### Added

- The [public project page](https://hendrikreh.github.io/Diastole/) links to the Mac download and shows both worlds. Help and Privacy explain how to review a bug report before copying it.
- Tap a graft twice to buy it by touch. Small screens reserve space for prices below each picture. Give Back shows how much nectar you will get for returning a level. The shield now says SHIELD HOT at three quarters of its heat limit.
- About lets you review a bug report before copying it. Controller names, graphics chip names and unrelated settings stay out of the report.
- Contributors can [check a build locally](docs/testing.md#verification-tiers), compare its inputs with a package manifest and verify the [flight reference](docs/reference.md) against the game.
- Older profiles are imported automatically. Settings stay editable, each world keeps its own score table, and finished regions are saved separately. The game keeps the original files and leaves newer save versions untouched. See [save recovery](docs/compatibility.md#profiles).
- Contributors can check all thirteen regions against the [content catalogue](src/catalogue.rs), including generated models, textures, recordings and old save codes. A [worked example](docs/testing.md#content-catalogue) adds a bionic enemy variant in a disposable copy.
- Flight recordings now identify the starting region by land key. Play older recordings with the build that made them. Player save formats are unchanged.
- Contributors can compare the current clock with a bounded 60 Hz prototype in tests, check campaigns with several pilots and collect timing reports locally. The flight clock is unchanged.
- Developers can choose a flight seed, record a headless campaign and replay it with the same build. A mismatch reports the first affected checkpoint.
- `--headless` flies one campaign without a window, graphics or sound. It prints the results without reading or writing player files.
- A [modernization plan](docs/modernization.md) for contributors records the flight rules, performance evidence and compatibility decisions behind future changes.

- **Frames per second.** Switch on Show FPS in the settings, under Display, and the number stands at the bottom right while you fly.
- **Equip in the pause menu.** It opens the Grafter’s Hollow in the middle of a flight. Everything out there waits until you are back,
  and what you bought is on the ship when you fly on.
- **A first prototype for the iPhone.** One finger flies and fires, and the buttons for shield, bomb, breath and pause are on the right.
  It runs in the simulator (`./tools/ios.sh sim`) and on a phone (`./tools/ios.sh device`). The menus are still small, and an iPhone 14
  draws 53 to 60 frames per second, depending on the region. When it gets hot, the game paints the world a little coarser and stays that
  fast, where it used to drop to 40. In pause, shop and settings it draws half the frames, to spare the battery.
- **The iPhone version speaks of the iPhone.** Settings for windows, keys and controllers are gone there, the sensitivity is that of your
  finger, hints say where to tap, and About names iOS and really copies the bug report.
- **The iPhone version can be packed for the App Store.** `./tools/ios.sh store` does it. The game now starts the way iOS 27 asks for, tells Apple
  that it collects nothing, and has an icon that fills its square instead of a small one in a dark frame.
- **What the game does with your data** now stands in the About dialog: it collects nothing, never goes online, and keeps scores and settings
  on your device. The privacy page of the website covers the iPhone, too.
- **A tool that measures the graphics chip**, for whoever works on the game. `tools/measure.py` flies variants of the game in turns and
  says how long the chip works on a frame in each of them. It reads the logs of an iPhone, too.
- **A speed test on the iPhone**, also for whoever works on the game. `tools/phone.py` flies all thirteen regions on a connected phone and
  makes a page that shows where the chip is too slow, what changed since an earlier run, and how both looked. The phone cools down before
  every region, so that heat does not decide the comparison.

### Changed

- The game releases CPU copies of textures and most model data after preparing them for drawing. The music page reuses its track list.
- Timed runs report the slowest frame, with bounded storage for percentiles. Ordinary flights keep no frame history. The Mac measurement tool also limits how long it waits for a timed-out game to exit.

- **Shots are alive, and they take after whoever fires them.** In the living world they are small creatures with eyes, jaws and stingers:
  gourds spit angry little gourds, the spine of Old Bones comes at you in pieces that crawl. In the bionic world they are dead flesh with
  needles, saws and cables grown through it, and a lens that has found you. They throb and twitch on their way, and glow in the colour of
  their region. Every guardian of either world now has a shot of its own.
- **Bosses hide their weak points.** No big light in the middle says where to shoot any more. A thin crack is all that shows. Watch
  your shots: armour throws them off, and what can be hurt flashes white.
- **The regions are easier to draw.** Walls, plants, skeletons and grounds of all thirteen consist of less than half as many triangles and
  look the same. The graphics chip has less to do, above all in a phone, and the game is 44 MB smaller.
- **New voices in the living world.** Two girls announce it now, nearly as one. The machine of the bionic world sounds as before.

### Fixed

- A failed model or texture load shows recovery instructions. Unattended runs report the file and request an error exit.
- Returning to Auto on iPhone starts in fast graphics, just as at launch.
- A guardian’s buds now have the same protection as its core while it arrives. Bombs and splash damage can no longer break them early.
- Splash and drone hits make their targets flash. The laser now gives the same burst as a shot when it strikes a closed valve.
- Pausing just as a boss lands a hit no longer lets the hit expire before the next flight update.
- Defeating the final boss wins the flight even when the last ship falls at the same time. An earlier boss still
  counts towards progress on an eligible flight, but the flight ends if no ships remain.
- Pause and Equip preserve the slowdown after a boss falls. Equip keeps shield heat and spent breath. The bench now
  positions grafts as they appear on the chosen ship, and only paid levels return nectar.
- High scores show MIXED SPEED when you changed speed during a flight. Earlier points keep their original value.
- Mac and iOS packages now use the selected build and drop obsolete assets. `./tools/release.sh --check` catches stale Mac
  versions and existing downloads before signing or upload.
- Benchmarks exclude flights that switch graphics quality or lack enough frames. Phone reports distinguish devices of the
  same model, compare known builds on a cool phone and label the 58 FPS threshold.
- A flight started in Regions now checks and saves its score in the world you chose there. Existing tables stay as they were.
- Pausing after losing a ship keeps the wait for the next one. Resuming can no longer bring two ships into play.
- Pausing as a guardian or boss falls no longer leaves the region stuck.
- Test flights and flights that use God Mode, even briefly while paused, no longer earn scores, ships or regions.
- Settings, scores and finished regions are saved by replacing a complete file. The previous good copy stays beside it.
- **The way back from Regions.** With a controller connected, the Back button did not say which button leads back. It is Circle.
- **Fast graphics kept some of the high ones.** On a Mac two hidden drawing steps stayed on. Without them the graphics chip needs 4 to 8
  percent less time for a frame, and in fast graphics blood, bog and sea now move in waves of their own instead of showing the shape of
  the ground below.
- **Blood looks liquid.** In high graphics the liquids of The Red Mains and The Cradles showed the joints and edges of the ground below them.
  They have waves of their own now.
- **Quit always quits.** Now and then the game froze after Quit in the menu, and only Force Quit got rid of it.
- **`--demo` leaves your settings alone.** Whoever changed something in such a run, by F2 or in a menu, lost their own keys, volumes and
  the rest, because the defaults were saved over them.

## [0.3.0] - 2026-12-28

### Added

- **A second world.** Left and right on the title screen, or a click, choose between the living world and the bionic one: a
  machine that has grown through everything alive and makes it beat as one. It has six regions, six guardians, six bosses with
  attacks of their own, its own enemies, shots, walls and music, and a high score table to itself. One of your wings is metal there.
- **Start where you like.** Regions on the title screen shows every region of a world in a drop of resin or behind glass, all on one
  branch. The land, the music and the living boss of the chosen one are right behind it. Finish a region once and you can start
  there from then on, with about the upgrades you would have by then. In god mode every region is open. Flights that have been in
  the high scores since before count, too.
- **Enemies that act as one.** In the bionic world a wave hangs on glowing threads and fires together. Shoot the one in the ring,
  and the others lose half their strength, tumble and stop firing.
- **Machines burst like machines.** Shutters fly open, wheels lose their teeth, cells go out one by one, clocks stop and sparks jump.
  Springs, rivets, glass and scraps of skin fly off, everything in the light of its region, and it sounds like tearing plate.
- **A voice for the machine.** In the bionic world the announcer is a woman with many others speaking in her.
- **A seventh region: the Midnight Trench.** It lies between the High Ridge and the Lava Field, so deep that no daylight gets there.
  Your ship lights its surroundings, your shots carry light ahead, and the walls glow only along their edges. Some of the nectar
  down there has teeth. Lantern Jaw, its guardian, puts its light out and is somewhere else when it comes back. At the end
  swims the Long Chain: twelve links that are all alive, and a light that runs along them and makes each one fire.
- **Risk pays.** Every shot that just misses you raises what points are worth, up to five times, and twice as fast while the
  shield is off. A hit ends it, and without near misses it fades. A violet corona around the ship shows how bold you are.
- **Gifts of the land.** After each boss the healed land offers three mutations out of nine. Each makes your ship better in one way
  and worse in another, for the rest of the flight. Take one, or none. You see what you have at the top right, and small
  signs in the pause menu show what it does. The gifts lie in three great flowers that grow up over the healed land and open for
  whichever you look at. Your ship comes to fetch the one you choose.
- **Three more ships.** The Dandelion is fast and hard to hit, but floats on and breaks easily. The Burr tears with its hooks at
  whatever comes close, and its shield overheats sooner. The Coconut shrugs off hits, and is slow and hard to miss. Each grows when
  a boss falls: that of region I, III or V, in either world. Choose one under Ship on the title screen. In the bionic world half of
  it is metal. In god mode you can fly all of them. The high scores show which ship a flight was made with, and ships that your
  high scores have already earned are there from the start.
- **Twenty-one new pieces of music.** Every region of both worlds has a fight track of its own, for its guardian and its boss. The
  fights used to share one short loop.
- **Everything bursts in its own way.** Moths leave the ghost of their wings, puffballs clouds of spores, bones crack, ice shoots
  out in needles and lava burns away from the middle. Each has at least three looks that take turns, and petals, seeds, splinters
  or embers fly off it. You can see what a shot struck and which weapon it came from. The larger the enemy, the larger the burst:
  a boss ends in one that fills half the picture, and its shots turn into blossoms.
- **A demo.** Choose it on the title screen, and the computer plays the complete game: every region, the shop and every boss.
- **All the music, whenever you like.** Settings has a page that plays every piece in the game: the regions, the fights, the
  title, the Grafter’s Hollow and the two short ones.

### Changed

- **The end of a flight is something to look at.** Your ship lies in the moss, and out of it grows a plant, one knot for every
  region you reached and a fruit for every boss you beat. In the bionic world the machine hoists your ship up its counting frame
  instead. Win, and the plant flowers. Your points count up beside it, with your near misses, your gifts and your place in the high scores.
- **The settings have grown.** A beating heart stands in the middle, and each of its four chambers feeds one group of settings.
  Volumes are drops of resin on a string, and the mouse can take hold of them and pull. The keyboard page shows a whole keyboard
  with your keys lit. The controller page has a controller that has grown and moves along with yours. And all the music comes
  out of a flower with a record of wood, with a picture for every piece and a meadow that dances to it.
- **High scores** from 0.1 and 0.2 stay in the table, marked as flown under old rules. The invented names in the table
  have moved up with the new rules, so they are as hard to beat as before.

## [0.2.0] - 2026-12-27

### Added

- **Spitters.** Cannons grow on the walls, a kind of their own in each region. They swell, spit a burst at your ship, and can
  be shot down.
- **A great attack for every boss**, each announced by a sign you can read. Bosses rise into the picture with a roar, have
  arms that can be shot off and lights along their bodies, and get angry towards the end.
- **Six different skeletons** lie in the Bone Desert, from a long-necked giant to a flyer, with frills, ribs, nests and shells
  around them.
- **Shots of their own.** Every kind of enemy throws something else: scales, drops, spores, pips, petals, thorns, fangs,
  icicles, bones. The pink dots are gone.
- **A key for the shield**: E, the side button of the mouse, or L2.
- **Four controller layouts**: Classic, Triggers, One Thumb and Left-Handed. Pick one under Settings, Controller, or put
  together your own, which is kept while you try the others. Both sticks fly the ship.
- **Three more keepers for the Grafter’s Hollow.** The Widow, the Bone Setter and the Leech take turns with the Grafter.

### Changed

- **The shield** is there from the start, and you switch it on and off. Hits heat it up, and it cools only while it is off.
  Too hot, it bursts and stays away until it is cold. It is a glowing skin of living cells now, from blue when it is cold
  over green and amber to red. Upgrades let it take more hits and cool faster. A capsule can cool it at once.
- **The Grafter** has grown teeth, antlers and embers for eyes. The manners are the same.
- **Old Bones** protects its marrow: arms with glowing wrists first, then the crown of its skull breaks open.
- Settings has a line for the shield, for keys and for buttons. Choices you made before are kept.
- Test runs with `--shots` take their pictures behind other windows and on a locked screen, too.

### Fixed

- The seeds of bloom turrets never left the block that the turret stood on, and shots could not reach the turret. Both do now.
- After some starts, wet surfaces sparkled until the game was started again.

## [0.1.0] - 2026-12-26

The first public version.

### Added

- **Six regions.** The Canopy, the Drowned Wood, the Reef, the Bone Desert, the High Ridge and the Lava Field, each with its
  own land, walls, light, weather and music.
- **Twelve large opponents.** A guardian halfway through every region and a boss at its end, from the Sunmaw to the
  Overgrown Heart.
- **Holding your breath.** The world slows down and a teal rim closes in while your ship and its shots keep their speed.
  Valves open and close with the heartbeat, so it also gets you through a closing gap.
- **The Grafter’s Hollow.** Nectar buys twelve upgrades: gun, spread, rear gun, rockets, laser, drones, bombs, a shield that
  grows back, engine, slow time, repairs and lives. Each has a picture, your ship on the bench shows what you are about to
  buy, and most can be given back.
- **Capsules.** Whole formations and guardians leave one with a random gift. The game says what was in it.
- **Three ways to fly.** Keyboard, mouse, and a PS5 controller. Keys and buttons can be changed, and a key that is already
  in use trades places. Holding fire is rapid fire.
- **An announcer.** She names regions, guardians, bosses and every upgrade, and the music steps back while she speaks.
- **A wide play field.** It fills a 16:9 picture from edge to edge, in a window or on the full screen, and there is usually
  more than one way through.
- **Game speed.** From 75 to 200 percent, under Difficulty. Points are multiplied by it.
- **High scores.** Ten flights along the rings of the oldest tree. Enter your name with the keyboard or the controller.
- **God mode.** Under Difficulty. Nothing harms the ship and every upgrade is free, but the flight earns no high score.
- **Walls that crush.** A ship caught between a wall and the edge of the picture is destroyed.
- **Settings** for all of that, for graphics and for three volumes, on the title screen and in the pause menu.
- **An About dialog** with the version, your system and graphics chip, and the licences. Copy for a Bug Report puts what a
  report needs on the clipboard, and nothing personal.
- **A Mac app.** Signed and notarized by Apple, for Macs with Apple silicon. `tools/package.sh` builds it from the source.
- **An autopilot** that plays through the whole game for tests, takes pictures and films.

[Unreleased]: https://github.com/HendrikReh/Diastole/compare/v0.4.2...HEAD
[0.4.2]: https://github.com/HendrikReh/Diastole/compare/v0.4.1...v0.4.2
[0.4.1]: https://github.com/HendrikReh/Diastole/compare/v0.4.0...v0.4.1
[0.4.0]: https://github.com/HendrikReh/Diastole/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/HendrikReh/Diastole/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/HendrikReh/Diastole/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/HendrikReh/Diastole/releases/tag/v0.1.0
