# Stride validation · 16 December 2026

## Compatibility checkpoint

On the Ryzen 7 9700X / RX 9070 XT Windows 11 host the emulator's acceleration probe and kernel startup both confirmed operational WHPX. No Windows feature change or reboot was needed. The 1920 × 1080 Android 15 guest exposed CPUs 0–3, 4,014,412 kB of usable RAM, the Radeon OpenGL ES translator, x86_64 and arm64-v8a with libndk_translation.so. The Play Store package is present. Cold boot, installation and launch of the project APK succeeded in headless and windowed mode.

Free Fire MAX installation in this AVD, official account availability, gameplay permission with this backend and input mapping, audio, actual game frame caps and Default-assist behavior have not been verified. Use the lab for development and the supported Google Play Games PC listing for a separate manual comparison if available. No Stride VM result in this document is game FPS.

## BlueStacks Training after update

The preliminary trace was excluded because the player restarted for the update. The confirmed three-minute Training run used HD-Player PID 4508 on Pie64_1 and one zero-address Other presentation stream. The before/after settings and control-file hashes matched. The saved cap was 240 FPS with six allocated CPUs, 8192 MB RAM, 2560 × 1440 and VSync disabled.

| Host metric | Result |
| --- | ---: |
| Positive present intervals | 35,705 |
| Average present rate | 198.40 FPS |
| 1% low / 0.1% low | 43.53 / 11.54 FPS |
| P99 / P99.9 | 12.68 / 37.45 ms |
| Over 50 / 100 ms | 30 / 11 |
| Maximum | 349.52 ms |
| Reported display-change rate | 161.89 FPS |

The two largest nearby delays ended at 93.67 and 93.81 seconds (349.52 and 138.98 ms). Ten intervals above 50 ms occurred in the first 30 seconds. These are candidate review points. We lack event labels, simultaneous guest timing and calibrated mouse data for this run. Do not attribute stalls to aiming, CPU scheduling or the renderer. November Clash Squad is a different workload.

The Rust analyzer reproduced both November cap runs, including all five fixed-threshold counts. Reanalysis of the 03:56:57 camera-only touch trace found 48 starts across only two slot/ID pairs, 47 complete lifetimes, one unmatched end and one unfinished contact. 9,273 of 13,884 samples were outside the advertised axes. This is not proof of an input defect.

## Stride measurements

* During 60.43 seconds at idle the native launcher reached 12.23 MiB resident and 1.68 MiB private. No additional CPU time was measurable at Windows process counter resolution. This excludes the VM and monitor.
* The headless lab reported 107,823 draws in 1,801.167 seconds, averaging 59.86 draws/s. There were 149 gaps above 25 ms, 32 above 50 ms and 3 above 100 ms. The maximum was 350 ms. The last 900 one-second blocks averaged 59.99 draws/s with a 34 ms maximum. Builds and synthetic lab exercises overlapped the earlier portion.
* Over 1,794.5 seconds of process samples the QEMU private commit median changed from 5,706.05 MiB in the first tenth to 5,702.19 MiB in the final tenth. There was no progressive growth apparent in this run. Changing resident memory is not evidence of freed guest allocations. The sampled GPU 3D counter stayed at zero and does not measure actual GPU work here.
* A separate windowed check produced 12 guest contact lifetimes for 12 host lifetimes and four complete three-contact sequences. After the round trips the net camera displacement error was zero on each axis. The 480-packet mapper p99 was 3 µs, with no reported recorder drops. The host stream measured 59.52 FPS, 29.36 FPS 1% low and 19.99 FPS 0.1% low over only 401 intervals. The six full guest seconds averaged 59.67 draws/s. This is a short smoke test. Stable 60 FPS tail targets remain open.

## Evidence on this PC

* [Post-update Training report](sessions/20261216-192154-training-postupdate/report.html)
* [Headless stability report](sessions/lab-soak-01/report.html)
* [Windowed transport check](sessions/1797431307125879-stride/report.html)
* [Idle measurement](sessions/20261216-193825-launcher/idle.json)

These captures stay outside version control. Use the README to reproduce tests or generate a metrics-only export.

## Physical mouse check

The user reported smooth trails and clean releases. During 42.28 seconds of captured input the mapper handled 28,073 mouse packets with 1 µs internal p99, zero reported recording drops, zero reported input errors and a maximum observed transport queue depth of one. All 40 host lifetimes paired (one camera, 12 stick and 27 action). The corresponding Android sequence had one initial down, 39 pointer downs, 39 pointer ups and a final up. One additional direct touch occurred outside capture.

The camera contact went from (1086, 596) to (1113, 518). Its mapped net displacement of (+27, −78) px agreed with the lab's (+27.012, −77.981) px within 0.02 px on both axes. This checks endpoints. It does not prove all intermediate movements were rendered. The physical test did not cross a camera boundary or trigger an F8 marker.

The monitor ran for 74.6 seconds. PresentMon recorded 3,192 presentations over about 53 seconds at 60.02 FPS with 48.32 / 32.41 FPS lows and a 36.58 ms maximum. The 52 complete Android draw seconds were 60.00 FPS with a 17 ms maximum interval. The difference merits a longer matched host presentation study. The recording has no proof of why the streams ended before the monitor. The lab does not contain game aim assist.

[Physical mouse report](sessions/1797431359321165-stride/report.html)
