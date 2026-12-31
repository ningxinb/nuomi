//! Windows desktop shortcuts, clipboard ownership and a frozen GDI selection.
use super::*;
use crate::desktop::work::{
    selection::{Cursor, Editor, Finish, Painter},
    Image,
};

#[link(name = "user32")]
extern "system" {
    fn RegisterHotKey(w: Ptr, id: i32, mods: u32, key: u32) -> i32;
    fn UnregisterHotKey(w: Ptr, id: i32) -> i32;
    fn GetSystemMetrics(index: i32) -> i32;
    fn OpenClipboard(owner: Ptr) -> i32;
    fn CloseClipboard() -> i32;
    fn EmptyClipboard() -> i32;
    fn SetClipboardData(format: u32, data: Ptr) -> Ptr;
    fn SetCursor(cursor: Ptr) -> Ptr;
    fn BeginPaint(w: Ptr, paint: *mut panel::Paint) -> Ptr;
    fn EndPaint(w: Ptr, paint: *const panel::Paint) -> i32;
    fn InvalidateRect(w: Ptr, rect: *const Rect, erase: i32) -> i32;
    fn GetClipboardData(format: u32) -> Ptr;
    fn FillRect(dc: Ptr, rect: *const Rect, brush: Ptr) -> i32;

}
#[link(name = "kernel32")]
extern "system" {
    fn GlobalAlloc(flags: u32, bytes: usize) -> Ptr;
    fn GlobalSize(handle: Ptr) -> usize;
    fn GlobalFree(handle: Ptr) -> Ptr;
    fn GlobalLock(handle: Ptr) -> Ptr;
    fn GlobalUnlock(handle: Ptr) -> i32;
}
#[link(name = "gdi32")]
extern "system" {
    fn BitBlt(dc: Ptr, x: i32, y: i32, w: i32, h: i32, src: Ptr, sx: i32, sy: i32, op: u32) -> i32;
    fn CreateSolidBrush(color: u32) -> Ptr;
    fn SetBkMode(dc: Ptr, mode: i32) -> i32;
    fn SetTextColor(dc: Ptr, color: u32) -> u32;
    fn GdiFlush() -> i32;
    fn GetStockObject(i: i32) -> Ptr;
    fn RoundRect(dc: Ptr, x: i32, y: i32, r: i32, b: i32, rx: i32, ry: i32) -> i32;
    fn GetTextExtentPoint32W(dc: Ptr, t: *const u16, n: i32, sz: *mut Pt) -> i32;
    fn TextOutW(dc: Ptr, x: i32, y: i32, t: *const u16, n: i32) -> i32;
    fn SaveDC(dc: Ptr) -> i32;
    fn RestoreDC(dc: Ptr, i: i32) -> i32;
    fn IntersectClipRect(dc: Ptr, x: i32, y: i32, r: i32, b: i32) -> i32;
}
pub(crate) fn hotkeys(win: Ptr, on: bool) -> u8 {
    let mut conflicts = 0;
    unsafe {
        for (i, (id, k)) in settings::SHORTCUTS.iter().enumerate() {
            if on {
                if RegisterHotKey(win, *id as i32, 0x4003, *k as u32) == 0 {
                    conflicts |= 1 << i;
                }
            } else {
                UnregisterHotKey(win, *id as i32);
            }
        }
    }
    conflicts
}
pub(crate) type Hint = panel::Panel;
pub(crate) fn hint(owner: Ptr, x: i32, y: i32, text: &str) -> Option<Hint> {
    unsafe {
        let mut h = Hint::new(owner, "糯米 · 提示", 40)?;
        let mut s = settings::Sheet::new(40);
        s.label([10, 0, 358, 40], text, 14, settings::GREEN, true, true);
        h.present(&s);
        SetWindowLongW(
            h.win,
            -20,
            (GetWindowLongW(h.win, -20) as u32 | 0x08000000 | TRANSPARENT) as i32,
        );
        SetWindowPos(h.win, TOPMOST, x, y, 378, 40, NO_ACTIVATE | 0x40);
        Some(h)
    }
}
fn copy(win: Ptr, format: u32, data: &[u8]) -> bool {
    unsafe {
        let handle = GlobalAlloc(2, data.len());
        if handle.is_null() {
            return false;
        }
        let p = GlobalLock(handle);
        if p.is_null() {
            GlobalFree(handle);
            return false;
        }
        std::ptr::copy_nonoverlapping(data.as_ptr(), p.cast(), data.len());
        GlobalUnlock(handle);
        let mut ok = false;
        if OpenClipboard(win) != 0 {
            ok = EmptyClipboard() != 0 && !SetClipboardData(format, handle).is_null();
            CloseClipboard();
        }
        // Only a successful SetClipboardData transfers ownership.
        if !ok {
            GlobalFree(handle);
        }
        ok
    }
}
pub(crate) fn copy_image(w: Ptr, image: &Image) -> bool {
    copy(w, 8, &image.bmp()[14..])
}
pub(crate) fn copy_text(w: Ptr, text: &str) -> bool {
    let data: Vec<_> = wide(&text.replace("\r\n", "\n").replace('\n', "\r\n"))
        .into_iter()
        .flat_map(u16::to_le_bytes)
        .collect();
    copy(w, 13, &data)
}

const COPY: u32 = 0x00cc0020;
struct Surface(Ptr);
impl Painter for Surface {
    fn block(&self, a: Area, r: i32, color: u32) {
        unsafe {
            let dc = self.0;
            let brush = CreateSolidBrush(color.swap_bytes() >> 8);
            if r > 0 {
                let old = SelectObject(dc, brush);
                let pen = SelectObject(dc, GetStockObject(8)); // NULL_PEN
                RoundRect(dc, a.x, a.y, a.x + a.w + 1, a.y + a.h + 1, 2 * r, 2 * r);
                SelectObject(dc, pen);
                SelectObject(dc, old);
            } else {
                FillRect(
                    dc,
                    &Rect {
                        left: a.x,
                        top: a.y,
                        right: a.x + a.w,
                        bottom: a.y + a.h,
                    },
                    brush,
                );
            }
            DeleteObject(brush);
        }
    }
    fn text(&self, a: Area, s: &str, px: i32, color: u32, annotation: bool) -> i32 {
        unsafe {
            let dc = self.0;
            let font = panel::font(px, true, false);
            let old = SelectObject(dc, font);
            SetBkMode(dc, 1);
            let value = wide(s);
            let len = value.len() as i32 - 1;
            let mut bounds = Pt { x: 0, y: 0 };
            GetTextExtentPoint32W(dc, value.as_ptr(), len, &mut bounds);
            let x = if annotation {
                a.x
            } else {
                a.x + (a.w - bounds.x) / 2
            };
            let y = a.y + (a.h - bounds.y) / 2;
            if annotation {
                SetTextColor(
                    dc,
                    crate::desktop::work::selection::outline(color).swap_bytes() >> 8,
                );
                for (dx, dy) in [
                    (-1, 0),
                    (1, 0),
                    (0, -1),
                    (0, 1),
                    (-1, -1),
                    (-1, 1),
                    (1, -1),
                    (1, 1),
                ] {
                    TextOutW(dc, x + dx, y + dy, value.as_ptr(), len);
                }
            }
            SetTextColor(dc, color.swap_bytes() >> 8);
            TextOutW(dc, x, y, value.as_ptr(), len);
            SelectObject(dc, old);
            DeleteObject(font);
            bounds.x
        }
    }
}

struct Frame {
    screen: Bitmap,
    shade: Bitmap,
    buffer: Bitmap,
    editor: Editor,
    high: Option<u16>,
}
impl Frame {
    unsafe fn capture(x: i32, y: i32, w: i32, h: i32) -> io::Result<Self> {
        let mut screen = Bitmap::new()?;
        let mut shade = Bitmap::new()?;
        let mut buffer = Bitmap::new()?;
        for b in [&mut screen, &mut shade, &mut buffer] {
            b.allocate((w, h))?;
        }
        let dc = GetDC(null_mut());
        if dc.is_null() {
            return Err(io::Error::last_os_error());
        }
        let ok = BitBlt(screen.dc, 0, 0, w, h, dc, x, y, COPY | 0x40000000);
        ReleaseDC(null_mut(), dc);
        if ok == 0 {
            return Err(io::Error::last_os_error());
        }
        GdiFlush();
        for i in 0..w as usize * h as usize {
            let p = *screen.pixels.add(i);
            *shade.pixels.add(i) = ((p & 0xfefefe) >> 1) + ((p & 0xf8f8f8) >> 3) + 0x081111;
        }
        Ok(Self {
            screen,
            shade,
            buffer,
            editor: Editor::new(w, h),
            high: None,
        })
    }
    // Recompose from the immutable screen on export too, even if a key was
    // pressed between two WM_PAINTs. No controls or caret can leak through.
    unsafe fn crop(&self, a: Area, preview: bool) {
        let dc = self.buffer.dc;
        BitBlt(dc, a.x, a.y, a.w, a.h, self.screen.dc, a.x, a.y, COPY);
        let saved = SaveDC(dc);
        IntersectClipRect(dc, a.x, a.y, a.x + a.w, a.y + a.h);
        self.editor.annotations(&Surface(dc), preview);
        RestoreDC(dc, saved);
    }
    unsafe fn paint(&self, dc: Ptr) {
        let (w, h) = self.screen.size;
        let target = self.buffer.dc;
        BitBlt(target, 0, 0, w, h, self.shade.dc, 0, 0, COPY);
        if let Some(a) = self.editor.area {
            self.crop(a, true);
        }
        self.editor.paint(&Surface(target), 1);
        BitBlt(dc, 0, 0, w, h, target, 0, 0, COPY);
    }
    fn character(&mut self, value: u16) {
        if (0xd800..=0xdbff).contains(&value) {
            self.high = Some(value);
            return;
        }
        let units = [self.high.take().unwrap_or(0), value];
        let start = if units[0] == 0 { 1 } else { 0 };
        if let Ok(s) = String::from_utf16(&units[start..]) {
            self.editor.insert(&s);
        }
    }
}

unsafe fn pasted(w: Ptr) -> String {
    if OpenClipboard(w) == 0 {
        return String::new();
    }
    let handle = GetClipboardData(13);
    let mut text = String::new();
    if !handle.is_null() {
        let data = GlobalLock(handle);
        if !data.is_null() {
            let n = (GlobalSize(handle) / 2).min(2048);
            let data = std::slice::from_raw_parts(data.cast::<u16>(), n);
            let end = data.iter().position(|x| *x == 0).unwrap_or(n);
            text = String::from_utf16_lossy(&data[..end]);
            GlobalUnlock(handle);
        }
    }
    CloseClipboard();
    text
}

thread_local! {static OVERLAY:RefCell<Option<Frame>>=const{RefCell::new(None)};}
unsafe extern "system" fn procedure(w: Ptr, id: u32, a: usize, b: isize) -> isize {
    match id {
        0x20 if a == w as usize => {
            let cursor = OVERLAY.with(|f| {
                f.borrow()
                    .as_ref()
                    .map_or(Cursor::Cross, |s| s.editor.cursor())
            });
            let code = match cursor {
                Cursor::Cross => 32515,
                Cursor::Hand => 32649,
                Cursor::Move => 32646,
                Cursor::Text => 32513,
                Cursor::Horizontal => 32644,
                Cursor::Vertical => 32645,
                Cursor::Diagonal => 32642,
                Cursor::Opposite => 32643,
            };
            SetCursor(LoadCursorW(null_mut(), code as usize as *const u16));
            return 1;
        }
        0x14 => return 1,
        15 => {
            let mut ps: panel::Paint = zeroed();
            let dc = BeginPaint(w, &mut ps);
            OVERLAY.with(|f| {
                if let Some(s) = f.borrow().as_ref() {
                    s.paint(dc)
                }
            });
            EndPaint(w, &ps);
            return 0;
        }
        WM_ACTIVATE if a & 0xffff != 0 => return DefWindowProcW(w, id, a, b),
        0x201 => {
            SetCapture(w);
        }
        WM_CLOSE | WM_ACTIVATE | 0x204 | 0x1f | 0x202 | 0x200 | WM_KEYDOWN | 0x102 => {}
        _ => return DefWindowProcW(w, id, a, b),
    }
    let ctrl = GetKeyState(0x11) < 0;
    let paste = id == WM_KEYDOWN
        && ctrl
        && a == 86
        && OVERLAY.with(|cell| cell.borrow().as_ref().is_some_and(|s| s.editor.typing()));
    let value = if paste { pasted(w) } else { String::new() };
    let (x, y) = (b as i16 as i32, (b >> 16) as i16 as i32);
    let (dirty, done) = OVERLAY.with(|frame| {
        let mut borrow = frame.borrow_mut();
        let Some(f) = borrow.as_mut() else {
            return (false, false);
        };
        if f.editor.result.is_some() {
            return (false, true);
        }
        let mut dirty = true;
        match id {
            0x201 => f.editor.press(x, y),
            0x202 => f.editor.release(x, y),
            0x200 => dirty = f.editor.motion(x, y),
            WM_KEYDOWN => match a {
                27 => f.editor.finish(Finish::Cancel),
                13 => f.editor.finish(Finish::Picture),
                8 => f.editor.backspace(),
                90 if ctrl => f.editor.undo(),
                86 if ctrl => f.editor.insert(&value),
                _ => dirty = false,
            },
            0x102 => {
                if a >= 32 && a != 127 {
                    f.character(a as u16);
                }
            }
            _ => f.editor.finish(Finish::Cancel),
        }
        (dirty, f.editor.result.is_some())
    });
    if id == 0x202 || done {
        ReleaseCapture();
    }
    if dirty {
        InvalidateRect(w, null(), 0);
    }
    0
}
pub(crate) struct Selector(Ptr, Ptr, ResultView);
impl Selector {
    pub(crate) fn open() -> Result<Self, &'static str> {
        let error = "无法开始框选，请检查桌面权限";
        unsafe {
            if let Err(e) = register("NuomiSelection", procedure, null_mut()) {
                if e.raw_os_error() != Some(1410) {
                    return Err(error);
                }
            }
            let old = GetForegroundWindow();
            let (x, y, w, h) = (
                GetSystemMetrics(76),
                GetSystemMetrics(77),
                GetSystemMetrics(78),
                GetSystemMetrics(79),
            );
            if w <= 0 || h <= 0 {
                return Err(error);
            }
            let frame = Frame::capture(x, y, w, h).map_err(|_| error)?;
            let win = CreateWindowExW(
                TOOLWINDOW | 8,
                wide("NuomiSelection").as_ptr(),
                wide("糯米 · 框选区域").as_ptr(),
                POPUP | 0x02000000, // WS_CLIPCHILDREN: leave native editing and scrolling intact.
                x,
                y,
                w,
                h,
                null_mut(),
                null_mut(),
                GetModuleHandleW(null()),
                null_mut(),
            );
            if win.is_null() {
                return Err(error);
            }
            OVERLAY.with(|f| *f.borrow_mut() = Some(frame));
            SetWindowPos(win, TOPMOST, x, y, w, h, 0x40);
            SetForegroundWindow(win);
            SetFocus(win);
            let Some(result) = ResultView::new(win) else {
                DestroyWindow(win);
                OVERLAY.with(|f| f.borrow_mut().take());
                return Err(error);
            };
            Ok(Self(win, old, result))
        }
    }
    pub(crate) fn done(&self) -> bool {
        OVERLAY.with(|f| {
            f.borrow()
                .as_ref()
                .map_or(true, |f| f.editor.result.is_some())
        })
    }
    pub(crate) fn editor<T>(&mut self, f: impl FnOnce(&mut Editor) -> T) -> T {
        OVERLAY.with(|cell| f(&mut cell.borrow_mut().as_mut().unwrap().editor))
    }
    pub(crate) fn image(&self, annotated: bool) -> Option<Image> {
        OVERLAY.with(|f| {
            let borrow = f.borrow();
            let frame = borrow.as_ref()?;
            let w = frame.screen.size.0;
            let a = frame.editor.area?;
            let mut pixels = Vec::with_capacity(a.w as usize * a.h as usize * 4);
            unsafe {
                let source = if annotated && frame.editor.has_notes() {
                    frame.crop(a, false);
                    &frame.buffer
                } else {
                    &frame.screen
                };
                GdiFlush();
                for row in a.y..a.y + a.h {
                    let start = source.pixels.add(row as usize * w as usize + a.x as usize);
                    for &p in std::slice::from_raw_parts(start, a.w as usize) {
                        pixels.extend((p | 0xff000000).to_le_bytes());
                    }
                }
            }
            Some(Image {
                w: a.w,
                h: a.h,
                pixels,
            })
        })
    }
}
impl Drop for Selector {
    fn drop(&mut self) {
        unsafe {
            if GetForegroundWindow() == self.0 && !self.1.is_null() {
                SetForegroundWindow(self.1);
            }
            DestroyWindow(self.0);
            OVERLAY.with(|f| f.borrow_mut().take());
        }
    }
}

// An ordinary multiline EDIT handles input methods, bidi selection, undo,
// clipboard shortcuts and wrapping. It is not part of the capture bitmap.
struct ResultView {
    edit: Ptr,
    font: Ptr,
    visible: bool,
}
const EM_SETSEL: u32 = 0xb1;
impl ResultView {
    unsafe fn new(parent: Ptr) -> Option<Self> {
        let child = 0x40000000;
        let vertical_scroll = 0x00200000;
        let multiline = 4 | 0x40 | 0x100 | 0x1000; // multiline, auto-scroll, keep selection, want return
        let edit = CreateWindowExW(
            0,
            wide("EDIT").as_ptr(),
            null(),
            child | vertical_scroll | multiline,
            0,
            0,
            1,
            1,
            parent,
            null_mut(),
            GetModuleHandleW(null()),
            null_mut(),
        );
        if edit.is_null() {
            return None;
        }
        let font = panel::font(16, false, false);
        SendMessageW(edit, 0x30, font as usize, 0); // WM_SETFONT
        SendMessageW(edit, 0xc5, 0x7ffffffe, 0); // EM_SETLIMITTEXT
        Some(Self {
            edit,
            font,
            visible: false,
        })
    }
}
impl Drop for ResultView {
    fn drop(&mut self) {
        // The edit control is a child destroyed with the owner.
        unsafe {
            DeleteObject(self.font);
        }
    }
}

impl Selector {
    pub unsafe fn route(&self, msg: &Msg) -> bool {
        if msg.hwnd != self.2.edit || msg.id != WM_KEYDOWN {
            return false;
        }
        match msg.w {
            27 => {
                SendMessageW(self.0, WM_KEYDOWN, 27, 0);
            }
            65 if GetKeyState(0x11) < 0 => {
                SendMessageW(self.2.edit, EM_SETSEL, 0, -1);
            }
            _ => return false,
        }
        true
    }
    pub(crate) fn set_text(&self, text: &str) {
        let value = wide(&text.replace("\r\n", "\n").replace('\n', "\r\n"));
        unsafe {
            SetWindowTextW(self.2.edit, value.as_ptr());
            SendMessageW(self.2.edit, EM_SETSEL, 0, 0);
            SendMessageW(self.2.edit, 0xb7, 0, 0); // EM_SCROLLCARET
        }
    }
    pub(crate) fn text(&self, selected: bool) -> String {
        unsafe {
            let edit = self.2.edit;
            let mut buf = vec![0u16; GetWindowTextLengthW(edit) as usize + 1];
            let len = GetWindowTextW(edit, buf.as_mut_ptr(), buf.len() as i32) as usize;
            let (mut start, mut end) = (0u32, len as u32);
            if selected {
                SendMessageW(
                    edit,
                    0xb0,
                    &mut start as *mut _ as usize,
                    &mut end as *mut _ as isize,
                ); // EM_GETSEL
            }
            String::from_utf16_lossy(buf.get(start as usize..end as usize).unwrap_or_default())
        }
    }
    pub(crate) fn sync_result(&mut self, redraw: bool) {
        let area = self.editor(|e| e.text_area());
        unsafe {
            let r = &mut self.2;
            if r.visible != area.is_some() {
                if let Some(a) = area {
                    SetWindowPos(r.edit, null_mut(), a.x, a.y, a.w, a.h, 0x40);
                    SetFocus(r.edit);
                } else {
                    SetFocus(self.0);
                    ShowWindow(r.edit, 0);
                }
                r.visible = area.is_some();
            }
            if redraw {
                InvalidateRect(self.0, null(), 0);
            }
        }
    }
}
