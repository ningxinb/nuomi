//! A native, frameless layered window. Only this thread owns Win32 handles.
#[path = "win_tools.rs"]
pub(super) mod tools;
use super::*;
#[path = "win32/api.rs"]
pub(crate) mod api;
#[path = "notify.rs"]
mod notify;
#[path = "win32/panel.rs"]
pub(crate) mod panel;
use api::*;
use std::{
    mem::{size_of, zeroed},
    os::windows::fs::OpenOptionsExt,
    ptr::{null, null_mut},
    time::{Duration, Instant},
};

pub(crate) fn attach_console() {
    unsafe {
        AttachConsole(u32::MAX);
    }
}
pub(crate) fn show_error(text: &str) {
    unsafe {
        MessageBoxW(null_mut(), wide(text).as_ptr(), wide("糯米").as_ptr(), 0x10);
    }
}

pub(super) fn calendar() -> (u64, u8) {
    unsafe {
        let mut t = zeroed();
        GetLocalTime(&mut t);
        (
            t.year as u64 * 10000 + t.month as u64 * 100 + t.day as u64,
            t.hour as u8,
        )
    }
}
pub(super) fn area(pt: Option<(i32, i32)>) -> Area {
    let (x, y) = pt.unwrap_or_default();
    unsafe {
        let monitor = MonitorFromPoint(Pt { x, y }, if pt.is_some() { 2 } else { 1 });
        let mut info: Monitor = zeroed();
        info.size = size_of::<Monitor>() as u32;
        if GetMonitorInfoW(monitor, &mut info) == 0 {
            return Area {
                x: 0,
                y: 0,
                w: 1024,
                h: 768,
            };
        }
        let r = info.work;
        Area {
            x: r.left,
            y: r.top,
            w: r.right - r.left,
            h: r.bottom - r.top,
        }
    }
}
// UpdateLayeredWindow submits size, position and pixels together.
pub(super) fn move_window(_: Ptr, _: (i32, i32)) {}
pub(super) fn resize(_: Ptr, _: i32, _: i32) {}
pub(super) fn native_window(w: Ptr) -> Ptr {
    w
}
pub(super) fn position(win: Ptr, pos: &mut (i32, i32)) {
    let mut r = Rect::default();
    if unsafe { GetWindowRect(win, &mut r) } != 0 {
        *pos = (r.left, r.top);
    }
}
pub(crate) fn quit() {
    unsafe { PostQuitMessage(0) }
}
pub(super) fn lock_file(path: &std::path::Path) -> io::Result<File> {
    std::fs::create_dir_all(path.parent().unwrap())?;
    // Deny other writers, allow --status to read the current activity.
    OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .share_mode(1)
        .open(path.with_extension("lock"))
        .map_err(|e| {
            if e.raw_os_error() == Some(32) {
                io::Error::new(io::ErrorKind::WouldBlock, "糯米已经在运行了")
            } else {
                e
            }
        })
}
pub(super) fn live_activity() -> Option<String> {
    let path = pet::save_path().with_extension("lock");
    if OpenOptions::new()
        .write(true)
        .open(&path)
        .err()?
        .raw_os_error()
        != Some(32)
    {
        return None;
    }
    std::fs::read_to_string(path)
        .ok()
        .filter(|s| !s.is_empty() && s.len() < 96 && !s.chars().any(char::is_control))
}

#[derive(Default)]
struct HitMask {
    width: usize,
    alpha: Vec<u8>,
}
thread_local! {static HIT: RefCell<HitMask>=RefCell::new(HitMask::default());}

pub(super) struct Bitmap {
    dc: Ptr,
    old: Ptr,
    dib: Ptr,
    pixels: *mut u32,
    size: (i32, i32),
    passing: bool,
}
impl Bitmap {
    pub(super) fn new() -> io::Result<Self> {
        let dc = unsafe { CreateCompatibleDC(null_mut()) };
        if dc.is_null() {
            return Err(io::Error::last_os_error());
        }
        Ok(Self {
            dc,
            old: null_mut(),
            dib: null_mut(),
            pixels: null_mut(),
            size: (0, 0),
            passing: false,
        })
    }
    unsafe fn allocate(&mut self, (w, h): (i32, i32)) -> io::Result<()> {
        if self.size == (w, h) {
            return Ok(());
        }
        let header = DibHeader {
            size: size_of::<DibHeader>() as u32,
            width: w,
            height: -h,
            planes: 1,
            bits: 32,
            ..zeroed()
        };
        let mut bits = null_mut();
        let dib = CreateDIBSection(self.dc, &header, 0, &mut bits, null_mut(), 0);
        if dib.is_null() {
            return Err(io::Error::last_os_error());
        }
        let prev = SelectObject(self.dc, dib);
        if prev.is_null() {
            DeleteObject(dib);
            return Err(io::Error::last_os_error());
        }
        if self.dib.is_null() {
            self.old = prev;
        } else {
            DeleteObject(self.dib);
        }
        self.dib = dib;
        self.pixels = bits;
        self.size = (w, h);
        Ok(())
    }
    fn submit(
        &mut self,
        win: Ptr,
        canvas: &Canvas,
        pos: (i32, i32),
        pass: bool,
        ready: f64,
        zoom: f64,
    ) -> io::Result<()> {
        let (w, h) = canvas.size();
        unsafe {
            self.allocate((w, h))?;
            if pass != self.passing {
                let flags = GetWindowLongW(win, -20) as u32;
                let flags = if pass {
                    flags | TRANSPARENT
                } else {
                    flags & !TRANSPARENT
                };
                SetWindowLongW(win, -20, flags as i32);
                self.passing = pass;
            }
            canvas.with_pixels(|src| {
                std::ptr::copy_nonoverlapping(src.as_ptr(), self.pixels, src.len());
                HIT.with(|cell| {
                    let mut hit = cell.borrow_mut();
                    hit.width = w as usize;
                    hit.alpha.resize(src.len(), 0);
                    for (a, &p) in hit.alpha.iter_mut().zip(src) {
                        *a = (p >> 24) as u8;
                    }
                    if ready.abs() > 0.01 {
                        let (l, r) = if ready > 0. {
                            ((178. * zoom) as usize, w as usize)
                        } else {
                            (0, (71. * zoom).ceil() as usize)
                        };
                        for row in hit
                            .alpha
                            .chunks_exact_mut(w as usize)
                            .skip((143. * zoom) as usize)
                        {
                            row[l..r].fill(0);
                        }
                    }
                });
            });
            let dst = Pt { x: pos.0, y: pos.1 };
            let sz = Pt { x: w, y: h };
            // AC_SRC_OVER, constant opacity 255, AC_SRC_ALPHA.
            if UpdateLayeredWindow(
                win,
                null_mut(),
                &dst,
                &sz,
                self.dc,
                &Pt::default(),
                0,
                [0, 0, 255, 1].as_ptr(),
                2,
            ) == 0
            {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(())
    }
}
impl Drop for Bitmap {
    fn drop(&mut self) {
        unsafe {
            if !self.dib.is_null() {
                SelectObject(self.dc, self.old);
                DeleteObject(self.dib);
            }
            DeleteDC(self.dc);
        }
    }
}
impl Desktop {
    pub(super) fn redraw(&mut self) {
        if self.capturing() {
            self.canvas.clear();
        } else {
            ui::draw(&self.canvas, &self.app);
        }
        let ready = if self.app.game.is_some() {
            0.
        } else {
            self.app.motion.cat.ready
        };
        if let Err(e) = self.bitmap.submit(
            self.win,
            &self.canvas,
            self.pos,
            self.brain.pouncing(),
            ready,
            self.app.scale(),
        ) {
            show_error(&format!("无法显示桌宠：{e}"));
            self.app.quit = true;
        }
        if self.trace_frame.is_some() {
            let _ = io::Write::write_all(&mut io::stdout(), b"f\n");
        }
    }
    pub(super) fn keep_above(&mut self, force: bool) {
        if self.app.panel_open || (!force && self.app.motion.t < self.layer_at) {
            return;
        }
        self.layer_at = self.app.motion.t + 0.85;
        unsafe {
            if force || GetWindowLongW(self.win, -20) & 8 == 0 {
                SetWindowPos(self.win, TOPMOST, 0, 0, 0, 0, NO_ACTIVATE | 3);
            }
        }
    }
    pub(super) fn cursor() -> Option<Point> {
        let mut p = Pt::default();
        (unsafe { GetCursorPos(&mut p) } != 0).then_some(Point::new(p.x as f64, p.y as f64))
    }
}

fn key(v: usize) -> u32 {
    match v {
        0x1b => 0xff1b,
        0xbc => 44,
        0x25 => 0xff51,
        0x27 => 0xff53,
        0x70..=0x75 => 0xffbe + (v - 0x70) as u32,
        0xbb | 0x6b => b'+' as u32,
        0xbd | 0x6d => b'-' as u32,
        0x41..=0x5a => (v + 32) as u32,
        0x60..=0x69 => (v - 0x60 + 48) as u32,
        0x20 | 0x30..=0x39 => v as u32,
        _ => 0,
    }
}
unsafe extern "system" fn procedure(w: Ptr, id: u32, a: usize, b: isize) -> isize {
    if notify::handle(w, id, a, b) {
        return 0;
    }
    let x = b as i16 as i32;
    let y = (b >> 16) as i16 as i32;
    match id {
        0x312 => {
            if settings::SHORTCUTS.iter().any(|v| v.0 == a) {
                enqueue(Input::Tool(a));
            }
        }
        0x84 => {
            // WM_NCHITTEST uses screen coordinates.
            let mut pos = (0, 0);
            position(w, &mut pos);
            let (x, y) = (x - pos.0, y - pos.1);
            let hit = HIT.with(|cell| {
                let mask = cell.borrow();
                x >= 0
                    && y >= 0
                    && (x as usize) < mask.width
                    && mask
                        .alpha
                        .get(y as usize * mask.width + x as usize)
                        .is_some_and(|a| *a >= 128)
            });
            return if hit { 1 } else { -1 };
        }
        0x200 | 0x201 | 0x202 | 0x204 | 0x205 | 0x207 | 0x208 => {
            let (kind, button) = match id {
                0x201 => {
                    SetForegroundWindow(w);
                    SetFocus(w);
                    SetCapture(w);
                    (1, 1)
                }
                0x202 => {
                    ReleaseCapture();
                    (2, 1)
                }
                0x204 => (1, 3),
                0x205 => (2, 3),
                0x207 => (1, 2),
                0x208 => (2, 2),
                _ => {
                    let mut track = Track {
                        size: size_of::<Track>() as u32,
                        flags: 2,
                        window: w,
                        hover: 0,
                    };
                    TrackMouseEvent(&mut track);
                    (0, 0)
                }
            };
            let mut pos = (0, 0);
            position(w, &mut pos);
            enqueue(Input::Pointer {
                kind,
                button,
                local: (x as f64, y as f64),
                root: (pos.0 + x, pos.1 + y),
            });
        }
        0x2a3 => enqueue(Input::Leave),
        8 => enqueue(Input::Blur),
        WM_KEYDOWN | WM_KEYUP => {
            if id == WM_KEYUP || b & (1 << 30) == 0 {
                enqueue(Input::Key(key(a), id == WM_KEYDOWN, GetKeyState(0x11) < 0));
            }
        }
        WM_CLOSE | 0x11 => {
            enqueue(Input::Close);
            return 1;
        }
        _ => return DefWindowProcW(w, id, a, b),
    }
    0
}
pub(crate) unsafe fn register(name: &str, proc: Proc, brush: Ptr) -> io::Result<()> {
    let name = wide(name);
    let class = Class {
        style: 0,
        proc,
        class_extra: 0,
        window_extra: 0,
        instance: GetModuleHandleW(null()),
        icon: null_mut(),
        cursor: LoadCursorW(null_mut(), 32512usize as *const u16),
        brush,
        menu: null(),
        name: name.as_ptr(),
    };
    if RegisterClassW(&class) == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
pub fn run() -> io::Result<()> {
    unsafe {
        SetProcessDPIAware();
        register("NuomiPet", procedure, null_mut())?;
        let win = CreateWindowExW(
            TOOLWINDOW | LAYERED | 8,
            wide("NuomiPet").as_ptr(),
            wide("糯米 · 桌面宠物").as_ptr(),
            POPUP,
            0,
            0,
            248,
            248,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null_mut(),
        );
        if win.is_null() {
            return Err(io::Error::last_os_error());
        }
        let mut host = Desktop::open(win)?;
        host.redraw();
        if host.app.quit {
            return Err(io::Error::last_os_error());
        }
        let tray = notify::Tray::new(win);
        ShowWindow(win, 4);
        host.keep_above(true);
        host.remember();
        host.save();
        let clock = Instant::now();
        let dc = GetDC(win);
        let hz = GetDeviceCaps(dc, 116);
        ReleaseDC(win, dc);
        let period =
            Duration::from_secs_f64(1. / (if (24..=500).contains(&hz) { hz } else { 60 }) as f64);
        loop {
            let start = Instant::now();
            let mut msg: Msg = zeroed();
            while PeekMessageW(&mut msg, null_mut(), 0, 0, 1) != 0 {
                if msg.id == WM_QUIT {
                    enqueue(Input::Close);
                    break;
                }
                if host.tools.selecting.as_ref().is_some_and(|s| s.route(&msg)) {
                    continue;
                }
                if host.app.panel_open
                    && (host.settings.as_ref().is_some_and(|s| s.route(&mut msg))
                        || host.tasks.as_ref().is_some_and(|n| n.route(&mut msg)))
                {
                    continue;
                }
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            host.update(clock.elapsed().as_micros() as i64);
            if host.app.quit {
                break;
            }
            // Follow the compositor. Headless sessions may implement DwmFlush as a no-op.
            let wait = Instant::now();
            if DwmFlush() != 0 || wait.elapsed() < Duration::from_micros(200) {
                std::thread::sleep(period.saturating_sub(start.elapsed()));
            }
        }
        host.shutdown();
        drop(tray);
        drop(host);
        DestroyWindow(win);
    }
    Ok(())
}
