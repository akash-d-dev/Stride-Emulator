# Stride • Windows Android Input Lab

Stride is a native Windows controller, Android test device and local metrics recorder. The MAX layout supports the Kotlin Input Lab and an experimental manual compatibility test for Free Fire MAX on Stride37. Automated exercises are confined to the lab. Free Fire MAX 2.136.1 reached interactive Training on Stride37 (Android 17) using normal clicks on the game controls. Android 15 and 16 crashed. See [current compatibility results](agent-guide/progress.md). No game, Google image, SDK or emulator binary is included in this repository.

## Play Store compatibility checks

Close any other Stride session before switching devices. Leave capture off. Use the following commands individually in PowerShell from the repository root. On this PC the game is already installed on Stride37. Choose that device and skip the Store step to relaunch. If the game is running, use only Status, Observe or Exits.

~~~powershell
# Choose ONE guest. The original Stride AVD keeps its own installed apps.
.\scripts\device.ps1 -SkipLab
# Alternatively, the independent Android 16 Play guest requires API 36 x86_64.
.\scripts\device.ps1 -Device Stride36
# The isolated Android 17 guest uses cmdline-tools;22.0 and the API 37.0 x86_64 Play image.
.\scripts\device.ps1 -Device Stride37

# Open the official listing. Sign in and install directly in Play.
.\scripts\free-fire-max.ps1 -Action Store
.\scripts\free-fire-max.ps1 -Action Status
.\scripts\free-fire-max.ps1 -Action Launch -ObserveSeconds 120
# For an already running game, watch without launching or taking focus.
.\scripts\free-fire-max.ps1 -Action Observe -ObserveSeconds 120
# Check recent game exits before restarting the device.
.\scripts\free-fire-max.ps1 -Action Exits

# When finished, shut down the active Stride guest.
.\scripts\stop.ps1
~~~

The AVDs share reserved ports and have separate data. Launch checks the installation, resolves the main activity and watches the original process. Confirm the visible screen separately. For a graphics comparison, add `-Gpu swiftshader` to the device command for one boot. The default remains host graphics. Stride disables the Pixel 6 simulated camera cutout after boot.

On this PC only, `-Action Import` can install the three verified Google Play APKs from `local/play-max-2019118644/` on an empty Stride37. It refuses to replace an installation. It copies no user data or login state. A standalone base APK cannot replace this set. For other builds use the Store.

## Run on this PC

Double-click **Start.cmd** in the project root. Choose **Start Input Lab**, wait for the grid and the device ready message, then choose **Capture**. Keep the Android window visible. When the mouse is captured, an almost transparent foreground Win32 input window covers Android. This avoids a second mouse-as-touch path. Input goes to the virtual device through its authenticated loopback gRPC service. The lab draws the received contacts and tracks LOOK movement plus any intentional MAIN drag.

* F2 or Esc releases the cursor and active contacts. F2 works from the launcher or the detected lab window. Hold the backtick key for a temporary release.
* F8 marks an issue. Keep the session open another ten seconds. **Diagnostics → End capture** finalizes the session. Allow several seconds for the monitor to finish writing the report.
* **View sessions** opens the sessions folder. Open the desired report.html there. **Export latest** creates a ZIP of the most recently updated completed report and selected metrics. Nothing is uploaded.
* **Stop VM** shuts down the dedicated guest. Closing the app also stops the VM it launched. If you launched the guest separately with PowerShell, use the Stop VM button or scripts\stop.ps1.
* Stop Android before changing its display mode or resource settings. The refresh control requests a guest vsync rate. Verify observed delivery independently. A request for 240 Hz does not mean a game or a 180 Hz monitor can deliver 240 distinct images per second.

### MAX layout

| Action | Default |
| --- | --- |
| Look | Relative mouse movement |
| Joystick | WASD |
| Main right-side button | Left mouse held down |
| Scope | Right mouse held down |
| Release or recapture | F2 |
| Release | Esc |
| Temporary release | Hold backtick |
| Toggle key labels | F3 |
| Bookmark a problem | F8 |

Use **Edit Controls** on Home. Drag a ring to reposition it over Android. Scroll over the joystick or look ring to change its radius or swipe region. The dashed rectangle shows where a camera gesture reaches its boundary. **Save** or Enter writes the positions. **Cancel** or Esc abandons the edits. **Defaults** restores the initial layout in the editor until you choose Save. Moving, minimizing or resizing the window during editing cancels the draft. The saved positions scale with the Android viewport.

In **Controls**, choose an action with the arrows, click its binding and press another key or mouse button. Occupied bindings swap. Esc cancels. Adjust horizontal and vertical gain separately in Android pixels per mouse count. **Save controls** keeps these settings. Save before switching profiles. Mouse look starts at 0.45 X and 0.28 Y. **Drag fire** starts at 0.45 X and 0.45 Y. These values are calibration estimates.

With **Drag fire ON**, pressing MAIN lifts the previous LOOK contact. Mouse movement directly drags MAIN. When either axis would cross the drag area, LOOK takes over both axes for the rest of that press, including reversals. MAIN stays pressed and still until release. Held-fire swipes restart before a normal mouse packet would cross an edge, so both components of the packet move together. The game may handle this extra LOOK contact differently from the lab. Use F8 immediately if movement stops. **Drag fire OFF** keeps MAIN stationary with the normal look gains. The switch applies to the next capture. Existing profiles without a mode default to OFF.

The MAX layout keeps LOOK, MAIN and SCOPE on the right and confines the joystick to the left. Align the WASD ring to the resting joystick center with the editor. Its starting point at 14% across and 84% down is an estimate from the Training HUD.

The [built-in profile](profiles/default-max.toml) has four control markers and six bindings. User saves go to ignored `profiles/free-fire-max.toml`. **Use legacy** switches to the original lab layout in [stride.toml](stride.toml). That file also stores shared VM settings. Restart the lab after changing CPU, RAM, resolution or requested refresh.

### Physical test

1. Use **Capture** in the launcher with Input Lab visible. Move the mouse slowly in both axes. The grid follows Android's observed touch displacement. X and Y show cumulative movement. The look contact can stay down when the mouse rests.
2. Check that the cursor disappears. Hold W and D, then hold left click and drag diagonally up and down. Release left click and continue with tiny movements. Repeat with right click, then both. MAIN and SCOPE count Android presses, turn green while held and briefly highlight short taps. Right click also draws a reticle while held. With Drag fire on, watch MAIN move in TOUCH view. A second LOOK contact may appear at an edge. Expect the joystick and scope to stay independent of mouse movement.
3. If a motion skips, shakes or changes sensitivity, press F8 immediately. Continue for ten seconds before ending the session. Use F2 or Esc and verify that Android returns to zero contacts. Select **Diagnostics → End capture**, then **View sessions** to open the completed report.

**Reading the trail.** CAMERA follows the lab's accumulated movement across swipes. Near the margins the path scrolls to keep the tip visible. With the cursor released, tap CAMERA above the grid to switch to TOUCH. This shows actual Android touch positions and lifetime numbers. At a swipe boundary Stride lifts the camera finger and starts another within the LOOK area while preserving the remaining movement. Long pans restart toward the opposite side to give the next swipe more room. Both views fade the oldest of 1,024 segments. The report compares accumulated X and Y across each matched handoff. This measures lab displacement only.
4. Record whether the issue started before, during or after a button press, and whether unlocking was needed to recover. The lab tests physical input conversion. It has no game-specific aim assistance.

### Stride37 manual compatibility test

The controller requires an explicit **Start controls** click for each new game session. Review the [runtime and account caveats](agent-guide/gotchas.md) first. Support for this mapper has not been established.

1. Open **Start.cmd**. If there is no device, choose **Start Stride37**. If the lab is still open, end its session and use **Stop VM** first. Choose **Launch MAX** once the device is ready. Handle sign-in and menus with the cursor released.
2. Enter Training manually. Keep Default aim precision. Use **Edit controls** to align the joystick, look anchor, main right-side fire button and scope with the HUD. Save changes with Enter or discard with Esc. Keep the mouse gains unchanged for the first comparison.
3. Select **Start controls**. Move with WASD. Check mouse look alone, a stationary left click, right click and then both buttons while moving. Hold left click and make diagonal movements followed by fine adjustments after release. Compare Drag fire on and off in separate sessions. For a direct comparison of the two gesture methods, use matching gain values.
4. Use F3 to show the mapping, F8 to mark shake or sticking, F2 to release or resume and Esc to release. Release before menus, text entry or leaving Training. Guest focus is polled and cannot distinguish a menu inside the same app. If the game loses foreground the session ends. After marking an issue, allow ten seconds of recording before ending the session.
5. Choose **Diagnostics → End capture**, then open the session report. Compare host restarts with MAIN and SCOPE held, packet displacement, queues and frame timing. The report compares slow host frames near swipe restarts with the rest of the capture. When available, it includes Android surface presentation timing, game memory samples and a sanitized exit record for the observed process. A failed game focus check automatically saves up to 30 seconds of preceding input history, separately from F8. Only the lab reports actual guest touches. Stride cannot see target lock or game camera angles.

Run `target\release\stride.exe check-max` for a read-only check of device, game focus, profile and resolution. It sends no input. The active test records performance automatically. For a separate comparison with mapping off, end the session first.

### Stride37 preview and passive measurement

When the existing Stride37 window is open, **Edit Controls** lets you align the same profile against the current HUD without sending touches. **Measure** records 180 seconds of the focused game's presentations and emulator resources. For a background-only CLI run use `./scripts/measure.ps1 -Seconds 180`. Supply `-NoSurface` to isolate guest polling overhead. The guest sampler discards pre-capture records, deduplicates Android presentation timestamps and reports buffer gaps. A guest presentation does not prove the app rendered a distinct image. See the [runtime notes](agent-guide/gotchas.md) before gameplay integration.

## Build and reproduce

This is a personal PC development checkout. The following dependencies are installed locally outside Git. Run commands from this directory in PowerShell 7.

| Component | Location or version |
|---|---|
| Rust + Cargo | stable x86_64-pc-windows-msvc, Visual Studio 2022 Build Tools and Windows SDK |
| Java and Gradle | E:\Stride\jdk-17… and E:\Stride\gradle-8.10.2 |
| Android | E:\Stride\sdk, platform 35, build tools 34/35, emulator 37.3.10 |
| AVD | E:\Stride\avd\Stride.avd, Google Play x86_64 API 35 revision 9 |
| Reporting | Python 3 standard library, pwsh, signed Intel PresentMon 2.6.0 in local\PresentMon.exe |

~~~powershell
.\scripts\build.ps1
.\scripts\test-history.ps1
python -B scripts\test_reports.py
.\scripts\check-launcher.ps1 -Seconds 60

# Optional CLI workflow, with the normal launcher and other VMs closed.
.\scripts\device.ps1 -Headless
.\scripts\check-lab.ps1
.\scripts\check-lab.ps1 -Trail
.\scripts\soak.ps1 -Seconds 1802
.\scripts\stop.ps1
~~~

Use `scripts/check-lab.ps1 -Rotation` for long pans and vertical corrections during one sustained fire hold, `-Drag` for primary dragging, `-Core` for fixed MAIN, `-Trail` for a long LOOK trace or no switch for legacy. **check-lab** requires the dedicated emulator, expected viewport and foreground dev.stride.lab activity. Synthetic tests are confined to that lab. It compares host and guest contact counts, terminal releases and camera displacement. The short automated marker is intentionally truncated. A marker during normal use keeps up to 30 seconds before and 10 after, subject to session duration and the bounded history. Very high polling rates can evict older rows. The summary reports those evictions.

The Android SDK license must be accepted directly by the user on any new machine. The paths above are local assumptions. On another machine update scripts/env.ps1 and the SDK path in stride.toml. Install the command-line tools, platform-tools, emulator, platforms;android-35, build-tools;35.0.0, build-tools;34.0.0 and system-images;android-35;google_apis_playstore;x86_64 using sdkmanager. Keep the SDK and images separate from any distribution. See [Android SDK terms](https://developer.android.com/studio/terms), [hardware acceleration](https://developer.android.com/studio/run/emulator-acceleration) and the [emulator RPC schema](https://android.googlesource.com/platform/hardware/google/aemu/+/36815ef31763c79dfc42b461e6ce35264ead08c4/protos/services/emulator-controller/emulator_controller.proto).

### Failure recovery

* The AVD uses console 5580, emulator ADB 5581, a private ADB server on 5041 and authenticated loopback gRPC on 8559. The launch script stops on port conflicts. Do not terminate unrelated ADB servers. Avoid simultaneous Android players when measuring.
* If startup fails, check local/start.log and local/emulator*.log. These local logs may include machine-specific details. They are excluded from report exports. If Stride's window was closed externally, scripts/stop.ps1 checks private server ownership before cleanup.
* Never paste the emulator discovery file or authorization token into a report. SDK files, settings, game data and credentials are outside Git.
* Input is captured only in the foreground input window. If focus changes the controller issues releases. If the connection dies before releases reach the guest, stop and restart the isolated lab. A failed stream cannot guarantee release delivery. Do not use any keyboard or mouse automation during a real match.

## Read the evidence

* Host frame statistics are grouped by process, PID, swap chain, runtime and metric. The largest presentation stream is a suggested headline only. Inspect each surface before comparing. The timings are not unique game frames. The static HTML chart bins the worst interval in each half second. Means, nearest-rank percentiles, 1% and 0.1% lows and fixed thresholds are retained in frames.json.
* Host input events use microseconds since the session epoch. context.csv records lifetime changes and markers. marker files add motion, residuals and queue depth. Life IDs are scoped to a session. A slot can serve several sequential fingers. Slot 0 is LOOK and 1 is the joystick. MAX uses 2 for MAIN and 3 for SCOPE. The legacy mapper assigns action slots dynamically. Rebase means lifting and reanchoring only the camera when reaching a margin.
* guest-events.csv estimates host time from guest uptime using the nearest ADB anchor. Uncertainty includes half the round trip plus 10 ms of uptime resolution. Additional scheduling jitter, suspend and clock changes are possible. Never infer submillisecond end-to-end latency from these anchors. Historical Android motion samples can be batched. Host packets, gRPC messages and Android callbacks have different counts.
* The lab records draw intervals, not rendered camera angles or scanout. Partial initial one-second blocks are excluded. The visible backend can be measured with PresentMon. A headless run has no gameplay swap chain.
* resources.csv measures one target PID. Private committed memory and resident memory are different. GPU 3D samples are optional and can be absent or zero under a different engine. The monitor does not claim whole-machine, game-thread or process-tree attribution.
* Monitor output is local. Raw guest logcat is filtered to the lab tag. Windows input logs omit typed text. Session folders retain large CSVs until removed. The local ZIP contains derived metrics and marker traces. Review it before sharing.

## Comparison procedure

For passive measurements, use the existing player's own controls. Open the intended workload, warm up and confirm the rendering process PID. The following example is for an already running, single BlueStacks instance.

~~~powershell
.\scripts\baseline.ps1 -TargetId (Get-Process HD-Player).Id -Scene Training -Seconds 180 -Settings 'Enter actual build, renderer, cap, resolution, controls and workload here'
.\scripts\compare.ps1 -Session @('sessions\first-run','sessions\second-run')
.\target\release\stride.exe analyze .\sessions\first-run\frames.csv
~~~

Use Training for the manual camera comparison and Classic Clash Squad for performance. Keep Default aim precision, HUD, sensitivity and scene fixed. Test camera alone, a stationary action, mixed X/Y motion during the action, then fine motion after release. Record normal menu unlocks separately from recovery actions. Keep these labels with the session. Collect three repeats per player at matching supported caps. Compare median run statistics, equal-duration fixed-threshold rates and host versus guest timing only where available. A single update-day Training run cannot establish that one emulator causes the symptom.

[Google Play Games for PC](https://play.google.com/pc-store/games/details?id=com.dts.freefiremax) is an independent comparator where offered. Its consumer client is not a Stride runtime. The local experimental controls have no verified publisher approval. The Android SDK terms limit the license grant to Android development. The test does not establish gameplay or redistribution rights. [Garena security FAQ](https://ffsupport.garena.com/hc/en-us/articles/4412920960922-Free-Fire-Game-Security-FAQ) and [emulator matchmaking information](https://ff.garena.com/en/article/814) are relevant. A working native bridge alone does not establish eligibility or gameplay compatibility.

