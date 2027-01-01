# Flight architecture

[Modernization plan](modernization.md) · [Decision records](decisions/README.md)

These are target contracts for a gradual migration. Today [main.rs](../src/main.rs) assembles one Bevy application. [Run](../src/play.rs) holds flight data, [design.rs](../src/design.rs) holds testable rules and [Screen](../src/main.rs#L67) gates systems. Keep the application and existing level format. Move responsibilities where an invariant needs an owner.

## Boundaries

| Owner | Reads and writes | Boundary to enforce |
| --- | --- | --- |
| Rules | Domain values and math, pure decisions about damage, paths, economy and rewards | No window, clock service, asset handles or file access |
| Content | Immutable definitions indexed by stable keys | Validate references once. Keep mutable flight data elsewhere. |
| Simulation | ECS positions, movement, collisions, identity, commands, seed streams and lifecycle | Same systems in a minimal test app and the rendered game |
| Input adapters | Device events, touch gestures, autopilot or recorded inputs | Emit logical actions. Menu navigation remains separate. |
| Presentation | Snapshots, optional children, effects, music, messages and HUD | A missing mesh, lamp or sound cannot suppress a hit or award |
| Storage | Validated snapshots and release-specific readers | Explicit writes at domain transitions. No filesystem dependency in rule tests. |
| Platform | Window, thermal state, clipboard, lifecycle and presentation capabilities | Narrow safe interfaces. Audit native assumptions on upgrades. |

Use private fields for eligibility, prices, rewards and state transitions. Group identity, player, equipment, economy, scoring, eligibility, region and encounter inside the flight first. Split resources where measured scheduling or borrowing needs justify it. Use module visibility, import checks where practical and a no-renderer construction test. A simulation may use ECS math and transforms while remaining independent of visual bundles.

## From loading to the first picture

[Art](../src/art.rs) waits for scenes, textures, shots, fragments and their dependencies. Pending assets can take as long as needed. Failed loads stay on a recovery message and log the asset key. An unattended run requests an error exit. Textures need their pixels until the mip chain is built. Only shot models keep mesh data for repeated changes to vertex colours. Models in the other world stay available for the title and region previews.

[Graphics policy](../src/heat.rs) chooses the starting quality and handles settings, late frames and heat. [The scene](../src/scene.rs) applies that choice, including removing the passes brought in by contact shadows. Touch rendering has cheaper materials, one shadow map and a smaller world target under a full-resolution interface. [ADR 08](decisions/08.md) records the platform defaults.

## One simulation update

1. Sample input and consume each edge once. Keep held buttons separate from presses. Preserve accumulated pointer movement across ticks.
2. Apply validated commands, then advance player and world clocks.
3. Move actors and projectiles, run behaviours, then detect contacts.
4. Resolve armour and damage, followed by deaths, points and drops.
5. Apply encounter and region transitions, then emit optional feedback.

[The shared schedule](../src/simulation.rs) orders input before the clock in `PreUpdate`. In `Update` the order is `Commands`, `Movement`, `Contacts`, `Damage`, `Deaths` and `Encounters`. Each phase sees the previous phase’s deferred entity changes. `PostUpdate` resolves `Progression` before `Feedback`.

The phase names describe the current passes. Weapon systems still resolve some hits as they move. The laser and bomb act before scrolling. Bosses act after ordinary deaths so that losing a part changes the same tick’s attack. A beam hit from that pass waits for the next active damage pass. Each contact resolves immediately through the shared combat rules. An earlier kill can change the next weapon’s target in the same update.

`Pending<T>` has a single consumer for hits, deaths, wave cuts, boss requests and defeated bosses. A pause keeps pending hits. A fresh launch discards hits from the previous ship, and leaving Regions discards pending previews. A sound, flash or toast can expire without changing the outcome.

The window adds [presentation](../src/play/presentation.rs). An observer attaches each actor’s requested appearance. The headless app never installs the observer, loads art or opens a device. Transforms, colliders, weapons and boss pieces remain in the simulation. A spitter can fire without a glowing charge, a lure can bite without its jaws and a ship can use barbs without a hull model.

## State transitions

| Event | Required outcome |
| --- | --- |
| Enter a region | Spawn once and begin scrolling. Retain the flight world and starting region. |
| Lose a ship | Remove the player, decrement once and enter respawn or elimination. Only the respawn owner may recreate the ship. |
| Pause, lose focus or visit Settings and Equip | Freeze cooldowns, movement, pickup expiry, breath, shield heat, Nerve, invulnerability, respawn and encounter timers. Menu time and appropriate audio may continue. |
| Resume | Return to the suspended state. Opening a menu cannot reset a fight, timer or player. |
| Defeat a guardian | Clear the hold and award its drops once, even across a pause. |
| Defeat a regional boss | Record eligible completion and rewards once. With ships remaining, proceed through the gift, shop and next region. |
| Defeat the final boss | Go directly to victory. The boss objective wins a simultaneous final loss. |
| Lose the last ship on a nonfinal boss kill | Preserve eligible boss credit and rewards. End the flight after credit. Skip the gift and shop. Test this case separately. |

[The lifecycle](../src/play/lifecycle.rs) tracks ship and encounter states independently. The combat schedule resolves losses and advances existing timers. After boss systems run, `defeat` accepts a matching defeat once, then `route` checks the destination. A pending pause leaves it available on resume. Only leaving the shop after a completed region resets the ship for a new launch.

Ship control and encounter phase are independent. The player can be respawning during a boss fight. A menu overlays both. An invulnerable preview in Regions is a presentation context and cannot affect a real flight.

## Scores and progress

Bind the destination table to the flight world at launch. Carry the world through qualification, name entry, saving and restart. The world shown by a menu or preview cannot change that identity. Qualification includes giving up and every direct ending.

| Condition | Enter scores | Earn progress |
| --- | --- | --- |
| Ordinary flight from I, including Regions | Yes | Yes |
| Ordinary flight from a later unlocked region | No | Yes |
| God Mode at any point, including while paused | No | No |
| Menu demonstration, CLI demo, bold pilot or automated test flight | No | No |
| Forced win or loss, skipped encounter, artificial equipment, gifts, nectar or forced locked ship | No | No |
| Normal accessibility options | Unchanged | Unchanged |

Classify assistance when constructing the flight and permanently record any subsequent disqualification at the point of use. Keep the reason for the ending screen. A player choosing an unlocked ship differs from a test override. Normal later starts may receive the standard region equipment. Test automation uses disposable storage. Keep the CLI demo's existing guarantee of no player file reads or writes.

Award points at the current speed with the existing Nerve and nature multipliers. Nectar is never multiplied. [Run](../src/play/eligibility.rs) tracks current, lowest and highest speed during active play. A single speed keeps its percentage. Zero represents MIXED SPEED in memory and in the old text tables. [JSON scores](compatibility.md#profiles) store that case as `"mixed"`. The score itself is unchanged. Previously earned points stay fixed. [Purchases and refunds](../src/play/economy.rs) validate the visit, stock, price and capacity together. Each paid level has a receipt for this flight. Starting equipment, capsule levels and free purchases have none. A sale consumes just the highest level and its receipt. Equip may change precisely what was purchased. It cannot reset unrelated cooldowns or provide a refund for free equipment.

## Reproducibility and timing

Keyboard, pointer, gamepad, touch and autopilot adapters produce the same [flight intent](../src/input.rs). After input sampling, the buffer retains held direction, firing and breath, sums pointer travel and counts bomb and shield edges separately. Each active update consumes the accumulated travel and at most one press per action. Sampling outside flight clears the buffer. Menu actions stay in the adapters.

[Each flight](../src/play/random.rs) derives encounter, reward, gift, boss and pilot streams from one seed in a fixed order. Global draws vary appearances and sounds. Enemies receive their order when the flight creates them, before insertion into the world. Competing hits, homing targets, simultaneous deaths and pickups use gameplay order or spatial ties. The pilot orders nearby threats before adding penalties. Ordinary hostile shots need ordering for damage only when they hit.

[Recordings](../src/replay.rs) identify the executable, platform, parsed levels, format and simulation version. The runner restores the setup, advances time by the recorded nanoseconds and supplies the recorded actions. Choices refer to offered cards and shop stock. The usual transaction rules still apply. The pilot stream advances for each gift even during playback so the next checkpoint compares like states.

The first update, each screen change and every 120th update compare command history and a sample of gameplay state. This includes both clocks, ship motion and supplies, scores, gifts, random streams, enemies, shots and pickups. Entity handles, presentation, paths and device identifiers stay out. A mismatch identifies the first affected checkpoint. These checks support local debugging with one executable and platform. They provide no authentication or cross-build compatibility.

Keep the current variable update in the game. The [test driver](../src/headless/timing.rs) evaluates 60 simulation ticks per game second and interpolates visual transforms only. Preserve `Clock.real` as speed-adjusted player time and `Clock.dt` as world time including breath and hush. At 200% this may cost 120 ticks per wall second. Bound catch-up, account for discarded excess delay and pause on significant interruptions. Do not spend a long suspension as one oversized collision step. See [timing evidence](performance.md#phase-5-timing-decision) and [ADR 03](decisions/03.md) for the adoption criteria.

## Combat and content

[Flight](../src/play.rs) and [grafts](../src/arms.rs) find contacts. [Combat](../src/play/combat.rs) applies each attack, keeping the first lethal hit on the enemy. The death pass visits those enemies in spawn order, pays out once through `Run::earn`, handles healing and drops, and passes the cause to the defeat queue. The ship takes incoming hits in the damage pass. A bursting shield still absorbs its last hit. Crushing bypasses the shield and invulnerability.

A hornet can strike the same living target directly and with its splash. A bomb remembers a target only after it deals damage. The laser stops at the nearest active block and can still burn a gun rooted there. A closed valve has its own burst in each world. Flash duration and the dark interval that follows affect only what the player sees.

[Boss direction](../src/boss.rs) advances the entrance, course, exposure and fury before dispatching to [matron](../src/boss/matron.rs), [wheel](../src/boss/wheel.rs), [lidded](../src/boss/lidded.rs), [chain](../src/boss/chain.rs) or [striker](../src/boss/striker.rs). All pieces start each pose with the same arrival protection. Families add their own core protection and choose when to fire. Shared fans take explicit angles and a separate aiming point. The wheel extends one side of its fan in later regions. The chain aims from its head and fires farther forward. Rings leave regular gaps where specified.

## Content identity

[The catalogue](../src/catalogue.rs) holds the two routes in flight order. Resolve a position through `world.region(index)`. The returned record supplies the compiled level, overview text, wall and gun models, wall shot, drop, music and covers. `RegionId` selects scenery and ship unlocks. `BossId` selects the [cast, models, health, limbs and shot](../src/boss/cast.rs) and the [major attack](../src/boss.rs). Both final bosses have explicit rotations.

Keep four meanings separate when changing a route.

| Value | What follows it |
| --- | --- |
| Route position | Next region, displayed numeral, difficulty, starting kit and branch hook |
| Land key | Progress file, recording start and generated names |
| Historical score code | Region where a flight ended in that world's table. The Trench uses 8 and victory uses 7 |
| Historical slot | Original unlock order for legacy scores, spoken lines, scenery seed, projectile appearance, lights and effects |

Keep existing land keys, slots and codes when moving or retitling a region. Allocate new values for additions. Preserve the [compatibility witnesses](../src/catalogue/tests.rs). Existing victory records cover seven Living and six Bionic regions. The [versioned profile readers](compatibility.md#profiles) resolve historical places to land keys and import unlocks once when no region history exists.

The [level grammar](../assets/levels/README.md) stays the same. A wave resolves a flier name to a behaviour and a bionic model. The same kind can carry another model without changing movement, damage, firing or scoring. Ships, upgrades, enemies and gifts have explicit keys independent of display text. Rules remain compiled Rust. The [extension exercise](testing.md#content-catalogue) adds one model and plays a wave in a disposable source copy.
