# Engineering and validation

## Performance budgets

| Measurement | MVP target |
| --- | --- |
| Sustained gameplay, 1% low, 0.1% low | 60 / 55 / 45 FPS or better |
| Input mapping p99 | Under 1 ms, excluding transport and rendering |
| Idle launcher | Under 1% CPU and 100 MiB working set |
| Guest allocation | Start at 4096 MB and tune from evidence |
| Reliability | Zero unexplained input loss, stuck contacts or leftover Stride services |

## Before finishing a change

- Add a regression test for the behavior. For complex functions, benchmark realistic and worst-case inputs in a release build. Measure time, CPU, allocations or peak memory against the prior implementation. Include repeated calls and failure paths.
- For hot paths, keep work bounded. Avoid routine allocation, blocking I/O and per-event formatting on the input thread. Count queue overflows and lost samples. Test high polling rates, reversals, rebasing, simultaneous contacts, focus loss and disconnects.
- Measure launcher, VM and monitor separately. Report working set and private commit separately. Check memory trends after warm-up, after repeated start/stop and during a 30-minute soak for lifecycle or memory changes.
- Compare like workloads on the same build settings. Warm up, vary one factor, repeat three times and report the median plus outliers. Compare instrumentation enabled and disabled where it can perturb results. Investigate regressions before claiming an improvement.
- Record the commands, workload, results and any unmeasured risks in [progress.md](progress.md) at checkpoints. For documentation-only edits, verify links, paths and commands against the checkout.

## Test selection

Run from the repository root in PowerShell 7. Use the checks relevant to the change.

~~~powershell
. .\scripts\env.ps1
cargo fmt --check
cargo clippy --locked --release --all-targets -- -D warnings
.\scripts\build.ps1
python -B scripts\test_reports.py
.\scripts\test-history.ps1
.\scripts\check-launcher.ps1 -Seconds 60
~~~

The build script runs Rust tests, builds the release executable and assembles the Android debug APK. Historical replay depends on local November captures. Record missing fixtures as unavailable.

For integration checks, start with the default profile and a closed Stride device. Leave other players closed during measurement. Use a windowed guest for host presentation data.

~~~powershell
.\scripts\device.ps1
try {
    .\scripts\check-lab.ps1
    .\scripts\check-lab.ps1 -Core
    .\scripts\check-lab.ps1 -Drag
    .\scripts\check-lab.ps1 -Trail
    .\scripts\soak.ps1 -Seconds 1802
} finally {
    .\scripts\stop.ps1
}
~~~

The soak disables host presentation recording. Use the [README comparison procedure](../README.md#comparison-procedure) for passive player measurements.

For a 30-minute active controller run use `target\release\stride.exe soak-core` instead of the idle soak. Run only one controller at a time on the dedicated lab. Expect 180 sequences, 21,600 mouse packets and 900 paired contacts at the supplied 1080p settings. Confirm the incident window is complete, check memory after warm-up and compare guest sequence gaps, stream dequeues and lifetimes. The brief core check expects 480 packets. Do not mix these tests with physical capture.
