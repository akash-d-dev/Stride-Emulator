use super::*;
use crate::layout;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};

pub(super) struct Editor {
    original: Profile,
    pub target: HWND,
    drag: Option<usize>,
    selected: usize,
    buttons: Vec<(RECT, usize)>,
    error: bool,
    pressed: Option<usize>,
}
pub(super) unsafe fn viewport(target: HWND, p: &Profile) -> Option<RECT> {
    let mut r: RECT = zeroed();
    let mut origin: POINT = zeroed();
    if IsWindowVisible(target) == 0
        || IsIconic(target) != 0
        || GetClientRect(target, &mut r) == 0
        || ClientToScreen(target, &mut origin) == 0
    {
        return None;
    }
    let (w, h) = (r.right, r.bottom);
    let scale = (w as f64 / p.width as f64).min(h as f64 / p.height as f64);
    let (vw, vh) = (
        (p.width as f64 * scale).round() as i32,
        (p.height as f64 * scale).round() as i32,
    );
    if vw < 540 || vh < 300 {
        return None;
    }
    let left = origin.x + (w - vw) / 2;
    let top = origin.y + (h - vh) / 2;
    Some(RECT {
        left,
        top,
        right: left + vw,
        bottom: top + vh,
    })
}
unsafe fn position(window: HWND, r: &RECT, passive: bool) {
    SetWindowPos(
        window,
        HWND_TOP,
        r.left,
        r.top,
        r.right - r.left,
        r.bottom - r.top,
        SWP_SHOWWINDOW | if passive { SWP_NOACTIVATE } else { 0 },
    );
}
fn pixels(p: &Profile, w: i32, h: i32) -> [[i32; 2]; 4] {
    layout::markers(p).map(|xy| {
        [
            (xy[0] * w as f64).round() as i32,
            (xy[1] * h as f64).round() as i32,
        ]
    })
}
fn nearest(p: &Profile, w: i32, h: i32, x: i32, y: i32) -> Option<usize> {
    pixels(p, w, h)
        .iter()
        .enumerate()
        .map(|(i, c)| (i, (c[0] - x).pow(2) + (c[1] - y).pow(2)))
        .min_by_key(|x| x.1)
        .filter(|(_, d)| *d <= 38 * 38)
        .map(|(i, _)| i)
}
fn caption(k: u16) -> String {
    match k {
        1 => "LMB".into(),
        2 => "RMB".into(),
        32 => "Space".into(),
        9 => "Tab".into(),
        48..=57 | 65..=90 => (k as u8 as char).to_string(),
        _ => format!("VK{k}"),
    }
}
impl Ui {
    pub(super) unsafe fn open_editor(&mut self) -> Result<(), String> {
        if self.task.is_some() {
            return Err("Wait for the current task to finish.".into());
        }
        self.paused = false;
        self.release();
        self.play = None;
        let id = crate::transport::editor_pid()
            .map_err(|_| "Open the windowed Input Lab or Stride37 first.")?;
        let mut best = (id, null_mut::<core::ffi::c_void>(), 0i64);
        EnumWindows(Some(find), &mut best as *mut _ as isize);
        let r = viewport(best.1, &self.p)
            .ok_or("Restore the Android window and enlarge it to at least 540 × 300.")?;
        if self.p.region.is_none() {
            self.p = layout::load(&self.p, false)?;
        }
        self.selected = 4;
        self.editor = Some(Editor {
            original: self.p.clone(),
            target: best.1,
            drag: None,
            selected: 0,
            buttons: vec![],
            error: false,
            pressed: None,
        });
        SetLayeredWindowAttributes(self.cover, 0, 166, LWA_ALPHA);
        SetForegroundWindow(best.1);
        position(self.cover, &r, false);
        SetForegroundWindow(self.cover);
        if GetForegroundWindow() != self.cover {
            self.finish_editor(false);
            return Err("Could not focus the layout editor.".into());
        }
        self.draw_controls();
        Ok(())
    }
    pub(super) unsafe fn finish_editor(&mut self, save: bool) {
        let Some(mut ed) = self.editor.take() else {
            return;
        };
        ReleaseCapture();
        if save {
            if let Err(err) = layout::save(&self.p) {
                ed.error = true;
                ed.drag = None;
                self.editor = Some(ed);
                self.note = err;
                self.draw_controls();
                return;
            }
            self.note = "MAX layout saved. Use Capture from Home when ready.".into();
        } else {
            self.p = ed.original;
            self.note = "Layout edits discarded.".into();
        }
        ShowWindow(self.cover, SW_HIDE);
        SetLayeredWindowAttributes(self.cover, 0, 1, LWA_ALPHA);
        self.paint();
    }
    pub(super) unsafe fn draw_controls(&mut self) {
        let edit = self.editor.is_some();
        if !edit && !(self.captured && self.hints && self.p.region.is_some()) {
            ShowWindow(self.legend, SW_HIDE);
            return;
        }
        let target = if edit { self.cover } else { self.legend };
        if !edit && IsWindowVisible(self.legend) == 0 {
            let mut viewport: RECT = zeroed();
            GetWindowRect(self.cover, &mut viewport);
            position(target, &viewport, true);
        }
        let mut r: RECT = zeroed();
        GetClientRect(target, &mut r);
        let (w, h) = (r.right, r.bottom);
        let dst = GetDC(target);
        let dc = CreateCompatibleDC(dst);
        let bmp = CreateCompatibleBitmap(dst, w, h);
        let old = SelectObject(dc, bmp);
        let mut a = Panel {
            dc,
            buttons: vec![],
        };
        a.rect(0, 0, w, h, BG);
        SetBkMode(dc, TRANSPARENT as i32);
        let p = &self.p;
        let pts = pixels(p, w, h);
        let keys = p.keys;
        let labels = [
            "Look".into(),
            keys[..4]
                .iter()
                .map(|k| caption(*k))
                .collect::<Vec<_>>()
                .join(""),
            caption(keys[4]),
            caption(keys[6]),
        ];
        let brush = SelectObject(dc, GetStockObject(HOLLOW_BRUSH));
        if let Some(ed) = &mut self.editor {
            let pen = CreatePen(PS_DASH, 1, MUTED);
            let oldpen = SelectObject(dc, pen);
            let [[x0, x1], [y0, y1]] = p.limits();
            MoveToEx(dc, w / 2, 0, null_mut());
            LineTo(dc, w / 2, h);
            Rectangle(
                dc,
                x0 * w / p.width,
                y0 * h / p.height,
                x1 * w / p.width,
                y1 * h / p.height,
            );
            let [x, y] = pts[1];
            let radius = (p.radius * h as f64) as i32;
            Ellipse(dc, x - radius, y - radius, x + radius, y + radius);
            SelectObject(dc, oldpen);
            DeleteObject(pen);
            let left = (w - 500) / 2;
            let y = if pts[ed.selected][1] < 110 {
                h - 96
            } else {
                10
            };
            a.rect(left, y, 500, 86, PANEL);
            let note = if ed.error {
                "Save failed. Check the profile and try again."
            } else {
                "Drag a ring   /   Wheel changes look or stick size"
            };
            a.text(left + 16, y + 7, 16, FG, note);
            a.button(1, left + 12, y + 36, 94, "Save", true);
            a.button(2, left + 114, y + 36, 96, "Cancel", false);
            a.button(3, left + 218, y + 36, 104, "Defaults", false);
            let [x, y0] = layout::markers(p)[ed.selected];
            a.text(
                left + 334,
                y + 44,
                16,
                FG,
                &format!("{:.1}%   {:.1}%", x * 100., y0 * 100.),
            );
            ed.buttons = std::mem::take(&mut a.buttons);
        }
        for (i, [x, y]) in pts.into_iter().enumerate() {
            let active = self.editor.as_ref().is_some_and(|ed| ed.selected == i);
            let color = if active { 0x52d6ff } else { GREEN };
            let pen = CreatePen(PS_SOLID, if edit { 3 } else { 2 }, color);
            let oldpen = SelectObject(dc, pen);
            let z = if edit { 27 } else { 19 };
            Ellipse(dc, x - z, y - z, x + z, y + z);
            SelectObject(dc, oldpen);
            DeleteObject(pen);
            a.rect(x - 2, y - 2, 5, 5, color);
            let label = &labels[i];
            let length = (label.len() as i32 * 10 + 12).min(w);
            let left = (x - length / 2).clamp(0, w - length);
            let top = if y < z + 28 { y + z + 3 } else { y - z - 26 };
            a.rect(left, top, length, 23, PANEL);
            a.text(left + 6, top + 2, 16, FG, label);
        }
        SelectObject(dc, brush);
        BitBlt(dst, 0, 0, w, h, dc, 0, 0, SRCCOPY);
        SelectObject(dc, old);
        DeleteObject(bmp);
        DeleteDC(dc);
        ReleaseDC(target, dst);
    }
    pub(super) unsafe fn editor_event(&mut self, m: &MSG) {
        let Some(ed) = &mut self.editor else { return };
        let mut rect: RECT = zeroed();
        GetClientRect(self.cover, &mut rect);
        let (w, h) = (rect.right, rect.bottom);
        let (x, y) = (m.lParam as i16 as i32, (m.lParam >> 16) as i16 as i32);
        match m.message {
            WM_KEYDOWN if m.wParam == 27 => return self.finish_editor(false),
            WM_KEYDOWN if m.wParam == 13 => return self.finish_editor(true),
            CMD if m.wParam == 99 || (m.wParam == 90 && GetForegroundWindow() != self.cover) => {
                return self.finish_editor(false)
            }
            WM_LBUTTONDOWN => {
                let button = ed
                    .buttons
                    .iter()
                    .find(|(r, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom)
                    .map(|b| b.1);
                ed.pressed = button;
                if button.is_none() {
                    if let Some(i) = nearest(&self.p, w, h, x, y) {
                        ed.drag = Some(i);
                        ed.selected = i;
                        SetCapture(self.cover);
                    }
                }
            }
            WM_MOUSEMOVE if ed.drag.is_some() && m.wParam & 1 != 0 => {
                layout::place(
                    &mut self.p,
                    ed.selected,
                    [x as f64 / w as f64, y as f64 / h as f64],
                );
            }
            WM_LBUTTONUP => {
                ed.drag = None;
                ReleaseCapture();
                let button = ed.pressed.take().filter(|id| {
                    ed.buttons.iter().any(|(r, n)| {
                        n == id && x >= r.left && x < r.right && y >= r.top && y < r.bottom
                    })
                });
                match button {
                    Some(1) => return self.finish_editor(true),
                    Some(2) => return self.finish_editor(false),
                    Some(3) => {
                        if let Ok(p) = layout::load(&self.p, true) {
                            self.p = p;
                            ed.error = false;
                        }
                    }
                    _ => (),
                }
            }
            WM_MOUSEWHEEL => {
                let mut pt = POINT { x, y };
                ScreenToClient(self.cover, &mut pt);
                if let Some(i) = nearest(&self.p, w, h, pt.x, pt.y) {
                    ed.selected = i
                }
                layout::resize(
                    &mut self.p,
                    ed.selected,
                    ((m.wParam >> 16) as i16).signum() as f64,
                );
            }
            REDRAW => (),
            _ => return,
        }
        self.draw_controls();
    }
}
#[cfg(test)]
pub(super) unsafe fn exercise_hidden_editor(ui: &mut Ui) {
    let original = ui.p.clone();
    SetWindowPos(
        ui.cover,
        HWND_TOP,
        0,
        0,
        1280,
        720,
        SWP_NOACTIVATE | SWP_NOZORDER,
    );
    ui.editor = Some(Editor {
        original: original.clone(),
        target: ui.main,
        drag: None,
        selected: 0,
        buttons: vec![],
        error: false,
        pressed: None,
    });
    ui.draw_controls();
    let [x, y] = pixels(&ui.p, 1280, 720)[2];
    let mut msg: MSG = zeroed();
    msg.hwnd = ui.cover;
    for (event, px, py) in [
        (WM_LBUTTONDOWN, x, y),
        (WM_MOUSEMOVE, 960, 540),
        (WM_LBUTTONUP, 960, 540),
    ] {
        msg.message = event;
        msg.wParam = 1;
        msg.lParam = ((py << 16) | px) as isize;
        ui.editor_event(&msg)
    }
    assert_eq!(ui.p.points[0], [0.75, 0.75]);
    msg.message = WM_KEYDOWN;
    msg.wParam = 27;
    ui.editor_event(&msg);
    assert_eq!(ui.p, original);
    assert!(ui.editor.is_none());
}
#[test]
fn viewport_scaling() {
    let p = layout::load(
        &toml::from_str(include_str!("../../stride.toml")).unwrap(),
        true,
    )
    .unwrap();
    for (w, h) in [(1600, 900), (1920, 1080), (1280, 720)] {
        for (i, [x, y]) in pixels(&p, w, h).into_iter().enumerate() {
            assert_eq!(nearest(&p, w, h, x, y), Some(i));
            assert!((layout::markers(&p)[i][0] - x as f64 / w as f64).abs() <= 0.5 / w as f64);
        }
    }
}
