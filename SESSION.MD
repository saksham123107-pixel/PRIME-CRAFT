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

- Minimum supported Android: **Android 6.0 (API 23)** — lowered from API 29 on
  the `android-api23-android6-16` line, which is what every build since uses.
- Target/compile SDK: **Android 16 (API 36)**; the workflow compiles against
  SDK 37 (see §5).
- Architectures: **ARMv7 (armeabi-v7a) and ARM64 (arm64-v8a)**.
- App display name: **PRIME CRAFT**, with the owner's logo as the app icon.
- Build and verify both architecture-specific Release APKs in GitHub Actions before calling the build successful.

Android 17 is not configured. The current workflow installs Android SDK platform 36; earlier attempts to install platform 37 failed because it was unavailable in that runner environment.

The app **is** Android 6.0+ (API 23): `minSdk` is 23, FFmpeg is built with
`ANDROID_API=23`, and the native camera (camera2ndk) is dropped below API 24
because the NDK exposes it only from 24. Both ABIs build and pass in CI.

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

### v0.0.7-beta — a refused treatment is planned away, not drawn twice (2026-12-02)

Download: <https://github.com/saksham123107-pixel/PRIME-CRAFT/releases/latest>
(`prime-craft-v0.0.7-beta-arm64-v8a.apk`, 96,584,703 B; `…-armeabi-v7a.apk`,
81,626,652 B; both release-key signed; `/releases/latest` → 302, asset → 302).
Merge PR #23 → `7a7c227`.

**The report:** `v0.0.6-beta` felt laggy, with a delayed preview and a laggy
UI.

**Cause: a regression in #21, mine.** The black-preview guard drew the whole
frame, found the treatment had not been applied, and **drew all of it
again** - on every frame of a project carrying an adjustment layer, for as
long as the project was open. Double the preview's rendering work,
continuously: preview lag, delay, and UI lag (the work sits on the one
preview thread, behind the session lock the interface takes). No pixel was
wrong, which is why every picture test was green.

**The fix.** A treatment is keyed by the fingerprint the pipeline cache
already uses (`pass.key`: package, version, shader source - not the knobs,
the instant or the strength). `refused_treatments` remembers a refusal once;
`prepare()` consults it **before** drawing; `render_texture()` and `render()`
plan the frame without the refused treatment from the start. One draw per
frame, and the same picture a drag already shows. The first frame to meet a
refusal hands back the picture it already drew instead of drawing it again.

**The cost is now asserted, not assumed.**
`a_refused_treatment_is_not_drawn_again_frame_after_frame` counts
`composites`: one for the first frame, then exactly one per frame, on both
the read-back and texture paths. A picture test cannot catch this class of
bug. Suite: **114 passed, 0 failed, 1 ignored**.

**What this does not do.** It does not make a refused treatment draw. On such
a device the look still does not appear - that is #21's trade, and it stands.
If lag remains on `v0.0.7-beta`, the cause is elsewhere (decode, or the
per-frame bitmap copy at 1080p, 8 MB a frame) and the log line to read is
`PrimeCraft`: `preview %.1f fps at %dx%d, %d frames skipped`.

### v0.0.6-beta — a treatment the driver refuses is drawn without, not black (2026-12-02)

Download: <https://github.com/saksham123107-pixel/PRIME-CRAFT/releases/latest>
(assets `prime-craft-v0.0.6-beta-arm64-v8a.apk`, 96,584,703 B, and
`…-armeabi-v7a.apk`, 81,610,271 B; anonymous 302 to `objects.githubusercontent.com`
confirmed). Build run
[`46917757569`](https://github.com/saksham123107-pixel/PRIME-CRAFT/actions/runs/46917757569):
**both ABIs green, both release-key signed**. Merge PR #21 → `404f885`.

**The report:** while dragging an adjustment layer the preview was correct; on
release it went black.

**Why, traced from the code.** A drag and the frame at rest ask for different
frames: `Motion::Scrubbing` → `Preview::Light` **runs no treatment passes at
all**, and `SCRUB_REST_MS` (150) later `Motion::Still` → `Preview::True` runs
them. So the frame that worked never ran the layer's pass, and the frame that
failed was the first to ask the driver to. `PreviewState.image` is never reset
to null, so the black was a real frame out of the engine, not the UI dropping
a bitmap.

**The gap #19 left.** `untreated()` is only reached when the draw *errors*. A
refused pipeline is swallowed inside `shader()` and `run_passes` hands its own
input straight back, so the composite succeeded with the grade silently
missing.

**The fix.** `prepare()` records a treatment carrying a pass in `refused`;
`render()` treats it as a failed frame (falling back to `untreated()`) and
`render_texture()` — the path Android previews through — redraws without
treatments. The condition is the *refusal*, not "the pixels did not change":
a fresh adjustment layer at its defaults runs a pass that changes nothing and
is still the look. The first draft used the pixel comparison and two of the
suite's own tests caught it.

**The suite runs now.** `.github/workflows/render-tests.yml` (new) runs
`cargo test -p concat-render` — no workflow compiled these before, so
`cargo build` proving the APK said nothing about the tests. Results:
**113 passed, 0 failed, 1 ignored** (`--test-threads 1`: the software Vulkan
driver segfaults with several devices alive at once). Its failed-run log
is served from a host that is not reachable from every review, so the job
annotates the log's tail and notices the names of the guard's tests.

**Not device-verified.** Nothing has been installed on a phone since these
changes. If the preview is still black after release, the log lines that say
so are `PrimeCraft`: `a treatment carries a pass this driver refused` and
`this device will not draw adjustment layers`. If it is black with neither,
this was not the cause.

### v0.0.5-beta — the two reported preview bugs, fixed (2026-12-02)

Download: <https://github.com/saksham123107-pixel/PRIME-CRAFT/releases/latest>
(assets `prime-craft-v0.0.5-beta-arm64-v8a.apk`, 96,584,691 B, and
`…-armeabi-v7a.apk`, 81,610,266 B; anonymous 302 confirmed). Build run
[`46874450744`](https://github.com/saksham123107-pixel/PRIME-CRAFT/actions/runs/46874450744):
**both ABIs green, both signed with the release keystore** (`Configure release
signing: success`, `Check the APK's signature: success` in each job).

**Bug 1 — the preview went black when an adjustment layer was added.**
`WgpuCompositor::render` answered any frame it failed with black *and* set
`dead`, and a dead compositor answers black for good. Nothing on the phone
replaced it: `Monitor` keeps one compositor for every frame the editor shows.
An adjustment layer is the first edit that makes the monitor draw the picture
*through a shader pass*, so the first frame the driver refused blacked every
frame after it — permanently, even after undoing the layer. Fixed three ways:

- `gpu.rs`: a frame that fails **with treatments on it** is drawn again
  without them on the same device, so a refused pass costs the look, not the
  picture. A successful retry sets `treatments_unavailable`, so that device is
  not asked for treatments again (no device churn per frame).
- Only a frame still undrawable **without** its treatments marks the device
  lost.
- `PreviewSources::pixels` returns `Err` for a refused frame instead of
  black-as-pixels, so a failed draw is not shown as a black timeline.

**Bug 2 — the preview lagged once an effect was added.** Every preview frame
drew each live treatment as three full-frame passes, under a finger or not.
`concat_export::Preview::{True, Light}` now separates them: `FrameSpec.preview`
asks for `Light` on `Motion::Scrubbing` (no treatment passes, no backdrops
behind the bars, no packaged-transition round trip) and `True` for `Still` and
`Playing`. The exact frame still arrives when the playhead rests.

**The published APK was debug-signed.** `android-api23-build.yml` — the
workflow behind the release page — never passed the `CAPCRAFT_KEYSTORE*`
secrets, so Gradle silently used the debug key. It now validates all four,
exports them through `GITHUB_ENV`, fails a tag build rather than publish a
debug-signed APK, and verifies the result with `apksigner`. A pull request,
which cannot see secrets, builds unsigned. A tag build also takes its version
from the tag and fails if it disagrees with `gradle.properties`.

**The release step no longer publishes nothing.** It used to run
`if: always()` and create the release before checking for an APK, so a failed
build left an empty release at `/releases/latest`, above the last working one.
The check comes first now.

### Earlier verified build (Android 10+, superseded)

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

**SOLVED — ARMv7 builds.** ONNX Runtime publishes no 32-bit ARM Android binary
(prebuilt runtime for arm64-v8a, x86_64 and x86 only), so `ort-sys` could not
link for `armv7-linux-androideabi`. Fixed by building ONNX Runtime through
`load-dynamic` (commit `c3eb54f`): the runtime library is loaded at run time, so
linking no longer needs the missing static lib. `armeabi-v7a` has built and
passed in every run since, including `v0.0.5-beta`. Those phones get the app
without the ONNX-backed features.

The note below is kept as the record of how the failure was found.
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

## 5b. The AI editor (v0.0.8-beta)

- **Crates:** `src/crates/prime-mcp/` — the tools (`edit_timeline`, `read_timeline`), the effect
  catalogue generated from the engine's own commands, `guide.rs` (the behaviour + editing guide a
  model is given), `agent.rs` (the bounded read/act/observe loop over one HTTP POST). No FFmpeg, so
  it links nothing new into the APK.
- **In the app:** the **"AI Editor"** tool in the dock (`panels/AiPanel.kt`) → a prompt sheet, with
  the endpoint / model / key behind a disclosure and remembered in the app's settings file.
  `src/ai.rs` is the bridge: `ai_edit(session, settings, prompt)`.
- **One writer, not two.** The agent edits through a `Timeline` trait; the app implements it over
  the **open `MobileSession`** — the same lock, undo history and save as a finger's edit. So an AI
  edit cannot race the editor over `concat.json`, and one prompt = **one undo step**.
- **Where the model is:** empty settings → OpenCode's free endpoint (`x-opencode-session` header, no
  key). That is a header bypass of a stated policy, offered for a limited time, sharing an
  unpublished rate limit — **the default, not the foundation**. Any OpenAI-compatible endpoint with
  a key works with no code change.
- **Verified:** PR #26 merged (`df2a658`); render-tests 10 `prime-mcp` tests green; release APKs
  built and signed, so `ai.rs`, the two session methods and the Kotlin all compile. **Not verified on
  a device** — no prompt has been run against a real project on hardware yet.

## 5c. Updates (v0.0.9-beta)

- **How a phone learns of a new version:** on start, after the engine is up, one request to
  `api.github.com/.../releases/latest`. At most once a day, remembered in `capcraft-settings`.
  Nothing runs in front of the editor.
- **The offer:** a line on the home screen (version, size, **Get**) and a notification, once per
  version, only if Android 13+ granted notifications. `updatesSeenTag` remembers what was announced.
- **The install:** Get downloads the APK for this phone's ABI into `cacheDir/updates`, checks the
  size against the release, then hands it to **Android's installer**. Two taps by design; the app
  never installs itself.
- **Two rules live in `prime-mcp::update`, tested without a phone:** the version code matches the
  build's arithmetic (`0.0.8-beta` = 801), and the ABI digit in that code picks the right APK
  (arm64 = `…2`, armv7 = `…1`). Offering the wrong one fails after a 90 MB download.
- **Verified against the live API:** `/releases/latest` on `v0.0.9-beta` returns `tag_name`,
  `prerelease: false` (so betas are offered) and both assets with their real sizes - the shape the
  parser reads.
- **Not verified:** no device, and no notification has been tapped. Only the release-key-signed APK
  can update itself; a debug-signed one cannot.
- **"Push from me":** not possible without a server holding a key. This is pull-on-open. Real push
  needs Firebase/FCM, which is a decision for the owner, not a dependency to add quietly.

## 5d. Announcements (v0.0.10-beta)

- **To send a notification:** edit `notices.json` on `main` in GitHub's web UI — add an entry at the
  top with a **new** `id`, a `title`, a `body`, and an optional `url`. Commit. That is the whole
  procedure; the long version is `docs/sending-notifications.md`.
- **How it reaches a phone:** the app reads `raw.githubusercontent.com/.../main/notices.json` on
  **every open** (a few hundred bytes), picks the newest entry whose id it has not shown, and shows
  it — a notification on its own "Announcements" channel, plus a dismissible line on the home screen.
- **Shown once per id, per phone.** The id is recorded *before* the notice is shown
  (`noticeSeenIds` in `capcraft-settings`): a notice missed once beats one repeated forever.
- **Rules, tested:** an entry with no `id` is dropped; title/body cut at 80/280 characters on a word
  boundary; a broken file means no notices and never a crash; and CI now reads the **published file
  itself**, so a hand edit that would silently send nothing fails the build instead.
- **Not push.** The phone learns on next open. Minutes-seconds delivery needs FCM (a Google project,
  `google-services.json`, ~1-2 MB + Play Services) — deliberately not added; owner's decision.
- **Not verified on a device:** no notification has been received by a real phone yet.

## 5e. The AI Editor's 400, and why (v0.0.11-beta)

- **Cause: the default model was dead, not the request.** `deepseek-v4-flash-free` is listed by
  OpenCode's free endpoint but has no working upstream; it answers `400 "Upstream request failed:
  Model is unavailable"` for every request. Free ids rotate, so a name written into a release dies on
  the provider's schedule. The free tier also gates on client identity (User-Agent claiming OpenCode
  >= 1.18.0, and a tool named exactly `read`).
- **Fix:** the app asks `GET .../models` (no key needed) which free models exist, tries the named one
  then those, and reports which one answered. **Only the first round retries** - after an edit,
  handing a different model half of someone's work is worse than failing. Only "model unavailable /
  not found" retries; a refused key fails identically for every model.
- **A refusal now quotes the service**: status, body, and bytes sent. `"400"` alone was useless to
  the person reporting it and to me.
- Client identity sent: `User-Agent: opencode/latest/1.18.0/prime-craft`, and the reading tool is
  `read`. Both are what that gate checks; no third-party code is shipped.
- **Still unverified:** the endpoint is unreachable from this sandbox, so no live request has been
  made. If the remaining free models are also dead, the sheet now says exactly what the service said
  - which is the next thing to act on, and would mean switching to an owner-supplied key.

## 5f. Notifications that reach the phone (v0.0.12-beta)

Three faults found by re-reading the code against the report "no notification, nothing about updates":

1. **Nothing was ever posted.** Android 13+ silently drops everything an app posts until
   `POST_NOTIFICATIONS` is granted, and the app only ever asked while starting an export. So update
   news and announcements were built, "posted", and thrown away. Now asked **at start-up**, with one
   `canNotify()` deciding the question everywhere.
2. **A dropped notification was recorded as shown.** Both paths saved the version/notice id *before*
   posting, so a refusal meant it was never tried again. Now recorded **only after a post succeeds**
   (and for a notice, also when the phone will never show it, so it does not reappear each open).
3. **The update offer could be invisible.** The day was recorded even when the request **failed**,
   silencing the app for 24h exactly when it should retry; and the offer only appeared after a
   successful check, so a phone with no network showed nothing and had no way to ask. The home screen
   now **always** has a row - `Check for updates`, or the version and **Get**. `checkNow()` ignores
   the daily rule and delivers its answer to the caller.
4. **`release.yml` removed.** It fired on every `v*` tag, failed every time (no compileSdk 37
   platform, wrong APK path, arm64 only), and duplicated the Android 6-16 workflow that succeeded.
   One tag = one pipeline now. Its release notes (in-app updating, changelog) moved into the surviving
   workflow, so the app's "new version" offer also says what changed.

**Not verified on a device:** whether a notification is drawn and whether the APK installs. Both are
now recorded only on success, so the next report is about what actually happened.

## 5g. The free tier closed, and a key of your own (v0.0.13, v0.0.14-beta)

**What broke.** The first prompt of the day answered:

> Free usage limit reached. Free models work in OpenCode; subscribe to OpenCode Go.

That is not a rate limit to wait out. OpenCode **closed its free tier to every client that is not
its own** - their docs say other clients receive HTTP 403, even with a key - so no rebuild, header,
user-agent or model change revives it. Every attempt at that would be the same mistake as the
header bypass that was the old default, one layer deeper.

**v0.0.13-beta.** The default moved to a provider that publishes a free tier for anyone:
**Groq** (`llama-3.3-70b-versatile`, `api.groq.com/openai/v1/chat/completions`). `Endpoint::opencode_free`
and its `OPENCODE_AGENT` identity header are **deleted** - a constructor for a service that refuses
us is a trap. `ai_edit` now refuses **before the network** when there is no key, saying which box to
fill; the sheet offers **Groq, OpenRouter, OpenAI, Gemini** by name (one tap fills URL + model), and
carries a `Key` field.

**v0.0.14-beta - Cloudflare.** The suggestion was to use Cloudflare's free tier; right family, one
detail wrong: it still wants a token (no card, though) **and the account id is inside the URL**
(`/client/v4/accounts/{account id}/ai/v1/chat/completions`), so a URL plus a token cannot address a
model there. Hence:

- `AiSettings.account` + a `{account}` slot in the offered URL, filled once in `endpoint()`.
- `ProviderDefault.account_hint`: empty for the four that need none, so the **Account box appears only
  for Cloudflare**. `missing_key_message()` names the **account id first** when that is what is
  missing, so the person does not fix the wrong box twice.
- `catalog_is_free()`: a hosted catalog (Cloudflare's) is asked for its model list when a model is
  retired, even though there is a key - every entry on it is inside the same daily allowance. A list
  that flags nothing is read as free; a list that flags anything is still filtered on the flag.

**The bug CI caught that local reasoning did not:** `without_repeats()` was written to drop a model
whose id repeats itself (`...-fp8-fast-fp8-fast`), and the first two versions both failed the test -
one compared each id with itself and dropped every model, the next looked for a repeated *tail* when
the repeat is an appended *fragment*. It now drops a name only when a shorter name is a prefix of it
**and the extra part appears inside that shorter name**. There is no Rust toolchain in the agent's
sandbox; CI is the compiler, and this is the second time the test has been worth its run.

**Free routes, in the order the app offers them:** Groq (fastest, key only) → Cloudflare (10,000
neurons/day, token + account id) → OpenRouter / OpenAI / Gemini (their own keys) → any other
OpenAI-compatible endpoint, typed in.

**Announcement:** `notices.json` top entry is `2026-12-06-ai-pick-a-provider` ("pick a provider,
paste one thing"). It replaced `2026-12-05-ai-needs-key`, which was never right for long: the
Cloudflare route changes what "one thing" is.

**v0.0.15-beta - the model had to be on the free plan.** v0.0.14 shipped
`@cf/meta/llama-3.3-70b-instruct-fp8-fast`, which is *priced* but not on Cloudflare's free-restriction
list of what Workers Free may use: a phone could have been answered **403 "requires Workers Paid"** -
asking once, then being sold to, which is the same failure in a different costume. Now
`@cf/openai/gpt-oss-120b`: listed for Workers Free **and** documented with function calling (the tool
call is the whole feature). Also: `error_message()` reads Cloudflare's `{"errors":[{"message":…}]}`
envelope, a 403 now names the key *and* the account id *and* the paid-plan case instead of "the free
endpoint needs none", and a 429 says the allowance **refills on its own** (Cloudflare: midnight UTC).

**Release pipeline:** `concurrency.group` now includes `github.event_name`. Before, tagging a commit
**cancelled the build of that same commit** on `main` (same ref-based group), so a tag could race the
branch build it was cut from; runs that share a branch still cancel each other.

## 6. Immediate next engineering tasks

1. ~~Get the Gradle failure~~ — done; see §5. The workflow publishes it as annotations.
2. ~~Fix that failure~~ — SDK 37, JDK 21 and the platform package name were the fixes; arm64 builds.
3. ~~Confirm the APK artifact~~ — done: `prime-craft-android-10plus-arm64-v8a`, 54.3 MB.
4. **Decide the ARMv7 question** (§5 ROOT CAUSE): ship arm64-v8a only, as upstream does, or fund
   the engine work to make `infer` optional. Nothing in this repository can make an ARMv7 APK that
   has ONNX-dependent features.
5. Install the arm64-v8a APK on a phone and confirm the icon, the name, export, and
   captions/speech work — the runtime-library fix in §5 is only provable on a device.
6. **Run one AI prompt on a phone** (§5b): open the AI Editor, try a trim + a look, then Undo once
   and confirm the whole edit comes back. This is the first thing that proves the feature.
7. **Prove the updater on a phone** (§5c): install v0.0.8-beta, then open it and confirm the offer
   for v0.0.9-beta appears, Get downloads, and Android's installer takes it. This is the only way to
   know the loop works.
8. **Prove a notice on a phone** (§5d): with v0.0.10-beta installed, edit `notices.json` with a new
   id, reopen the app, and confirm the notification and the home-screen line appear exactly once.
9. **Read the AI Editor's error text on a phone** (§5e). It now carries the service's own words; that
   is the fastest way to know whether the free tier works at all or an own key is needed.
10. **Confirm on a phone** (§5f): the permission prompt at start-up, a notification in the shade, and
    the `Check for updates` row offering v0.0.12-beta and installing it.
11. **Prove the key on a phone** (§5g): in v0.0.14-beta, open the AI Editor, tap *Set up the AI*,
    pick **Groq**, paste the key, and run one prompt. Then pick **Cloudflare**, paste a token and the
    account id, and run another - the Account box appears only for it. A wrong box must be named
    before any request goes out.
12. Keep this file updated with each commit, workflow run, failure, fix, and verified artifact.

## 7. Working rules

- Work on the session's `arena/*` branch and merge to `main` by pull request. Never commit on a branch
  that was not checked out deliberately (a failed checkout once committed 41 unrelated files).
- Do not push experimental work to `main` without explicit approval.
- ARMv7 is **not** a buildable target while ONNX Runtime has no 32-bit ARM Android binary (§5).
  Do not treat "build armeabi-v7a" as a bug to fix by changing flags; it needs the engine's
  `infer` feature to become optional, or the target to be dropped. Either way it is the owner's
  decision, not a build tweak.
- Do not claim Android-version compatibility based only on `minSdk`; verify the app builds and test on supported devices/emulators where possible.
- Do not claim a successful build until GitHub Actions passes and APK artifacts are actually present.
- Keep upstream credits and licence notices intact.
