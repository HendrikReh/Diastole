# Diastole modernization

**Planning baseline · d67e4f6 · 30 December 2026 · Beads Xenon2-4n9**

Preserve the feel of both campaigns while making a flight reproducible without a display. The first release risk is lost or misattributed player progress. Start with the four flight defects below. The simulation changes can follow once those behaviours have regression coverage.

This is an approved design. The current game uses variable frame time and text saves. The autopilot can fly with or without a display. A measurement goal, proposed command or target operating system in this plan describes future work.

| Reader | Reference |
| --- | --- |
| Reviewing the evidence | [Assessment](#assessment) and [performance evidence](performance.md) |
| Changing a game rule | [Simulation and player contracts](architecture.md) |
| Changing storage, platforms or distribution | [Compatibility and release policy](compatibility.md) |
| Verifying a change | [Local verification](testing.md) |
| Looking up a decision | [Ten architecture records](decisions/README.md) and [all 104 answers](decisions/index.md) |

## First implementation

The first changes cover flight routing, pausing, assistance, [local saves](compatibility.md#profiles) and [packaging and measurement checks](testing.md#packaging-and-measurements). Phase 2 places [flight transitions, scoring and transactions](architecture.md#state-transitions) under `src/play/`. Phase 3 runs both versions of the autopilot on one [simulation schedule](architecture.md#one-simulation-update) and adds [campaign checks without a display](testing.md#campaigns-without-a-display). Phase 4 adds [shared input commands, random streams](architecture.md#reproducibility-and-timing) and [local headless recordings](testing.md#recording-a-flight). Phase 5 [retains variable updates](decisions/03.md) after the local comparison. The prototype runs only in tests. Phase 6 shares [combat resolution](architecture.md#combat-and-content) and separates five boss families. [Arena checks](testing.md#combat-and-bosses) compare the fights and previews. Phase 7 puts [region identity and content](architecture.md#content-identity) in a shared catalogue. [Historical profiles and a generated enemy variant](testing.md#content-catalogue) exercise compatibility and extension. Phase 8 [migrates older profiles](compatibility.md#profiles) and [checks interrupted upgrades](testing.md#profile-migration). Phase 9 [measures memory in both worlds](performance.md#phase-9-rendering-and-memory) and [centralizes graphics selection](decisions/08.md). The assessment below records the starting point at `d67e4f6`. Its source line numbers refer to that revision. See [local verification](testing.md#flight-and-profile-regressions) for the corresponding checks in this checkout.

## Local verification status

Phase 10 adds [offline verification tiers](testing.md#verification-tiers), a [checked flight reference](reference.md) and a [Mac rehearsal record](verification.md). The risk descriptions below refer to the planning baseline. A development rehearsal does not qualify a version for release.

## Assessment

The project already has a useful separation between rule functions and ECS systems. Text levels, procedurally generated assets, tests of content relationships, a scripted pilot and on-device measurements make incremental changes practical. Keep one Rust crate, Bevy and the existing generators. Keep hand formatting, original art, vocabulary, sound and narrative. The risky boundaries are transitions between systems that separately decide who is flying, whether a ship exists and where a score goes.

At the review baseline 148 Mac tests passed. Mac Clippy with all targets and separate iOS Clippy passed with warnings denied. The cached advisory scan dated 29 December reported no known vulnerability and one [maintenance warning](https://rustsec.org/advisories/RUSTSEC-2026-0192.html) outside the two Apple target trees. The local registry index lock was unavailable. This was a cached dependency check. The runtime evidence below comes from the existing Mac release binary in disposable profiles. It establishes behaviour, without certifying a particular release artifact.

### Flight defects

| Beads issue | Evidence at review | Regression that proves the repair |
| --- | --- | --- |
| Xenon2-4n9.2.1 | **Reproduced.** Changing Living to Bionic in Regions logged a Bionic start. A synthetic score of 367,440 went to `scores.txt` instead of `scores_bionic.txt`. [Regions](../src/regions.rs#L318) changes world without the [title's table switch](../src/ui.rs#L230). [Progress](../src/progress.rs#L30) can then infer unlocks in the wrong world. | Switch both ways, launch region I, qualify against distinct thresholds and reload each profile. Only the flight world changes. |
| Xenon2-4n9.2.4 | **Reproduced.** `--god --over won` saved 428,680 points. The [direct ending](../src/ui.rs#L382) bypasses the [Playing update](../src/play.rs#L529). **Source finding.** Free upgrades can also be taken through Equip between enabling and disabling God Mode during one pause. | Simulated victories never write. Pause, enable, buy, disable and resume. No score or unlock follows. |
| Xenon2-4n9.2.2 | **Source finding.** [Re-entry](../src/play.rs#L483) can spawn a ship before the [respawn timer](../src/play.rs#L1561) creates another. Single-player queries then stop working. | Pause repeatedly during the 1.8 s delay. Observe zero ships until expiry and one afterwards, or none after a final loss. |
| Xenon2-4n9.2.3 | **Source finding.** [Boss defeat](../src/boss.rs#L1489) is emitted after the [consumer](../src/play.rs#L455). Pausing can let the message expire while the map is held. | Suspend across several message updates on the defeat tick. The map resumes or the ending begins exactly once. |

Schedule tests reproduced both pause failures before the fixes. The world regression supplies a qualifying score independently of the CLI shortcut. Disqualifying test flights would otherwise hide the routing error.

### Other release risks

[Direct overwrites](../src/settings.rs#L317) risk truncated profiles. [Loading](../src/art.rs#L452) polls for success without a failure exit. [Packaging](../tools/ios.sh#L39) can preserve removed assets. The [Mac release check](../tools/release.sh#L11) accepts a historical changelog heading, including the already-tagged 0.3.0. Fix each locally without publishing.

The [shop](../src/shop.rs#L416) hides resale on touch and [controls](../src/controls.rs#L100) provide no equivalent intent. [Help](../pages/help.html#L37) and the [README](../README.md#L103) promise a stop after every boss, but the [last boss](../src/play.rs#L1633) goes straight to victory. The README's public-source claim also conflicts with the recorded private distribution state. The repository has since become public. The [project page](https://hendrikreh.github.io/Diastole/) distinguishes the Mac release from development builds.

## Delivery sequence

Each row describes a change boundary and the evidence needed to move on. **Beads owns live status and prerequisites.** Phase numbers describe the preferred sequence. Independent safety improvements can land earlier.

| Phase | Deliverable | Evidence for moving on |
| --- | --- | --- |
| 0 | Preserve the current executable, synthetic saves, scripts, reference pictures and performance context | Repeatable inputs, explicit uncertainty and separate known defects |
| 1 | Repair the four flight defects, save safety and release preflight | Focused failures reproduced and passing on the corrected paths |
| 2 | Give lifecycle, eligibility and economy explicit owners | Suspensions, simultaneous deaths and trades resolve once |
| 3 | Separate simulation from optional presentation | Same gameplay state with and without a renderer |
| 4 | Normalize inputs, isolate random streams and record runs | Same-build playback through both campaigns |
| 5 | Compare bounded 60 Hz simulation with existing timing | Recorded adopt or retain decision based on device and gameplay evidence |
| 6 | Unify damage and extract one boss family at a time | Weapon matrix and every arena verified after each extraction |
| 7 | Introduce permanent keys and validated content sets | Reordering a fixture preserves behaviour and historical identity |
| 8 | Migrate profiles using fixtures, stable keys and safe writes | Interrupted migration recovers and a second pass is harmless |
| 9 | Reduce retained data and evaluate rendering policy | Before and after traces with visual review, including a hot phone |
| 10 | Verify documentation, support and local release integrity | Clean rehearsal, scope of support and outstanding limits recorded |

### Dependencies that determine order

```mermaid
flowchart TD
    A[Flight reference] --> B[Lifecycle]
    C[Respawn and defeat fixes] --> B
    D[Score and assistance fixes] --> E[Eligibility]
    B --> F[Economy]
    E --> F
    B --> G[Simulation phases]
    E --> G
    F --> H[Headless runner]
    G --> H
    G --> I[Inputs and random streams]
    H --> J[Developer playback]
    I --> J
    J --> K[Campaign checks]
    K --> L[Timing experiment]
    K --> M[Damage and boss families]
    N[Historical fixtures] --> O[Stable keys]
    O --> P[Region catalogue]
    O --> Q[Profile migration]
    E --> Q
    R[Safe writes] --> Q
    S[Comparable measurements] --> L
    S --> T[Loading and thermal experiments]
```

This diagram condenses the main paths. In particular the timing experiment can be declined without delaying combat work. The memory experiment needs the CPU-copy results in Xenon2-b61. Start the catalogue with identity mappings independent of combat, then coordinate edits to `boss.rs`. Avoid concurrent ownership of `play.rs` during lifecycle work, `scores.rs` during migration or `tools/ios.sh` during packaging changes.

```sh
bd show Xenon2-4n9
bd ready --label modernization --exclude-type epic --limit 0
bd graph --open Xenon2-4n9.2
bd dep cycles
```

### Existing work and scope

Xenon2-c15 retains ambiguous findings such as the aimed fan. Confirm intent before adjusting it. Recheck old touch reports against the newer menus. Xenon2-b7u retains unrelated duplication. Xenon2-ofn holds thermal measurements. Xenon2-8ro owns mobile distribution and its existing children retain their acceptance criteria. The first production target is the local M4 Pro Mac. The first mobile target is iPhone, with packaging still pending under Xenon2-8ro.5. Xenon2-7nl.39 retains future modes. Do not treat already shipped gifts, ships or Nerve as missing.

Keep major content, multiplayer, public replays, daily challenges, flight checkpoints, executable mods and new operating systems outside this work. Accessibility and verified defect corrections remain in scope. No changes to balance, artwork, language or sound without a separate deliberate decision.

### Milestones and completion

Provisional milestones are 0.3.x for urgent repairs if needed, 0.4 for reliable transitions, 0.5 for reproducible simulation, 0.6 for content, combat and storage, 0.7 for resources, 0.8 for mobile usability, 0.9 for compatibility rehearsal and 1.0 for a supported public release. Choose actual versions at release time.

Close the modernization epic when both campaigns reproduce headlessly, critical transitions have regression tests, released profiles remain readable, a contributor can extend a representative content set from the guide, platform assumptions are isolated, measured targets hold on supported hardware and a local release rehearsal verifies privacy and artifact provenance. Record any unverified device or unresolved regression explicitly. An optional experiment may conclude with evidence for preserving the current design.
