# Performance evidence and budgets

[Modernization plan](modernization.md) · [Verification](testing.md)

## Uncapped Auto on the M4 Pro · 31 December 2026

On macOS 27.3, the 0.4.0 Mac download switched from High to Fast 12.66 and 3.41 seconds after the first playable frame in two uncapped runs. With Metal's overlay disabled the switch still occurred. Two paced controls stayed High. The same flight used Living V, kit 2, seed 44, 1920 × 1080, a 25-second limit and a disposable profile.

[Auto](../src/heat.rs) adds the duration of each playing frame longer than 1/42 second to a counter. Shorter frames subtract half their duration. Above three accumulated seconds the game selects Fast. Before a switch we saw stretches of 33 ms display intervals while main update work averaged about 2 ms. Neither reducing the drawable queue nor forcing continuous event handling prevented the switch.

The uncapped Mac path now renders to a full-size image and [borrows the window image for the final copy](../src/handover.rs). In alternating trials the original path switched after 5.68 and 4.79 seconds. The late copies stayed High. This isolates a sensitivity to presentation timing. The logs do not measure the exact time spent waiting for a drawable. Keep uncapped GPU measurements separate from normal play because the extra copy changes the work being timed.

The final build based on `64cd84f` passed all three rounds of `just benchmark-local` with Auto active and no quality change. The table uses Metal samples after the six-sample warmup.

| Round | Frames | GPU median | Display median | Display p99 | Display maximum |
| --- | ---: | ---: | ---: | ---: | ---: |
| 1 | 1054 | 17.31 ms | 16.67 ms | 33.33 ms | 50.00 ms |
| 2 | 978 | 17.91 ms | 16.67 ms | 33.33 ms | 66.67 ms |
| 3 | 1091 | 17.14 ms | 16.67 ms | 33.33 ms | 33.33 ms |

Two more uncapped flights stayed High with the same 33.33 ms display p99. The intervening paced controls stayed High with p99 of 50.00 and 16.67 ms. Other graphics jobs ran during testing. The 25 ms target remains unverified on a quiet Mac. Discard flights that change quality or log a covered window, even when enough frames remain.

## Phase 9 rendering and memory

On 30 December 2026 the local M4 Pro (64 GiB, macOS 27.3) ran the Phase 8 release build at `5030eec` and the Phase 9 build with identical assets. Each run used a fresh home, fixed graphics, ordinary display pacing, no screenshots and local timing markers. Other jobs kept the Mac busy and the system was using swap. These are exploratory measurements under variable pressure.

The table gives **peak / late physical footprint in GiB**. A local sampler read `proc_pid_rusage` every 250 ms. Peak is the largest lifetime high-water mark observed before the summary. Late is the median of samples in the five seconds ending at the summary. This excludes teardown. Resident memory fluctuated with compression, and the Metal overlay measures a different quantity.

| Scenario | Phase 8 | Phase 9 |
| --- | ---: | ---: |
| Title, twelve switches between worlds | 4.37 / 3.14 | 2.43 / 1.50 |
| Living II, High | 3.11 / 2.19 | 2.19 / 1.55 |
| Bionic II, High | 4.51 / 4.50 | 2.50 / 1.51 |
| Living II, Fast | 4.51 / 4.42 | 2.39 / 1.46 |
| Bionic II, Fast | 3.63 / 2.55 | 2.35 / 1.48 |
| Bionic II, shop | 3.12 / 2.11 | 2.36 / 1.82 |
| Living V, High, 1920 × 1080 | 3.11 / 3.02 | 2.54 / 1.94 |
| Living V, repeat with Phase 9 first | 2.96 / 2.89 | 2.64 / 2.43 |
| Title switches, repeat with Phase 9 first | 2.81 / 2.18 | 2.43 / 1.59 |

Unless specified, windows were 960 × 540 and graphics were High. Switches alternated Right and Left every three seconds from second four through 37, ending at 43. The other trials used kit 2 and a 21-second limit. The menu chose Demo at 7.75 seconds with the profile's graphics choice. The shop trial used `--at shop --nectar 900` and Accept at five seconds. These runs measure the cost of the scene. The menu's demo uses a fresh seed and trajectories can differ.

In the first series Phase 9 reached Title in 908–1,035 ms and the first playable update in 8.13–8.25 seconds including the scripted delay. The second switch series reached Title in 981 ms versus 892 ms on Phase 8. Sampling one second after the music changed on each of the twelve switches showed 1.49–1.51 GiB in the first Phase 9 pass and a decline from 1.98 to 1.60 GiB in the second. This short run cannot establish a long-term plateau.

The two Phase 9 Living V runs had median frame intervals of 31.6 and 30.8 ms and p99 of 70.9 and 75.2 ms. Phase 8 measured 27.4 and 17.2 ms with p99 of 74.8 and 76.5 ms. During the switches the Phase 9 maxima were 172.6 and 196.2 ms. These are real application intervals. The old summary capped intervals at 250 ms and reported a percentile as the maximum. Neither summary measures input to display latency.

The automated 1080p trial using the same seed on both builds could not establish a baseline. An early attempt timed out after 138 seconds. Both standalone Auto trials and the later alternating run encountered a quality change. The latter stopped in round one, before reaching the second build. Repeat on a quiet machine before accepting the frame target.

### Rendered checks

Four alternating Mac touch runs passed the [measurement checks](testing.md#local-timing-reports) with no quality transition. Local app copies ran Living V at 1920 × 1080 with `--touch --demo --god --mute --uncapped --level 5 --kit 2 --seed 44 --quit-after 19`. Touch uses a smaller world target and cheaper materials. These results apply to that path only.

| Build in run order | Usable frames | GPU median / fastest quartile (ms) | Display median / p99 / max (ms) | Overlay peak (GB) |
| --- | ---: | ---: | ---: | ---: |
| Phase 9 | 583 | 9.26 / 5.8 | 16.67 / 33.33 / 50.00 | 1.845 |
| Phase 8 | 616 | 9.96 / 6.7 | 16.67 / 33.33 / 33.33 | 2.393 |
| Phase 9 | 610 | 11.14 / 7.3 | 16.67 / 33.33 / 50.00 | 1.836 |
| Phase 8 | 621 | 10.07 / 6.3 | 16.67 / 33.33 / 50.00 | 2.831 |

GPU time varied more between Phase 9 runs than between builds. The first run reached playable state after 11.6 seconds versus 3.6–3.7 seconds in the other three. Repeat cold launches before attributing a startup cost to either build. Desktop retries changed quality or stalled during direct launch. A separate 960 × 540 run lacked overlay samples. The 1080p desktop target remains unverified.

Visual checks covered all thirteen region previews, both graphics settings in Living II and The Red Mains, the bionic shop, incoming shots and the music covers. The Mac touch trial crossed the simulated heat threshold with and without screenshots. The warnings and controls remained visible. A missing model, invalid texture and missing model buffer each logged the asset and returned status 1. The restored copy reached Title and returned status 0.

### Music menu work

A disposable test build counted calls to `parse_level` while exercising the old and new music lists. Both opened with 13 parses and identical headings, labels and track keys. A thousand idle updates went from 13,000 parses to zero. A further thousand cursor moves with label access also added zero. The old count alone created at least one 31-entry list and 31 nonempty owned labels per update. The new count sums a stack array and reuses the same label storage across redraws. This lower bound follows from the data structures. Whole-screen allocation bytes were not measured.

### Decisions

Keep the CPU-copy reduction. The peak target remains unmet. Retain both worlds for now. Switching reuses the loaded art, and a one-world loader would add work before a preview can appear. No trial measured an eviction or reload, so there is no evidence for a streaming or cache recovery threshold. Test a one-world prototype separately before considering finer region streaming. Keep the active flight and next frame intact during pressure recovery.

Keep Auto and the existing gameplay pacing. Mac touch emulation exercises the rendering paths. A lower frame cap still needs matched unplugged device runs with warnings, input response, thermal transitions and the post-30-minute rate. No physical phone was used.

## Phase 6 combat checks

On 30 December 2026 the Mac test build based on `5b120b8` repeated the [campaign matrix](testing.md#timing-trials) at warp 3 with kit 0. Values below follow seed order 44, then 71. Each assisted flight reached victory, earned every encounter bonus and matched playback. All flights reached ×5.

| World and pilot | Ships lost | Near misses | Ending |
| --- | --- | --- | --- |
| Living, assisted | 0, 0 | 258, 252 | Both won |
| Living, careful | 3, 3 | 238, 332 | Both lost after 12 encounters |
| Living, bold | 3, 3 | 112, 120 | Both lost |
| Bionic, assisted | 0, 0 | 297, 258 | Both won |
| Bionic, careful | 1, 2 | 466, 267 | Both won |
| Bionic, bold | 3, 3 | 125, 146 | Both lost |

The careful pilot’s results reversed in both worlds compared with the [Phase 5 reference](#reference-campaigns). The pilot targets vulnerable enemies. A local control build kept the extracted families and restored only the old vulnerability of guardian buds during arrival. All 12 result rows then matched Phase 5 exactly, including tick counts and points. Two seeds cannot establish a change in difficulty for players.

Each family extraction also passed both assisted campaigns and matched all 39 [arena traces](testing.md#combat-and-bosses) captured after the armour correction. The wheel’s ring scales a direction by the radius first and by the boss size second. Combining those factors first changed launch coordinates in all four live wheel fights.

## Phase 5 timing decision

**Retain variable updates.** The [test-only prototype](../src/headless/timing.rs) improved one contact case but changed projectile counts, delayed some first responses and required more simulation work at higher speeds. [ADR 03](decisions/03.md) records the decision. No player-facing switch or fixed-tick recording format was added.

### Method and limits

On 30 December 2026 the Mac test build based on `9fa98e2` ran three pairs per speed and world. Each pair replayed the same six seconds of pilot actions at 60 display updates per second in the final arena, with seed 44 and god mode. The middle pair reversed the order. The variable path made 360 updates. The fixed path made 270, 360, 450, 540, 630 or 720 updates. A full app update per simulation tick includes scheduling overhead. The fixed path also copied and interpolated ship, enemy and projectile transforms. The test excluded rendering, checkpoint hashing and the first 30 display updates from timing.

Each cell gives the median of three per-round medians followed by the median of three per-round 99th percentiles, in milliseconds per display update. Other work was running on the Mac. At 100% in Living the candidate medians ranged from 0.94 to 1.78 ms. Treat these as local observations. They cannot establish production frame budgets, a change in GPU cost or a thermal effect.

| Speed | Living variable | Living fixed | Bionic variable | Bionic fixed |
| --- | ---: | ---: | ---: | ---: |
| 75% | 0.53 / 1.44 | 0.41 / 1.72 | 0.96 / 3.42 | 0.80 / 3.20 |
| 100% | 0.71 / 2.35 | 1.09 / 5.43 | 0.71 / 2.13 | 0.95 / 4.01 |
| 125% | 0.77 / 2.64 | 0.94 / 4.23 | 1.03 / 3.98 | 2.01 / 12.31 |
| 150% | 0.71 / 2.20 | 1.00 / 3.69 | 1.31 / 27.71 | 2.39 / 21.95 |
| 175% | 0.83 / 2.72 | 1.61 / 4.98 | 1.22 / 5.91 | 2.23 / 8.62 |
| 200% | 1.15 / 4.14 | 2.23 / 11.33 | 1.10 / 2.67 | 2.41 / 6.05 |

### Gameplay evidence

- **Timing and traces.** At 100% and 60 display updates per second both worlds matched at every sampled checkpoint. At the other speeds the clocks already differed on update one, so a hash mismatch alone says little about play. At 75% the same commands left 22 projectiles in either reference arena and 23 with fixed ticks. At 125% the corresponding counts were 44 and 45. A separate 30 Hz input trace at 100% also diverged.
- **Steering.** After 120 display updates at 60 Hz a rightward command moved the current ship on the next update at all six speeds. At 75% the fixed ship first moved on update two. At 100% its simulation moved on update one and its interpolated pose on update two. At 125–200% both moved on update one in this test. The threshold was 0.001 world units. This measures a particular input phase, without hardware or scanout.
- **Contact accuracy.** At 150% and 30 display updates per second a thorn travelling 30 units per game second crosses 1.5 units per frame. Against a stationary spore, twelve lateral offsets from 0.0 to 1.1 gave four missed contacts in the variable pass and one with three fixed steps. The reference was the distance to the swept segment. Smaller discrete steps can still miss a grazing hit.
- **Interruptions.** Four ticks at most run per display update. A 200 ms delay at 200% makes 24 ticks due, of which 20 are counted and discarded. A delay of 250 ms or focus loss suspends the driver until explicit resume. The test checks breath, hush, input edges, accumulated drag and absence of catch-up after suspension. These are experimental limits.

### Reference campaigns

The [campaign matrix](../src/headless/campaigns.rs) used the normal scheduler at warp 3, kit 0, with seeds 44 and 71 in that order. Both assisted runs per world won, earned all 14 or 12 encounter bonuses and matched a second app using the recorded commands. All runs reached a best multiplier of ×5. Near misses are totals per flight, so early losses shorten the sample.

| World and pilot | Ships lost | Near misses | Ending |
| --- | --- | --- | --- |
| Living, assisted | 0, 0 | 240, 327 | Both won |
| Living, careful | 1, 2 | 282, 881 | Both won |
| Living, bold | 3, 3 | 97, 129 | Both lost |
| Bionic, assisted | 0, 0 | 343, 309 | Both won |
| Bionic, careful | 3, 3 | 339, 270 | Both lost |
| Bionic, bold | 3, 3 | 104, 187 | Both lost |

### Rendered reference

Three identical 16-second runs of the normal Mac release clock in Living I used touch mode, 874 × 402, kit 2 and seed 44. After a rejected series, a full repeat passed the [measurement checks](testing.md#local-timing-reports). GPU medians were 7.38, 6.11 and 5.20 ms. All three median display intervals were 16.67 ms and their 99th percentiles were 33.33, 16.67 and 16.67 ms. Reported peak memory ranged from 2.24 to 2.29 GB. Across all threads each process used 22.05–23.45 CPU seconds including startup.

The first update completed after 398–414 ms, the title appeared in game state after 997–1,096 ms and the first playable update after 3,918–4,062 ms. The first directional sample to changed transform took 0.68–0.90 ms. No physical input or display latency was measured. These are exploratory observations on a busy Mac. The 1920 × 1080 and 960 × 540 Living V series switched graphics quality and were rejected. There is no valid 1080p result or rendered fixed-clock comparison. Sustained phone performance, thermal transitions and unplugged energy remain unknown for this change.

## Phase 4 local checks

In the Mac test build, the [ordering probe](testing.md#recording-a-flight) copied and sorted the same seeded set of shot references 10,000 times per size. The mean per iteration was 0.41 µs for 32 shots, 2.50 µs for 128 and 18.50 µs for 512. The probe excludes the simulation query, allocation and rendering. Repeat it with representative populations before drawing conclusions about frame time.

The first active update moved the ship to x = 0.37756103, fired and spent one bomb both before and after the input buffer change. This measures the update at which the action takes effect. Physical input and display latency still require a device measurement.

## What has been measured

These historical observations from the repository and local Beads predate the implementation trials above.

| Source and conditions | Observation | Limit |
| --- | --- | --- |
| [Mac reference](../AGENTS.md#L75), quiet M4 Pro, 1920 × 1080 | Median 16.7 ms, p99 below 25 ms | Re-establish high-graphics baseline on the pinned build |
| Xenon2-b61, Mac, Living region V, 28 December | Releasing eligible CPU copies reduced reported memory from 3.2 to 2.0 GB | One trial. Bionic, relit meshes and peak pressure unverified |
| Xenon2-ofn, iPhone 14, iOS 27.2.1, a18648c and fd768dc, 30 min each | Last ten minutes improved from 48 to 58 FPS. Last three improved from 41.9 to 57.1. | Different initial temperatures. These windows do not establish the rate after 30 minutes. |
| Same flights, unplugged, 53% brightness | 32.4 and 32.9% battery per hour, extrapolated | No demonstrated energy saving. Recordings and wireless instruments consume power. |
| [Repeated cool runs](../README.md#L257) over five regions | Differences up to 1.4 FPS and 2.5% for the fastest tenth | Repeat small differences. The chip can slow as headroom grows. |

## Targets and decisions

| Metric | Proposed target | How to use it |
| --- | --- | --- |
| M4 Pro, high, 1920 × 1080 | Stable 60 FPS and p99 ≤ 25 ms | Protect demonstrated delivery on a quiet machine |
| iPhone 14, automatic | ≥ 55 FPS sustained average and ≥ 55 FPS after 30 min | Measure active play across the flight and a separate post-30-minute segment |
| Memory over repeated flights and world switches | No sustained growth after warmup | Require a stable plateau, including after returning to Title |
| Peak memory | Mac below 2 GB and phone below 1.5 GB | Feasibility goals pending representative trials |
| iPhone battery | Below 25% per hour | Optimization goal, requiring extended unplugged measurement |

Track latency from input to simulation and from input to visible response separately. Record launch to first feedback, interactive title, world readiness, playable flight and region transition. Record distributions and worst cases before proposing absolute limits. Keep unavailable data marked unknown.

## Comparison protocol

1. Pin source, build, assets, device alias, OS, window, graphics, seed or scenario, kit, duration, refresh policy, thermal start and tool version. Keep device identifiers local and out of shared reports. Separate installed builds of unknown provenance. Retain old and new binaries with their matching assets.
2. Alternate variants and repeat identical controls. Exclude rounds with a quality change, interrupted playback, incompatible thermal history or insufficient frames. [measure.py](../tools/measure.py) stops the entire comparison on a logged quality change or fewer than 100 usable frames. Repeat all variants together. Keep the game’s info logs enabled when collecting samples for `--read`. Avoid timing with screenshots, builds or other GPU work running.
3. For the Mac compare GPU median and fastest quarter alongside delivered frames, p99, actual maximum and peak memory. A percentile is not a maximum. Collect timing samples only on request or in a bounded window. Keep CPU and presentation waits separate from GPU time.
4. For a cool phone use [phone.py](../tools/phone.py) only with permission. The script ends the running game. Rest **at least three minutes before every flight** and wait longer if warm. The terminal and report use the same local device alias, model, OS, duration and rest checks. Both builds must be identified, and thermal state must be nominal at the start of every shared region. Historical runs without an alias remain viewable individually. The script retries a flight with fewer than 100 usable frames, a logged quality change or more than one missing second of samples. Compare FPS first and fastest tenth only at comparable delivery. The report counts regions at 58 FPS or above.
5. Separately run uninterrupted play for 30 minutes plus a follow-up segment. Record active, menu, last-ten-minute and post-30-minute rates, thermal transitions and resolution. Use Metal frame intervals. Check late handover without `--shots`. For energy use an extended unplugged trace with matched brightness, battery range, connectivity and ambient conditions. Document measurement overhead.
6. Retain commands, samples, variation, pictures and the adoption or rejection rationale in the relevant Bead. A controlled increase of 5% in GPU time, median frame time, peak memory or installed size, 10% in p99 or startup, or a 3 FPS sustained phone loss prompts investigation. Repeat above the observed noise floor. Block release on a reproducible unexplained regression. Mac GPU timing may vary by a fifth under load.

## Where to spend resources

[Art](../src/art.rs) releases texture pixels after mip generation and preserves shot meshes read by `relight`. Exercise Bionic accents, previews, both worlds and repeated transitions. Evaluate loading one world next. Stream regions only if measured savings justify latency and stutter. Under memory pressure release unused data and rebuildable caches first. Retain the current flight and assets needed for the next frame.

[Music](../src/audio.rs) now builds the 31 labels once. [Menu navigation](../src/setup.rs) counts five rows on the stack. [Frame summaries](testing.md#local-timing-reports) allocate samples only for timed runs. Compare allocations before considering pooling, custom allocation, spatial indexing, unsafe shortcuts or additional serialization of systems.

[Quality selection](../src/heat.rs) shares one policy for startup and later changes. Reduce environment cost, shadows, decorative debris, world resolution and expensive materials in that preferred order, adjusting from measurements. Preserve projectile silhouettes, telegraphs, ship, heat, hit feedback and readable UI at native interface resolution. Keep intentional differences between high and fast water and inspect The Red Mains after engine upgrades. Compare automatic mode with a lower-cap experiment before exposing a battery option. Automatic stays the default.

For each new content set measure visible triangles, material slots, decoded texture and audio memory, installed size, draws, shadow and transparency costs, entity counts, simultaneous effects, peak memory and transition time against a comparable existing set. Record numeric budgets once calibrated and justify exceptions with paired evidence.
