# Compatibility, privacy and distribution

[Modernization plan](modernization.md) · [Verification](testing.md)

## Profiles

[Local storage](../src/storage.rs) keeps the existing text formats for settings, progress and the two score tables. A save writes and verifies a temporary file beside its destination, then renames it into place. A previous readable copy goes through the same procedure first, with `.bak` added to the name. The first save has no prior copy. Each file is replaced independently.

On load, a partially readable file keeps its usable records. If the file is absent or unusable, the reader tries the backup. A later write preserves damaged bytes separately in a file ending in `.damaged`. Read errors and files larger than 64 KiB stop replacement. The game reports recovery, unreadable data and failed saves on screen. Copy the whole folder before trying a manual repair, including any backup and damaged files.

The current readers cannot detect every truncation that still looks like valid text. The following contract also covers the later schema migration.

1. Parse into validated domain data with explicit limits on sizes, counts, identifiers and numeric ranges. Preserve tolerant handling of unknown settings and valid rows of a damaged file. Treat unsupported newer versions as read-only.
2. Write a temporary file in the same directory. Check all writes, flush, sync as supported, read back and validate. Retain a known-good prior version before atomic replacement. Never rotate damaged contents over the last good copy.
3. On failure preserve the original evidence. Try the known-good version and recover valid records. Report meaningful loss or failure to save in plain language. Avoid silently replacing unreadable data with defaults.
4. Introduce explicit schema versions for human-readable settings and JSON scores and progress. Keep synthetic fixtures derived from every released format, including `best.txt`, pre-Nerve scores, ship signs, both worlds, partial records and mixed speeds. Migrate idempotently. Keep originals until successful conversion is verified, including after a restart.

Existing Living codes 1–5, 8 and 6 are in flight order. Code 7 means victory. Preserve [historical numbering and land keys](../src/catalogue.rs) and the [victory code](../src/scores.rs). Limit score-derived reconstruction to appropriate legacy imports and exclude built-in scores. Preserve legitimate progress when no score qualified. Reordering a region cannot reinterpret a previous victory.

[Synthetic profiles](../src/scores/fixtures.rs) exercise the earlier `best.txt` value, the four-column tables and settings in v0.1.0 and v0.2.0, and v0.3.0's ship signs and two tables. [Progress checks](../src/progress.rs) cover independent region history. An unrecognised JSON document exercises rejection by the legacy score parser. Versioned migration and read-only handling of newer profiles belong to Phase 8.

**Ambiguous scores.** Older records lack proof of the originating world. Keep them in their recorded table. To recover a known error, quit the game, copy the complete profile, then compare the affected files with a trusted earlier backup in a scratch profile. Restore only verified data with the player's agreement. Preserve the current copy and explain which later entries would be lost. Without independent evidence leave the records untouched. On iPhone avoid deleting the app as a recovery step.

Full unfinished-flight restoration is deferred. Developer recordings are versioned test inputs, with no promise of playback across incompatible builds. Released player data remains readable across upgrades.

## Supported experience

| Target | Policy and evidence needed |
| --- | --- |
| Apple silicon Mac | Keep wide and full-screen behaviour. Validate 16:9, 16:10 and ultrawide with identical playable boundaries. M4 Pro is the reference. M1 with 8 GB in fast mode is a candidate floor. |
| macOS 13 and iOS 17 | Declared packaging minima at review. Check actual deployment targets, dependencies, native startup and return from background. Advertise only verified support. |
| iPhone landscape | First mobile distribution target. iPhone 14 is the performance reference. Exercise the smallest layout, oldest compatible physical device and recent hardware separately. |
| iPad | Experimental until layouts, orientations, controls, performance and screenshots have separate evidence. [The current package](../tools/ios.sh#L98) still declares both families. Xenon2-8ro.5 covers the change. |
| Other targets | Portrait phone play, Intel Mac, Windows, Linux and Android are outside the current scope. Phone controller support is a separate enhancement. |

Across platforms preserve the 44 × 26 field, spawn concealment and collision geometry. Wide margins must not reveal extra threats early. Match rules, scoring, equipment, progression and difficulty. Adjust input, safe areas, font sizes, contrast and controls for the device. Exercise every menu and essential action by touch, including a distinct resale action, with no keyboard-only instructions.

Offer independent adjustments for shake, flashes, decorative particles, background motion and intense bursts where useful. Test reduced intensity with audio muted. Confirm attack warnings, hits, purchases, unlocks and shield temperature with shapes, fill or text alongside colour. Preserve eligibility and gameplay timing. Verify with a physical phone before claiming support.

## Native integration

Keep unsafe calls behind small safe platform interfaces. Record the thread, object lifetime, ABI, expected runtime names and fallback for each call. Review these assumptions at each operating-system, Bevy or winit upgrade.

| Existing constraint | Verification before changing it |
| --- | --- |
| [Scene creation](../src/stage.rs) must occur before drawing can begin | Test first and repeated warm starts, background reconnection and safe margins. Inspect actual orientation separately from rotated capture output in Xenon2-zco. Retire the workaround only after native support is verified. |
| [Late presentation](../src/handover.rs) avoids borrowing a display image too early | Check actual frame intervals on hardware without screenshots. Ensure the final camera fills the picture after resizing or thermal changes. |
| [Window lifetime](../src/main.rs#L322) avoids a shutdown deadlock | Repeatedly quit a real window and check process termination before removing the lifetime workaround. |
| Thermal state and clipboard calls | Verify supported API types, main-thread access where required, user-initiated copy and a useful failure message. |

## Offline operation and releases

The game requires no account, ads, analytics, telemetry, remote configuration, downloaded content, automatic reporting or network-dependent play. Any exception requires a new decision, review of actual behaviour and updated disclosures. Compare [About](../src/about.rs), [privacy page](../pages/privacy.html), [manifest](../tools/ios/PrivacyInfo.xcprivacy) and packaging declarations. A list of dependency names cannot prove absence of network behaviour.

Keep diagnostics local, opt-in and inspectable. Include versions, graphics and display facts, relevant configuration, error categories, performance summaries and an optional reproduction seed. Exclude player names, scores, private paths, device or account identifiers, custom personal labels and unrelated settings. Test with synthetic sensitive data.

Review production dependencies for maintenance, licences, advisories, transitive cost, build time, binary size, native and unsafe code, privacy and alternatives already present. Check actual Apple-target trees, freshness of the advisory database and relevant system APIs. Apply proportionate review to test-only tools.

For distribution, verify the clean revision, intended version increment, unused release version, corresponding changelog and fresh staging directory. Resolve the actual Cargo output, include only expected assets, notices and licences, and reject stale files and overwrites. Record build number, commit, compiler and SDK, lockfile, architecture, generator versions, asset manifest, packaging environment and artifact checksums. Compare unsigned inputs separately from signatures.

Keep compilation, development packaging, local archive preparation, account changes, signing for distribution, notarization, upload and publication distinct. Local verification must stop before any external action. A device installation or physical run, any provisioning change, distribution signing, notarization, upload, publication or deployment needs explicit authorization. A local archive may use existing credentials only. Use [the local checks](testing.md#packaging-and-measurements) for a rehearsal. Running `./tools/release.sh` without `--check` contacts Apple. Keep GitHub CI and website deployment off.
