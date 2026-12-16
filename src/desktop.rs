//! Single UI thread. Win32 callbacks post commands, never retain Rust references.
use crate::{backend, session::Play, Profile};
use std::{
    mem::{size_of, zeroed},
    process::{Child, Command},
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{
        Input::{KeyboardAndMouse::GetAsyncKeyState, *},
        WindowsAndMessaging::*,
    },
};
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
const BG: u32 = 0x201711;
const PANEL: u32 = 0x32261d;
const FG: u32 = 0xf9f6ed;
const MUTED: u32 = 0xc2afa2;
const GREEN: u32 = 0xb1ed75;
const CMD: u32 = WM_APP + 1;
const REDRAW: u32 = WM_APP + 2;
unsafe extern "system" fn window(w: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_CLOSE => {
            PostMessageW(w, CMD, 99, 0);
            0
        }
        WM_PAINT => {
            let mut paint = zeroed();
            BeginPaint(w, &mut paint);
            EndPaint(w, &paint);
            PostMessageW(w, REDRAW, 0, 0);
            0
        }
        WM_ERASEBKGND => 1,
        WM_LBUTTONUP => {
            PostMessageW(w, CMD, 0, lp);
            0
        }
        WM_KILLFOCUS => {
            PostMessageW(w, CMD, 90, 0);
            0
        }
        _ => DefWindowProcW(w, msg, wp, lp),
    }
}
unsafe fn belongs(w: HWND, pid: u32) -> bool {
    let mut id = 0;
    !w.is_null() && GetWindowThreadProcessId(w, &mut id) != 0 && id == pid
}
unsafe extern "system" fn find(w: HWND, arg: LPARAM) -> BOOL {
    let (pid, best, area) = &mut *(arg as *mut (u32, HWND, i64));
    let mut r = zeroed();
    if belongs(w, *pid)
        && IsWindowVisible(w) != 0
        && IsIconic(w) == 0
        && GetWindowRect(w, &mut r) != 0
    {
        let a = (r.right - r.left) as i64 * (r.bottom - r.top) as i64;
        if a > *area {
            *area = a;
            *best = w
        }
    }
    1
}
struct Panel {
    dc: HDC,
    buttons: Vec<(RECT, usize)>,
}
impl Panel {
    unsafe fn rect(&self, x: i32, y: i32, w: i32, h: i32, color: u32) -> RECT {
        let r = RECT {
            left: x,
            top: y,
            right: x + w,
            bottom: y + h,
        };
        let brush = CreateSolidBrush(color);
        FillRect(self.dc, &r, brush);
        DeleteObject(brush);
        r
    }
    unsafe fn text(&self, x: i32, y: i32, size: i32, color: u32, s: &str) {
        let font = CreateFontW(
            -size,
            0,
            0,
            0,
            if size >= 20 { 650 } else { 450 },
            0,
            0,
            0,
            1,
            0,
            0,
            5,
            0,
            wide("Segoe UI").as_ptr(),
        );
        let old = SelectObject(self.dc, font);
        SetTextColor(self.dc, color);
        SetBkMode(self.dc, 1);
        let a = wide(s);
        TextOutW(self.dc, x, y, a.as_ptr(), a.len() as i32 - 1);
        SelectObject(self.dc, old);
        DeleteObject(font);
    }
    unsafe fn button(&mut self, id: usize, x: i32, y: i32, w: i32, label: &str, on: bool) {
        let r = self.rect(x, y, w, 40, if on { GREEN } else { 0x49362a });
        self.text(x + 14, y + 9, 16, if on { BG } else { FG }, label);
        self.buttons.push((r, id))
    }
    unsafe fn step(&mut self, id: usize, y: i32, label: &str, value: &str) {
        self.text(56, y + 10, 17, FG, label);
        self.button(id, 460, y, 44, "−", false);
        self.text(528, y + 9, 18, FG, value);
        self.button(id + 1, 712, y, 44, "+", false);
    }
}
struct Ui {
    selected: usize,
    binding: bool,
    owns_vm: bool,
    main: HWND,
    cover: HWND,
    p: Profile,
    tab: usize,
    buttons: Vec<(RECT, usize)>,
    note: String,
    play: Option<Play>,
    captured: bool,
    paused: bool,
    f2: bool,
    task: Option<(Child, bool)>,
    check: Instant,
}
impl Ui {
    unsafe fn paint(&mut self) {
        let dst = GetDC(self.main);
        let mut r = zeroed();
        GetClientRect(self.main, &mut r);
        let dc = CreateCompatibleDC(dst);
        let bmp = CreateCompatibleBitmap(dst, r.right, r.bottom);
        let old = SelectObject(dc, bmp);
        let mut a = Panel {
            dc,
            buttons: vec![],
        };
        a.rect(0, 0, r.right, r.bottom, BG);
        for i in 0..3 {
            a.rect(35 + 8 * i, 39 - 6 * i, 5, 10 + 6 * i, GREEN);
        }
        a.text(70, 21, 26, FG, "Stride");
        a.text(168, 30, 14, MUTED, "ANDROID   /   INPUT LAB");
        let state = if self.captured {
            "CAPTURED"
        } else if self.play.as_ref().is_some_and(Play::ready) {
            "CONNECTED"
        } else if self.task.is_some() {
            "WORKING"
        } else {
            "STANDBY"
        };
        a.rect(639, 35, 7, 7, GREEN);
        a.text(659, 26, 16, GREEN, state);
        for (i, label) in ["Home", "Controls", "Performance", "Diagnostics"]
            .iter()
            .enumerate()
        {
            a.button(i + 1, 34 + i as i32 * 188, 78, 182, label, self.tab == i);
        }
        a.rect(34, 142, 746, 326, PANEL);
        match self.tab {
            0 => {
                a.text(56, 162, 15, GREEN, "LOCAL DEVICE     /     API 35");
                a.text(56, 193, 32, FG, "Stride Input Lab");
                a.text(
                    56,
                    245,
                    18,
                    FG,
                    &format!(
                        "{} × {}     •     {} Hz requested     •     {} cores     •     {} MB",
                        self.p.width, self.p.height, self.p.fps, self.p.cores, self.p.memory_mb
                    ),
                );
                a.text(
                    56,
                    284,
                    16,
                    MUTED,
                    "Start Android, wait for the lab, then capture the mouse. F2 releases it.",
                );
                a.text(
                    56,
                    312,
                    16,
                    MUTED,
                    "Hold backtick for menu access. Press F8 to mark an input issue.",
                );
                a.button(10, 56, 388, 172, "Start Android", true);
                a.button(11, 240, 388, 191, "Capture   /   F2", false);
                a.button(12, 443, 388, 134, "Stop VM", false);
                a.button(13, 589, 388, 167, "Open logs", false);
            }
            1 => {
                a.step(
                    20,
                    160,
                    "Horizontal gain   /   px per count",
                    &format!("{:.3}", self.p.gain[0]),
                );
                a.step(
                    22,
                    213,
                    "Vertical gain   /   px per count",
                    &format!("{:.3}", self.p.gain[1]),
                );
                let label = [
                    "Forward",
                    "Left",
                    "Back",
                    "Right",
                    "Main",
                    "Secondary",
                    "Scope",
                    "Reload",
                    "Jump",
                    "Crouch",
                    "Slot 1",
                    "Slot 2",
                    "Slot 3",
                    "Slot 4",
                ][self.selected];
                a.button(50, 56, 277, 44, "‹", false);
                a.text(115, 285, 18, FG, label);
                a.button(51, 240, 277, 44, "›", false);
                let key = self.p.keys[self.selected];
                let binding = match key {
                    1 => "Left mouse".into(),
                    2 => "Right mouse".into(),
                    9 => "Tab".into(),
                    32 => "Space".into(),
                    48..=57 | 65..=90 => (key as u8 as char).to_string(),
                    _ => format!("VK {key}"),
                };
                a.button(
                    52,
                    300,
                    277,
                    261,
                    if self.binding {
                        "Press a key or Esc"
                    } else {
                        &binding
                    },
                    self.binding,
                );
                a.text(580, 287, 15, MUTED, "Click to rebind");
                let pos = if self.selected < 4 {
                    self.p.stick
                } else {
                    self.p.points[self.selected - 4]
                };
                for k in 0..2 {
                    let x = 56 + k as i32 * 334;
                    a.button(53 + 2 * k, x, 336, 44, "−", false);
                    a.text(
                        x + 60,
                        345,
                        17,
                        FG,
                        &format!("{}    {:.2}%", ["X", "Y"][k], pos[k] * 100.),
                    );
                    a.button(54 + 2 * k, x + 208, 336, 44, "+", false);
                }
                a.button(24, 56, 400, 171, "Save controls", true);
                a.button(25, 240, 400, 170, "Edit profile", false);
                a.button(26, 423, 400, 170, "Reload file", false);
            }
            2 => {
                a.step(
                    30,
                    159,
                    "Guest resolution",
                    &format!("{} × {}", self.p.width, self.p.height),
                );
                a.step(32, 214, "Guest CPU cores", &self.p.cores.to_string());
                a.step(34, 269, "Guest RAM", &format!("{} MB", self.p.memory_mb));
                a.step(
                    36,
                    324,
                    "Requested refresh rate",
                    &format!("{} Hz", self.p.fps),
                );
                a.button(24, 56, 400, 171, "Save settings", true);
                a.text(
                    244,
                    409,
                    16,
                    MUTED,
                    "Restart the device to apply. Game FPS may differ.",
                );
            }
            _ => {
                a.text(56, 163, 24, FG, "Session evidence");
                a.text(
                    56,
                    213,
                    17,
                    FG,
                    "F8 saves the preceding 30 seconds and the following 10 seconds.",
                );
                a.text(
                    56,
                    247,
                    16,
                    MUTED,
                    "Local metrics only. No screenshots, video or text input.",
                );
                a.text(56,281,16,MUTED,"Reports are finalized on session end. Review host and guest streams separately.");
                a.text(
                    56,
                    327,
                    16,
                    FG,
                    &self
                        .play
                        .as_ref()
                        .map_or("No session attached".into(), |s| {
                            s.log.dir.display().to_string()
                        }),
                );
                a.button(40, 56, 396, 167, "View sessions", true);
                a.button(41, 237, 396, 152, "Mark issue", false);
                a.button(42, 403, 396, 155, "End capture", false);
                a.button(43, 572, 396, 177, "Export latest", false);
            }
        }
        a.text(
            36,
            489,
            16,
            MUTED,
            &self.note.chars().take(92).collect::<String>(),
        );
        self.buttons = a.buttons;
        BitBlt(dst, 0, 0, r.right, r.bottom, dc, 0, 0, SRCCOPY);
        SelectObject(dc, old);
        DeleteObject(bmp);
        DeleteDC(dc);
        ReleaseDC(self.main, dst);
    }
    unsafe fn release(&mut self) {
        if !self.captured {
            return;
        }
        self.captured = false;
        ClipCursor(null());
        ShowCursor(1);
        ShowWindow(self.cover, SW_HIDE);
        if let Some(s) = &mut self.play {
            s.release();
        }
        self.note = "Mouse released. Use Capture or F2 to return.".into();
    }
    unsafe fn capture(&mut self) -> Result<(), String> {
        if self.task.is_some() {
            return Err("Wait for Android to finish starting.".into());
        }
        if !backend::available() || !backend::lab_active(&self.p) {
            return Err("Open Stride Input Lab and check the configured resolution.".into());
        }
        if self
            .play
            .as_ref()
            .is_some_and(|s| !s.ready() || s.profile != self.p)
        {
            self.play = None
        }
        if self.play.is_none() {
            let s = Play::open(self.p.clone())?;
            for _ in 0..80 {
                if s.ready() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(15))
            }
            if !s.ready() {
                return Err("Authenticated transport unavailable.".into());
            }
            self.play = Some(s);
        }
        let s = self.play.as_mut().unwrap();
        s.profile = self.p.clone();
        let mut best = (s.pid, null_mut::<core::ffi::c_void>(), 0i64);
        EnumWindows(Some(find), &mut best as *mut _ as isize);
        let mut r: RECT = zeroed();
        if best.2 < 50000 || GetWindowRect(best.1, &mut r) == 0 {
            return Err("Restore the visible Android window first.".into());
        }
        SetForegroundWindow(best.1);
        SetWindowPos(
            self.cover,
            HWND_TOP,
            r.left,
            r.top,
            r.right - r.left,
            r.bottom - r.top,
            SWP_SHOWWINDOW,
        );
        SetForegroundWindow(self.cover);
        if GetForegroundWindow() != self.cover || ClipCursor(&r) == 0 {
            ShowWindow(self.cover, SW_HIDE);
            return Err("Could not focus input surface.".into());
        }
        ShowCursor(0);
        self.captured = true;
        s.log.mark("capture");
        self.note = "Mouse captured. F2 or Esc releases all contacts.".into();
        Ok(())
    }
    unsafe fn command(&mut self, id: usize) -> Result<(), String> {
        let err = |e: std::io::Error| e.to_string();
        self.binding = false;
        match id {
            50 => self.selected = (self.selected + 13) % 14,
            51 => self.selected = (self.selected + 1) % 14,
            52 => {
                self.binding = true;
                self.note =
                    "Choose a key or mouse button. An existing assignment will swap.".into();
            }
            53..=56 => {
                let floor = if self.selected < 4 {
                    self.p.radius
                } else {
                    0.0
                };
                let pt = if self.selected < 4 {
                    &mut self.p.stick
                } else {
                    &mut self.p.points[self.selected - 4]
                };
                let v = &mut pt[(id - 53) / 2];
                *v = ((*v * 10000.).round() + if id.is_multiple_of(2) { 25. } else { -25. })
                    .clamp(floor * 10000., (1. - floor) * 10000. - 1.)
                    / 10000.;
            }
            1..=4 => self.tab = id - 1,
            10 if self.task.is_none() => {
                if backend::available() {
                    return Err("Stride is already running.".into());
                }
                self.p.validate()?;
                self.task = Some((backend::start(&self.p).map_err(err)?, true));
                self.note = "Starting Stride. First boot can take a minute.".into();
            }
            11 => {
                if self.captured {
                    self.release()
                } else {
                    self.capture()?
                }
            }
            12 if self.task.is_none() => {
                self.release();
                self.play = None;
                if !backend::available() {
                    return Err("No running Stride device found.".into());
                }
                self.owns_vm = false;
                self.task = Some((backend::stop().spawn().map_err(err)?, false));
                self.note = "Stopping the Stride device…".into();
            }
            13 | 40 => {
                let dir = if id == 13 { "local" } else { "sessions" };
                std::fs::create_dir_all(dir).map_err(err)?;
                let _ = Command::new("explorer.exe")
                    .arg(std::fs::canonicalize(dir).map_err(err)?)
                    .spawn()
                    .map_err(err)?;
            }
            20..=23 => {
                let g = &mut self.p.gain[(id - 20) / 2];
                *g = ((*g * 1000.).round() + if id.is_multiple_of(2) { -10. } else { 10. })
                    .clamp(1., 8000.)
                    / 1000.;
            }
            24 => {
                self.p.validate()?;
                std::fs::write("stride.toml", toml::to_string_pretty(&self.p).unwrap())
                    .map_err(err)?;
                self.note = "Profile saved. Restart Android for device changes.".into()
            }
            25 => {
                let _ = Command::new("notepad.exe")
                    .arg("stride.toml")
                    .spawn()
                    .map_err(err)?;
            }
            26 => {
                self.p = Profile::read()?;
                self.note = "Profile reloaded.".into()
            }
            30..=37 => {
                let step = if id.is_multiple_of(2) { -1 } else { 1 };
                match id {
                    30 | 31 => {
                        (self.p.width, self.p.height) = cycle(
                            &[(1280, 720), (1920, 1080), (2560, 1440)],
                            (self.p.width, self.p.height),
                            step,
                        )
                    }
                    32 | 33 => self.p.cores = cycle(&[2, 4, 6, 8], self.p.cores, step),
                    34 | 35 => {
                        self.p.memory_mb =
                            cycle(&[2048, 3072, 4096, 6144, 8192], self.p.memory_mb, step)
                    }
                    _ => self.p.fps = cycle(&[60, 90, 120, 144, 180, 240], self.p.fps, step),
                }
            }
            41 => {
                self.play
                    .as_ref()
                    .ok_or("Attach the lab first.")?
                    .log
                    .mark("marker");
                self.note = "Issue marked. Keep the session open for 10 seconds.".into()
            }
            42 => {
                self.release();
                self.play = None;
                self.note = "Session closed. Finalizing metrics…".into()
            }
            43 if self.task.is_none() => {
                self.task = Some((backend::script("export").spawn().map_err(err)?, false));
                self.note = "Exporting the last finished session…".into()
            }
            _ => {}
        }
        Ok(())
    }
}
fn cycle<T: Copy + PartialEq>(values: &[T], current: T, step: i32) -> T {
    let n = values.iter().position(|v| *v == current).unwrap_or(0) as i32;
    values[(n + step).clamp(0, values.len() as i32 - 1) as usize]
}

unsafe fn pointer(lp: LPARAM, s: &mut Play) -> bool {
    let mut raw: RAWINPUT = zeroed();
    let mut n = size_of::<RAWINPUT>() as u32;
    if GetRawInputData(
        lp as _,
        RID_INPUT,
        &mut raw as *mut _ as _,
        &mut n,
        size_of::<RAWINPUTHEADER>() as u32,
    ) == u32::MAX
    {
        s.log.mark("read_error");
        return false;
    }
    if raw.header.dwType != RIM_TYPEMOUSE {
        return true;
    }
    let m = raw.data.mouse;
    if m.usFlags & MOUSE_MOVE_ABSOLUTE != 0 {
        s.log.mark("absolute_mouse");
        return false;
    }
    let flags = m.Anonymous.Anonymous.usButtonFlags;
    for (bit, key, down) in [(1, 1, true), (2, 1, false), (4, 2, true), (8, 2, false)] {
        if flags & bit != 0 && !s.key(key, down) {
            return false;
        }
    }
    s.mouse(m.lLastX, m.lLastY)
}

impl Ui {
    unsafe fn tick(&mut self) {
        let mut refresh = false;
        if let Some((proc, start)) = &mut self.task {
            if let Ok(Some(exit)) = proc.try_wait() {
                if *start && exit.success() {
                    self.owns_vm = true;
                }
                self.note = if !exit.success() {
                    "Operation failed. Check local logs and SDK settings."
                } else if *start {
                    "Lab ready. Use Capture to try the controls."
                } else {
                    "Operation complete."
                }
                .into();
                self.task = None;
                refresh = true;
            }
        }
        let fg = GetForegroundWindow();
        if self.captured && (fg != self.cover || self.play.as_ref().is_none_or(|s| !s.ready())) {
            self.release();
            self.paused = false;
            refresh = true;
        }
        if self
            .play
            .as_ref()
            .is_some_and(|s| !s.ready() || s.profile != self.p)
        {
            self.play = None;
            self.note = "Session ended after disconnection or a profile change.".into();
            refresh = true
        }
        if !self.captured {
            let local = fg == self.main || self.play.as_ref().is_some_and(|s| belongs(fg, s.pid));
            let f2 = local && !self.binding && GetAsyncKeyState(113) < 0;
            if local && ((f2 && !self.f2) || (self.paused && GetAsyncKeyState(192) >= 0)) {
                self.paused = false;
                if let Err(e) = self.capture() {
                    self.note = e
                }
                refresh = true;
            }
            if !local {
                self.paused = false
            }
            self.f2 = f2;
        }
        if self.check.elapsed() > Duration::from_secs(1) {
            if self.owns_vm && self.task.is_none() && !backend::available() {
                self.owns_vm = false;
                self.release();
                self.play = None;
                let _ = backend::stop().spawn();
                self.note = "Device closed.".into();
                refresh = true;
            }
            self.check = Instant::now();
            if let Some(s) = &self.play {
                if !s.ready() {
                    self.release();
                    self.play = None;
                    refresh = true
                }
            }
        }
        if refresh {
            self.paint()
        }
    }
    unsafe fn interact(&mut self, m: &MSG) -> bool {
        let id = m.wParam;
        match m.message {
            REDRAW => self.paint(),
            CMD => {
                if id == 99 {
                    return false;
                }
                if id == 90 {
                    if m.hwnd == self.main && self.binding {
                        self.binding = false;
                        self.paint();
                    }
                    if m.hwnd == self.cover && GetForegroundWindow() != self.cover {
                        self.release();
                        self.paint()
                    }
                } else if m.hwnd == self.main {
                    let (x, y) = (m.lParam as u16 as i32, (m.lParam >> 16) as u16 as i32);
                    if let Some((_, button)) = self
                        .buttons
                        .iter()
                        .find(|(r, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom)
                    {
                        if let Err(e) = self.command(*button) {
                            self.note = e
                        }
                        self.paint()
                    }
                }
            }
            WM_KEYDOWN | WM_LBUTTONUP | WM_RBUTTONUP if self.binding && m.hwnd == self.main => {
                let key = match m.message {
                    WM_LBUTTONUP => 1,
                    WM_RBUTTONUP => 2,
                    _ => id as u16,
                };
                self.binding = false;
                let backup = self.p.keys;
                if let Some(i) = backup.iter().position(|&k| k == key) {
                    self.p.keys.swap(i, self.selected)
                } else {
                    self.p.keys[self.selected] = key
                }
                if self.p.validate().is_err() {
                    self.p.keys = backup;
                    self.note = "Cancelled or reserved key.".into();
                } else {
                    self.note = "Assignment updated. Save controls to keep it.".into()
                }
                self.paint();
                return true;
            }
            WM_TIMER => self.tick(),
            WM_INPUT if m.hwnd == self.cover && self.captured => {
                if GetForegroundWindow() != self.cover
                    || !pointer(m.lParam, self.play.as_mut().unwrap())
                {
                    self.release();
                    self.note = "Capture stopped. Check the input diagnostic counters.".into();
                    self.paint();
                }
            }
            WM_KEYDOWN | WM_KEYUP if self.captured && m.hwnd == self.cover => {
                let down = m.message == WM_KEYDOWN;
                if down && m.lParam & (1 << 30) != 0 {
                    return true;
                }
                match id {
                    113 | 27 | 192 if down => {
                        self.f2 = id == 113;
                        self.paused = id == 192;
                        let pid = self.play.as_ref().unwrap().pid;
                        self.release();
                        let mut best = (pid, null_mut::<core::ffi::c_void>(), 0i64);
                        EnumWindows(Some(find), &mut best as *mut _ as isize);
                        if !best.1.is_null() {
                            SetForegroundWindow(best.1);
                        }
                        self.paint()
                    }
                    119 if down => {
                        let _ = self.command(41);
                        self.paint()
                    }
                    _ => {
                        if !self.play.as_mut().unwrap().key(id as u16, down) {
                            self.release();
                            self.paint()
                        }
                    }
                }
            }
            _ => {}
        }
        true
    }
}
pub fn run(p: Profile) -> Result<(), String> {
    unsafe {
        let instance = GetModuleHandleW(null());
        let name = wide("StrideWindow");
        let mut wc: WNDCLASSW = zeroed();
        wc.lpfnWndProc = Some(window);
        wc.hInstance = instance;
        wc.lpszClassName = name.as_ptr();
        wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
        if RegisterClassW(&wc) == 0 {
            return Err("Window registration failed".into());
        }
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 814,
            bottom: 536,
        };
        AdjustWindowRect(&mut rect, style, 0);
        let main = CreateWindowExW(
            0,
            name.as_ptr(),
            wide("Stride  /  Android Input Lab").as_ptr(),
            style,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            rect.right - rect.left,
            rect.bottom - rect.top,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        let cover = CreateWindowExW(
            WS_EX_LAYERED | WS_EX_TOOLWINDOW,
            name.as_ptr(),
            wide("Stride Input").as_ptr(),
            WS_POPUP,
            0,
            0,
            1,
            1,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if main.is_null()
            || cover.is_null()
            || SetLayeredWindowAttributes(cover, 0, 1, LWA_ALPHA) == 0
        {
            return Err("Could not create input surface".into());
        }
        let device = RAWINPUTDEVICE {
            usUsagePage: 1,
            usUsage: 2,
            dwFlags: 0,
            hwndTarget: cover,
        };
        if RegisterRawInputDevices(&device, 1, size_of::<RAWINPUTDEVICE>() as u32) == 0 {
            return Err("Raw input unavailable".into());
        }
        let mut ui = Ui {
            selected: 4,
            binding: false,
            owns_vm: false,
            p,
            main,
            cover,
            task: None,
            play: None,
            note: "Ready. Controls are enabled only for the local Android lab.".into(),
            tab: 0,
            buttons: vec![],
            paused: false,
            captured: false,
            f2: false,
            check: Instant::now(),
        };
        if cfg!(test) {
            for id in 1..=4 {
                ui.command(id)?;
                ui.paint();
                assert!(ui.buttons.len() >= 7);
            }
            ui.command(37)?;
            assert_eq!(ui.p.fps, 90);
            ui.command(36)?;
            assert_eq!(ui.p.fps, 60);
            DestroyWindow(cover);
            DestroyWindow(main);
            return Ok(());
        }
        // A hidden PowerShell launcher may override the first ShowWindow call.
        ShowWindow(main, SW_SHOW);
        if IsWindowVisible(main) == 0 {
            ShowWindow(main, SW_SHOW);
        }
        SetTimer(main, 1, 50, None);
        let mut msg = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            let remapping = ui.binding
                && msg.hwnd == main
                && matches!(msg.message, WM_KEYDOWN | WM_LBUTTONUP | WM_RBUTTONUP);
            if !ui.interact(&msg) {
                break;
            }
            if remapping {
                continue;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        ui.release();
        ui.play = None;
        if let Some((mut child, starting)) = ui.task.take() {
            let success = child.wait().is_ok_and(|s| s.success());
            if starting && success {
                ui.owns_vm = true;
            }
        }
        if ui.owns_vm {
            let _ = backend::stop().status();
        }
        DestroyWindow(cover);
        DestroyWindow(main);
        Ok(())
    }
}
#[test]
fn hidden_native_pages() {
    let p: Profile = toml::from_str(include_str!("../stride.toml")).unwrap();
    run(p).unwrap()
}
