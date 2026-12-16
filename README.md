# Stride 0.2 • Windows Android Input Lab

Stride is a native Windows controller, Android test device and local metrics recorder. The controller targets the included Kotlin lab. Free Fire MAX 2.136.1 reached interactive Training on Stride37 (Android 17) using normal clicks on the game controls. Android 15 and 16 crashed. See [current compatibility results](agent-guide/progress.md). No game, Google image, SDK or emulator binary is included in this repository.

## Play Store compatibility checks

Close any other Stride session before switching devices. Keep the controller off. Use the following commands individually in PowerShell from the repository root. On this PC the game is already installed on Stride37. Choose that device and skip the Store step to relaunch. If the game is running, use only Status, Observe or Exits.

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

Double-click **Start.cmd** in the project root. Choose **Start Android**, wait for the grid and the “Lab ready” message, then choose **Capture**. Keep the Android window visible. When the mouse is captured, an almost transparent foreground Win32 input window covers Android. This avoids a second mouse-as-touch path. Input goes to the virtual device through its authenticated loopback gRPC service. The lab draws each contact and tracks displacement of a contact starting inside its center box.

* F2 or Esc releases the cursor and active contacts. After initial capture, F2 from the launcher or its attached Android window recaptures. Hold the backtick key for a temporary release.
* F8 marks an issue. Keep the session open another ten seconds. **Diagnostics → End capture** finalizes the session. Allow several seconds for the monitor to finish writing the report.
* **View sessions** opens the sessions folder. Open the desired report.html there. **Export latest** creates a ZIP of the most recently updated completed report and selected metrics. Nothing is uploaded.
* **Stop VM** shuts down the dedicated guest. Closing the app also stops the VM it launched. If you launched the guest separately with PowerShell, use the Stop VM button or scripts\stop.ps1.
* Stop Android before changing its display mode or resource settings. The refresh control requests a guest vsync rate. Verify observed delivery independently. A request for 240 Hz does not mean a game or a 180 Hz monitor can deliver 240 distinct images per second.

### Controls

The default assignments use W/A/S/D for a virtual stick, mouse movement for the camera, left mouse for the main action, Tab for secondary, right mouse for scope, R for reload, Space for jump, C for crouch and 1 through 4 for selection. The lab visualizes contacts only. It does not implement game mechanics.

Use the arrows on **Controls** to choose an action. Click its binding, then press a key or a mouse button. An occupied binding swaps with the selected one. Esc cancels. The X and Y steppers change normalized touch positions in 0.25 percentage point increments. All movement keys share one stick center. Save changes or use **Reload file** to discard them. Editing the profile ends an existing recording to keep its settings consistent.

For exact calibration, edit stride.toml. Gains are pixels per relative mouse count, independent per axis. They are initial estimates, not a direct conversion of BlueStacks sensitivity. Keys are Windows virtual key codes in the order forward, left, back, right, main, secondary, scope, reload, jump, crouch and four selection keys. Points follow the last ten actions in the same order. Positions are fractions of the unrotated landscape viewport. The stick radius is relative to height. Use an anchor in the lab's center box. The default points are approximate positions from the December HUD with main assigned to left click. The current in-game HUD still needs confirmation. No scripts, repeating actions, compensation or automatic target tracking are imported.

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
.\scripts\soak.ps1 -Seconds 1802
.\scripts\stop.ps1
~~~

Use the default profile for the predefined gesture checks. **check-lab** requires the dedicated emulator, expected viewport and foreground dev.stride.lab activity. Synthetic tests are confined to that lab. It compares host and guest contact counts, terminal releases and camera displacement. The short automated marker is intentionally truncated. A marker during normal use keeps up to 30 seconds before and 10 after, subject to session duration and the bounded history. Very high polling rates can evict older rows. The summary reports those evictions.

The Android SDK license must be accepted directly by the user on any new machine. The paths above are local assumptions. On another machine update scripts/env.ps1 and the SDK path in stride.toml. Install the command-line tools, platform-tools, emulator, platforms;android-35, build-tools;35.0.0, build-tools;34.0.0 and system-images;android-35;google_apis_playstore;x86_64 using sdkmanager. Keep the SDK and images separate from any distribution. See [Android SDK terms](https://developer.android.com/studio/terms), [hardware acceleration](https://developer.android.com/studio/run/emulator-acceleration) and the [emulator RPC schema](https://android.googlesource.com/platform/hardware/google/aemu/+/36815ef31763c79dfc42b461e6ce35264ead08c4/protos/services/emulator-controller/emulator_controller.proto).

### Failure recovery

* The AVD uses console 5580, emulator ADB 5581, a private ADB server on 5041 and authenticated loopback gRPC on 8559. The launch script stops on port conflicts. Do not terminate unrelated ADB servers. Avoid simultaneous Android players when measuring.
* If startup fails, check local/start.log and local/emulator*.log. These local logs may include machine-specific details. They are excluded from report exports. If Stride's window was closed externally, scripts/stop.ps1 checks private server ownership before cleanup.
* Never paste the emulator discovery file or authorization token into a report. SDK files, settings, game data and credentials are outside Git.
* Input is captured only in the foreground input window. If focus changes the controller issues releases. If the connection dies before releases reach the guest, stop and restart the isolated lab. A failed stream cannot guarantee release delivery. Do not use any keyboard or mouse automation during a real match.

## Read the evidence

* Host frame statistics are grouped by process, PID, swap chain, runtime and metric. The largest presentation stream is a suggested headline only. Inspect each surface before comparing. The timings are not unique game frames. The static HTML chart bins the worst interval in each half second. Means, nearest-rank percentiles, 1% and 0.1% lows and fixed thresholds are retained in frames.json.
* Host input events use microseconds since the session epoch. context.csv records lifetime changes and markers. marker files add motion, residuals and queue depth. Life IDs are scoped to a session. A slot can serve several sequential fingers. Slot 0 is the camera, 1 the stick and 2–9 are dynamic. Rebase means lifting and reanchoring only the camera when reaching a margin.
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

[Google Play Games for PC](https://play.google.com/pc-store/games/details?id=com.dts.freefiremax) is an independent comparator where offered. Its consumer client is not a Stride runtime. Do not use a custom controller with the game until applicable runtime and publisher permissions have been confirmed. [Garena security FAQ](https://ffsupport.garena.com/hc/en-us/articles/4412920960922-Free-Fire-Game-Security-FAQ) and [emulator matchmaking information](https://ff.garena.com/en/article/814) are relevant. A working native bridge alone does not establish eligibility or gameplay compatibility.

