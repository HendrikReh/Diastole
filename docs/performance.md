# Performance evidence and budgets

[Modernization plan](modernization.md) · [Verification](testing.md)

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
