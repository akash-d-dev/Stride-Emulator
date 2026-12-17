//! Operations that depend on the emulator backend. The input engine only emits Changes.
use crate::{
    input::Profile,
    transport::{discovery, max_device, Link},
};
use std::{
    os::windows::process::CommandExt,
    path::Path,
    process::{Child, Command},
};
pub fn available() -> bool {
    discovery().is_ok()
}
#[derive(Clone, Copy, PartialEq)]
pub enum Surface {
    Lab(u32),
    Max(u32),
}
impl Surface {
    pub fn is_max(self) -> bool {
        matches!(self, Self::Max(_))
    }
    pub fn pid(self) -> u32 {
        match self {
            Self::Lab(id) | Self::Max(id) => id,
        }
    }
    fn identity(self) -> (&'static str, &'static str) {
        match self {
            Self::Lab(_) => ("Stride", "dev.stride.lab"),
            Self::Max(_) => ("Stride37", "com.dts.freefiremax"),
        }
    }
    pub fn matches(self, p: &Profile, name: &str, size: &str, display: &str) -> bool {
        let (avd, package) = self.identity();
        let mut focus = display
            .lines()
            .filter_map(|line| line.trim().strip_prefix("mCurrentFocus="));
        let Some(current) = focus.next() else {
            return false;
        };
        (!self.is_max() || p.region.is_some())
            && name.lines().next().map(str::trim) == Some(avd)
            && size == format!("{}x{}", p.width, p.height)
            && focus.next().is_none()
            && current.split_whitespace().any(|s| {
                s.split_once('/').is_some_and(|(pkg, activity)| {
                    pkg == package && !activity.trim_end_matches('}').is_empty()
                })
            })
    }
}
pub fn surface() -> Option<Surface> {
    if let Ok((pid, _, _)) = discovery() {
        return Some(Surface::Lab(pid));
    }
    max_device().ok().map(|(pid, _, _)| Surface::Max(pid))
}
// The CLI replay and lab checks always use discovery() for API 35.
pub fn connect(trace: Option<crate::record::Trace>) -> Result<(u32, Link), String> {
    let (pid, port, token) = discovery()?;
    Ok((pid, Link::open(port, token, trace)))
}
pub fn manual_link(target: Surface, trace: crate::record::Trace) -> Result<Link, String> {
    let (pid, port, token) = if target.is_max() {
        max_device()?
    } else {
        discovery()?
    };
    if pid != target.pid() {
        return Err("Android restarted. Select the device again.".into());
    }
    Ok(Link::open(port, token, Some(trace)))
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
pub fn start(p: &Profile, max: bool) -> std::io::Result<Child> {
    std::fs::create_dir_all("local")?;
    let f = std::fs::File::create("local/start.log")?;
    script("device")
        .args([
            "-Device",
            if max { "Stride37" } else { "Stride" },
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
pub fn configure_lab(p: &Profile) -> Result<(), String> {
    if !lab_active(p) {
        return Err("Open the dedicated Input Lab first.".into());
    }
    let points = crate::layout::markers(p)
        .into_iter()
        .flatten()
        .chain([p.radius])
        .map(|x| format!("{x:.8}"))
        .collect::<Vec<_>>()
        .join(",");
    let starts = [false, true]
        .into_iter()
        .flat_map(|drag| {
            (-1..=1).flat_map(move |x| (-1..=1).flat_map(move |y| p.restart([x, y], drag)))
        })
        .map(|v| v.to_string())
        .collect::<Vec<_>>()
        .join(",");
    let status = Command::new(Path::new(&p.sdk).join("platform-tools/adb.exe"))
        .creation_flags(0x08000000)
        .args([
            "-P",
            "5041",
            "-s",
            "emulator-5580",
            "shell",
            "am",
            "broadcast",
            "-p",
            "dev.stride.lab",
            "-a",
            "dev.stride.lab.LAYOUT",
            "--es",
            "points",
            &points,
            "--es",
            "look_starts",
            &starts,
            "--ez",
            "drag",
            if p.drag_fire { "true" } else { "false" },
        ])
        .output()
        .map_err(|e| e.to_string())?;
    if !status.status.success()
        || !String::from_utf8_lossy(&status.stdout)
            .lines()
            .any(|s| s.trim() == "Broadcast completed: result=1")
    {
        return Err("Update Input Lab with Start Android before capturing.".into());
    }
    Ok(())
}
pub fn lab_active(p: &Profile) -> bool {
    let Some(target @ Surface::Lab(_)) = surface() else {
        return false;
    };
    active(p, target)
}
pub fn active(p: &Profile, target: Surface) -> bool {
    if surface() != Some(target) {
        return false;
    }
    // One foreground snapshot instead of spawning three adb processes per
    // poll. Only request the identity, active display geometry and focus.
    let output = Command::new(Path::new(&p.sdk).join("platform-tools/adb.exe"))
        .creation_flags(0x08000000)
        .args(["-P", "5041", "-s", "emulator-5580", "shell",
          "getprop ro.boot.qemu.avd_name; dumpsys window displays | grep -E 'mCurrentFocus=|init=[0-9]'"])
        .output();
    let Ok(output) = output else { return false };
    output.status.success() && valid_snapshot(target, p, &String::from_utf8_lossy(&output.stdout))
}

fn valid_snapshot(target: Surface, p: &Profile, output: &str) -> bool {
    let mut sizes = output
        .lines()
        .filter(|line| line.trim_start().starts_with("init="))
        .flat_map(|line| {
            line.split_whitespace()
                .filter_map(|w| w.strip_prefix("cur="))
        });
    let Some(size) = sizes.next() else {
        return false;
    };
    sizes.next().is_none() && target.matches(p, output, size, output)
}

#[test]
fn manual_target_requires_exact_device_layout_and_foreground() {
    let base: Profile = toml::from_str(include_str!("../stride.toml")).unwrap();
    let p = crate::layout::load(&base, true).unwrap();
    let max = Surface::Max(123);
    let size = "1920x1080";
    let game = "  mCurrentFocus=Window{123 u0 com.dts.freefiremax/.Main}";
    let sample = format!("Stride37\n init=1920x1080 320dpi cur=1920x1080 app=1920x1080\n{game}");
    assert!(valid_snapshot(max, &p, &sample));
    assert!(!valid_snapshot(
        max,
        &p,
        &sample.replace("cur=1920x1080", "cur=1080x1920")
    ));
    assert!(!valid_snapshot(
        max,
        &p,
        &format!("{sample}\n init=1920x1080 cur=1920x1080")
    ));
    assert!(!valid_snapshot(max, &p, game));
    assert!(max.matches(&p, "Stride37\r\nOK", size, game));
    assert!(!max.matches(&base, "Stride37", size, game));
    assert!(!max.matches(&p, "Stride", size, game));
    assert!(!max.matches(&p, "Stride37", "11920x1080", game));
    assert!(!max.matches(
        &p,
        "Stride37",
        &format!("{size}\nOverride size: 1280x720"),
        game
    ));
    assert!(!Surface::Lab(123).matches(&p, "Stride", size, game));
    for display in [
        "mCurrentFocus=null",
        "mCurrentFocus=Window{123 u0 com.dts.freefiremax.fake/.Main}",
        "mCurrentFocus=Window{123 u0 dev.stride.lab/.Lab}",
        "mCurrentFocus=Window{123 u0 com.android.systemui/.Notification}",
    ] {
        assert!(!max.matches(&p, "Stride37", size, display));
        assert!(!max.matches(&p, "Stride37", size, &format!("{game}\n{display}")));
    }
}
