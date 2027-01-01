# Compatibility, privacy and distribution

[Modernization plan](modernization.md) · [Verification](testing.md)

## Profiles

On the Mac, quit the game and copy the whole `~/Library/Application Support/Diastole` folder before making changes. The first regular launch imports older files. The command-line demo and headless flights skip the profile entirely.

| Live file | Version 1 contents | Legacy source retained |
| --- | --- | --- |
| `settings.txt` | A `version = 1` line and editable settings. Unknown settings keep their defaults. | The original readable file is retained as `settings.txt.legacy`. A partially readable original is preserved with a `.damaged` suffix. |
| `scores.json` | World `living` and up to ten scores | `scores.txt`, or the single `best.txt` if the table is absent |
| `scores_bionic.json` | World `bionic` and up to ten scores | `scores_bionic.txt` |
| `regions.json` | A `finished` list of unique world and region pairs | `regions.txt`, including an explicitly empty history |

[The score reader](../src/scores/profile.rs) checks the world and each entry. A score stores the name, positive point total, land key or `freed`, ship key, old-rules flag and speed. A speed is a selectable percentage or the string `"mixed"`. The text importer understands the historical ship signs, pre-Nerve scores and zero for mixed speed. Ties keep their previous order. A blank name is possible before name entry finishes.

Living score codes 1–5, 8 and 6 follow today's route. The Trench uses 8. Bionic codes are 1–6. Code 7 means victory in either world. The [catalogue](../src/catalogue.rs) resolves codes within the recorded world. An unknown code cannot become a victory. Display names have no role in resolving regions.

[Progress](../src/progress.rs) is independent of qualification. If neither a current history nor a legacy history exists, the importer can reconstruct progress from named legacy flights using historical slots. Built-in names are excluded. Recording that result, even an empty list, ends reconstruction. Editing a leaderboard cannot grant a ship. A world switch or a missing score never removes an explicit unlock.

### Recovery after an interruption

[Local storage](../src/storage.rs) checks each file separately. A temporary file beside its destination is flushed, synced, read back and renamed. A sound prior file goes through the same procedure first as `.bak`. The game retries missing conversions on restart and keeps completed ones. Unsupported versions are read-only, including during backup rotation. The game reports damaged data or a failed save without printing personal paths or score names.

Valid entries in a partially readable file survive. The next replacement preserves those original bytes under a unique name ending in `.damaged`. For an absent or unusable primary, a sound backup can restore the file. Structurally broken JSON requires a backup for automatic recovery. Read errors and files larger than 64 KiB prevent replacement. If recovery fails, keep the originals and restore verified files from a copy with the game closed. To read a newer version use a build that supports it.

The [released profile fixtures](../src/scores/fixtures.rs) cover the four-column tables and settings in v0.1.0 and v0.2.0, v0.3.0's ship signs and two tables, and the earlier single best score. [Restart tests](testing.md#profile-migration) exercise interrupted writes and recovery.

**Ambiguous scores.** Older records lack proof of the originating world. Keep them in their recorded table. To recover a known error, quit the game, copy the complete profile, then compare the affected files with a trusted earlier backup in a scratch profile. Restore only verified data with the player's agreement. Preserve the current copy and explain which later entries would be lost. Without independent evidence leave the records untouched. On iPhone avoid deleting the app as a recovery step.

Full unfinished-flight restoration is deferred. Developer recordings are versioned test inputs, with no promise of playback across incompatible builds. Released player data remains readable across upgrades.

## Supported experience

| Target | Policy and evidence needed |
| --- | --- |
| Apple silicon Mac | Keep wide and full-screen behaviour. Validate 16:9, 16:10 and ultrawide with identical playable boundaries. The first production release prioritizes this M4 Pro Mac with 64 GiB. M1 with 8 GB in fast mode is a candidate floor. |
| macOS 13 and iOS 17 | Declared packaging minima at review. Check actual deployment targets, dependencies, native startup and return from background. Advertise only verified support. |
| iPhone landscape | First mobile distribution target. iPhone 14 is the performance reference. Exercise the smallest layout, oldest compatible physical device and recent hardware separately. |
| iPad | Experimental until layouts, orientations, controls, performance and screenshots have separate evidence. [The package](../tools/ios.sh) declares the iPhone family alone, so an iPad runs it as an iPhone app. |
| Other targets | Portrait phone play, Intel Mac, Windows, Linux and Android are outside the current scope. Phone controller support is a separate enhancement. |

Across platforms preserve the 44 × 26 field, spawn concealment and collision geometry. Wide margins must not reveal extra threats early. Match rules, scoring, equipment, progression and difficulty. Adjust input, safe areas, font sizes, contrast and controls for the device. Exercise every menu and essential action by touch, including a distinct resale action, with no keyboard-only instructions.

Offer independent adjustments for shake, flashes, decorative particles, background motion and intense bursts where useful. Test reduced intensity with audio muted. Confirm attack warnings, hits, purchases, unlocks and shield temperature with shapes, fill or text alongside colour. Preserve eligibility and gameplay timing. Verify with a physical phone before claiming support.

## Native integration

Keep unsafe calls behind small safe platform interfaces. Record the thread, object lifetime, ABI, expected runtime names and fallback for each call. Review these assumptions at each operating-system, Bevy or winit upgrade.

| Existing constraint | Verification before changing it |
| --- | --- |
| [Scene creation](../src/stage.rs) must occur before drawing can begin | Test first and repeated warm starts, background reconnection and safe margins. Inspect actual orientation separately from rotated capture output in Xenon2-zco. Retire the workaround only after native support is verified. |
| [Late presentation](../src/handover.rs) avoids borrowing a display image too early | Check actual frame intervals on hardware without screenshots. Ensure the final camera fills the picture after resizing or thermal changes. |
| [Window lifetime](../src/platform.rs) avoids a shutdown deadlock | Repeatedly quit a real window and check process termination before removing the lifetime workaround. |
| Thermal state, clipboard and browser calls | Verify supported API types, main-thread access where required, user-initiated copy or link and a useful failure message. |

[Platform calls](../src/platform.rs) read thermal state and OS versions from the process on iOS. The returned version uses three pointer-sized signed integers. On Mac a missing or malformed plist yields only the OS name. Clipboard writes and links on iOS require a main-thread system and an owned string. A link goes to the system, which opens the browser, so the game opens no connection. Bevy handles the Mac clipboard. Review freezes the two displayed lines until Copy Report or exit. The Mac window handle is held until process exit so the render thread cannot become responsible for final window teardown.

[Scene startup](../src/stage.rs) depends on the UIKit main thread, the `WinitUIWindow` runtime name, the window initializer ABI and an implementation distinct from the view initializer. UIKit keeps the reconnect observer block. Unrelated windows use the original initializer. A new scene can arrive after startup, so the existing window may need reattachment. [Margins](../src/touch.rs) borrow the current winit window only on the main thread, using a minimum inset until it has landscape dimensions. [Late presentation](../src/handover.rs) copies the complete final picture in the render schedule. Normal screenshot capture bypasses that path. Recheck each assumption when the SDK, winit or Bevy changes. See the [actual verification scope](verification.md).

## Offline operation and releases

The game requires no account, ads, analytics, telemetry, remote configuration, downloaded content, automatic reporting or network-dependent play. Any exception requires a new decision, review of actual behaviour and updated disclosures. Compare [About](../src/about.rs), [privacy page](../pages/privacy.html), [manifest](../tools/ios/PrivacyInfo.xcprivacy) and packaging declarations. A list of dependency names cannot prove absence of network behaviour.

Keep diagnostics local, opt-in and inspectable. The current report includes game, system and engine versions, physical window dimensions, the selected graphics setting and controller count. Review any proposed new field separately. Exclude player names, scores, private paths, device or account identifiers, custom personal labels and unrelated settings. Test with synthetic sensitive data.

Review production dependencies for maintenance, licences, advisories, transitive cost, build time, binary size, native and unsafe code, privacy and alternatives already present. Check actual Apple-target trees, freshness of the advisory database and relevant system APIs. Apply proportionate review to test-only tools.

For distribution, verify the clean revision, intended version increment, unused release version, corresponding changelog and fresh staging directory. Resolve the actual Cargo output, include only expected assets, notices and licences, and reject stale files and overwrites. Record build number, commit, compiler and SDK, lockfile, architecture, generator versions, asset manifest, packaging environment and artifact checksums. Compare unsigned inputs separately from signatures.

Keep compilation, development packaging, local archive preparation, account changes, signing for distribution, notarization, upload and publication distinct. Local verification must stop before any external action. A device installation or physical run, any provisioning change, distribution signing, notarization, upload, publication or deployment needs explicit authorization. A local archive may use existing credentials only. Use [the local checks](testing.md#packaging-and-measurements) for a rehearsal. Running `./tools/release.sh` without `--check` contacts Apple. Run game checks locally. Pushing changes to `pages/` or the Pages workflow on main publishes the public site through GitHub Pages.
