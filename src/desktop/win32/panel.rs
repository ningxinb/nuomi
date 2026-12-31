//! A frameless, rounded Win32 tool window. Compose a sheet once per change,
//! then let native owner-drawn buttons copy their part of the backing store.
//! The edit control remains a normal Unicode EDIT with its own caret and IME.
use super::*;
use crate::settings::{self, Sheet};
use std::collections::HashMap;

#[repr(C)]
pub(super) struct Paint {
    dc: Ptr,
    erase: i32,
    rect: Rect,
    restore: i32,
    incremental: i32,
    reserved: [u8; 32],
}
#[repr(C)]
struct Item {
    kind: u32,
    id: u32,
    item: u32,
    action: u32,
    state: u32,
    handle: Ptr,
    dc: Ptr,
    rect: Rect,
    data: usize,
}
#[link(name = "user32")]
extern "system" {
    fn BeginPaint(w: Ptr, paint: *mut Paint) -> Ptr;
    fn EndPaint(w: Ptr, paint: *const Paint) -> i32;
    fn InvalidateRect(w: Ptr, rect: *const Rect, erase: i32) -> i32;
    fn SetWindowRgn(w: Ptr, r: Ptr, redraw: i32) -> i32;
    fn DrawTextW(dc: Ptr, text: *const u16, count: i32, rect: *mut Rect, flags: u32) -> i32;
    fn DrawFocusRect(dc: Ptr, rect: *const Rect) -> i32;
    fn GetFocus() -> Ptr;
}
#[link(name = "gdi32")]
extern "system" {
    fn CreateRoundRectRgn(x: i32, y: i32, right: i32, bottom: i32, rx: i32, ry: i32) -> Ptr;
    fn SetTextColor(dc: Ptr, color: u32) -> u32;
    fn SetBkColor(dc: Ptr, color: u32) -> u32;
    fn SetBkMode(dc: Ptr, mode: i32) -> i32;
    fn GetStockObject(id: i32) -> Ptr;
    fn BitBlt(dc: Ptr, x: i32, y: i32, w: i32, h: i32, src: Ptr, sx: i32, sy: i32, op: u32) -> i32;
}
pub const UP: usize = 4;
pub const DOWN: usize = 5;
const WM_PAINT: u32 = 15;
const WM_ERASEBKGND: u32 = 20;
const WM_DRAWITEM: u32 = 43;
const WM_CTLCOLOREDIT: u32 = 0x133;
const WM_MOUSEWHEEL: u32 = 0x20a;
const WS_CLIPCHILDREN: u32 = 0x02000000;
const SRCCOPY: u32 = 0xcc0020;
struct Frame {
    image: Bitmap,
    regions: HashMap<usize, [i32; 4]>,
}
thread_local! {
    static FRAMES:RefCell<HashMap<Ptr,Frame>>=RefCell::new(HashMap::new());
    static EVENTS:RefCell<Vec<(Ptr,usize)>>=const {RefCell::new(Vec::new())};
}
fn enqueue(w: Ptr, id: usize) {
    EVENTS.with(|events| events.borrow_mut().push((w, id)));
}
fn bgr(rgb: u32) -> u32 {
    rgb.swap_bytes() >> 8
}
pub unsafe fn font(px: i32, bold: bool, strike: bool) -> Ptr {
    CreateFontW(
        -px,
        0,
        0,
        0,
        if bold { 700 } else { 400 },
        0,
        0,
        strike as u32,
        1,
        0,
        0,
        5,
        0,
        wide("Microsoft YaHei UI").as_ptr(),
    )
}
unsafe extern "system" fn procedure(w: Ptr, id: u32, a: usize, b: isize) -> isize {
    match id {
        WM_CLOSE => enqueue(w, settings::CANCEL),
        WM_ACTIVATE if a & 65535 == 0 => enqueue(w, settings::CANCEL),
        WM_COMMAND if a >> 16 == 0 => enqueue(w, a & 65535),
        WM_MOUSEWHEEL => enqueue(w, if (a >> 16) as i16 > 0 { UP } else { DOWN }),
        WM_ERASEBKGND => return 1,
        WM_CTLCOLOREDIT => {
            SetTextColor(a as Ptr, bgr(0x393633));
            SetBkColor(a as Ptr, 0xffffff);
            return GetStockObject(0) as isize;
        }
        WM_PAINT => {
            let mut ps: Paint = zeroed();
            let dc = BeginPaint(w, &mut ps);
            FRAMES.with(|frames| {
                if let Some(frame) = frames.borrow().get(&w) {
                    let (width, height) = frame.image.size;
                    BitBlt(dc, 0, 0, width, height, frame.image.dc, 0, 0, SRCCOPY);
                }
            });
            EndPaint(w, &ps);
        }
        WM_DRAWITEM if b != 0 => {
            let item = &*(b as *const Item);
            FRAMES.with(|frames| {
                let frames = frames.borrow();
                let Some(frame) = frames.get(&w) else {
                    return;
                };
                if let Some(&[x, y, width, height]) = frame.regions.get(&a) {
                    let pressed = (item.state & 1 != 0) as i32;
                    BitBlt(
                        item.dc,
                        0,
                        0,
                        width,
                        height,
                        frame.image.dc,
                        x,
                        y - pressed,
                        SRCCOPY,
                    );
                    if item.state & 0x10 != 0 && item.state & 0x200 == 0 {
                        DrawFocusRect(
                            item.dc,
                            &Rect {
                                left: 3,
                                top: 3,
                                right: width - 3,
                                bottom: height - 3,
                            },
                        );
                    }
                }
            });
            return 1;
        }
        _ => return DefWindowProcW(w, id, a, b),
    }
    0
}

pub struct Panel {
    pub win: Ptr,
    owner: Ptr,
    height: i32,
    controls: Vec<(usize, Ptr)>,
}
impl Panel {
    pub unsafe fn new(owner: Ptr, title: &str, height: i32) -> Option<Self> {
        if let Err(e) = register("NuomiSheet", procedure, null_mut()) {
            if e.raw_os_error() != Some(1410) {
                show_error(&e.to_string());
                return None;
            }
        }
        let win = CreateWindowExW(
            TOOLWINDOW | 8,
            wide("NuomiSheet").as_ptr(),
            wide(title).as_ptr(),
            POPUP | WS_CLIPCHILDREN,
            0,
            0,
            settings::WIDTH,
            height,
            owner,
            null_mut(),
            GetModuleHandleW(null()),
            null_mut(),
        );
        if win.is_null() {
            show_error(&io::Error::last_os_error().to_string());
            return None;
        }
        let r = CreateRoundRectRgn(0, 0, settings::WIDTH + 1, height + 1, 36, 36);
        if !r.is_null() && SetWindowRgn(win, r, 0) == 0 {
            DeleteObject(r);
        }
        Some(Self {
            win,
            owner,
            height,
            controls: vec![],
        })
    }
    pub unsafe fn show(&self, x: i32, y: i32, focus: Ptr) {
        self.events();
        SetWindowPos(self.win, TOPMOST, x, y, settings::WIDTH, self.height, 0x40);
        SetForegroundWindow(self.win);
        SetFocus(if focus.is_null() { self.win } else { focus });
    }
    pub fn hide(&self) {
        unsafe {
            if GetForegroundWindow() == self.win {
                SetForegroundWindow(self.owner);
            }
            ShowWindow(self.win, 0);
        }
        self.events();
    }
    pub fn control(&self, child: Ptr) -> Option<usize> {
        self.controls
            .iter()
            .find_map(|&(id, w)| (w == child).then_some(id))
    }
    pub fn command(&self, id: usize) {
        enqueue(self.win, id)
    }
    pub fn events(&self) -> Vec<usize> {
        let mut out = vec![];
        EVENTS.with(|q| {
            q.borrow_mut().retain(|&(w, id)| {
                if w == self.win {
                    out.push(id);
                    false
                } else {
                    true
                }
            })
        });
        out
    }
    pub unsafe fn route(&self, msg: &mut Msg, enter: usize) -> bool {
        if msg.hwnd != self.win && IsChild(self.win, msg.hwnd) == 0 {
            return false;
        }
        if msg.id == WM_MOUSEWHEEL {
            enqueue(self.win, if (msg.w >> 16) as i16 > 0 { UP } else { DOWN });
            return true;
        }
        if msg.id != WM_KEYDOWN {
            return false;
        }
        let ctrl = GetKeyState(0x11) < 0;
        match msg.w {
            0x1b => enqueue(self.win, settings::CANCEL),
            0x57 if ctrl => enqueue(self.win, settings::CANCEL),
            0x51 if ctrl => quit(),
            0x0d => {
                self.command(self.control(GetFocus()).unwrap_or(enter));
            }
            0x09 => return IsDialogMessageW(self.win, msg) != 0,
            _ => return false,
        }
        true
    }
    pub fn present(&mut self, s: &Sheet) {
        if let Err(e) = unsafe { self.compose(s) } {
            show_error(&e.to_string());
        }
    }
    unsafe fn compose(&mut self, s: &Sheet) -> io::Result<()> {
        let mut bitmap = Bitmap::new()?;
        bitmap.allocate(s.art.size())?;
        s.art
            .with_pixels(|p| std::ptr::copy_nonoverlapping(p.as_ptr(), bitmap.pixels, p.len()));
        let dc = bitmap.dc;
        SetBkMode(dc, 1);
        let mut fonts = HashMap::new();
        for label in &s.labels {
            let [x, y, w, h] = label.area;
            let mut rect = Rect {
                left: x,
                top: y,
                right: x + w,
                bottom: y + h,
            };
            let strike = label.color == 0x918a83;
            let f = *fonts
                .entry((label.px, label.bold, strike))
                .or_insert_with(|| font(label.px, label.bold, strike));
            let old = SelectObject(dc, f);
            SetTextColor(dc, bgr(label.color));
            // DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS
            DrawTextW(
                dc,
                wide(&label.text).as_ptr(),
                -1,
                &mut rect,
                0x8824 | u32::from(label.center),
            );
            SelectObject(dc, old);
        }
        for f in fonts.into_values() {
            DeleteObject(f);
        }
        let regions = s.buttons.iter().map(|b| (b.id, b.area)).collect();
        FRAMES.with(|frames| {
            frames.borrow_mut().insert(
                self.win,
                Frame {
                    image: bitmap,
                    regions,
                },
            )
        });
        // Keep focus and tab order when changing a colour or checking a task.
        let mut old = std::mem::take(&mut self.controls);
        for b in &s.buttons {
            let [x, y, w, h] = b.area;
            let child = if let Some(index) = old.iter().position(|&(id, _)| id == b.id) {
                let child = old.remove(index).1;
                SetWindowTextW(child, wide(&b.title).as_ptr());
                SetWindowPos(child, null_mut(), x, y, w, h, 0x14);
                child
            } else {
                // WS_CHILD | WS_VISIBLE | WS_TABSTOP | BS_OWNERDRAW
                CreateWindowExW(
                    0,
                    wide("BUTTON").as_ptr(),
                    wide(&b.title).as_ptr(),
                    0x5001000b,
                    x,
                    y,
                    w,
                    h,
                    self.win,
                    b.id as Ptr,
                    GetModuleHandleW(null()),
                    null_mut(),
                )
            };
            self.controls.push((b.id, child));
            if !child.is_null() {
                InvalidateRect(child, null(), 0);
            }
        }
        for (_, child) in old {
            DestroyWindow(child);
        }
        InvalidateRect(self.win, null(), 0);
        Ok(())
    }
}
impl Drop for Panel {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.win);
        }
        FRAMES.with(|frames| frames.borrow_mut().remove(&self.win));
        self.events();
    }
}
