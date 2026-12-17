# Progress tracker

## Current state

**Retest sustained fire against a wall first.** The user reports smooth stationary rotation, occasional resistance with WASD and jumps followed by a horizontal freeze during prolonged fire with no target. The revised mapper keeps both axes together. Verify that repeated pans and small vertical corrections continue without releasing fire. Default aim precision, 60 Hz and the existing gains stay unchanged. Assisted-target tests are pending. Authorization for gameplay remains unverified.

| Milestone | Status | Evidence needed to advance |
| --- | --- | --- |
| Hardware-accelerated Android, controls and recording | Verified in the lab | Retest affected paths after changes |
| Free Fire MAX compatibility | Interactive Training on API 37.0. Crashes on 35 and 36 | Verify repeat launches, sustained play, audio, caps and permitted controller use |
| Camera stability with Default aim assist | Open | Manually confirm diagonal movement during firing and fine control afterward, without recovery resets |
| Stable 60 FPS MVP | Open | Repeat matched gameplay runs and meet all [performance budgets](engineering.md). The short physical lab test missed both host low targets |
| 90 Hz experiment | Lab renders at 90. PresentMon saw about 72–73 display changes/s | Investigate Windows presentation pacing. No claim about game FPS |
| Stable 120 FPS and higher modes | Later | Preserve input quality and resource budgets before raising the cap |

If the runtime fails compatibility, record the exact blocker and evaluate a second existing engine. Continue independent input work in the lab. A custom VMM is a later decision.

## Checkpoint log

### 2026-12-17 — Horizontal freeze during long fire holds

- Training session `1797513963941608-stride` had 48 MAIN holds. 44 reached LOOK and 19 of those showed horizontal travel with zero net Y displacement on each LOOK lifetime. One 6.057 s hold had 39 such swipes while MAIN finished 282 px above its origin. Host records contain contact endpoints, no F8 marker or in-game response. All 193,799 changes dequeued at 18 µs p99, with no errors or left aim samples. Host capture averaged 58.37 FPS with 27.93/19.53 lows and a 99.32 ms worst interval. Frame pacing and occasional resistance with WASD remain open.
- Reproduced competing movement in a new `scripts/check-lab.ps1 -Rotation` exercise on API 35 in a separate read-only 1,536 MB instance on 5582/8560 using the port-adjusted lab build. The original mapper sent 1,076 MAIN moves from the first LOOK packet during a single press. Combining X and Y stopped this but one clipped endpoint appeared 4.52 px beyond its intended position in Android. The guest trace showed an extrapolated MOVE beyond the last historical sample before UP. Held-fire LOOK now restarts before the crossing packet, with symmetric horizontal travel in the default layout. Oversized packets still split. MAIN stays pressed and motionless after handoff. No gain or ordinary camera path changes.
- Three runs `1797514625075752`, `1797514636292703`, `1797514647749559` each exercised 1,200 packets with one continuous MAIN hold, changes in WASD, scope, 21,600 px each way and small vertical corrections. Each matched 82 lifetimes, 78 zero-jump handoffs, zero MAIN moves from handoff, no mismatched packets or stuck contacts, maximum endpoint error 0.113 px and final error below 0.072 px per axis. Mapper p99 3 µs and queue p99 28–29 µs. Peak controller working set/private commit 10.14/4.60 MiB. Lab displacement cannot establish what Free Fire accepts.
- Release Clippy, 23 Rust tests including one million alternating deltas at 200 ns mapper p99, 16 Python tests, Gradle assembleDebug and testDebugUnitTest passed. Fixed reporting of net camera motion to include initial MAIN drag. Core, Trail and Drag passed contact checks. One short Drag run had a 35.44 ms queue peak during concurrent builds. Three isolated repeats peaked at 199, 215 and 39 µs, with no loss. A final Rotation run passed again, including zero net mapped displacement. The isolated guest is closed.
- Next manual pass is a prolonged empty-wall fire hold with reversals and small vertical corrections. Bookmark sticking immediately with F8. If both axes stop, investigate whether the game continues accepting LOOK while MAIN stays pressed. Avoid automatic re-presses and avoid increasing sensitivity to mask lost input. Revisit assisted-target behavior after the wall test passes.

### 2026-12-17 — Rotation cuts, fire reversals and API 37 crash

- Manual Training session `1797512743098296-stride` recorded 224,938 mouse packets and 1,644 paired host contacts. All 204,099 mapped changes dequeued, p99 wait 19 µs and maximum 634 µs. No rejected batches, recorder drops or left-side aim samples. This measures Stride through transport dequeue only. No F8 markers were available.
- During 93 MAIN holds, 921 LOOK starts included 196 boundary restarts. Of those 921 lifetimes, 495 were shorter than 16.67 ms. The old mapper lifted LOOK when a small reversal fit on MAIN again. Each exhausted axis now stays on LOOK through reversals until fire release. New LOOK swipes after a boundary use more of the right-side area and avoid starting near mapped buttons. One physical fire press still gives one MAIN lifetime. No gain, HUD, aim assist or VM changes.
- During capture 39/1,546 host intervals ending within ±25 ms of a restart exceeded 33 ms versus 172/17,248 elsewhere. This includes the 1,499.79 ms stall at shutdown. Before session second 352 the capture averaged 59.12 FPS with 29.46/26.50 lows and a 50.69 ms worst interval. Frame pacing remains below target. The association cannot isolate a cause.
- On Stride37 PID 3360, Android recorded a native crash at 18:41:37 local, after 3,164 seconds of process uptime. UnityMain aborted in the ARM translator while mapping a translated code region. No allocation error number was available. Retained sanitized evidence in the session. Updated Android 17 exit parsing, added periodic guest memory sampling, PID-specific exit checks and an automatic partial marker on failed foreground checks. The relaunch and passive sample `Stride37-20261217-185248-presentation` verified foreground and memory reporting during startup. No sustained crash fix established.
- Release Rust tests included 1,000 reversals without LOOK churn, one million alternating packets at 200 ns mapper p99, 440 B engine and 1,296 B fixed batch. Over 9,000 horizontal pixels, normal swipes required 14/16 restarts versus 23 from center, held fire required 13/14. Verified on a separate read-only API 35 lab on 5582/8560 using a port-adjusted build. Three `check-lab.ps1 -Drag` runs each paired 36 lifetimes, 12 boundary handoffs and 4 other LOOK starts across 4 holds. No handoff jump, round-trip error below 0.24 px per axis, mapper p99 2–3 µs, queue p99 28–49 µs, controller working set under 10 MiB. Core and Trail passed too. Short tests only. Validation used release Clippy, Cargo tests/build, Gradle assembleDebug/testDebugUnitTest, test-compatibility.ps1 and test_reports.py.
- Next manual test in Training with Drag fire on. Compare large pans in both directions with no firing, sustained fire against a wall and upward diagonal dragging against a target. F8 immediately on a cut or freeze, before any recovery reset. Compare timing, contact ownership and residuals. No automated input to the game. Long-session memory behavior, manual response and the crash trigger remain unverified.

### 2026-12-17 — First manual Training test and control changes

- Session `1797510161078615` had 188,642 mouse packets and 986 paired host contacts. WASD started at (498,851) all 138 times. LOOK ended in the left half 207 times. Of 733 LOOK restarts, 582 occurred during 93 MAIN holds. All 93 began with a LOOK contact already active. The game may reinterpret a moving finger or prioritize a stationary MAIN finger. No F8 markers or guest touch observations were available to establish causality. Three mouse capture losses occurred separately. Queue p99 was 20 µs with no rejected batches or recorder drops.
- The revised report filters complete host presentation intervals inside capture. This run measured 58.58 FPS with 25.98/14.19 lows, 20 intervals over 50 ms and a 148.01 ms worst interval. Android also measured a 148.02 ms peak across the session. The foreground watchdog now takes one filtered ADB snapshot per check instead of three commands. Three six-check batches in the lab gave median batch means of 34.62 ms versus 80.31 ms before. No game FPS improvement claimed.
- The saved and built-in MAX profiles now use LOOK at 72% across with a 52% left boundary. Joystick center 14%/84% and radius 5.8% of height are estimates from the resting screenshot. Previous local profile backed up under `local/max-before-drag-20261217-180958.toml`. Drag fire on gives PRIMARY a single lifetime, transfers only excess motion to LOOK at edges and preserves normal gain 0.45/0.28. The separate manual drag gain starts at 0.45/0.45. No aim detection, auto fire or gameplay replay.
- Release build, Clippy, 19 Rust tests, 14 Python tests and Kotlin unit tests passed. The million mixed-delta test bounded rounding error to half a pixel per axis. Fixed mapper state is 440 B. Three Android drag checks (`1797511086617991`, `1797511094500811`, `1797511101983018`) passed 36/36 lifetimes apiece, 480/480 comparable packets each, zero left-side aim samples, zero missing rows, 0.133 px maximum round-trip error and 3 µs mapper p99. Peak controller working set/private commit were 9.91/4.36 MiB. Fixed MAIN and continuous trace checks passed 24/24 and 4/4 contacts. Tests used a separate read-only, headless API 35 lab on ports 5582/8560 with an isolated build changing only endpoint constants, under `local/drag-lab-5582`. That guest is closed. Stride37 stayed open and received no synthetic input.
- Next compare the revised mapping on the user's HUD, mark failures with F8 and inspect MAIN versus overflow motion. Repeat the frame measurement with the same scene. The game's acceptance of long drag overflow and the revised profile's sustained performance remain unverified.

### 2026-12-17 — Manual MAX integration

- Added launcher actions for Stride37, the verified installation and manual capture. A new game session requires **Start controls**. F2 resumes an existing session. The foreground watchdog checks device, emulator process, geometry and package periodically. It cannot recognize Training or distinguish in-app menus. Release before interacting with menus. The original sensitivity, independent camera, WASD, MAIN and SCOPE mappings are unchanged. No automated game input or game changes.
- Verified the original Play split hashes, then launched 2.136.1 on Stride37 at 1920 × 1080 and 60 Hz. The read-only check rejected Home and accepted the game. Lab replay rejected Stride37. Release checks passed 16 Rust tests, Clippy, 12 Python tests and both API 35 lab checks (20/20 and 4/4 contacts, 2 µs mapper p99). Finalized physical lab run `1797509344990272` had 20 of 21 handoffs observable, zero measured jumps and two unpaired starts before the first guest clock sample. No recorded capture failures.
- Passive sample `Stride37-20261217-175015-presentation` measured 60.00 Android presentations/s over 11.87 s with lows of 46.73/45.87 and 37.26 host display changes/s. PresentMon flagged 271/716 dropped presents. Window visibility and gameplay scene were uncontrolled. Idle launcher peak working set was 12.33 MiB with 1.66 MiB private commit. Repeat under active foreground play before drawing conclusions.
- Game reports include host swipe restarts with MAIN and SCOPE held, F8 history and passive timing. They cannot verify Android touch delivery or aim state. The combined report format passed an offline fixture. Real capture, HUD alignment, gameplay feel and active overhead remain unverified. No publisher approval or broader SDK license inferred.

### 2026-12-17 — Continuous camera retest accepted

- The user confirmed that the requested controls and updated trail feel correct in Input Lab. A read-only snapshot of the still-open session `1797509344990272` showed zero displacement jumps across 17 matched handoffs, no button drift and no missing guest sequence rows. One of 18 recorded handoffs lacked a match in that snapshot. Recheck the finalized report before classifying incomplete pairs.
- Preserve the current sensitivity and independent contacts. Next verify foreground frame delivery and distinguish intentional focus switches from unexpected capture loss. Manual Default aim-assist behavior in Training and 90 FPS remain open. Keep synthetic input in the lab.

### 2026-12-17 — Physical swipe boundaries and continuous camera view

- Physical session `1797501672738372` included 153,861 mouse packets and 327 matched contact lifetimes. All 104 camera restarts were at configured swipe edges in the same mouse packet as the lift. Thirteen occurred with MAIN held and six with SCOPE held. The maximum change in Android lab displacement between paired camera UP and DOWN events was 0 px. No guest sequence gaps or button drift. Four separate Windows capture losses remain unexplained. Six additional guest touches began outside capture. No click was followed by loss within 10 ms.
- CAMERA now renders accumulated movement with a scrolling viewport. Release with F2 and tap the badge to see TOUCH coordinates and lifetimes. No change to sensitivity, camera mapping or touch transport. The report pairs same-packet handoffs across distinct guest lifetimes. The core check fails when a handoff is missing or changes lab displacement.
- Two Kotlin tests, 11 Python tests and two pairs of core and long-trail Android checks passed. Runs `1797502150150277`, `1797502157964802`, `1797502197964942` and `1797502205643744` had zero round-trip error and 2–3 µs mapper p99. Controller working set peaked at 10.47 MiB, private commit at 4.91 MiB. Android drew at 60 Hz but host display changes were 44–49/s in short tests and 49.61/s in the preceding physical session. Window visibility was uncontrolled. Recheck presentation while playing in the foreground. The updated launcher and lab were reopened with counters cleared. The new visualization, badge switching and actual game behavior still need manual confirmation.

### 2026-12-17 — Mouse capture and trail continuity

- Physical lab sessions `1797497109812741`, `1797497141046323` and `1797498939855607` show Windows focus loss within 10 ms of one SCOPE and five MAIN starts. The scope press preceded focus loss by 2.421 ms. Click-through is plausible. The specific Android navigation event was not established. The prior automated transport check bypassed Windows click routing.
- Updated the desktop to acquire and verify Windows mouse capture, paint the full capture surface, suppress legacy mouse input only during capture and balance cursor visibility on exit. Added session evidence for early focus loss, mouse capture failures and visible cursor samples. Replaced the lab's full trail reset every 1,024 changed positions with bounded fading segments. Guest press counters and a held scope reticle show delivery.
- Release checks passed 15 Rust tests including hidden native registration and cursor balancing, Clippy, 10 Python tests, legacy 12/12 contacts and MAX 20/20 (`1797499654608758`). The long lab test (`1797499662450809`) compared 1,440 packets with zero mismatches, four complete contacts, no button drift, no missing guest rows, no rebases and 2 µs mapper p99. Its controller peaked at 10.19 MiB working set and 4.67 MiB private commit. The lab drew at 60 Hz over ten reported seconds. PresentMon flagged 6 of 684 host presents as dropped.
- Left the updated launcher beside the 60 Hz lab with counters cleared and cursor free. Physical click routing, visual cursor behavior, perceived trail continuity and longer stability on this build still need confirmation. No live game test.

### 2026-12-17 — Ready for physical testing at 60 Hz

- Left the windowed API 35 lab and launcher open side by side with the MAX profile applied and cursor free. Use Capture or F2. Test movement, diagonal drags while holding the main button, right click, releases and recapture. Use F8 for incidents. The legacy layout also passed its 12-contact check. No live game input or changes to Stride37.
- Three 30 s lab runs (`055454`, `055526`, `055558`) after the 90 Hz experiment had no PresentMon drops or Android buffer gaps. Median Android presentation rate and lows were 60.00/53.61/51.92. Median host presents and lows were 60.00/54.53/53.69. Windows display changes averaged about 60/s with weaker lows around 44.7/44.6. The 1% target remains open.
- Release validation passed 15 Rust tests, nine Python report tests, Clippy with warnings denied, the PowerShell compatibility checks and both historical analyzer comparisons. The hidden UI test exercises dragging and cancellation. A separate profile test verifies saving and reloading. Manual feel, real high-rate mouse hardware, a longer run on the smaller history buffer and game response remain unverified.

### 2026-12-17 — Windowed lab at 90 Hz

- A 90 Hz launch initially gave 45.0 Android presentations/s over 30 s (`Stride-20261217-055024-presentation`). Android reported a 90 Hz display mode with a 45 Hz active render rate. A per-window refresh preference in Input Lab raised its render rate to 90 Hz. No device-wide refresh setting or game file was changed.
- Three windowed 30 s lab samples (`055136`, `055214`, `055246` under `sessions/Stride-20261217-*-presentation`) averaged 90.00 Android presentations/s. Median Android lows were 77.17/73.80. PresentMon reported approximately 90 host presents/s but only 72.03–72.80 host display changes/s and 515–538 dropped presents per run. Without the guest sampler (`055319`) it still reported 72.49 changes/s and 524 drops. The primary display reported 180 Hz. Investigate the host presentation path separately before claiming visible 90 FPS.
- Both the 90 Hz (`1797467030686721-stride`) and restored 60 Hz (`1797467085777889-stride`) four-contact checks passed on the revised release. Each matched 20 lifetimes, 480 packets and four boundary crossings with zero observed drift or movement discrepancies. Both reported 2 µs p99 mapping. At 60 Hz the short controller run peaked at 10.00 MiB working set and 4.54 MiB private commit. These checks do not cover physical mouse feel or game aim assist.

### 2026-12-17 — 30-minute active controller test

- `sessions/1797464960441022-stride` ran 180 four-contact sequences in 1803 s on the headless 60 Hz API 35 lab. Matched all 900 Android lifetimes, including 180 camera rebases. No button drift, cancellations, missing guest sequences, rejected batches, unmatched releases or recorder drops. Maximum endpoint error was 0.11 px. The complete F8 interval had zero mismatches across 478 comparable packets.
- Mapped 21,600 mouse packets into 23,760 total changes including the keyboard and button transitions. All changes were dequeued. P99 mapper time was 2 µs and queue time 34 µs, with a 21.01 ms worst queue delay. The mapper result excludes delivery and display latency.
- Private commit medians in the first and last tenths were 12.89 and 13.13 MiB for the controller and 5838.63 and 5838.09 MiB for the VM. Controller working set increased from 11.77 to 17.86 MiB with an 18.17 MiB peak. Controller CPU averaged 0.012 logical cores excluding separate ADB and monitoring processes. A 65-second launcher check peaked at 12.16 MiB resident.
- Android reported 59.86 draw callbacks/s, lows 48.00/18.07, 29 intervals over 50 ms and a 650 ms maximum. Only one of those gaps, the longest, overlapped a touch sample within 25 ms. The host also ran development tools. No causal inference. These metrics miss the intended pacing targets.
- This run used the first Phase 2 release. Subsequent changes reduced initial history storage from 9.6 MB to 1.2 MB, eliminated the per-change vector in the stream encoder and tightened focus checks. An offline 72,000-row simulation reused the smaller capacity, and an overflow test retained the latest 400,000 rows. Check the latest release with physical input and repeat the long run before claiming a working-set plateau.

### 2026-12-17 — MAX layout, Android history and transport diagnostics

- The user confirmed the current in-game layout matches their usual BlueStacks HUD. Use the right-side main button for left click, scope for right click and WASD for movement. Ignore the secondary button. Initial coordinates come from the selected Standard (2) export with its upper main button reassigned. Keep the camera separate from both stationary button contacts.
- The old physical test included 23,579 batched camera samples whose intermediate positions were absent from the trace. Input Lab now saves the historical positions before each current sample. The first scripted run exposed an expired focus check after a three-second wait. The check now keeps the newest observation.
- Headless 60 Hz check `sessions/1797464907893179-stride` matched all 20 lifetimes and 480 movement packets, with four rebases, zero button drift rows and maximum endpoint error 0.11 px. Mapping p99 was 4 µs. The legacy check matched 12 lifetimes. These results cover the development lab, not game response.
- A separate short Android-layer sample in `sessions/Stride-20261217-052107-presentation` averaged 60.00/s with 53.91/52.40 lows over 712 intervals. The original mixed lab run ended at 601 s following an APK update. Use the separate extended four-contact run for endurance.
- The earlier Android 17 exit at 23:56 was recorded as REMOVE TASK and the user reported a restart. This is compatible with the user's account of the session. Preserve the signed-in AVD. The publisher and SDK checks still do not establish authorization for Stride gameplay mapping. See the [runtime notes](gotchas.md).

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
