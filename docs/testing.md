# Local verification

[Verification tiers](#verification-tiers) · [Mac evidence](verification.md) · [Modernization plan](modernization.md) · [Budgets](performance.md) · [Compatibility](compatibility.md)

## Running today's checks

The first production target is the local M4 Pro Mac with 64 GiB (Mac16,11, macOS 27.3 during Phases 8 and 9). Run the checks on this machine. No hosted runner or GitHub CLI is required. Results on this Mac do not establish support for older hardware or other OS versions.

Use a target directory exclusive to the checkout. Preserve the real Cargo and rustup environment during builds. Give the executable a disposable home. [AGENTS.md](../AGENTS.md) has the current visual and device procedures.

```sh
export CARGO_TARGET_DIR="$PWD/target"
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
CARGO_TARGET_DIR="$PWD/target-ios-lint" PATH="$(dirname "$(rustup which cargo)"):$PATH" cargo clippy --locked --target aarch64-apple-ios -- -D warnings
cargo build --locked --release
profile=$(mktemp -d) || exit 1
HOME="$profile" "$CARGO_TARGET_DIR/release/diastole" --demo --god --mute --level 4 --kit 2 --shots shots/desert --every 3 --quit-after 30
```

For campaign smoke tests run the same binary without screenshots using `--demo --god --warp 3 --quit-after 700`. Repeat with `--world bionic`. Check the log for all guardians and bosses, completion, stalls and shader errors. A timeout alone does not demonstrate victory. For graphics comparisons use the [two-profile procedure](../README.md#high-and-fast-graphics) because CLI demo ignores settings.

## Extending the catalogue

Begin with [the level format](../assets/levels/README.md), [the runtime catalogue](../src/catalogue.rs) and [the player reference](reference.md). The [generator commands](../AGENTS.md#commands) update exports. Always run the rule and asset tests before looking at a flight.

| Change | Rules and identity | Presentation and checks |
| --- | --- | --- |
| Region | Add its world, permanent land key and unused historical score code. Keep existing codes stable when changing route order. Add the level and encounter data. | Supply scenery, lighting, guardian, boss, effects, overview hook, ending step, music and voice. Inspect the overview, both graphics modes and ending. Recheck [old saves](compatibility.md#profiles). |
| Enemy | Register its flight and wave key, attack, damage and ammo. A skin can share a kind. A new kind needs its own shot. | Generate the model and shot, attach the burst and sound, update the shop warning and inspect the first attack muted. See [Glasswing](#content-catalogue). |
| Upgrade | Define its stable key, prices, limits, effects and refund policy. Use [the same transaction](../src/play/economy.rs) in Equip and scheduled visits. | Generate the graft, shop picture and spoken lines. Check each ship, buy and return paid and free levels, inspect touch and keyboard use and update the player guidance. |

## Campaigns without a display

Build once as above. The first two commands use the same autopilot, flight schedule and region files as the window. The third checks both campaigns, counting fights, gifts, shops and endings.

```sh
HOME="$profile" "$CARGO_TARGET_DIR/release/diastole" --headless --god --warp 3
HOME="$profile" "$CARGO_TARGET_DIR/release/diastole" --headless --god --warp 3 --world bionic
cargo test --locked both_campaigns_reach_victory_without_presentation -- --ignored
```

`--headless` implies `--demo`. It starts in flight with default settings and in-memory progress. It skips menu delays, chooses one offered gift and buys affordable upgrades using the same policy as the visible autopilot. No window, renderer, audio device, runtime assets or player files are needed. Levels are compiled into the binary.

The first line reports the flight seed. Each subsequent status line gives the update number, world, region, screen, points, ships, nectar and gift count. The last screen is `Victory` or `GameOver`. Both are completed flights and exit successfully. With `--god`, expect victory, seven guardian and boss pairs in Living and six in Bionic. Each nonfinal region gives one gift and a second shop visit.

The runner advances the input clock by one thirtieth of a second per update, using the same speed multiplier and 50 ms clamp as the game. `--quit-after` sets a limit in seconds on that input clock, before the multiplier. Reaching the limit without an ending exits with status 1. The default limit is 3,600 seconds. Display capture and forced endings are incompatible with this mode. The only supported scripted press is `pause`, which also resumes play.

Compare fight order and screen transitions across whole flights. Random choices, menu delays and frame times can differ, so final scores can differ too. The snapshot test below isolates the openings of fights. Keep the rendered checks for models, shaders and screen transitions. Headless elapsed time cannot measure frame delivery.

## Recording a flight

Use one executable for recording and both passes. Run the following after building it as above. The recording commands imply `--headless` and `--demo`. They do not load a player profile.

```sh
profile=$(mktemp -d) || exit 1
game="$CARGO_TARGET_DIR/release/diastole"
for world in living bionic; do
    file="$profile/$world.flight"
    HOME="$profile" "$game" --record "$file" --world "$world" --seed 44 --god --warp 3 --press 1:pause,2:pause || exit 1
    HOME="$profile" "$game" --replay "$file" || exit 1
    HOME="$profile" "$game" --replay "$file" || exit 1
done
```

Look for Pause and resume, purchases, gifts and victory at the same updates on all three passes. Playback uses the recorded controls, timing and choices. It refuses extra options. `--seed` also works with a visible demo. Its frame durations can vary, so the seed alone cannot reproduce a rendered flight.

Recording format 2 stores a land key inside the selected world. A key from the other world fails validation. Simulation version 2 includes arrival protection for guardian buds. Use the original build to replay earlier flights. A new `.flight` file is written only after an ending. Existing files are never replaced. The limit is 108,000 updates and 32 MiB. The first JSON line describes the setup and compatibility checks. Subsequent lines contain the commands and elapsed nanoseconds for each update. A different build, platform, content or version stops playback. A missing or mismatched checkpoint reports the tick. Compare commands from the previous matching checkpoint through that tick. A checkpoint samples gameplay state and includes the command history. It cannot restore a saved game.

Run `cargo test --locked replay` for the short checks, including a changed command at update 100 that must fail at 120. To time ordering in isolation use `cargo test --locked profile_trajectory_order -- --ignored --nocapture`. This measures copying and sorting synthetic shots in the test build. Use the usual rendered checks for frame costs.

## Combat and bosses

Run the [weapon tests](../src/play/combat.rs), then check all five families after each extraction. Use the same build settings, machine and toolchain for trace comparisons.

```sh
cargo test --locked play::combat
cargo test --locked arena_traces -- --nocapture
cargo test --locked both_campaigns_reach_victory_without_presentation -- --ignored
```

See [Phase 6 results](performance.md#phase-6-combat-checks) for the comparison with the earlier arrival rule. The [arena test](../src/boss/arenas.rs) prints 39 lines beginning with `arena`. Save those lines before a change and compare them afterwards. Each region has a guardian, boss and quiet boss preview. Each case runs for 18 seconds at 30 updates per second. The test removes the outer parts at nine seconds and lowers core health at thirteen seconds in live fights. It checks arrival protection, finite poses and quiet previews. The trace samples body and arm poses every fifth tick and records the firing tick, position and velocity of each shot. These hashes are for local comparisons and can vary across toolchains.

For the visual check, capture both campaigns and inspect each fight. In a separate scratch home use `--god --press 5:down,5.5:accept,10:right,14:right` to open Regions and advance twice. Continue with Right every four seconds for the other previews. Repeat with `--world bionic`. Look for an unobstructed head, moving arms, visible warnings and gaps in the volleys.

## Content catalogue

Run `cargo test --locked` in the checkout. The [catalogue checks](../src/catalogue/tests.rs) reverse the routes, retitle levels, check historical identities and reject broken references. The [profile fixtures](../src/scores/fixtures.rs) run with isolated saves. The [export checks](../src/art/generated.rs) read the JSON chunk of each registered model to check material names, numeric motion rates, branch hooks and ending counts. The art, audio and voice tests check the expected files. These checks do not decode every texture or recording. Inspect the rendered results too.

The [Glasswing patch](../tools/fixtures/glasswing.patch) adds a model in the bionic generator, registers it as a moth variant in `FLIERS` and changes one wave in The Plated Skin. Its behaviour, shot and shop description come from the moth. Use an archive of the revision containing the patch so a local generator run leaves the checkout untouched.

```sh
(
    set -e
    sample=$(mktemp -d)
    git archive HEAD | tar -x -C "$sample"
    cd "$sample"
    git apply --check tools/fixtures/glasswing.patch
    git apply tools/fixtures/glasswing.patch
    mkdir home
    HOME="$sample/home" /Applications/Blender.app/Contents/MacOS/Blender -b --factory-startup --python-exit-code 1 -P tools/make_bionic.py -- drones --sheet preview.png
    export CARGO_TARGET_DIR="$sample/target"
    cargo test --locked
    cargo test --locked both_campaigns_reach_victory_without_presentation -- --ignored
    printf 'Preview and disposable build in %s\n' "$sample"
)
```

Check the four pale wing panes in `preview.png`, the extra `glasswing.glb` and both campaign victories. The first moth formation in the bionic world now uses the new model. The regular wire moth still appears in later waves. For an on-screen check run the sample build with `--demo --god --world bionic --level 1` and a temporary home.

## Timing trials

Use the checkout and Cargo environment above. Run these commands separately. Keep the machine quiet for the last one.

```sh
cargo test --locked campaign_matrix -- --ignored --nocapture
cargo test --locked headless::timing -- --nocapture
cargo test --locked compare_flight_timing -- --ignored --nocapture
```

The [campaign test](../src/headless/campaigns.rs) flies both worlds with seeds 44 and 71 at warp 3. It plays each seed with god mode, with the ordinary pilot and with the bold pilot. It replays the assisted commands in a second app and verifies the recorded checkpoints. An ordinary pilot may lose. An assisted pilot must reach victory with the expected fights, gifts, shops and bonuses. A missing active ship fails immediately. Each row or encounter has a limit of 600 player seconds and a limit of 180 without progress. Damage to boss pieces counts as progress. The whole run has a separate update limit.

The [timing trial](../src/headless/timing.rs) captures six seconds of commands at 60 display updates per second in each final arena at each offered game speed. It repeats each pair three times, reversing the order in the middle round. It validates reference playback before comparing state at matching display updates. A first difference of zero means every sampled state matched. The first 30 updates and checkpoint computation are excluded from cost samples. The bounded side includes pose capture and interpolation. Neither side draws to a screen. Run the separate grazing, input, suspension and cadence checks even when the frame costs look good.

### Loading and graphics

Run the [high and fast comparison](../README.md#high-and-fast-graphics) in Living II and Bionic II. Check the water, The Red Mains, the colour of incoming shots, warning lights and text. Switch worlds repeatedly with `--press 4:right,7:left,10:right,13:left` on Title, browse every region in both directions and enter the shop. Compare the same sequence before and after the change. Sample resident memory during startup, after warmup and on return to Title. Keep resident size, physical footprint and the Metal overlay's memory value separate.

Use a disposable copy of the binary with a copy of `assets` beside it. In that copy only, omit `models/samara.glb`, then restore it and replace `textures/bark_c.png` with invalid bytes. For each fixture use a fresh scratch home. An ordinary launch should show recovery instructions. A launch with `--mute --quit-after 10` should log the failed path and exit nonzero. Restore both files and check that Title appears. The asset tests also inject direct and recursive dependency failures and a slow successful transition.

Metal can report every access outside a buffer. Do this after an update of Bevy and after changes to passes or effects of the camera:

```sh
HOME="$(mktemp -d)" MTL_SHADER_VALIDATION=1 MTL_SHADER_VALIDATION_REPORT_TO_STDERR=1 "$CARGO_TARGET_DIR/release/diastole" --mute --demo --god --world bionic --level 4 --kit 4 --size 800x450 --quit-after 45 > shots/strays.log 2>&1
grep -c "graphics: Fast" shots/strays.log
grep -c "Invalid load\|Invalid store" shots/strays.log
```

Fly both worlds. The check makes the game so slow that Auto drops to Fast within seconds, which is the moment to look at. The first count must be 1 and the second 0. Version 0.4.1 has hundreds to thousands, because Bevy 0.20.1 repeats the work of passes that the camera has lost. `forget_old_work` in [scene.rs](../src/scene.rs) prevents that. Reports about `INF or NAN` in a normal or tangent are known and concern the light on some models. Frame times from such a run mean nothing.

On the Mac, `--touch --hot 9` exercises the resolution change. Run once with pictures and again without them to use late handover. A hardware temperature, energy or latency claim needs a separate device trial.

### Local timing reports

Use a fresh output name each time. This command uses the normal game clock with local markers and a disposable home. It opens a window.

```sh
mkdir -p shots
python3 tools/measure.py --game "$CARGO_TARGET_DIR/release/diastole" --level 5 --seed 44 --seconds 25 --rounds 3 --report shots/mac-timing.json
```

Only `--quit-after` collects the game's frame summary. It skips five seconds after loading and uses real frame intervals, including stalls longer than the simulation's time limit. Median and p99 cover the latest 131,072 samples (over 36 minutes at 60 Hz). The maximum covers the entire measured period. A run ending during warmup reports zeros. The summary is emitted once even when iOS continues drawing.

The optional `--report` adds a build digest, OS, arguments and timings for each successful round. The report defaults to seed 44. It can also accompany `--read` for existing logs. A quality switch, a covered game window or too few usable frames invalidates a comparison. The script refuses to overwrite a report. A flight has its requested duration plus 120 seconds to finish. On timeout the tool stops its own child, waits at most five further seconds for exit and reports the log tail. A process still exiting is identified by its local process ID. On an authorized phone run, `tools/phone.py --metrics` uses seed 44 and adds the measurements to each flight in `run.json`. Instrumented phone runs compare only with other instrumented runs. The usual permission, cooling and unplugged testing rules still apply.

`DIASTOLE_METRICS=1` enables the [game markers](../src/measure.rs) in a rendered run. Startup times begin at entry to the program. The first completed update, title and first playable update per region are distinct events. Entering Title bounds asset readiness because the game waits for loading and mip generation. Main update windows hold the count, mean and maximum elapsed milliseconds, including any waits. CPU time covers all threads of the Mac process, including startup. Display intervals and GPU times come from the overlay after warmup. The input marker measures the first directional sample followed by a changed ship transform during movement. It cannot measure a physical button or a displayed pixel. Unobserved channels stay null. See the [timing decision](decisions/03.md).

## Comparing pictures

[scenes.py](../tools/scenes.py) takes the same pictures from two builds and shows what has changed between them. Take a set before a change and one after it:

```sh
python3 tools/scenes.py take reference
python3 tools/scenes.py take softer-light
python3 tools/scenes.py compare reference softer-light
```

A set covers every region, guardian, boss and ship of both worlds, all screens of the menus, the shop, gifts, both endings, bombs and the whole range of bursts, each in high and in fast graphics. Further scenes have the shape and the fast graphics of an iPhone, cool and hot, and the shape of a whole MacBook display. `list` shows them with their options and seconds. `--only boss,high/region-3` takes parts of names, `--game <program>` pictures another build with the assets beside it, and `--replace` takes a set again. Sets stay in `shots/scenes`, outside of Git. A whole one has some 400 pictures, 550 MB, and takes about nine minutes on the M4 Pro, or twice that while other programs draw. Do not build the game meanwhile: a set of two builds is refused.

Every scene is a start of its own with `--steady`, which needs `--shots`. The game then shows no window, counts a sixtieth of a second for every frame, draws every chance from seed 44 and holds the world still for some frames before each picture. So the same build takes the same pictures, but for the shimmer of single pixels. Chances of looks and sounds come from [chance.rs](../src/chance.rs) for that reason: Bevy draws from the generator of `fastrand` too, whenever its threads happen to need it. A test keeps the two apart.

Three things are different from normal play in such a run. The camera does without indirect drawing, because with it Bevy 0.20 loses the order of the models in a batch. Bursts keep theirs in normal play too, because each is drawn alone (`NoAutomaticBatching` in `src/fx.rs`), but edges where solid models touch would differ by some pixels. The processor finds out which lights reach what, because the graphics chip answers some frames late and a light can be missing until then. And the bars on the music page follow a made-up tune, as the sound card has a clock of its own. So these pictures cannot show a fault in any of the three.

`set.json` has the revision, the hashes of program and assets, the Mac, macOS, the renderer, the scale, the graphics and the command of every scene. `compare` names every difference between those of two sets. Pictures from another Mac or macOS can differ with nothing changed in the game, so take the reference again after an update.

| What `compare` reports | What it means |
| --- | --- |
| Places that differ | Both pictures are averaged over 4 by 4 pixels and compared in CIELAB, where equal distances look about equally far apart. A place is a tile of 32 pixels with at least six such cells that are 6 or more apart. |
| Another light or colour all over | The mean of all cells is 1 or more apart. |
| A new fault of a text | The game itself notes texts that leave the picture or their box, or cross another text. Faults that were there before stay listed below the picture. |
| Shots that are hard to see | The colours of more shots than before are less than 18 away from those of the ground around them. |
| The flight itself went another way | The ship or a shot is somewhere else, so rules, balance or random choices have changed. The picture has to look different then. Judge it by itself. |

It writes a page beside the sets and ends with 1 if something needs a look. Hold a picture there to see the other one. The tool cannot say whether a change is good: that is for a person. Once the change is accepted, its set is the next reference. The name entry after a good flight is the one screen it cannot reach, because flights with test options never count.

Frame times of these runs say nothing about speed, and `--steady` refuses `--quit-after`, which would print them. Use [timing trials](#timing-trials) for that. The scenes of a phone show its layout and its coarser picture, drawn by the chip of the Mac. They are no evidence for a real iPhone.

## Packaging and measurements

Run these checks in the checkout with Python 3.11 or newer. The fixtures use temporary bundles, simulated build output and recorded log formats. They exercise failed staging, stale assets, mismatched versions, mixed graphics quality and incompatible phone runs offline.

```sh
python3 -m unittest discover -s tools -p 'test_*.py'
./tools/release.sh --check
```

The second command is a local Mac release gate. Expect rejection for a dirty tree, a version already tagged locally, inconsistent metadata or an existing versioned zip. A new candidate needs a matching package and lockfile version, a newer version than all local release tags and one matching dated changelog section above the earlier releases. Check that the local tags are current before a release. The gate never fetches tags or contacts Apple.

For a local package rehearsal, leave `SIGN_AS` unset and run `./tools/package.sh`. With Xcode and the Rust simulator target installed, `BUILD=only ./tools/ios.sh sim` also stops before installation. Use a separate Cargo target directory for each build. Compare the packaged executable UUID with the selected build, check both licence files and compare the four runtime asset directories with their sources, excluding `.DS_Store`. Verify each app with `codesign --verify --deep --strict`. A successful local rehearsal gives no evidence about distribution signatures or device behaviour.

## Profile migration

Run these checks locally with a target directory exclusive to the checkout. The tests use generated data in disposable profile folders.

```sh
cargo test --locked scores::fixtures
cargo test --locked storage::
cargo test --locked progress::
cargo test --locked settings_and_progress_survive_a_damaged_save
```

[Migration tests](../src/storage/migration.rs) interrupt each of 30 checkpoints across the preserved settings original, the backup, live settings, both JSON score tables and region history. Restart twice. Confirm that settings, mixed speeds, old rules, ship signs and unlocks survive, and the second restart leaves every byte unchanged. The separate replacement tests also simulate full storage and permission errors.

For a visual check, create a scratch home and populate its [profile folder](compatibility.md#profiles) with synthetic legacy files. Include different names in the two worlds, a mixed-speed score at the Trench and a region unlocked without a score. Start once with `--demo` and confirm no writes. Start normally in the same scratch home, check Scores, Regions, Ships and Settings, then repeat. Verify that retained originals are unchanged, that a future version survives a settings change and that the log contains no synthetic names or private labels. Never use the player's profile for this check.

## Flight and profile regressions

`cargo test --locked` includes the following checks. They use the same flight systems with and without placeholder art handles. Tests that exercise disk I/O use disposable directories. Tests have no path to a player profile.

| Test | What it exercises |
| --- | --- |
| `regions_uses_the_flight_table_for_giving_up_and_winning` | Switch in each direction, qualify against a different cutoff, enter a name and reopen the table. The other table must remain byte-for-byte unchanged and the new score must grant no progress. |
| `resuming_waits_for_the_next_ship` | Lose a ship and move through Pause and Settings repeatedly. Check the ship count, steering, shield, shots and final loss. |
| `defeat_survives_a_pause_on_the_same_tick` | Emit a defeat after the flight systems, request a pause or lose focus and let several message rotations pass. Check pickups, progress and the next screen. |
| `test_flights_never_score_or_open_regions` and `god_mode_between_pauses_stays_with_the_flight` | Check launch options and take a free graft in Equip before turning God Mode off. |
| `boss_and_last_ship_fall_together` and `a_shop_cannot_skip_a_region_or_replace_a_live_ship` | Resolve double defeats, count a boss bonus once and distinguish a scheduled stop from a completed region. |
| `suspension_preserves_both_clocks_and_the_post_boss_slowdown` | Freeze the two clocks, slowdown scale and remaining hush through each overlay. |
| `only_a_qualifying_flight_can_be_recorded_and_mixed_speed_survives_reload` | Earn at three speeds, reload the designation, preserve legacy percentages and refuse the wrong table. |
| `play::economy::tests` and `equip_preview_matches_the_same_ship_after_resuming` | Exercise all twelve cards, paid and free levels, depleted resources, the Coconut’s graft position and the original ship’s invulnerability timer. |
| `phases_publish_deferred_changes_before_their_consumers` and `a_late_hit_waits_through_pause_and_is_applied_once` | Check phase order, deferred spawns and a hit that spans several paused updates. |
| `presentation_does_not_change_the_opening_of_a_fight` | Compare ship, supplies, scores, enemy health and projectile positions at updates 1, 10 and 30 of a guardian and a boss in each world, with and without art attached. |
| `flight_actions_reach_the_first_active_update` and `input::tests` | Check immediate movement, bomb and fire, held controls, accumulated drag and clearing menu input on resume. |
| `one_shot_uses_spawn_order_even_when_entities_are_inserted_backwards` and `play::random::tests` | Reverse enemy insertion and vary decorative and boss draws without changing the target or future gifts. |
| `replay::tests` and `replay_applies_trades_pause_damage_and_variable_deltas_and_reports_the_first_difference` | Check file isolation, compatibility, round trips, variable timing, purchases, hull damage and the first divergent checkpoint. |
| `a_real_shop_trades_without_a_bench_or_input_device` | Enter a scheduled stop in each world and verify a purchase and the return to flight. |
| `storage::tests` and `settings_and_progress_survive_a_damaged_save` | Inject write failures at the backup and primary replacements, then reopen files. Check the prior copy and preserve damaged bytes. |

### Generated sequences

Some rules have to hold whatever comes after whatever. [proptest](https://docs.rs/proptest) makes up inputs for these and shrinks what fails to the shortest case. It is a dependency of the tests only.

| Where | What it makes up, and what has to hold |
| --- | --- |
| [Flights](../src/play/sequences.rs) | Up to 300 trades, hits, pauses for breath, gifts, fights, shops and changes of speed or god mode, in any region. Heat, hull, breath and stock stay within their limits. No trade makes anybody richer, and a refused one changes nothing. A fight pays once. A flight that has lost its right to a score never gets it back. |
| [Scores](../src/scores/profile.rs), [regions](../src/progress.rs) | JSON with missing, wrong and foreign values or without its end, and tables of older versions. Exactly the sound rows stay, nothing is invented or counted twice, and what was read can be saved and read again. |
| [Settings](../src/settings.rs) | Files edited by hand. The game gets settings it can use, with one key for each action, and leaves files of a later version alone. |

They run with `cargo test --locked`. Add `PROPTEST_CASES=20000` in front to try more than the usual few hundred to a thousand. Only the flights and the settings on disk have a number of their own in the source. A failure prints the shortest case and writes its seed to `proptest-regressions/`, under the name of the source file. Commit that file together with the fix: every later run starts with it. The seed only fits the generator that made it, so also write the case out as an ordinary test when it matters. After a change to a rule or a generator, break the rule on purpose once and see that a test notices.

The schedule tests do not compile shaders, run a native window or simulate a physical power cut. Keep the rendered campaign and device checks separate.

## Verification tiers

Run `just verify-local` from a worktree. Every recipe has a `-local` form which pins output to this checkout’s `target`. Plain recipes respect a custom `CARGO_TARGET_DIR`. The driver uses a disposable home, the existing toolchain and offline caches. Plain Cargo commands still work. To update the [flight reference](reference.md) after an intentional change, run `DIASTOLE_WRITE_REFERENCE=1 cargo test --locked documentation::write_reference -- --ignored` and inspect the diff. Ordinary tests only read the reference.

| Tier | Commands | Required evidence |
| --- | --- | --- |
| Fast | `check`, `test`, `lint` | Compilation, warnings denied for applicable targets, focused regression, short simulations and rule properties |
| Comprehensive | `assets`, `audit`, `smoke`, `verify` | Fast tier plus catalogue, generated assets, documentation checks, dependency review, migration fixtures and complete campaigns |
| Candidate | `benchmark`, `release-check` | Controlled performance, visual comparisons, supported-device evidence and a non-publishing packaging rehearsal |

Report pass, fail or unverified per check, including the build, commands and reason for missing evidence. Never start a phone session, register devices or publish from a general verification recipe. Device evidence is gathered separately with permission.

Use Python 3.11 or later, just, the [Rust and SDK setup](../README.md#install), the rustup iOS target, cargo-audit and a populated Cargo cache with a local advisory database. The commands never refresh it. The audit prints the snapshot revision and date. Review its age before accepting a candidate. An unavailable SDK, missing dependency or failed command stops the tier.

`just verify-local` runs the fast checks, asset and documentation checks, cached advisory review, both simulated campaigns and a recording and replay of each world. It uses no phone, distribution credentials or hosted service. The [Mac evidence](verification.md) separates these results from visual, hardware and performance checks. For timings run `just benchmark-local` by itself on a quiet Mac. Keep the game visible for all three flights.
The recipe requests uncapped presentation, starts Auto in High and leaves adaptation active. The display can still limit delivery.
The uncapped Mac path draws the world to a full-size image and acquires the window image for the final copy. Touch still uses its smaller image. Screenshots and normal paced play keep their existing paths.
Compare results only with the same presentation path. Use the paced game separately to assess normal play. Inspect the new report under `shots/` alongside the [performance criteria](performance.md).

### Mac package rehearsal

Use `just rehearse-local` to build an ad-hoc app in `dist` with signing identities disabled. This replaces the previous local app after staging and signing succeed. It allows work in progress and records that fact. `just release-check-local` first requires a clean revision, unused version, matching lockfile, dated changelog and free archive name. Both commands run the cached audit, check the actual Cargo executable against the packaged UUID, verify the signature, compare runtime resources and check versions, deployment target, credits and notices. Neither creates a distribution archive or contacts Apple.

Run `python3 tools/provenance.py` to recheck the existing app against `dist/Diastole.local.json` without rebuilding. Preserve the manifest beside the app before another build. Input hashes cover source, levels, generators, packaging tools, lockfile, licences and runtime assets. The bundle hash covers the sorted JSON map of file paths to SHA-256 digests, including signatures. Compare input hashes separately when diagnosing a rebuild. The installed Blender version alone cannot identify the original producer of existing assets. This local file is for detecting drift, and can itself be changed by anyone with write access.

## Regression matrix

| Scenario | Evidence |
| --- | --- |
| Select the other world through Regions | Both directions, region I, distinct thresholds, give up, victory, name entry and restart. Correct table and unlocks. |
| Lose a ship and interrupt play | Pause before and at expiry, visit Settings, background and resume. Player count, hull, inventory, shots and timers agree. |
| Interrupt a boss death | Delay across multiple message rotations. Exactly one reward, transition and completion where eligible. Simulate simultaneous last-ship death. |
| Enable God Mode only while paused | Buy in Equip and disable before resume. Assert permanent disqualification, including refunds and direct endings. |
| Change speed while firing or breathing | Check point totals, multiplier record, both clocks, cooldowns and input edges under stalls. |
| [Generate command and save sequences](#generated-sequences) | Minimize and retain failing seeds. No currency underflow, net item creation by sale, duplicate rewards, unbounded heat, regained eligibility or invalid settings. |
| Reorder or rename content | Stable identity, old table numbers, generated links, costs, unlocks and boss behaviour remain consistent. |
| Interrupt persistence | Fail every replacement and migration stage, restart twice, retain the last valid data and distinguish an unsupported version. |
| Fail a load | Missing and corrupt direct and indirect assets lead to an actionable message or nonzero unattended exit. Normal slow loads finish. |
| Repeat campaigns | Compare all seven Living and six Bionic regions with guaranteed completion, ordinary pilot and recorded commands. Include transitions through gifts, shop and endings. Watch for retained entities and memory growth. |

For balance, compare repeated seeded distributions using the current approximate kit of half the region number. The historical careful pilot loses zero to two ships per region and up to four in the last. Typical Nerve ranges are ×1.2–3 careful and ×2–5 bold. Both reach ×5 with God Mode and no kit. Treat these as references for investigation. Keep intentional differences separate from defects and compare ambiguous changes individually.

For pictures use [the comparison of two builds](#comparing-pictures). It fixes initial state, viewpoint, input, seed and capture tick, and records build, renderer, OS, window, scale and quality. Cover every region, boss, guardian, ship, major screen and intense effect in both graphics modes, plus representative touch layouts and hot rendering. Review what it reports by eye. Preserve raw evidence outside tracked assets. Measure delivery without capture.

## Delivery discipline

Use one task branch and isolated checkout for each independently reversible change. Keep main available for reviews and integration. Scope Cargo outputs to that checkout. On the external drive limit active worktrees to two or three. Separate tasks may proceed concurrently only if authorized and isolated, including services and overlapping files. Use Beads for claims, prerequisites and results. Do not mix unrelated formatting, balance or visual redesign into a refactor.

Record affected targets, expected behaviour, before and after results, added tests, compatibility, visual inspection, performance impact and documentation changes on the issue. For a meaningful regression preserve a failing fixture before applying the repair. Update Unreleased for visible or contributor changes. Independently review migrations, timing, eligibility, native interfaces, presentation synchronization, release scripts and major dependency changes before integration. Game changes require applicable local gates. A documentation-only change requires link, consistency and whitespace checks. Keep incomplete hardware verification explicit.

For documentation, preserve player guidance in README, help and the game. Keep operating instructions in AGENTS.md, rationale in the decision records and measured observations in their original evidence. Check or generate tables for controls, settings, options, content and prices. Keep authored explanations in the player's language. Test any changed site locally.
