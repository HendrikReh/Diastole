# Diastole: instructions for coding agents

The one source of truth for every coding agent. `CLAUDE.md` only imports this file (`@AGENTS.md`), so edit here.

Diastole is a vertical shooter for Apple silicon Macs: Rust (edition 2024) and Bevy 0.20, one binary crate. Models, textures
and sounds are made by Python scripts inside Blender 5.3, the announcer by the speech model Kokoro.
[README.md](README.md) has the controls and a table of what each source file does.

## Rules that are easy to break

- **Everything is original.** Invent names, creatures, screens, riffs and texts. A reference gives era, mood and genre, and
  stops there. Real product and studio names stay out of the game, the documents and the project page.
- **The living world is organic.** The ship is a winged seed, weapons are grafts, bosses are plants, fungi, bones and a heart.
  Metal, circuits and straight machined edges belong to the bionic world, and even there they have grown through something
  alive: skin between the plates, a face in the wall, a heart in the clock.
- **Change the generator, then run it.** `assets/models`, `assets/textures`, `assets/pictures`, `assets/audio` and most of
  `pages/assets` are output. A hand edit there is lost at the next run.
- **Test with a scratch `HOME`.** `~/Library/Application Support/Diastole` holds the player's high scores and settings. `--demo`
  reads and writes neither. Every other run needs `HOME` set to a scratch folder.
- **Lay out code by hand.** Lines are long on purpose and `cargo fmt` would rewrite most files. Match the lines around you.
- **Run tests locally.** This M4 Pro Mac with 64 GiB is the priority target for the first production release.
  Local checks need no GitHub CLI. Test the game on this Mac. The Pages workflow only publishes the [public site](https://hendrikreh.github.io/Diastole/).
  Check `pages/` locally before pushing. A push to main changing `pages/**` or `.github/workflows/pages.yml` publishes the site.

## Commands

| To | Run |
| --- | --- |
| Test | `cargo test` |
| Verify locally in an isolated worktree | `just verify-local` · [Tiers, evidence and prerequisites](docs/testing.md#verification-tiers) |
| Rehearse a Mac package offline | `just rehearse-local` then `python3 tools/provenance.py` |
| Lint, must be silent | `cargo clippy` |
| Play from the source | `cargo run --release` |
| Build `dist/Diastole.app` | `./tools/package.sh` |
| Build the signed download. Sends the app to Apple, so only when asked to release | `./tools/release.sh` |
| Fly by touch on this Mac, in the shape of an iPhone | `cargo run --release -- --touch --size 1748x804` |
| Build the iPhone prototype and start it in the simulator | `./tools/ios.sh sim` |
| Pack the iPhone version for the App Store, on this Mac only. With `SIGN=store` before it Xcode changes things in the user's account at Apple, so only when asked to | `./tools/ios.sh store` |
| Measure the GPU time of a frame, and compare variants or builds | `python3 tools/measure.py --level 5 --vs="--size 1280x720"` |
| Take the same pictures of everything from two builds and see what changed | `python3 tools/scenes.py take reference`, later `take <name>` and `compare reference <name>` |
| Fly every region on the connected iPhone, and compare with earlier runs | `python3 tools/phone.py --name "<what is new>"`, or only some: `--only l5,b6` |
| List all options for test runs | `cargo run --release -- --help` |
| Retake the project page's pictures and film | `./tools/pages.sh`, or only some: `./tools/pages.sh boss-4 shop` |
| Redraw the icon | `./tools/icon.sh <picture of the title screen at 3400x2000>` |

Generators run in Blender. Models take the names of groups to make only those (`shots`, `region_bosses`; every function that the
end of the script lists), and `--sheet` for a contact sheet, which is the fastest way to look at them. `make_bionic.py` makes
those of the bionic world and takes the same options:

```bash
/Applications/Blender.app/Contents/MacOS/Blender -b --factory-startup --python-exit-code 1 -P tools/make_models.py -- --sheet shots/models.png
```

`make_textures.py` runs the same way without options. `make_audio.py` and `make_pictures.py` (shop and high scores,
rendered with Cycles) take names to make only those. The pictures also take `--draft` for a quick look. `make_voice.py` needs a Python with Kokoro. Its
docstring says which, and `every_line_is_recorded` fails while a line is missing. `living` or `unison` makes the lines of one world only.

## Checking your work

1. `cargo test` and `cargo clippy` are clean.
2. Look at what you changed. The autopilot plays while the game takes pictures:

   ```bash
   cargo run --release -- --mute --demo --god --level 4 --kit 2 --shots shots/desert --every 3 --quit-after 30
   ```

   `--world bionic` flies in the other world. `--at guardian`, `--at shop` and `--at boss` skip ahead, and `--nectar 900` fills
   the purse. `--ship burr` flies another ship, and `--over won` or `--over lost` makes FLY go straight to the screen after a flight.
   `--press 4:down,4.5:accept` walks through menus (this one opens the overview, `--god` with all regions), and a key such as
   `KeyJ` in that list is typed. The autopilot overrules it in flight, so try a bomb without `--demo`:
   `--level 4 --god --press 2:accept,11:bomb`. `--bursts`, also without `--demo`, shows all hits and explosions of a world on the
   title screen. Done means you have seen a picture of every screen or region you touched.
3. After changes to rules, enemies or balance, let it play a whole run: `--demo --god --warp 3 --quit-after 700`. It has to
   get past all seven bosses, and past all six with `--world bionic`. The log names every guardian and boss beaten, and where ships
   were lost. Without `--god` and with
   `--kit` at about half the region's number, the autopilot loses none to two ships in a region, at worst four in the last.
   `--bold` instead of `--demo` flies close past shots without the shield. It gets to x2 to x5 in a region, the careful one mostly
   to x1.2 to x3. With `--god` and no `--kit` both get to x5.
4. The log ends with frame times. At 1920×1080 on an M4 Pro the median is 16.7 ms, and the 99th percentile stays below 25.
   Time it only on a quiet Mac: builds and other programs that keep the CPU busy push it past 33 with nothing wrong in the game.
5. After changes to light, shadows, materials, models or layouts, compare with before. `tools/scenes.py` pictures every region,
   boss and screen of two builds at the same moments and lists what differs: [how to read
   it](docs/testing.md#comparing-pictures). Frame times hide a slower picture until it no longer fits between two refreshes of
   the display, `tools/measure.py` shows it at once. Keep a copy of the old `target/release/diastole` and fly both in turns:
   `python3 tools/measure.py --level 5 --vs="@/tmp/before/diastole"`. The first line is the new one. Rounds of the same build
   differ by up to a fifth while other programs draw, so believe only what is clearly more than that, or add `--rounds`. To find
   out what one thing costs, let the code ask for an environment variable of your own while you try, and switch it off in one of
   the variants: `--vs="NO_CLOUDS=1"`.
6. Whatever should make the game faster on a phone has to show there: `python3 tools/phone.py --name "<what is new>"`, and look at
   the pictures on the page it makes. Go by the frames per second, and where those stay the same, by the change of the fastest tenth
   of the frames, from three percent on. Two runs of the same build, over five regions, differed by up to 1.4 frames per second and
   2.5 percent, so fly again when a gain is not clearly above that. Below 16.7 ms the chip slows itself down, so a gain there does not
   show in full. The phone rests three minutes before every flight, so all regions take about fifty minutes, and `--only` with those you
   touched is often enough. Do not shorten the rest: right after a flight the phone still calls itself cool, and without the rest the same
   build lost 11 to 15 frames per second in three regions. Every run ends the game that is on the phone, so ask before you start
   one: the phone belongs to the user, and other sessions fly on it, too. `README.md` says how to prepare the phone.

With `--shots` the game draws into an image and shows that in its window, so pictures also come out behind other windows and
while the screen is locked. Take frame times from a run without it.

## How it is built

- **Rules live in `src/design.rs`**, as plain data and functions with their tests next to them. Systems in `play.rs`, `arms.rs`
  and `boss.rs` act them out. Put a new rule where a test reaches it without starting the game.
- **Two worlds.** `World` in `src/world.rs` owns the shared queries. `src/catalogue.rs` gives each world its route. The player picks
  one on the title screen, `Settings::world` keeps it and `Run::world` holds it for a flight. Rules, ships, shop and gifts are shared.
  The regions of both are counted from 0, seven here and six there (`World::regions`), so ask for the world wherever you ask for
  the region.
- **Unison.** `src/unison.rs` ties every bionic wave of `CHOIR` or more to a keeper: one shot at the same moment, announced by the
  threads. Each region has its own colour, `accent`, and `Art::tune` gives it to everything that glows. `ACCENTS` in
  `tools/make_pictures.py` repeats the colours for the pictures on the music page.
- **The machine has three depths of the same grey.** `make_bionic.py` puts `near_` before the materials of what flies and `deep_` before those of
  the land. Without that, drones vanish against the ground.
- **Two clocks.** `Clock.dt` is the world's time and slows down while the player holds their breath. `Clock.real` is the
  player's time, for the ship, its weapons and its shots. Both already contain the game speed. Menus and texts use `Time`.
- **Chance has two sources.** What decides a flight comes from `src/play/random.rs`. What only looks or sounds comes from `src/chance.rs`, never from
  `fastrand` itself, which Bevy shares. Otherwise pictures of `--steady` stop being comparable, and a test fails.
- **Points go through `Run::earn`**, which multiplies them by the game speed and by `Nerve`, what daring is worth. Nectar is money and is never multiplied.
  `Run::counts` says whether a flight may enter the high scores: neither god mode nor `--god` may.
- **The play field** is 44 by 26 units around the origin at z = 0, all that a 16:9 window shows, and the camera stands at z = 40.
  Enemies enter from above or below, because nothing hides them at the sides. A test checks every flight path. They hold their
  fire when the ship is more than `EARSHOT` to the side, since waves come on both sides at once.
- **Levels are text files** in `assets/levels`, compiled into the program. [Their README](assets/levels/README.md) has the
  format. Tests check that every row can be passed, that the whole width is used and that boss arenas are open.
- **Names carry meaning in models.** A material name picks a shared material in `src/art.rs`. A node called `spin_`, `flap_`,
  `sway_` or `pulse_` followed by a rate moves by itself. Models are built in game space: +Y is up the screen, +Z towards
  the camera.
- **What bursts how** is data in `src/burst.rs`. A `Make` is what something is made of: three colours, the pieces that fly off it and at
  least three looks, which take turns. The pieces are `bit_` models with one material each, listed in `BITS` in `src/art.rs`. A look
  is made of `Shape`s, and each of them is a function in `src/fx.wesl` under the same number. `TINTS` stands in both files, too. Whatever
  is large lies below the ship and the shots (`UNDER` in `src/fx.rs`) or fades quickly, so that nothing hides a shot. Bursts follow
  `Clock.dt`, only the bomb follows `Clock.real`. `MAX_BITS` and `MAX_FLARES` keep frame times flat. Machines burst into shapes of
  their own (from `Arc` on), in the light of their region (`Tint::Signal`), and with sounds of their own.
- **A region is a set.** Add a record in `src/catalogue.rs` with its level file and sentence. Use `World::region` and
  `RegionId` for identity. Reserve a fresh land key, historical slot and score code. Keep all three when reordering.
  Code 7 means victory and the Trench has code 8. The route controls difficulty and what comes next.
  Add the look in `src/scene.rs`, the guardian and boss in `src/boss/cast.rs`, and the major attack in `src/boss.rs`.
  Include the land, props, walls, gun, limbs, branch hook, music, three spoken lines, effects in `src/burst.rs`, and
  pictures in `tools/make_pictures.py`. Bionic regions also have an accent in `src/world.rs`. Check the generated set
  and compatibility witnesses as described in [Local verification](docs/testing.md#content-catalogue).
- **Land casts shadows only where they show**: `relief` in its `Look`. Without them The High Ridge looks flat, and in most regions nobody can
  tell. Compare pictures of both before you choose. `NotShadowCaster` on a model does nothing, because Bevy asks the meshes inside it.
  `Propagate(NotShadowCaster)` passes it on.
- **Bosses hide their weak points.** Small enemies and guns wear a lamp in a collar (`nectary` in `tools/make_models.py`, `port` in
  `tools/make_bionic.py`) as a sign to shoot there. The cores of bosses look like the rest of the boss and only have a thin crack of
  light (`seam`, `gap`). A hit tells the player: `Armored` parts throw shots off, all others flash.
- **The dark**: where `World::dark(region)` holds, sun and sky are almost off and light comes from what lives there. The ship, its
  shield and every third volley carry lamps, each enemy that swims has one, and `edge_` models glow where a wall ends in the open.
- **Every enemy has its own shot**: an `Ammo` in `src/design.rs` and a `shot_` model, a small creature or machine that takes after whoever
  throws it and looks dangerous. A test fails when two enemies share one. They are drawn without light: `wet` in `tools/make_models.py`
  paints it on. Whatever is pure grey on those of the machines is a lamp, and `relight` in `src/art.rs` gives it the light of the region.
  All of them throb or twitch (`Ammo::throb`). Those that point somewhere fly along +Y, mouth first. Those in the waves also have a
  `Make` of their own in `src/burst.rs`.
- **The shield’s colour is its temperature**, on the skin, on the light it throws and on its bar. All three take it from
  `shield_tint`. `src/shield.wesl` and the structs in `src/shield.rs` have to match. A shader that does not compile only shows as
  an `ERROR` in the log, and the shield is missing.
- **The overview of the regions** is `src/regions.rs`. Its branches are the models `bough` and `gantry`, with a node `hook_` for every
  region, and what hangs there are the pictures `drop_` from `tools/make_pictures.py`. The land behind it is the real one. Its boss is
  the real one too: `SpawnBoss::show` makes `src/boss.rs` build a tame one, which has no shots, sounds or texts. Only regions the
  player has finished are open (`src/progress.rs`), or all in god mode. God mode, the demo and `--demo` finish none.
- **An upgrade is a set** too: an `Item` with price, limit and texts in `src/design.rs`, its effect, its part on the ship, and a
  spoken line for each level. Its picture for the shop comes from `tools/make_pictures.py`.
- **A gift is a set**: a `Gift` in `src/design.rs` with its name and its two terms, what it changes in `Nature`, a picture under its
  `key` from `tools/make_pictures.py`, and its name in `tools/make_voice.py`. The numbers on its signs come from `Nature::changes`,
  the signs from `tools/make_signs.py`, which runs in Blender too. The flowers around them are `cradle_` models, whose nodes `fold_`, `wick_`
  and `kernel` `src/gift.rs` opens and closes. Ask `Run` for speed, breath and hit radius, not
  `Loadout`, so that gifts count. Try some with `--gifts bark,nerves`.
- **A ship is a set**: a `Seed` in `src/seed.rs` with its nature, its grip, its marks and terms, the boss it grows after and where its
  grafts sit, a `seed_` and a `half_` model, a `Make` for each world in `src/burst.rs`, a sign in `src/scores.rs`, and its name in
  `tools/make_voice.py`. Grafts are placed for the winged seed, and `joint` moves them on to another hull. The nature of the ship and
  the gifts multiply into `Run::nature`. What has grown follows from the finished regions (`Progress::grown`). Ask `Settings::flies` which
  ship to use, not `Settings::ship`: without god mode the chosen one may not have grown yet.
- **The screen after a flight** is `src/ending.rs`. Its models `clod`, `regrowth` and `mast` move by the names of their nodes, which `limb`
  reads. `STEPS` in `tools/make_models.py` has to be the number of regions in the living world, and `FLOORS` in
  `tools/make_bionic.py` that of the bionic one.
- **Fingers** are `src/touch.rs`. What one does is settled when it goes down: fly, press a `Pad`, or stand for the mouse in a menu.
  Ask `Fingers::pointer` where the mouse is, not the window, and `Mouse::card` where a first tap should only show what a card is.
  The shop records the first inspection even on the highlighted card. Give Back requires a tap inside its own border.
  Neither keyboards nor controllers reach the game on iOS, because winit and gilrs do not know them there. So no text may name a key where
  `Fingers::on`, and `lines` in `src/setup.rs` leaves out the settings that a phone cannot use. A controller on this Mac brings its button names back.
  With `--touch`, `--press 2:tap@437x258` taps at that point of the window. The log goes to the system on iOS: `xcrun simctl spawn booted log show --last 5m
  --info --predicate 'process == "Diastole"'`. `--quit-after` prints the frame times there but cannot end the app.
- **The scene of iOS** is `src/stage.rs`. iOS 27 ends an app that does not start by scenes, and winit 0.30 does not know them, so the game answers
  in the place of UIKit when winit asks for its window, and makes it on the scene. No system may do that: Bevy waits with the next frame until
  iOS has drawn the window, and iOS draws none without a scene, so the screen stays black for good. A window that moves in later, because iOS
  has replaced the scene, does so hidden and without its controller. If something is wrong with either way, the
  buttons slide under the camera: the last `margins:` in the log then says 16 points instead of 47 on an iPhone 14. The first start after
  an installation and those in the simulator load more slowly and hide such faults, so start it several times on a phone after changes there.
  This file is only built for iOS, so `cargo clippy` on the Mac does not see it. Lint it with the Rust of rustup and a target folder of its own:
  `CARGO_TARGET_DIR=/tmp/lint PATH="$(dirname "$(rustup which cargo)"):$PATH" cargo clippy --target aarch64-apple-ios`.
- **What Apple wants to know** is in `tools/ios/PrivacyInfo.xcprivacy`: that the game collects nothing, and why it reads file dates and the
  clock. A new library or anything that goes online can make that untrue, and then the App Store refuses the app. The same goes for `PRIVACY` in
  `src/about.rs`, which the player reads, for `pages/privacy.html`, whose address the App Store asks for, and for the line in `tools/ios.sh` that
  says the game encrypts nothing.
- **A phone's graphics chip is the bottleneck**, not the rules. With `Fingers::on` the world is painted with two thirds of the pixels along
  each side (`COARSE` in `src/heat.rs`) while texts stay sharp, there is one shadow map instead of two, and the sky is filtered once
  (`keep_sky` in `src/scene.rs`). `--touch` does all of that on this Mac, too. Measure on a phone: the simulator uses the Mac's chip.
  `MTL_HUD_ENABLED` and `MTL_HUD_LOG_ENABLED` in the environment log the time of the chip for every frame, and `tools/measure.py --read`
  makes a table of such logs. How to get one from a phone is at the start of that script, and `tools/phone.py` does it for all regions.
- **A phone gets hot, and iOS then slows its chip down.** The game uses whatever the chip gives, so an iPhone 14 is seriously hot after two to seven
  minutes. From then on `src/heat.rs` paints the world with half the pixels along each side, until the phone is cool again. In flights of 30
  minutes that kept 58 frames per second over the last ten, where there had been 48. The battery lasts no longer: both used 33 percent an hour. Menus over a
  flight, gifts and the shop draw 30 frames. `--hot 10` gets hot after ten seconds, with `--touch` on this Mac, too. `tools/phone.py` only sees the
  cool phone. For the hot one record with `xctrace` and the instruments Power Profiler and Thermal State, off the cable, or it reads no battery. Count
  frames with Metal's log: the instrument Core Animation FPS showed 60 in a pause that drew 30.
- **Never let a camera write into the window of a phone.** iOS lends three images of the screen, and Bevy borrows one before it prepares a
  frame. That alone held every region at 40 frames per second. So the last camera keeps its picture (`keeps_its_picture` in
  `src/handover.rs`), and `hand_over` borrows an image when the frame is on its way to the chip. The sign of the old fault are frames that
  stay for one refresh, two, one, two in the log of the phone. That camera cannot clear, so whatever it shows has to fill it. `--shots` takes
  the usual way, so look at `--touch` without it, or at the phone, after changes there. Judge by frames per second: the time of the chip
  does not show whether a frame had to wait.
- **What covers much of the picture has to be cheap on a phone.** Bevy lights every pixel of a material with `diffuse_transmission` twice, from
  the front and from behind, however little shines through. Leaves, corals and skin have it, so every region full of them was slow. `load` in
  `src/art.rs` leaves it out with `Fingers::on`, and gives the reef a sea of its own (`src/sea.rs`). To compare pictures with those of the
  phone, mind that a Mac starts in high graphics and a phone in fast ones. The line `graphics = fast` in the `settings.txt` of a scratch
  `HOME` gives a Mac those, too, but not with `--demo`, which reads no settings and may drop from high to fast on its way. DEMO in the menu
  flies with the settings. `README.md` has the commands, under "High and fast graphics".
- **An effect of Bevy can bring parts of its own**, and they stay on the camera when the effect goes. For the contact shadows those are two
  passes over all models. So whatever `apply_quality` in `src/scene.rs` puts on the camera for high graphics it has to take off by name,
  and a test compares the camera before and after. Bevy 0.20.1 also repeats the last work of a pass that is gone, past the end of its
  buffers, until `forget_old_work` clears it. Take that out with the first Bevy that has its change 26095, and check for
  [stray writes](docs/testing.md#loading-and-graphics) then.
- **Liquids look different in high and in fast graphics.** One of those two passes keeps the normals of the ground, and Bevy 0.20 lights
  everything transparent above it with them, too. So in high graphics pools, bog and sea show the relief of their bed, and in fast ones
  waves of their own. The user has seen both and keeps it that way in the living world, where it makes the bog glitter and gives the reef
  depth. On the blood it looked like bricks, so the liquid of the machine has waves of its own in both: `src/serum.rs` takes the ground out
  of its light by the name of a definition in Bevy's shader. If Bevy renames that, nothing fails and the bricks are back, so look at The
  Red Mains after an update of Bevy.
- **A run on the phone** is a folder in `dist/phone` with a `run.json`, a picture and a log for each region. `tools/phone.html` is the page
  around them: the script puts all runs in as data, and `python3 tools/phone.py --page` does only that, to try out changes to the page.
- **A keeper of the shop** is an entry in `KEEPERS` in `src/shop.rs` and one in `tools/make_pictures.py`, with a picture `hollow_` plus
  the name. The ship on the bench hides everything below the shoulders.
- **Local profiles.** Keep the version line in `settings.txt`. The two JSON score tables and `regions.json` use stable
  keys. Use `storage::Save` and the [migration checks](docs/testing.md#profile-migration) when changing a reader.
  Only missing history can be reconstructed from old text scores. New score tables never grant progress.
- **Settings** are read tolerantly: a line the game does not understand keeps its default. New ones get a line in `rows`,
  `step`, `dial`, `set`, `read` and `write` in `src/settings.rs`, and a sign in `SIGNS` in `src/setup.rs`. `dial` says how the
  value is drawn: names, a scale or a switch.
- **The settings screen** is `src/setup.rs`. Its three models move by the names of their nodes, which `limb` reads: `chamber_0`,
  `vein_0_3`, `key_south`, `disc`. An action that can be assigned needs its key on the keyboard drawn in `keyboard`.
- **Fixed keys.** Arrows, Enter, Escape, Tab, Backspace, M and F2 cannot be reassigned, so that nobody is locked out.
- **Models of a region are thinned** when they are written (`thin` in `tools/make_models.py`, for both worlds). Whatever nobody can see
  from `EYES` goes, from above and up to 47 degrees to every side, and what is left is simplified until the number in `SPARE` for the
  start of its name is reached. So build them as fine as you like, but do not tilt them in the game or look at them from below. If the
  generator stops because a model has too many triangles, it consists of small pieces that cannot shrink: give those fewer sides and
  steps, or the model a line of its own in `SPARE`. In a land only the ground (`Sheet`) is simplified, never its ends or the line
  between its two materials. The light still falls as on the fine shape, so compare pictures at the size of the game, not the wireframe.
- **glTF export** needs `export_all_vertex_colors=False` and the first colour attribute as render colour. Otherwise Blender
  writes a white one first, and every model turns grey.

## Texts and documents

- What the About dialog says is in `src/about.rs`. `tools/package.sh` puts the same texts into the Mac's own About window.
- Everything the player reads is short, plain English. The four keepers of the shop look dangerous and speak
  dry and kind.
- Comments say why, in a sentence or two. Each file starts with a `//!` line that says what it is for.
- Add what players or contributors will notice to `Unreleased` in [CHANGELOG.md](CHANGELOG.md).
- New keys, settings or upgrades also go into `README.md` and `pages/help.html`.

## Shell

`cp`, `mv` and `rm` may be aliased to ask before they overwrite, which hangs an agent. Use `cp -f`, `mv -f`, `rm -f`, and
`-rf` for folders. Pass `-o BatchMode=yes` to `ssh` and `scp`, and set `HOMEBREW_NO_AUTO_UPDATE=1` for `brew`.

## Issue tracking

The two sections below belong to `bd setup`, which overwrites anything between its markers. Add project rules above this line.
Which profile applies: **conservative**. Commit and push only when the user asks.

<!-- BEGIN BEADS INTEGRATION v:1 profile:minimal hash:cdcea925 -->
## Beads Issue Tracker

This project uses **bd (beads)** for issue tracking. Run `bd prime` to see full workflow context and commands.

### Quick Reference

```bash
bd ready              # Find available work
bd show <id>          # View issue details
bd update <id> --claim  # Claim work
bd close <id>         # Complete work
```

### Rules

- Use `bd` for ALL task tracking — do NOT use TodoWrite, TaskCreate, or markdown TODO lists
- Run `bd prime` for detailed command reference and session close protocol
- Use `bd remember` for durable project facts — not per-tool memory files, which fragment across accounts; keep per-operator preferences in your harness's own memory

**Architecture in one line:** issues live in a local Dolt DB; sync uses `refs/dolt/data` on your git remote; `.beads/issues.jsonl` is a passive export. See https://github.com/gastownhall/beads/blob/main/docs/core-concepts/sync-concepts.md for details and anti-patterns.

## Agent Context Profiles

The managed Beads block is task-tracking guidance, not permission to override repository, user, or orchestrator instructions.

- **Conservative (default)**: Use `bd` for task tracking. Do not run git commits, git pushes, or Dolt remote sync unless explicitly asked. At handoff, report changed files, validation, and suggested next commands.
- **Minimal**: Keep tool instruction files as pointers to `bd prime`; use the same conservative git policy unless active instructions say otherwise.
- **Team-maintainer**: Only when the repository explicitly opts in, agents may close beads, run quality gates, commit, and push as part of session close. A current "do not commit" or "do not push" instruction still wins.

## Session Completion

This protocol applies when ending a Beads implementation workflow. It is subordinate to explicit user, repository, and orchestrator instructions.

1. **File issues for remaining work** - Create beads for anything that needs follow-up
2. **Run quality gates** (if code changed) - Tests, linters, builds
3. **Update issue status** - Close finished work, update in-progress items
4. **Handle git/sync by active profile**:
   ```bash
   # Conservative/minimal/default: report status and proposed commands; wait for approval.
   git status

   # Team-maintainer opt-in only, unless current instructions forbid it:
   git pull --rebase
   git push
   git status
   ```
5. **Hand off** - Summarize changes, validation, issue status, and any blocked sync/commit/push step

**Critical rules:**
- Explicit user or orchestrator instructions override this Beads block.
- Do not commit or push without clear authority from the active profile or the current user request.
- If a required sync or push is blocked, stop and report the exact command and error.
<!-- END BEADS INTEGRATION -->

<!-- BEGIN BEADS CODEX SETUP: generated by bd setup codex -->
## Beads Issue Tracker

Use Beads (`bd`) for durable task tracking in repositories that include it. Use the `beads` skill at `.agents/skills/beads/SKILL.md` (project install) or `~/.agents/skills/beads/SKILL.md` (global install) for Beads workflow guidance, then use the `bd` CLI for issue operations.

### Quick Reference

```bash
bd ready                # Find available work
bd show <id>            # View issue details
bd update <id> --claim  # Claim work
bd close <id>           # Complete work
bd prime                # Refresh Beads context
```

### Rules

- Use `bd` for all task tracking; do not create markdown TODO lists.
- Run `bd prime` when Beads context is missing or stale. Codex 0.129.0+ can load Beads context automatically through native hooks; use `/hooks` to inspect or toggle them.
- Keep durable project facts in Beads via `bd remember` rather than in per-tool memory files, which fragment across accounts; per-operator preferences belong in your harness's own memory.

**Architecture in one line:** issues live in a local Dolt DB; sync uses `refs/dolt/data` on your git remote; `.beads/issues.jsonl` is a passive export. See https://github.com/gastownhall/beads/blob/main/docs/core-concepts/sync-concepts.md for details and anti-patterns.
<!-- END BEADS CODEX SETUP -->
