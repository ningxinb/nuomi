//! Win32 ABI used by the pet and its owned editor. Handles live on the UI thread.
use crate::draw::Ptr;
pub type Proc = unsafe extern "system" fn(Ptr, u32, usize, isize) -> isize;
pub const TOPMOST: Ptr = -1isize as Ptr;
pub const POPUP: u32 = 0x80000000;
pub const TOOLWINDOW: u32 = 0x80;
pub const LAYERED: u32 = 0x80000;
pub const TRANSPARENT: u32 = 0x20;
pub const NO_ACTIVATE: u32 = 0x10;
pub const WM_CLOSE: u32 = 0x10;
pub const WM_KEYDOWN: u32 = 0x100;
pub const WM_KEYUP: u32 = 0x101;
pub const WM_COMMAND: u32 = 0x111;
pub const WM_ACTIVATE: u32 = 6;
pub const WM_QUIT: u32 = 0x12;
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
#[repr(C)]
pub struct Class {
    pub style: u32,
    pub proc: Proc,
    pub class_extra: i32,
    pub window_extra: i32,
    pub instance: Ptr,
    pub icon: Ptr,
    pub cursor: Ptr,
    pub brush: Ptr,
    pub menu: *const u16,
    pub name: *const u16,
}
#[repr(C)]
#[derive(Default, Copy, Clone)]
pub struct Pt {
    pub x: i32,
    pub y: i32,
}
#[repr(C)]
#[derive(Default, Copy, Clone)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}
#[repr(C)]
pub struct Monitor {
    pub size: u32,
    pub screen: Rect,
    pub work: Rect,
    pub flags: u32,
}
#[repr(C)]
pub struct Msg {
    pub hwnd: Ptr,
    pub id: u32,
    pub w: usize,
    pub l: isize,
    pub time: u32,
    pub point: Pt,
    pub private: u32,
}
#[repr(C)]
pub struct Track {
    pub size: u32,
    pub flags: u32,
    pub window: Ptr,
    pub hover: u32,
}
#[repr(C)]
pub struct DibHeader {
    pub size: u32,
    pub width: i32,
    pub height: i32,
    pub planes: u16,
    pub bits: u16,
    pub compression: u32,
    pub bytes: u32,
    pub x: i32,
    pub y: i32,
    pub used: u32,
    pub important: u32,
}
#[repr(C)]
pub struct LocalTime {
    pub year: u16,
    pub month: u16,
    pub weekday: u16,
    pub day: u16,
    pub hour: u16,
    pub minutes: u16,
    pub seconds: u16,
    pub millis: u16,
}

#[link(name = "kernel32")]
extern "system" {
    pub fn GetModuleHandleW(name: *const u16) -> Ptr;
    pub fn GetLocalTime(t: *mut LocalTime);
    pub fn AttachConsole(process: u32) -> i32;
}
#[link(name = "user32")]
extern "system" {
    pub fn RegisterClassW(c: *const Class) -> u16;
    pub fn DefWindowProcW(w: Ptr, id: u32, a: usize, b: isize) -> isize;
    pub fn CreateWindowExW(
        ex: u32,
        class: *const u16,
        title: *const u16,
        style: u32,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        owner: Ptr,
        menu: Ptr,
        instance: Ptr,
        param: Ptr,
    ) -> Ptr;
    pub fn DestroyWindow(w: Ptr) -> i32;
    pub fn ShowWindow(w: Ptr, cmd: i32) -> i32;
    pub fn SetWindowPos(
        w: Ptr,
        after: Ptr,
        x: i32,
        y: i32,
        width: i32,
        height: i32,
        flags: u32,
    ) -> i32;
    pub fn GetWindowLongW(w: Ptr, index: i32) -> i32;
    pub fn SetWindowLongW(w: Ptr, index: i32, value: i32) -> i32;
    pub fn GetWindowRect(w: Ptr, rect: *mut Rect) -> i32;
    pub fn GetCursorPos(pt: *mut Pt) -> i32;
    pub fn TrackMouseEvent(t: *mut Track) -> i32;
    pub fn SetCapture(w: Ptr) -> Ptr;
    pub fn ReleaseCapture() -> i32;
    pub fn GetForegroundWindow() -> Ptr;
    pub fn SetForegroundWindow(w: Ptr) -> i32;
    pub fn SetFocus(w: Ptr) -> Ptr;
    pub fn GetKeyState(key: i32) -> i16;
    pub fn MonitorFromPoint(p: Pt, flags: u32) -> Ptr;
    pub fn GetMonitorInfoW(m: Ptr, info: *mut Monitor) -> i32;
    pub fn LoadCursorW(inst: Ptr, name: *const u16) -> Ptr;
    pub fn UpdateLayeredWindow(
        w: Ptr,
        dest: Ptr,
        point: *const Pt,
        size: *const Pt,
        dc: Ptr,
        src: *const Pt,
        key: u32,
        blend: *const u8,
        flags: u32,
    ) -> i32;
    pub fn PeekMessageW(msg: *mut Msg, win: Ptr, lo: u32, hi: u32, flags: u32) -> i32;
    pub fn TranslateMessage(msg: *const Msg) -> i32;
    pub fn DispatchMessageW(msg: *const Msg) -> isize;
    pub fn PostQuitMessage(code: i32);
    pub fn MessageBoxW(win: Ptr, text: *const u16, title: *const u16, flags: u32) -> i32;
    pub fn SendMessageW(w: Ptr, id: u32, a: usize, b: isize) -> isize;
    pub fn SetWindowTextW(w: Ptr, value: *const u16) -> i32;
    pub fn GetWindowTextW(w: Ptr, value: *mut u16, count: i32) -> i32;
    pub fn GetWindowTextLengthW(w: Ptr) -> i32;
    pub fn IsChild(parent: Ptr, w: Ptr) -> i32;
    pub fn EnableWindow(w: Ptr, enable: i32) -> i32;
    pub fn IsDialogMessageW(w: Ptr, msg: *mut Msg) -> i32;
    pub fn SetProcessDPIAware() -> i32;
    pub fn GetDC(w: Ptr) -> Ptr;
    pub fn ReleaseDC(w: Ptr, dc: Ptr) -> i32;
}
#[link(name = "gdi32")]
extern "system" {
    pub fn CreateCompatibleDC(dc: Ptr) -> Ptr;
    pub fn DeleteDC(dc: Ptr) -> i32;
    pub fn CreateDIBSection(
        dc: Ptr,
        info: *const DibHeader,
        usage: u32,
        bits: *mut *mut u32,
        section: Ptr,
        offset: u32,
    ) -> Ptr;
    pub fn SelectObject(dc: Ptr, obj: Ptr) -> Ptr;
    pub fn DeleteObject(obj: Ptr) -> i32;
    pub fn GetDeviceCaps(dc: Ptr, kind: i32) -> i32;
    pub fn CreateFontW(
        h: i32,
        w: i32,
        angle: i32,
        orientation: i32,
        weight: i32,
        italic: u32,
        underline: u32,
        strike: u32,
        charset: u32,
        out: u32,
        clip: u32,
        quality: u32,
        pitch: u32,
        face: *const u16,
    ) -> Ptr;
}
#[link(name = "dwmapi")]
extern "system" {
    pub fn DwmFlush() -> i32;
    pub fn DwmGetWindowAttribute(window: Ptr, kind: u32, value: Ptr, bytes: u32) -> i32;
}
