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

**Builds are still failing.** No Release APK artifact has been verified yet.

- Run with the ARMv7 NDK runtime path fix: https://github.com/saksham123107-pixel/PRIME-CRAFT/actions/runs/46402337124
  - ARMv7: FFmpeg ✅, sherpa-onnx runtime ✅ (the `libc++_shared.so` path fix works), **Build release APK ❌**.
    The Gradle error was not captured; add `--stacktrace` to the Gradle call in the workflow to see it.
  - ARM64: also ❌ on the same step.
- Earlier run: https://github.com/saksham123107-pixel/PRIME-CRAFT/actions/runs/46400767501 (see git history).
- GitHub Actions job logs are served from `productionresultssa30.blob.core.windows.net`, which is not
  reachable from every environment. Annotations only report "Process completed with exit code 1", so the
  Gradle failure has to be read from the run page itself.

### Fixed but not yet seen passing in CI

- **ARMv7 would have shipped without its sherpa-onnx runtime.** `CargoNdkBuild` copied the runtime
  libraries into a hard-coded `arm64-v8a/` folder and only when `arm64-v8a` was being built, so the
  ARMv7 APK built with speech/caption support missing. It now uses the ABI the runtime directory is
  named after (falling back to the single ABI being built). This would not have failed the build — it
  would have crashed at runtime on speech features — so it needs a device or emulator check.

## 6. Immediate next engineering tasks

1. Get the Gradle failure for the Release APK step (run page, or add `--stacktrace` to the workflow).
2. Fix that failure; re-run both Release jobs and inspect their logs.
3. Confirm both APK artifacts are uploaded and downloadable.
4. Install both APKs (ARM64 and ARMv7) on real devices or emulators and confirm the icon, the name,
   export, and captions/speech work — the runtime-library fix in §5 is only provable on a device.
5. Keep this file updated with each commit, workflow run, failure, fix, and verified artifact.

## 7. Working rules

- Make changes on `android-6-api23-compat` unless the owner explicitly asks to merge or switch branches.
- Do not push experimental work to `main` without explicit approval.
- Do not remove ARMv7; it is a required target.
- Do not claim Android-version compatibility based only on `minSdk`; verify the app builds and test on supported devices/emulators where possible.
- Do not claim a successful build until GitHub Actions passes and APK artifacts are actually present.
- Keep upstream credits and licence notices intact.
