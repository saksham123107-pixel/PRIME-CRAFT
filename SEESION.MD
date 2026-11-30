# PRIME CRAFT — Project Session Notes

## 0.2. Successful two-ABI Release build — 2026-11-30

**Verified successful workflow:** [run 46405437552](https://github.com/saksham123107-pixel/PRIME-CRAFT/actions/runs/46405437552)  
**Built commit:** `c6068625d9d08adc596a5a297110760c54203cd7`  
**Workflow conclusion:** `success`

Both architecture jobs completed successfully, including Release compilation and artifact upload:

- **ARM64:** `prime-craft-android-10plus-arm64-v8a`
  - Artifact ID: `15373770742`
  - Archive size: 46,675,619 bytes
  - Extracted APK: `app-release.apk`
  - APK archive test: passed
  - Contains `lib/arm64-v8a/libcapcraft_android.so`, `libonnxruntime.so`, and `libc++_shared.so`.
- **ARMv7:** `prime-craft-android-10plus-armeabi-v7a`
  - Artifact ID: `15373102011`
  - Archive size: 44,146,946 bytes
  - Extracted APK: `app-release.apk`
  - APK archive test: passed
  - Contains `lib/armeabi-v7a/libcapcraft_android.so`, `libonnxruntime.so`, and `libc++_shared.so`.

The following build blockers are now resolved:
- NDK ARMv7 libc++ sysroot directory.
- Shell script executable-bit assumptions.
- Gradle wrapper permission.
- ONNX Runtime binary download missing for ARMv7, by dynamically loading the ABI-specific sherpa-bundled runtime.
- Compose 1.12.1 AAR metadata requiring compile SDK 37.
- Android Cargo target-table placement that had excluded shared speech dependencies.

Build configuration remains: minimum Android 10 (`minSdk 29`), target Android 16 (`targetSdk 36`), compile SDK 37, ARMv7 and ARM64.

**Remaining validation:** the APKs are CI-built and archive-verified. They have not yet been installed and tested on physical Android 10–16 devices. Test launch, video/audio import, editing, and export on representative ARMv7 and ARM64 devices before a public production release.

---

## 0.1. Follow-up Cargo manifest correction — 2026-11-30

The next build reached Rust compilation. ARMv7 passed FFmpeg and sherpa setup and entered `cargoBuildRelease`, then `concat-speech` failed because the Android ORT target tables had been placed before the remaining shared dependencies. Cargo consequently treated `log`, `whisper-rs`, and other dependencies as non-Android-only.

**Correction:** moved the Android/non-Android ORT feature overrides to the bottom of `concat-speech/Cargo.toml`, after the ordinary dependency declarations. This keeps `log`, `whisper-rs`, and the other shared dependencies available on Android. A fresh two-ABI Release run is required to verify the correction.

---

## 0. Latest build-fix update — 2026-11-30

The previous Release run ( [run 46402337124](https://github.com/saksham123107-pixel/PRIME-CRAFT/actions/runs/46402337124) ) failed after both architectures completed FFmpeg and sherpa preparation.

Verified root causes:
- `ort-sys 2.0.0-rc.13` has no downloadable ONNX Runtime binary for `armv7-linux-androideabi`.
- Compose 1.12.1 requires `compileSdk 37`, while the workflow was compiling against API 36.

New fixes committed for validation:
- Removed globally enabled ORT binary downloads. Non-Android targets retain downloaded/copied binaries; Android uses `load-dynamic`.
- Android initializes ORT from the ABI-specific `libonnxruntime.so` supplied by the sherpa-onnx Android runtime.
- The Gradle native packaging task now copies sherpa/ORT shared libraries into every selected ABI directory, including `armeabi-v7a`.
- Upgraded Android Gradle Plugin to 9.3.0, set `compileSdk = 37`, and install SDK package `platforms;android-37.0` with the directory alias expected by AGP.
- Kept `minSdk = 29` (Android 10) and `targetSdk = 36` (Android 16). API 37 is compile-only; it does not raise the install minimum or opt the app into Android 17 runtime behavior.

**Build status:** fixes are pushed for CI validation. No APK is declared ready until both ARMv7 and ARM64 Release jobs pass and upload their artifacts. The Android runtime loading path will still require device testing after compilation.

---

> This file is the running handoff log for the PRIME CRAFT Android fork. Update it whenever project work changes.

## 1. Current project identity

- **Project name:** PRIME CRAFT
- **Repository:** https://github.com/saksham123107-pixel/PRIME-CRAFT
- **Working branch:** `android-6-api23-compat`
- **Default branch:** `main` — intentionally not changed during this work.
- **Upstream basis:** CapCraft Android / Concat project. Preserve upstream attribution and licences.
- **Maintainer credit:** PRIMEx — Saksham / `saksham123107-pixel`.

## 2. Current goal

Prepare a working Android Release APK for PRIME CRAFT with:

- Minimum supported Android: **Android 10 (API 29)**.
- Target SDK: **Android 16 (API 36)**.
- Architectures: **ARMv7 (armeabi-v7a) and ARM64 (arm64-v8a)**.
- App display name: **PRIME CRAFT**.
- Use the exact blue play-button / film-strip logo supplied by the project owner as the app icon and README logo.
- Build and verify both architecture-specific Release APKs in GitHub Actions before calling the build successful.

Android 17 is not configured. The current workflow installs Android SDK platform 36; earlier attempts to install platform 37 failed because it was unavailable in that runner environment.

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
- Earlier Android 6 / API 23 compatibility experiments were superseded by the current Android 10 / API 29 minimum. Do not describe the current branch as Android 6 compatible.

## 4. Latest verified Release build status

**Previous run:** https://github.com/saksham123107-pixel/PRIME-CRAFT/actions/runs/46400767501
**Previous result:** Failed on both architectures; fixes for these failures are now committed in the current working tree.

- Overall result: **FAILED**.
- ARMv7 job: **FAILED** during the sherpa-onnx runtime setup step.
  - FFmpeg compilation completed successfully for ARMv7.
  - Failure: script attempted to copy `libc++_shared.so` from an NDK sysroot folder named `armv7-linux-androideabi`, but that path does not exist. **Fix now made:** map the Rust ARMv7 target to NDK sysroot directory `arm-linux-androideabi` and fail with a clear path message if it is absent.
  - Release APK build was skipped for this job.
- ARM64 job: **FAILED** during the Release APK step.
  - FFmpeg compilation completed successfully.
  - sherpa-onnx runtime setup completed successfully.
  - Failure: `./gradlew: Permission denied` (exit code 126). **Fix now made:** invoke the wrapper via `bash ./gradlew`, so the checkout's executable bit is not required.
  - Artifact upload was skipped.

### Earlier build problems observed

- Android SDK platform 37 was unavailable in the runner; workflow was moved to platform 36.
- Direct execution of shell scripts failed with permission denied; workflow now invokes those scripts using `bash`.
- The latest run got past FFmpeg on both architectures, so the remaining errors are in sherpa's ARMv7 NDK runtime path and Gradle wrapper execution on ARM64.

**Important:** No successful Release APK or uploaded APK artifact has been verified yet. Do not claim that PRIME CRAFT has been compiled successfully until both jobs pass and artifacts are present.

## 5. Branding status — still unfinished

- Owner supplied the new PRIME CRAFT logo: blue gradient play symbol with a film-strip motif on a light rounded-square background.
- The supplied logo has **not yet been committed to the repository** as of this note.
- README still references the old image `docs/images/capcraft-512.png` and still has the old CapCraft heading/description and an Android 6 badge. README branding is therefore **not finished**.
- Android string resource says PRIME CRAFT, but the manifest still points to the existing launcher resources `@mipmap/ic_launcher`; the new supplied logo has not yet been installed as the launcher icon.
- Next branding tasks:
  1. Add the supplied logo to a repository asset path (keep a high-resolution source and generate proper Android launcher icon sizes/adaptive icon resources).
  2. Point README's top logo to the new asset and update its title, description, and Android 10 minimum badge.
  3. Update any remaining user-facing CapCraft labels where appropriate, without renaming package IDs or internal namespaces blindly.

## 6. Immediate next engineering tasks

1. Fix `src/scripts/sherpa-mobile.sh` so the NDK `libc++_shared.so` source path is mapped correctly for each ABI. ARMv7 must use the actual NDK sysroot directory name rather than blindly using the Rust target triple.
2. Change the workflow Gradle invocation from direct `./gradlew` execution to `bash ./gradlew` (or explicitly set the executable bit in Git); using `bash` avoids depending on the checkout executable bit.
3. Re-run both Release jobs and inspect their logs.
4. Fix any subsequent Rust/Gradle/packaging errors revealed after those two blockers are cleared.
5. Confirm both APK artifacts are uploaded and downloadable.
6. Integrate the supplied logo into README and Android launcher resources.
7. Keep this file updated with each commit, workflow run, failure, fix, and verified artifact.

## 7. Working rules

- Make changes on `android-6-api23-compat` unless the owner explicitly asks to merge or switch branches.
- Do not push experimental work to `main` without explicit approval.
- Do not remove ARMv7; it is a required target.
- Do not claim Android-version compatibility based only on `minSdk`; verify the app builds and test on supported devices/emulators where possible.
- Do not claim a successful build until GitHub Actions passes and APK artifacts are actually present.
- Keep upstream credits and licence notices intact.
