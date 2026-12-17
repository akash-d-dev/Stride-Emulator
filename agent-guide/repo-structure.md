# Repository map

Start with [README.md](../README.md) for setup and usage. [FINDINGS.md](../FINDINGS.md) records the initial investigation. Keep the [tracker](progress.md) current as the project evolves.

| Responsibility | Where to look |
| --- | --- |
| Windows launcher and CLI | [Start.cmd](../Start.cmd), [main.rs](../src/main.rs), [desktop.rs](../src/desktop.rs) |
| Profile, sensitivity, normalized HUD points and contact state | [stride.toml](../stride.toml), [input.rs](../src/input.rs) |
| MAX layout and drag editor | [Built-in defaults](../profiles/default-max.toml), [layout.rs](../src/layout.rs), [editor.rs](../src/desktop/editor.rs). Local saves go to ignored `profiles/free-fire-max.toml`. |
| F8 comparison and interactive report | [incidents.py](../scripts/incidents.py), [incident-chart.js](../scripts/incident-chart.js) |
| Manual MAX capture | [Desktop](../src/desktop.rs) starts the session. [Backend](../src/backend.rs) checks exact foreground identity and geometry. [Session](../src/session.rs) manages the stream, focus watchdog and monitoring. The check-max command is read-only. |
| Passive Android presentation sampling | [measure.ps1](../scripts/measure.ps1), [presentation.py](../scripts/presentation.py) |
| Runtime lifecycle, cutout and lab identity checks | [backend.rs](../src/backend.rs), [device.ps1](../scripts/device.ps1), [display.ps1](../scripts/display.ps1), [stop.ps1](../scripts/stop.ps1) |
| Free Fire MAX compatibility | [free-fire-max.ps1](../scripts/free-fire-max.ps1) with `-Action Status`, `Store`, `Launch`, passive `Observe`, `Exits` or isolated `Import`. See [exit classification](../scripts/max-exits.ps1), [Play file checks](../scripts/play-set.ps1) and [offline regression tests](../scripts/test-compatibility.ps1). |
| Active session, bounded delivery and authenticated emulator gRPC | [session.rs](../src/session.rs), [transport.rs](../src/transport.rs) |
| Android touch visualization and draw timing | [Lab.kt](../lab/src/main/java/dev/stride/lab/Lab.kt) |
| Event history, F8 markers, resource and guest sampling | [record.rs](../src/record.rs), [monitor.ps1](../scripts/monitor.ps1) |
| Frame statistics, comparison and reports | [metrics.rs](../src/metrics.rs), [compare.ps1](../scripts/compare.ps1), [report.py](../scripts/report.py), [export.ps1](../scripts/export.ps1) |
| Toolchain paths, builds and tests | [env.ps1](../scripts/env.ps1), [build.ps1](../scripts/build.ps1), [test commands](engineering.md) |

Trace input from Win32 Raw Input through the session and mapping engine to the transport, then compare the guest's Android events. Keep analysis and disk I/O off the input path.

Local-only directories include `sessions/` for captures and reports, `local/` for runtime logs and PresentMon, and `target/` and `lab/build/` for generated builds. This PC keeps the Android SDK, AVD and Java tooling under `E:\Stride`. Check the actual paths before assuming another machine matches.
