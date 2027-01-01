# Diastole

**[Project page](https://hendrikreh.github.io/Diastole/)** · **[Controls and help](https://hendrikreh.github.io/Diastole/help.html)** · **[Changelog](CHANGELOG.md)** · [Flight reference](docs/reference.md) · [Local verification](docs/testing.md#verification-tiers) · [Support and recovery](docs/compatibility.md)

A vertical shooter over two worlds, one alive and one taken over by a machine, for Apple silicon Macs. Written in Rust with [Bevy](https://bevy.org) 0.20, with
every model grown by a script in Blender.

You are a samara, a winged seed. Something is choking the heart of the world, and you fly there over seven regions:
jungle, swamp, reef, desert, mountains, a deep sea trench and lava. The field fills the whole wide picture, so there is
usually more than one way through. Collect nectar and have the Grafter turn it into rockets, a laser, drones, bombs and a
shield. When it gets too tight, hold your breath: the world slows down, and you do not.

Or fly over the bionic world. There a machine has grown through everything alive and makes it beat as one. Left and right on
the title screen choose between the two. Three more ships grow on the way.

![A samara fires a laser past the ribs of a dinosaur skeleton in the desert](pages/assets/desert.webp)

| The Canopy | The Drowned Wood |
| --- | --- |
| ![Fern crowns and roots far below the ship](pages/assets/jungle.webp) | ![Dark water between round pads and a wall of fungi](pages/assets/swamp.webp) |
| **The Reef** | **The Bone Desert** |
| ![Branching coral under clear blue water](pages/assets/reef.webp) | ![A skeleton half buried in rippled sand](pages/assets/desert.webp) |
| **The High Ridge** | **The Lava Field** |
| ![Snowy walls and clouds over a mountain range](pages/assets/mountains.webp) | ![Black crust with glowing cracks](pages/assets/lava.webp) |

Every texture, sound and piece of music is synthesized. The game plays offline, has no account and sends nothing.

## Install

[Download Diastole for Mac](https://github.com/HendrikReh/Diastole/releases/latest), open the ZIP and move the app to Applications.
The [0.4.2 release](https://github.com/HendrikReh/Diastole/releases/tag/v0.4.2) requires Apple silicon and macOS 13 or later.
This README describes the current source, including [unreleased changes](CHANGELOG.md#unreleased).

To build it yourself, you need Apple’s command line tools (`xcode-select --install`) and Rust 1.97.1 or newer from
[rustup.rs](https://rustup.rs). Blender is only needed to change the models or sounds.

```bash
git clone https://github.com/HendrikReh/Diastole.git
cd Diastole
./tools/package.sh
open dist/Diastole.app
```

The first build compiles the Bevy engine and takes several minutes. An app you build yourself is signed only for the Mac that
built it. The Mac and iOS scripts use the executable Cargo reports, including with a custom `CARGO_TARGET_DIR`.
They assemble a fresh app and keep the previous one until signing succeeds. For a simulator build without installation
or launch, use `BUILD=only ./tools/ios.sh sim`.

`./tools/release.sh --check` checks a Mac release candidate locally with Python 3.11 or newer. It checks the working tree,
version, local tags, changelog and destination zip. It stops before building or signing. Running the script without
`--check` sends the signed app to Apple. See [local verification](docs/testing.md#packaging-and-measurements).

Developed and tested on macOS 27.3 with an M4 Pro.

## Play

| | Keyboard | Mouse | PS5 controller |
| --- | --- | --- | --- |
| Fly | Arrow keys or W, A, S, D | Move it | Either stick or D-pad |
| Fire, hold for rapid fire | Space | Left button | ✕ |
| Bomb | B | Middle button | R1 |
| Hold your breath | Left Shift | Right button | L1 |
| Shield on and off | E | Side button | L2 |
| Pause | Esc | | Options |
| Choose, back | Enter, Esc | Click | ✕, ○ |
| Give an upgrade back | Backspace | | □ |
| Sound off | M | | |

Connect the controller with a USB cable, before or during the game. Bluetooth and controllers from other makers should work
as well, but nobody has tried yet.

The table shows the Classic layout. Settings, Controller has three more, and your own if you change a button:

| | Fire | Bomb | Hold your breath | Shield |
| --- | --- | --- | --- | --- |
| Classic | ✕ | R1 | L1 | L2 |
| Triggers | R2 | R1 | L2 | L1 |
| One Thumb | ✕ | △ | □ | ○ |
| Left-Handed | L2 | L1 | R2 | R1 |

**Upgrades.** The Grafter’s Hollow opens halfway through each region and after every boss except the last.
The last boss leads straight to victory. There is no further gift or shop visit.
On a touch screen tap a card to inspect it, then tap it again to buy. Tap Give Back beside the description to return one level.
The button shows the refund and appears only for grafts you can return. SHIELD HOT warns you when the shield reaches three quarters of its heat limit.
Four keepers take turns behind the bench. They look worse than they are. The Hollow sells a stronger gun, a
spread, a rear gun, rockets, a laser, drones, bombs, a stronger shield, a faster engine, more breath, repairs and
lives, each with a picture, and shows on your ship what you are about to buy. Give a graft back and you get half
of what you paid for its last level. Free levels return no nectar. Choose Equip while paused to shop during a fight.
Your shield stays as hot as it was. Deeper Breath adds the extra capacity and preserves the breath already spent.
Shooting down a whole formation leaves a capsule with a surprise, sometimes a gun level.

**The bionic world** has six regions of its own: the Plated Skin, the Red Mains, the Cradles, the Bone Works, the Quiet Mind and
the Engine Heart. The ships, the Hollow and the gifts are the same. What flies there does not act alone: a wave of three or more
hangs on glowing threads and fires at the same moment. Shoot the one in the ring, and the others lose half their strength,
tumble and stop firing. A machine speaks there instead of the announcer, and it has high scores of its own.

**Four ships.** The Winged Seed is good at everything and best at nothing. The others grow when the boss of region I, III or V
falls, in either world, and then stay. Choose under Ship on the title screen.

| Ship | Good | Bad | Grows after |
| --- | --- | --- | --- |
| Dandelion | Fast, and very hard to hit | Floats on, and hits hurt it badly | the first boss |
| Burr | Its hooks tear at whatever is close | The shield overheats sooner | the third boss |
| Coconut | A thick husk and a strong shield | Slow, and easy to hit | the fifth boss |

**The shield** is there from the start and keeps off whatever hits it. Every hit heats it up, and its colour shows how hot
it is: blue, green, amber, red. It cools only while it is switched off. Let it get too hot and it bursts, and stays away
until it is cold. Every upgrade lets it take more hits and cool faster.

**Risk pays.** Every shot that just misses you makes all points worth more, up to five times, and twice as fast while the
shield is off. Any hit ends it, also one that the shield takes, and after a few seconds without a near miss it begins to
fade. The number next to your score and the violet corona around the ship show how bold you are.

**Gifts of the land.** Between regions the healed land offers three mutations, and you take one or none. Each has its price and
stays until the flight ends: thick bark makes hits hurt less but slows you down, bare nerves make near misses count double but
your shield heats up faster. There are nine, and none comes twice.

**Walls** push the ship along. If it has nowhere left to go, between a wall and the edge of the picture, it is crushed.

**Regions** on the title screen shows every region of a world in a drop on one branch, with its land and its boss behind it. Finish
a region once and you can start there from then on; in god mode all of them are open. Your ship brings about the upgrades it would
have by then. A flight that begins later than the first region does not enter the high scores, and when it ends you are back at the
branch. Left and right choose, the number keys jump, up and down lead to the other world, Enter flies, and Escape or Circle leads
back to the title screen.

**High scores.** The ten best flights in each world are kept with a name, the region they reached, the game speed and the ship.
Each point counts at the speed at which you earned it. A flight at more than one speed shows MIXED SPEED.
Flights from before near misses counted are marked as flown under old rules.

The final boss falling wins the game even if you lose your last ship at the same time. At an earlier boss, that ends
the flight with credit for the region if you were flying without assistance.

**Settings** are on the title screen and in the pause menu:

- a wide window or the full screen
- graphics, which drop from high to fast by themselves if your Mac cannot keep up
- the frame rate, shown at the bottom right while you fly, if you switch it on
- volumes for music, effects and the voice that announces regions, bosses and upgrades
- a page to listen to every piece of music in the game
- the game speed, from 75 to 200 percent. Every point counts as many times as the game is fast
- god mode: nothing harms the ship, every upgrade is free, every region is open and you can fly all ships, but the flight does not
  count for the high scores and no ship grows
- the sensitivity of the mouse, the layout of the controller, and which key or button does what

**Demo** on the title screen lets the computer play the complete game while you watch. Nothing hurts its ship, and it does not
enter the high scores. Esc pauses it, and from there you can end it.

**About** on the title screen has the version, what the game does with your data, and Review Bug Report.
Read the preview, then choose Copy Report if you want to share it. It includes game, system and engine versions, window size,
graphics mode and the number of controllers. You choose where to paste it. Privacy Policy opens the
[whole policy](https://hendrikreh.github.io/Diastole/privacy.html) in your browser. The game itself never goes online.

Your high scores, settings and finished regions live in `~/Library/Application Support/Diastole`.
The first launch after an upgrade converts older saves automatically. Keep the whole folder together when backing up.
You can still edit `settings.txt` while the game is closed. Leave the version line in place.
[Save formats and recovery](docs/compatibility.md#profiles) explains the originals and backups.

## Change things

The [engineering plan](docs/modernization.md) explains the proposed architecture, compatibility rules and how to verify each change. The table below describes the current game.

| Path | What |
| --- | --- |
| [`src/catalogue.rs`](src/catalogue.rs) | Both routes, permanent region and boss IDs, score codes, recording slots and generated names |
| [`src/art/generated.rs`](src/art/generated.rs) | Checks on exported materials, movement, hooks and endings |
| `src/design.rs` | Enemies, flight paths, upgrades, prices and the level format, with tests |
| `src/seed.rs`, `src/nursery.rs` | The four ships and how each one flies, with tests; the screen where you choose one |
| `src/world.rs`, `src/unison.rs` | World-specific rules and the waves that hang on one keeper |
| `assets/levels/` | The seven regions as text files, and the six of the bionic world in `bionic`. [How they work](assets/levels/README.md) |
| `src/simulation.rs`, `src/headless.rs` | Shared flight schedule, pending commands and the display-free campaign runner |
| `src/headless/campaigns.rs`, `src/headless/timing.rs` | Test-only campaign checks and 60 Hz trials |
| `src/options.rs` | The options for test runs and their limits, with tests |
| `src/measure.rs` | Optional startup, update and steering markers for local measurement |
| `src/play/presentation.rs` | Attaches models, lights, shield, grafts and hit effects to the flight |
| `src/play.rs`, `src/arms.rs` | Scrolling, waves, shots, contacts, pickups, laser, bombs and drones |
| `src/play/combat.rs` | Armour, damage, hit flashes, credit for kills, points and drops |
| `src/input.rs` | Held controls, presses and accumulated pointer movement for one flight update |
| `src/play/sequences.rs` | Test-only flights of made-up commands. [What they check](docs/testing.md#generated-sequences) |
| `src/play/random.rs` | Independent random choices for encounters, rewards, gifts, bosses and the pilot |
| `src/chance.rs`, `src/steady.rs` | Chance for looks and sounds, and test runs that repeat to the pixel |
| `src/replay.rs` | Versioned developer recordings and gameplay checksums |
| `src/play/lifecycle.rs` | Ship loss and replacement, boss credit and the next destination |
| `src/play/eligibility.rs` | Score and progress eligibility, flight identity and scoring at each speed |
| `src/play/economy.rs` | Stock, prices, purchases and refunds for individual graft levels |
| `src/nerve.rs`, `src/nerve.wesl` | Near misses, and the corona that shows what they are worth |
| `src/shield.rs`, `src/shield.wesl` | The shield’s switch and heat; the shader of its glowing skin |
| `src/boss.rs` | Entrances, shared volleys, great attacks, arm motion and defeat |
| `src/boss/` | [Cast and model sets](src/boss/cast.rs), matron, wheel, lidded, chain and striker behaviour, with arena and preview checks |
| `src/scene.rs` | Camera, light, water, fog and the land of each region |
| `src/art.rs` | Models and materials |
| `src/burst.rs` | What everything is made of, and how it looks when it is struck or bursts, with tests |
| `src/fx.rs`, `src/fx.wesl` | Hits and explosions: drawings of light, flying pieces and lamps; the shader that draws them |
| `src/platform.rs` | Native system version, thermal state, phone clipboard, links to the browser and Mac window lifetime |
| `src/ui.rs`, `src/about.rs` | Title and menus; what the About dialog and the bug report say |
| `src/regions.rs`, `src/progress.rs` | The branch with all regions; which of them the player has finished |
| `src/ending.rs` | The screen after a flight |
| `src/setup.rs` | The settings screen with its four pages |
| `src/gift.rs` | The three gifts after a boss |
| `src/touch.rs` | Fingers on an iPhone, and the buttons drawn for them |
| `src/sea.rs`, `src/sea.wesl` | The sea above The Reef on an iPhone, cheaper to draw than that on a Mac |
| `src/serum.rs` | The liquid of the bionic world, which keeps its own waves in high graphics |
| `src/stage.rs` | Puts the window on the scene that iOS gives it. Only part of the iPhone version |
| `src/heat.rs` | Chooses graphics quality, adjusts world resolution for heat and slows quiet menus on a phone |
| `src/handover.rs` | Borrows the window image late for touch and uncapped Mac flights |
| `src/shop.rs`, `src/scores.rs` | The Grafter’s Hollow; the high scores and entering a name |
| `src/storage.rs`, `src/storage/migration.rs` | Local saves, backup, recovery and restart tests |
| `src/scores/profile.rs`, `src/scores/fixtures.rs` | Score formats, validation and historical profiles |
| `src/settings.rs`, `src/bindings.rs`, `src/controls.rs` | What the player can set; keys and buttons; input and the autopilot |
| `src/audio.rs`, `src/voice.rs` | Music and effects; the announcer |
| `tools/make_models.py`, `tools/make_textures.py` | Grow the models and the surfaces |
| `tools/make_bionic.py` | Builds the models of the bionic world |
| `tools/make_pictures.py` | Renders the pictures in the shop, of the gifts, the high scores, the settings, the two worlds and their regions from those models |
| `tools/make_signs.py` | Draws the small signs that say what a gift changes or what a setting is about |
| `tools/make_audio.py`, `tools/make_voice.py` | Music and effects; the announcer’s lines |
| `tools/package.sh`, `tools/release.sh` | Build the app for this Mac or prepare a signed, notarized download |
| `tools/build.py`, `tools/bundle.sh`, `tools/preflight.py` | Locate the built game, stage fresh apps and check a Mac release candidate |
| `tools/ios.sh` | Build the prototype for an iPhone or its simulator, and start it there. Or pack it for the App Store |
| `tools/ios/` | What Apple wants to know about privacy. The About dialog says the same |
| `tools/measure.py`, `tools/hud.py` | Measures how long the graphics chip works on a frame, and compares variants or builds |
| `tools/scenes.py`, `tools/scenes.html` | Takes the same pictures of every region, boss and screen from two builds, and the page that shows what changed |
| `tools/phone.py` | Flies every region on a connected iPhone and makes a page of the results, with pictures. `tools/phone.html` is that page |
| `tools/pages.sh` | Takes the pictures and the film for the project page (needs ffmpeg and ImageMagick) |
| `AGENTS.md` | Rules and facts for coding agents. `CLAUDE.md` only imports it |
| `pages/` | Project page and help. Not online, open `pages/index.html` in a browser |

`cargo run --release` starts the game from the source. The scripts for models, textures and audio run inside Blender 5.3:

```bash
/Applications/Blender.app/Contents/MacOS/Blender -b --factory-startup -P tools/make_models.py
```

The announcer was recorded with the open speech model [Kokoro-82M](https://huggingface.co/hexgrad/Kokoro-82M).
`tools/make_voice.py` says what it needs.

## Test

```bash
cargo test
```

To check a whole campaign without opening a window, run either command below. The autopilot uses the usual flight systems.
It reads the levels compiled into the game, skips pictures and sound and leaves the player’s files alone.

```bash
cargo run --release -- --headless --god --warp 3
cargo run --release -- --headless --god --warp 3 --world bionic
```

Look for `Victory` at the end. Leave out `--god` to allow a loss. The [verification guide](docs/testing.md#campaigns-without-a-display) explains the output and time limit.

Add `--seed 44` to repeat the random choices for a given sequence of updates. To check a whole flight, use
`--record living.flight --god --warp 3 --seed 44`, then `--replay living.flight` with the same executable.
Both commands run without a display. See [Recording a flight](docs/testing.md#recording-a-flight) for both worlds and pause tests.

See [Timing trials](docs/testing.md#timing-trials) to run the two-seed campaign checks or compare the current scheduler with the test-only 60 Hz prototype. The game still uses variable updates.

The game can also play itself on screen. This flies over the desert for half a minute and saves a picture every three seconds:

```bash
cargo run --release -- --demo --god --level 4 --kit 2 --shots shots/desert --every 3 --quit-after 30
```

`cargo run --release -- --help` lists all options. Automated flights, forced endings, skips, a changed time scale, a locked ship
or supplies from the command line cannot earn scores or unlocks. The same goes for turning on god mode during a pause, even
if you turn it off before flying on. Choosing a later region in the overview still lets you earn unlocks.

How long the graphics chip works on a frame, and what a change does to that, shows `tools/measure.py`. This compares two window sizes
over the High Ridge, in turns, and prints a table:

```bash
python3 tools/measure.py --level 5 --size 1920x1080 --vs="--size 1280x720"
```

`--vs="@<program>"` compares with another build, and `--read` evaluates the log of an iPhone. The start of the script says how to get one.
The Mac benchmark uses `--uncapped` with Auto. It draws the world at full size and takes the window image just before presenting the frame.
Keep the window visible. A covered window, a change of graphics quality or fewer than 100 usable frames cancels the comparison, including with `--read`.
Repeat all variants together on a quiet machine.

### High and fast graphics

The game draws in one of two ways, and a change to light, surfaces or land can look right in one and wrong in the other. So look at both.
F2 switches during a flight, and the game remembers it. To compare pictures of the same region, give each way a folder of its own for the
settings. That also leaves your own settings and high scores alone:

```bash
cargo build --release
for g in high fast; do
  folder="/tmp/diastole-$g/Library/Application Support/Diastole"
  mkdir -p "$folder" && echo "graphics = $g" > "$folder/settings.txt"
  HOME=/tmp/diastole-$g ./target/release/diastole --mute --god --level 2 --kit 2 --press 2:down,2.4:down,2.8:down,3.2:accept \
    --shots shots/$g --every 4 --quit-after 24
done
```

The pictures are in `shots/high` and `shots/fast`. `--press` chooses DEMO in the menu, where the autopilot flies with these settings.
`--demo` does not do for this. It reads no settings, starts in high graphics and drops to fast ones when frames arrive late, as they can
while the game takes pictures. The log marks changes with `graphics: High` or `graphics: Fast`. Auto on an iPhone starts in fast graphics, including when you return to Auto from another setting.

One difference is there on purpose: in high graphics the waters of the living world show the shape of the ground below them instead of waves
of their own. That began as a fault, but it makes the bog glitter and gives the reef depth.

### On an iPhone

The graphics chip of a phone is much slower than that of a Mac, and the simulator uses the Mac's. So `tools/phone.py` measures on a real
one. It builds and installs the game, flies the thirteen regions one after the other, and makes a page of the results:

```bash
python3 tools/phone.py --name "simpler models"
```

It needs what `tools/ios.sh device` needs: Xcode with an account, `rustup target add aarch64-apple-ios`, and an iPhone in developer mode.
Before you start it:

1. Plug the iPhone in, unlock it, and set Auto-Lock to Never (Settings, Display & Brightness).
2. Leave it alone until the script is done. The game starts once for every region, all in all for about fifty minutes after the build.
3. Most of that time the phone rests, three minutes before every flight, and longer if it is still warm then, but never more than ten. A
   warm chip slows itself down, so without the rest a region would look slow only because of those before it. If the phone is locked or
   somebody else flies on it, the script says so and waits, too.

`--only l5,b6` flies only some regions: `l1` to `l7` are those of the living world, `b1` to `b6` those of the bionic one. `--installed`
flies the build that is on the phone already. Ctrl-C stops a run and keeps the regions that are done.

Open `dist/phone/index.html` for the results. `python3 tools/phone.py --page` rebuilds it without connecting to a phone.
The script uses Python 3.11 or newer. Each phone gets a local alias made with a random key in `dist/.phone-key`.
Keep that key private and in place so the same phone keeps its alias. The report records a digest of the installed
executable when the script builds it. Older runs and `--installed` runs remain visible on their own.

Comparisons require identified builds, matching phone aliases, models, iOS versions, durations and rest intervals.
The runs must share at least one region and the phone must have started cool in all shared regions. A quality change,
fewer than 100 frames or more than one missing second of samples triggers another attempt after the usual rest.

- **Typical frame** is what the player gets. 60 frames a second need 16.7 ms.
- **Its change** compares the fastest tenth of the frames, because heat moves the others more. Believe it from three percent on, but only
  between runs with about the same frames a second: a chip that never rests gets hot and slows down, and then that tenth takes longer, too.
  Otherwise go by the frames a second. Two runs of the same build, over five regions, differed by up to 2.5 percent here and by up to 1.4
  frames a second, so fly again when a change is not clearly above that.
- **Frames a second** is what arrives on the screen. A region around 16.7 ms comes close to 60, but not all the way.
- **How it looks** shows both runs at the same moment of the flight. Compare the land, because the autopilot flies differently every time.

### For the App Store

```bash
./tools/ios.sh store
```

This packs `dist/ios/store/Diastole.xcarchive` on this Mac and sends nothing to Apple. It needs a profile for development, which
`./tools/ios.sh device` leaves behind. The App Store takes an `.ipa` with a signature of its own, and only Apple hands that out:

```bash
SIGN=store ./tools/ios.sh store
```

Move any previous `dist/ios/store/Diastole.ipa` aside before exporting. Xcode registers the app under your account, has a certificate and a profile for the App Store made, and writes `dist/ios/store/Diastole.ipa`.
It does not upload it. Apple's app Transporter does, once the app has an entry in App Store Connect. The number of the build is the number of
commits, so commit before every upload.

## Licence

© 2026 Hendrik Reh. The game is free for noncommercial use under the
[PolyForm Noncommercial License 1.0.0](LICENSE.md). You may play it, read it, change it and share it, with or without your
changes, as long as nobody makes money with it. Pass the licence and its "Required Notice" line on with every copy. This
covers everything in this repository: code, models, pictures, sounds, music, voices and texts.

Bevy and the other libraries the build downloads have their own licences, and so does Kokoro-82M (Apache 2.0), which is not
part of this repository. The app carries their texts in `Third-party licences.txt`, next to its assets. The marked sections at the end of `AGENTS.md` and the folders `.agents`, `.beads`, `.codex` and
`.cursor` come from the issue tracker [Beads](https://github.com/gastownhall/beads) and are under its MIT licence.
