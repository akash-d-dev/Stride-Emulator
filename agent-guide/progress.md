# Progress tracker

## Current state

**Stride37 reached a populated Free Fire MAX Training session on Android 17.** The user signed into the game and played by clicking on-screen controls. The mapper is still lab-only. Next, confirm repeatability on a fresh boot, run a longer Training test and measure frame pacing at fixed window size. Check permissions before integrating controls.

| Milestone | Status | Evidence needed to advance |
| --- | --- | --- |
| Hardware-accelerated Android, controls and recording | Verified in the lab | Retest affected paths after changes |
| Free Fire MAX compatibility | Interactive Training on API 37.0. Crashes on 35 and 36 | Verify repeat launches, sustained play, audio, caps and permitted controller use |
| Camera stability with Default aim assist | Open | Manually confirm diagonal movement during firing and fine control afterward, without recovery resets |
| Stable 60 FPS MVP | Open | Repeat matched gameplay runs and meet all [performance budgets](engineering.md). The short physical lab test missed both host low targets |
| Stable 120 FPS and higher modes | Later | Preserve input quality and resource budgets before raising the cap |

If the runtime fails compatibility, record the exact blocker and evaluate a second existing engine. Continue independent input work in the lab. A custom VMM is a later decision.

## Checkpoint log

### 2026-12-16 — First interactive Training session on Stride37

- The user confirmed game login, the main lobby and a populated Training area with working mouse clicks. The emulator remained at 1920 × 1080 after a window resize. Confirmed zero cutout insets during play. No keyboard mapping, synthetic input or game changes.
- The same game PID persisted across the lobby and Training. A transient ADB failure at about 80 seconds triggered an incorrect process exit warning. The observer now retries and reports unavailable data separately. The new passive `-Action Observe` completed 120 seconds with that original PID and the game focused at the end. No game exit recorded. Added offline tests for connection loss, missing PID and cached display insets.
- Local report `sessions/Stride37-MAX-check-20261216-234655/report.html` covers 90 seconds of host emulator activity. PresentMon recorded 63.96 presents/s with 22.30/10.56 FPS lows and 14 gaps over 50 ms. Display changes averaged 60.50/s with 21.70/10.28 lows. Host emulator peak working set was 4692 MiB, peak private commit 7653 MiB, mean CPU 2.03 logical cores. These measurements exclude the lab controller.
- One mixed session with unmarked scene and resize times cannot establish game FPS or stability. Host lows missed the 55/45 targets. No guest game frame counters, audio check, full return to the main lobby or extended soak verified. Keep the signed-in guest intact. Next time, cold boot Stride37, verify the automatic notch fix, repeat lobby → Training → lobby at fixed window size and run a 30-minute soak. Keep controls in the lab pending permission checks.

### 2026-12-16 — Android 17 boot and installation on Stride37

- Android 17 Play x86_64 revision 7 initially timed out on WHPX. Kernel output showed repeated SurfaceFlinger aborts on both Radeon and SwiftShader. Tools 19.0 wrote `target=android-0`. Preserved the empty AVD separately and recreated it with Command-line Tools 22.0. Confirmed `target=android-37.0`, a 43-second boot, host Radeon rendering, 1920 × 1080, four guest CPUs, 4096 MB and ARM64 translation. Creation reported missing devices.xml files but produced the requested Pixel 6 profile.
- WindowManager initially retained a 128 px inset with the overlay disabled. Reapplying and disabling that overlay after startup restored zero insets. Added this as a conditional fallback. Verify the automatic path on the next cold boot.
- Imported the three signed APKs on the fresh device without signing into Play. The installer is recorded as null. Revalidated all three SHA-256 hashes on the guest before starting the game. Verified that a second import refuses to overwrite the installation. This does not establish game login or Play service requirements.
- All seven release Rust tests and `scripts/test-compatibility.ps1` passed. Local file verification took 466/489/500 ms over three warm runs. PowerShell private memory rose 4.7 MiB and working set 7.8 MiB across those runs. These one-off checks run outside the controller. No gameplay performance or endurance claim.

### 2026-12-16 — Android 16 reached Training and the lobby

- The user installed MAX 2.136.1 (2019118644, arm64-v8a) through Google Play on Stride36 and reported reaching Training and the lobby on separate attempts. Both sessions ended unexpectedly with no Stride controller running.
- The Android exit records at 23:28:21 and 23:29:19 both report signal 6. Both crash traces show `Unsupported guest syscall number in PR_SET_SECCOMP` in Android's `libndk_translation.so` (`berberis::PrctlForGuest`). This identifies the immediate abort, without establishing which component requested the operation. Retain normal platform security settings.
- The user's 15 MB base APK has the same signing certificate but a different version code (2019118645) and requires an ABI split. Preserved the three matching signed Play APKs from Stride36 under ignored local storage for an isolated Android 17 test. No accounts or game data copied.
- The [launch check](../scripts/free-fire-max.ps1) now watches the same PID for 120 seconds by default. Use `-Action Exits` before shutting down for a sanitized failure summary. Verify the displayed game state manually even if the process survives.

### 2026-12-16 — Android 15 launch failure and display correction

- Google Play installed MAX 2.136.1 (2019118644, arm64-v8a). Android recorded native crashes with status 11 on the host renderer and SwiftShader. The repeated stack includes Android's ARM translator and Unity. This narrows the investigation but does not identify the faulty component. No evidence of a deliberate redirect to the lab.
- Disabled the simulated Pixel 6 framework cutout after the emulator applies its startup profile. Verified zero insets following a cold boot, down from 128 px at the top. MAX still crashed with the cutout disabled and the lab skipped.
- Use `scripts/device.ps1 -SkipLab` to start the original AVD without opening Input Lab. The [launch check](../scripts/free-fire-max.ps1) resolves the installed launcher activity and observes the process for 30 seconds. A successful activity start alone is insufficient.

### 2026-12-16 — Play Store preflight

- The official listing intent for `com.dts.freefiremax` opened Google Play on the Stride API 35 guest. Android reported 4.4 GB free. Play requested Google sign-in before showing device eligibility.
- Use [free-fire-max.ps1](../scripts/free-fire-max.ps1) on the running guest to check installation source and launch separately from Input Lab. The user handles sign-in directly. Keep the controller and synthetic tests off during compatibility checks.

### 2026-12-16 — Initial Windows validation

Baseline revision `5891ea7`. [Validation notes and local report links](../FINDINGS.md) contain the detailed measurements.

- Booted Android 15 on WHPX using the RX 9070 XT, four guest CPUs and 4096 MB RAM. Verified the lab APK in windowed and headless modes.
- Passed one million randomized movement samples. The automated windowed check paired all 12 host and guest contact lifetimes. The user reported smooth trails during the physical test. All 40 mapped contacts released, with zero reported recorder drops across 28,073 packets.
- The launcher peaked at 12.23 MiB resident during the idle test. The 30-minute headless run showed no progressive private memory growth. It included concurrent builds and had a 350 ms worst draw gap.
- Physical lab host timing averaged 60.02 FPS with 48.32/32.41 FPS lows. Guest draw callbacks averaged 60.00/s. Repeat longer windowed runs without concurrent builds, compare monitor overhead and investigate the difference.
- BlueStacks post-update Training averaged 198.40 host FPS with 43.53/11.54 FPS lows. The cause of the original camera shake remains unknown. This workload cannot establish a performance comparison with the lab.

## How to maintain this tracker

Update the current state and add a dated entry for each milestone, meaningful regression, blocker or decision. Keep older evidence and explicitly supersede outdated conclusions. Link related guide pages. Summarize local evidence so another checkout can still understand the result.

### YYYY-MM-DD — Checkpoint title

- **Result** — What changed and what is now verified?
- **Evidence** — Revision, workload, commands or report reference, and before/after performance and memory where relevant.
- **Limits** — What failed, remains untested or could explain the result?
- **Next** — The next concrete action and how to judge it.
