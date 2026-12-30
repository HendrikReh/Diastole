# Performance evidence and budgets

[Modernization plan](modernization.md) · [Verification](testing.md)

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

These are historical observations from the repository and local Beads. No device or GPU benchmark was run for this plan.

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

Start with the retained images and meshes in [art.rs](../src/art.rs#L346). Finish mip generation before releasing CPU data and preserve meshes read by `relight`. Exercise Bionic accents, previews, both worlds and repeated transitions. Evaluate loading one world next. Stream regions only if measured savings justify latency and stutter. Under memory pressure release unused data and rebuildable caches first. Retain the current flight and assets needed for the next frame.

Cache the immutable music catalogue instead of parsing all levels for [a menu count](../src/setup.rs#L209). Bound ordinary frame sampling. Compare allocations before considering pooling, custom allocation, spatial indexing, unsafe shortcuts or additional serialization of systems.

Centralize quality selection. Reduce environment cost, shadows, decorative debris, world resolution and expensive materials in that preferred order, adjusting from measurements. Preserve projectile silhouettes, telegraphs, ship, heat, hit feedback and readable UI at native interface resolution. Keep intentional differences between high and fast water and inspect The Red Mains after engine upgrades. Compare automatic mode with a lower-cap experiment before exposing a battery option. Automatic stays the default.

For each new content set measure visible triangles, material slots, decoded texture and audio memory, installed size, draws, shadow and transparency costs, entity counts, simultaneous effects, peak memory and transition time against a comparable existing set. Record numeric budgets once calibrated and justify exceptions with paired evidence.
