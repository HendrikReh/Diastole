# Mac rehearsal · 31 December 2026

[Local commands](testing.md#verification-tiers) · [Player guide](../README.md#play) · [Support and recovery](compatibility.md) · [Release decisions](decisions/10.md)

The priority machine is an M4 Pro with 64 GiB, Mac16,11, macOS 27.3. These checks cover Phase 10 development changes based on `6d32ac9`. The app version is still 0.3.0, already tagged. A production candidate requires a separate clean revision and unused version.

| Evidence | Scope |
| --- | --- |
| Rust and tooling | Locked offline builds, isolated scratch profiles and strict Mac and iOS Clippy. Fast checks passed in two target directories. The main run passed 229 Rust tests and 22 tooling tests. Five Rust tests are opt-in. The campaign test also ran separately. Legacy profile fixtures, transaction tests and broken reference fixtures run with the normal tests. |
| Content extension | Applied the [Glasswing example](testing.md#content-catalogue) in a disposable copy. The generators matched the earlier run byte for byte, so this check reused its output. Inspected the wing panes on the contact sheet. The variant passed the regular suite and both campaign simulations. |
| Campaigns | Both simulated worlds finished. Seed 44 with assistance, warp 3 and a pause produced identical recorded and replayed victory scores of 531525 in Living and 463807 in Bionic. These are replay checks, independent of score eligibility. |
| Visual checks | Muted Mac windows at 1280×720, 1280×800 and 1680×720, plus touch simulations at 1136×640, 1334×750 and 1748×804. The smallest layout exposed overlapping pictures and prices. After resizing the pictures, the gun purchase and return showed 900, 504 and 702 nectar with the labels inside the cards. Inspected both worlds, fast graphics, About preview, full repair, Equip and return to pause. Fan Spines inspection, purchase and refund left 900, 740 and 820 nectar respectively. Scripted accept and sell actions shared by the keyboard and controller produced the same balances. A free graft returned zero. Local Help and Privacy fit 390 and 1440 CSS pixels. |
| Accessible cues | The shield gauge has a hot label at 75% and distinct off, cooling and burst states. Enemy threads, warning text, damage flashes, purchase messages and region and ship unlock text remain separate from audio. Fast graphics alone does not establish reduced-motion accessibility. A full reduced-effects review and independent review of sensitive changes remain open. |
| Offline and privacy | RustSec snapshot `3231c623` from 30 December 2026 reported no vulnerabilities. The unmaintained ttf-parser warning RUSTSEC-2026-0192 was absent from both Apple target trees. No dependency or lockfile change. Checked the report field list, preview, privacy manifest and encryption declaration. The native clipboard was left untouched. |
| Bundle | Ad-hoc arm64 app using SDK 27.3. The executable requests macOS 11.0 and the bundle requires 13.0. Verified declared versions, Cargo UUID, credits, notices, signature and resource digests. Source changes invalidated the saved manifest. The dirty-tree gate refused the development checkout. Separate fixtures reject reused versions and stale assets. |
| Timing | A capture-free simulated thermal transition switched to coarser rendering and the window quit. Both uncapped Auto trials changed graphics quality and were rejected. See the separate fixed-High results below. |

## Fixed High on the priority Mac

Two consecutive 1920×1080 runs of the packaged app used a fresh profile with `graphics = high`, the title menu’s Demo entry, Living V, kit 2 and no screenshots. The menu demo respects the saved setting and picks its own seed. The automated benchmark uses CLI demo and Auto. These measurements cannot substitute for its failed comparisons.

| Flight seed | Usable frames | GPU median | Display median | Display p99 | Display maximum |
| --- | ---: | ---: | ---: | ---: | ---: |
| 8763070216974050860 | 1014 | 11.48 ms | 16.67 ms | 16.67 ms | 33.33 ms |
| 561830006931006226 | 1017 | 11.07 ms | 16.67 ms | 16.67 ms | 33.33 ms |

Launch with a scratch home and the Metal overlay and logging enabled. Use `--mute --god --size 1920x1080 --world living --level 5 --kit 2 --press 10:down,11.5:down,13:down,14.5:accept --quit-after 37` and `DIASTOLE_METRICS=1`. Confirm the mountain music, `trial playable 5` and stable quality. Read the log from that marker with `tools/measure.py --read`, which drops the first six samples. Full-session update p99, including startup and menus, was 24.4 and 27.3 ms. These are different from display intervals during the sampled flight.

## Release limits

The default Auto path still needs a stable quiet-machine comparison. Remaining hardware checks include M1 with 8 GB in Fast mode, macOS 13, physical iPhone launch, reconnect, orientation, insets, clipboard, controller behaviour, sustained heat and presentation cadence. The iOS 17 deployment floor is declared only. iPad remains experimental. Device tests need permission. No provisioning, distribution signing, upload or publication occurred.
