# PRIME CRAFT — Project Session Notes

> This file is the running handoff log for the PRIME CRAFT Android fork. Update it whenever project work changes.

## 1. Current project identity

- **Project name:** PRIME CRAFT
- **Repository:** https://github.com/saksham123107-pixel/PRIME-CRAFT
- **Working branch:** `android-6-api23-compat`
- **Default branch:** `main` — PRIME CRAFT's rebrand and icon are merged there.
- **Upstream basis:** CapCraft Android / Concat project. Preserve upstream attribution and licences.
- **Maintainer credit:** PRIMEx — Saksham / `saksham123107-pixel`.

## 2. Current goal

Prepare a working Android Release APK for PRIME CRAFT with:

- Minimum supported Android: **Android 10 (API 29)**.
- Target SDK: **Android 16 (API 36)**.
- Architectures: **ARMv7 (armeabi-v7a) and ARM64 (arm64-v8a)**.
- App display name: **PRIME CRAFT**, with the owner's logo as the app icon.
- Build and verify both architecture-specific Release APKs in GitHub Actions before calling the build successful.

Android 17 is not configured. The current workflow installs Android SDK platform 36; earlier attempts to install platform 37 failed because it was unavailable in that runner environment.

**Do not describe the app as Android 6 compatible.** The branch is still named `android-6-api23-compat` for history, but the minimum is API 29 (see §5).

## 3. Work completed on the working branch

- Added/updated GitHub Actions workflow for Android Release builds.
- Workflow is configured to build separate `armeabi-v7a` and `arm64-v8a` jobs.
- Pinned Android SDK platform 36 and NDK `27.2.12479018`.
- Set Android app `minSdk` to 29, `compileSdk` to 36, and `targetSdk` to 36.
- Changed Android app display string to **PRIME CRAFT**.
- Changed the Android share-target label to **Edit in PRIME CRAFT**.
- Updated FFmpeg mobile build script to use Android API 29 and the NDK ARMv7 compiler target spelling.
- Updated workflow script invocations to call the shell scripts through `bash`, avoiding executable-bit failures for those scripts.
- Updated README credit to identify PRIMEx as the fork maintainer/adaptor and acknowledge upstream contributors.
- Earlier Android 6 / API 23 compatibility experiments were superseded by the current Android 10 / API 29 minimum.

## 4. Rebrand to PRIME CRAFT (merged to `main`)

- **App icon:** the owner's blue play/film-strip logo is now the launcher icon at every density —
  `mipmap-{m,h,xh,xxh,xxx}dpi/ic_launcher.png` (rounded white tile),
  `ic_launcher_round.png` (circle), and the adaptive layers
  `ic_launcher_foreground.png` / `ic_launcher_monochrome.png` with
  `mipmap-anydpi-v26/ic_launcher{,_round}.xml` and the white `ic_launcher_background` colour.
  The old camera vectors (`drawable/ic_launcher_background.xml`,
  `drawable/ic_launcher_foreground.xml`, `mipmap-anydpi/ic_launcher.xml`) are deleted.
- **Regeneration:** `src/crates/capcraft-android/android/tools/make-icons.sh <master-logo>` rebuilds
  every icon from the master. The master is committed at `docs/images/prime-craft-logo-master.jpg`
  (256x256 — the largest the owner supplied; a higher-resolution master would sharpen the
  xxxhdpi 432px layers, which are currently upscaled).
- **README:** PRIME CRAFT title and logo, the API 29 minimum badge, correct build-dependency
  versions (SDK 36 / NDK 27.2), and download badges pointed at this fork's releases.
- **In-app text:** About screen, the photo-picker explanation, "you can leave PRIME CRAFT while the
  video saves", and the gallery album/filename prefix (`PRIME_CRAFT_…`) all say PRIME CRAFT.
  Log tags are `PrimeCraft`. The Rust engine's startup log line says `PRIME CRAFT engine …`.
- **Not renamed on purpose:** the Kotlin package `io.github.artcraftandroid.capcraft`, the Gradle
  property prefix `capcraft.*`, the crate names, and `capcraft-512.png` (kept for upstream history).
  Renaming the applicationId would create a different app, and existing installs would not upgrade.
- **Attribution:** `NOTICE` now credits the icon as PRIME CRAFT's own artwork.

## 5. Latest verified Release build status

**arm64-v8a: BUILT AND VERIFIED.** Run
[`46412097670`](https://github.com/saksham123107-pixel/PRIME-CRAFT/actions/runs/46412097670)
passed every step and uploaded **`prime-craft-android-10plus-arm64-v8a`
(54,284,019 bytes)** as an artifact.

**armeabi-v7a: cannot build, and the cause is not in this repository.** See
"ROOT CAUSE" below: ONNX Runtime publishes no 32-bit ARM Android binary.

### The compile errors, and why they happened

The failures were invisible at first: GitHub stores job logs on
`productionresultssa30.blob.core.windows.net`, which is not reachable from every
environment, and the only annotation was "Process completed with exit code 1".
The workflow now writes Gradle's error lines to check-run annotations (served by
`api.github.com`), which is how the causes below were read.

1. **`RuntimeException: 9 issues were found when checking AAR metadata`.**
   `compileSdk` had been lowered to 36, but AndroidX, Jetpack Compose and
   Material 3 are compiled against 37 and the AAR metadata check refuses an app
   that compiles against less. Fixed: `compileSdk = 37` again. **`targetSdk`
   stays 36** — that is what decides runtime behaviour; `compileSdk` only has to
   be new enough to read the dependencies' resources. `minSdk` stays 29.
2. **The wrong conclusion that caused (1).** An earlier attempt ran
   `sdkmanager "platforms;android-37"` and failed. The runner's own annotation
   showed why: the image ships the platform as **`android-37.0`, `android-37.1`,
   `android-37.2`** — a plain `platforms;android-37` does not exist as a package.
   So platform 37 was never unavailable; the package name was wrong. Do not
   "fix" a missing platform by lowering `compileSdk`.
3. **Gradle ran on JDK 17 while the release workflow uses JDK 21.** AGP 9.2.1
   and Gradle 9.5.1 are built for the newer JDK. Aligned to **JDK 21**.
4. **`Process 'command .../cargo' finished with non-zero exit value 101`** — a
   Rust compile error, reported by the same run. Its text was truncated by the
   first version of the annotation; the widened annotation now prints rustc's
   `error:` / `error[E…]` lines with context. **This is the next thing to read**
   from the newest run's check-run annotations.
5. The workflow runs on **`ubuntu-24.04`**, the image the release workflow uses.

### ROOT CAUSE of the ARMv7 failure (confirmed from CI, 2026-11-30)

```
error: ort-sys@2.0.0-rc.13: no prebuilt binaries available for target armv7-linux-androideabi
error: build script logged errors
```

**ONNX Runtime publishes no 32-bit ARM Android binary.** `ort`/`ort-sys` ships
prebuilt runtime for arm64-v8a, x86_64 and x86 on Android — not armeabi-v7a.
`concat-vision` uses it behind the `infer` feature for remove-background,
AutoCut and similar; `concat-host` turns `infer` on unconditionally, so every
build needs ONNX Runtime.

Consequences that matter more than the build error:

- **The upstream project has never shipped 32-bit ARM.** Its release workflow
  runs `rustup target add aarch64-linux-android` and builds
  `-Pcapcraft.abis=arm64-v8a` only. So the "ARMv7 is a required target" rule
  in §7 is not something upstream supports today: the camera, audio and NDK
  plumbing for armeabi-v7a exists (and works — FFmpeg and the sherpa runtime
  both build for it), but the ONNX-dependent features cannot link.
- **32-bit phones are almost all below the app's floor anyway.** Android 10+
  (API 29) on 32-bit-only hardware is vanishingly rare; the ARMv7 build would
  serve very few devices.
- Making it build would need `infer` to be optional for ARMv7 *and* every
  caller of the cutout (concat-host's `cutout` module, the Android crate's
  `cutout.rs`/`body.rs`) to be feature-gated and to degrade at runtime. That is
  a real change to the engine's API surface, not a flag.

**Recommended:** ship arm64-v8a (as upstream does), keep Android 10 / API 29,
and drop ARMv7 rather than adding compile-time-missing features to an APK that
would crash on them. Fixing the runtime-library bug (below) is still right: it
is what would have made an ARMv7 APK *look* built while missing its speech
runtime.

### How to read a failure without the job log

```
gh run list --branch main --limit 1
gh api repos/saksham123107-pixel/PRIME-CRAFT/actions/runs/<run>/jobs \
  --jq '.jobs[] | "\(.name) \(.status)/\(.conclusion)"'
gh api repos/saksham123107-pixel/PRIME-CRAFT/check-runs/<job>/annotations \
  --jq '.[] | select(.annotation_level=="failure") | .message'
```

### Fixed but not yet proven

- **ARMv7 would have shipped without its sherpa-onnx runtime.** `CargoNdkBuild`
  copied the runtime libraries into a hard-coded `arm64-v8a/` folder and only
  when `arm64-v8a` was being built, so the 32-bit APK would have had no speech
  runtime and crashed on captions/speech. It now uses the ABI the runtime
  directory is named after. Only a device or emulator run proves it.

## 6. Immediate next engineering tasks

1. ~~Get the Gradle failure~~ — done; see §5. The workflow publishes it as annotations.
2. ~~Fix that failure~~ — SDK 37, JDK 21 and the platform package name were the fixes; arm64 builds.
3. ~~Confirm the APK artifact~~ — done: `prime-craft-android-10plus-arm64-v8a`, 54.3 MB.
4. **Decide the ARMv7 question** (§5 ROOT CAUSE): ship arm64-v8a only, as upstream does, or fund
   the engine work to make `infer` optional. Nothing in this repository can make an ARMv7 APK that
   has ONNX-dependent features.
5. Install the arm64-v8a APK on a phone and confirm the icon, the name, export, and
   captions/speech work — the runtime-library fix in §5 is only provable on a device.
6. Keep this file updated with each commit, workflow run, failure, fix, and verified artifact.

## 7. Working rules

- Make changes on `android-6-api23-compat` unless the owner explicitly asks to merge or switch branches.
- Do not push experimental work to `main` without explicit approval.
- ARMv7 is **not** a buildable target while ONNX Runtime has no 32-bit ARM Android binary (§5).
  Do not treat "build armeabi-v7a" as a bug to fix by changing flags; it needs the engine's
  `infer` feature to become optional, or the target to be dropped. Either way it is the owner's
  decision, not a build tweak.
- Do not claim Android-version compatibility based only on `minSdk`; verify the app builds and test on supported devices/emulators where possible.
- Do not claim a successful build until GitHub Actions passes and APK artifacts are actually present.
- Keep upstream credits and licence notices intact.
