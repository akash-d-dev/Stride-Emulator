# Gotchas and decisions

## Input

- Keep Aim Precision on Default. Camera shake, fine movement skips, sensitivity drift and normal assist resistance are distinct observations. Check diagonal motion during firing and slow movement afterward. Separate menu unlocks from attempts to recover control.
- Left-click maps to main fire and Tab to secondary. Confirm the current HUD before calibrating. Older BlueStacks profiles reversed these assignments. The previous improvement changed several settings together, so fire routing alone is unproven.
- Preserve fractional movement on each axis. A reused tracking ID can represent a new contact. Pair starts and ends by lifetime and slot. Flag incomplete trace boundaries separately. Out-of-range coordinates alone do not prove a bug.
- The lab measures contact displacement. Matching endpoints can hide intermediate skips. Test boundary crossings explicitly. On a failed stream, a release request may never reach Android.

## Evidence and privacy

- Use Training for input isolation and Classic Clash Squad for representative play. Never seize focus during gameplay. Use passive, local, metrics-only capture. F8 retains up to 30 seconds before and 10 seconds after a marker. Check truncation and drop counters.
- Keep process, PID, swap chain, runtime and timing column separate. PresentMon header capitalization varies. Compute lows as 1000 divided by the mean of the slowest rounded-up fraction of positive intervals in milliseconds. A percentile is a different statistic.
- Distinguish requested refresh, host presents, display changes and guest draws. None proves unique game frames or mouse-to-photon latency. Check clock uncertainty and coverage before correlating stalls.
- Do not store discovery tokens, credentials, account details, raw logs or captures in the guide. Link sanitized results and summarize conclusions.

## Runtime

- WHPX worked on this PC despite the optional-feature query. Check actual acceleration and boot before proposing Windows changes. ARM64 translation and Play Store presence alone do not establish game support.
- Stride uses private ADB port 5041, emulator ports 5580/5581 and local authenticated gRPC on 8559. Use the ownership checks in [stop.ps1](../scripts/stop.ps1). Leave the default ADB server and other emulators alone.
- After a game crash, run `scripts/free-fire-max.ps1 -Action Exits` before reboot. Android can report a successful launch before a crash. Match the crashed PID in the tombstone to the exit record. The reporter's PID is different. A missing signature may mean the crash buffer rotated.
- The Pixel 6 framework overlay can return during startup even with the device frame off. Verify the actual display cutout insets after Android finishes booting.
- Check `Stride37.ini` for `target=android-37.0`. Command-line Tools 19.0 created `target=android-0` here. That guest repeatedly lost SurfaceFlinger during boot with both GPU modes. Create this AVD with Tools 22.0. See the [similar CI report](https://github.com/actions/runner-images/issues/14484). Use `-ShowKernel` only to diagnose guest startup and keep the logs local.
- MAX 2.136.1 has multiple version codes. The downloaded 2019118645 base requires an ABI split and cannot be combined with Play build 2019118644. Keep APKs local and out of source control. Installing a complete matching set never transfers account state.
- Verify applicable runtime and publisher permissions before game integration. Use official distribution and preserve emulator matchmaking. No game patching, detection bypass, aim correction or automated recovery resets. Keep synthetic replay in the project lab.
