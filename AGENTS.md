# Stride

Stride is a Windows-native Android gaming emulator project focused on **Free Fire MAX**. We own the controls, diagnostics and desktop app and use an existing Android engine. Start by reading [the progress tracker](agent-guide/progress.md) for what actually works and the next checkpoint.

## Priorities

1. **Input first.** Preserve Default aim assist and fine diagonal movement during and after firing. Camera, movement and action contacts must stay independent. Correctness must never depend on manual resets.
2. **Playable MVP.** Verify a permitted runtime and official game installation, then demonstrate stable 60 FPS with 1% lows ≥55 and 0.1% lows ≥45. Keep diagnostics local, useful and cheap.
3. **Long term.** Reach stable 120 FPS with lows ≥100/80, then explore 180 and 240 Hz where supported. Minimize CPU, memory and latency without sacrificing control quality or frame pacing. Replace engine components only when measurements justify it.

## Working agreement

- Use [the repo map](agent-guide/repo-structure.md), [engineering guidelines](agent-guide/engineering.md) and [gotchas](agent-guide/gotchas.md) before changing the relevant subsystem. Keep synthetic input confined to the Android lab. Preserve game integrity and the user's existing emulator setup.
- Test behavior, performance and memory for code changes, especially complex or frequently executed paths. Report what remains unverified.
- **At every major checkpoint, update [progress.md](agent-guide/progress.md) in the same change.** Record the result, evidence, limitations and next step. This includes failed experiments that change our direction.
- **`agent-guide/` is the shared project memory.** Keep durable decisions, discoveries and instructions there. Extend the appropriate file or create a focused Markdown file and link it here. Keep this brief. Keep raw captures, credentials and machine-specific logs out of Git.
