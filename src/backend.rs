//! Operations that depend on the emulator backend. The input engine only emits Changes.
use crate::{
    input::Profile,
    transport::{discovery, Link},
};
use std::{
    os::windows::process::CommandExt,
    path::Path,
    process::{Child, Command},
};
pub fn available() -> bool {
    discovery().is_ok()
}
pub fn connect() -> Result<(u32, Link), String> {
    let (pid, port, token) = discovery()?;
    Ok((pid, Link::open(port, token)))
}
pub fn stop() -> Command {
    script("stop")
}
pub fn script(name: &str) -> Command {
    let mut cmd = Command::new("pwsh.exe");
    cmd.creation_flags(0x08000000)
        .args(["-NoProfile", "-File", &format!("scripts/{name}.ps1")]);
    cmd
}
pub fn start(p: &Profile) -> std::io::Result<Child> {
    std::fs::create_dir_all("local")?;
    let f = std::fs::File::create("local/start.log")?;
    script("device")
        .args([
            "-Width",
            &p.width.to_string(),
            "-Height",
            &p.height.to_string(),
            "-Cores",
            &p.cores.to_string(),
            "-MemoryMB",
            &p.memory_mb.to_string(),
            "-Fps",
            &p.fps.to_string(),
        ])
        .stdout(f.try_clone()?)
        .stderr(f)
        .spawn()
}
pub fn lab_active(p: &Profile) -> bool {
    let adb = |cmd: &[&str]| {
        Command::new(Path::new(&p.sdk).join("platform-tools/adb.exe"))
            .creation_flags(0x08000000)
            .args(["-P", "5041", "-s", "emulator-5580"])
            .args(cmd)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
            .unwrap_or_default()
    };
    adb(&["emu", "avd", "name"]).lines().next().map(str::trim) == Some("Stride")
        && adb(&["shell", "wm", "size"])
            .trim()
            .ends_with(&format!("{}x{}", p.width, p.height))
        && adb(&["shell", "dumpsys", "window"])
            .lines()
            .any(|l| l.contains("mCurrentFocus=") && l.contains("dev.stride.lab/"))
}
