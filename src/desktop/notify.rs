//! Notification area icon, owned by the lifetime of the Win32 pet window.
use super::*;
use std::sync::OnceLock;

const MESSAGE: u32 = 0x8000 + 17; // WM_APP + 17
const ICON_ID: u32 = 1;
const NIM_ADD: u32 = 0;
const NIM_DELETE: u32 = 2;
const WM_SETICON: u32 = 0x80;
const WM_GETICON: u32 = 0x7f;
static RESTART: OnceLock<u32> = OnceLock::new();

#[repr(C)]
struct NotifyData {
    size: u32,
    window: Ptr,
    id: u32,
    flags: u32,
    callback: u32,
    icon: Ptr,
    tooltip: [u16; 128],
    state: u32,
    mask: u32,
    info: [u16; 256],
    version: u32,
    title: [u16; 64],
    info_flags: u32,
    guid: [u32; 4],
    balloon: Ptr,
}
#[repr(C)]
struct IconInfo {
    is_icon: i32,
    x: u32,
    y: u32,
    mask: Ptr,
    color: Ptr,
}
#[link(name = "shell32")]
extern "system" {
    fn Shell_NotifyIconW(op: u32, data: *const NotifyData) -> i32;
}
#[link(name = "gdi32")]
extern "system" {
    fn CreateBitmap(width: i32, height: i32, planes: u32, bits: u32, data: *const u8) -> Ptr;
}
#[link(name = "user32")]
extern "system" {
    fn RegisterWindowMessageW(name: *const u16) -> u32;
    fn CreateIconIndirect(info: *const IconInfo) -> Ptr;
    fn DestroyIcon(icon: Ptr) -> i32;
    fn CreatePopupMenu() -> Ptr;
    fn AppendMenuW(menu: Ptr, flags: u32, id: usize, text: *const u16) -> i32;
    fn TrackPopupMenu(
        menu: Ptr,
        flags: u32,
        x: i32,
        y: i32,
        reserved: i32,
        w: Ptr,
        rect: *const Rect,
    ) -> i32;
    fn DestroyMenu(menu: Ptr) -> i32;
    fn PostMessageW(w: Ptr, id: u32, a: usize, b: isize) -> i32;
}

unsafe fn face() -> io::Result<Ptr> {
    let mut bitmap = Bitmap::new()?;
    bitmap.allocate((32, 32))?;
    crate::kitten::avatar(32).with_pixels(|buf| {
        std::ptr::copy_nonoverlapping(buf.as_ptr(), bitmap.pixels, buf.len());
    });
    SelectObject(bitmap.dc, bitmap.old);
    let mask = CreateBitmap(32, 32, 1, 1, [0u8; 128].as_ptr());
    if mask.is_null() {
        return Err(io::Error::last_os_error());
    }
    let icon = CreateIconIndirect(&IconInfo {
        is_icon: 1,
        x: 0,
        y: 0,
        mask,
        color: bitmap.dib,
    });
    DeleteObject(mask);
    if icon.is_null() {
        return Err(io::Error::last_os_error());
    }
    Ok(icon)
}
unsafe fn notify(window: Ptr, icon: Ptr, op: u32) -> bool {
    let mut data: NotifyData = zeroed();
    data.size = size_of::<NotifyData>() as u32;
    data.window = window;
    data.id = ICON_ID;
    data.flags = 1 | 2 | 4; // message, icon, tooltip
    data.callback = MESSAGE;
    data.icon = icon;
    let title = wide("糯米 · 桌面宠物");
    data.tooltip[..title.len()].copy_from_slice(&title);
    Shell_NotifyIconW(op, &data) != 0
}
pub(super) struct Tray {
    win: Ptr,
    icon: Ptr,
}
impl Tray {
    pub(super) unsafe fn new(win: Ptr) -> Option<Self> {
        RESTART.get_or_init(|| RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()));
        let icon = face().ok()?;
        // Explorer can restart independently of the application. WM_GETICON
        // lets us register again without borrowing the live Desktop instance.
        SendMessageW(win, WM_SETICON, 0, icon as isize);
        if !notify(win, icon, NIM_ADD) {
            // Show the taskbar button if the notification area isn't usable.
            let ex = GetWindowLongW(win, -20) as u32;
            SetWindowLongW(win, -20, ((ex & !TOOLWINDOW) | 0x40000) as i32);
        }
        Some(Self { win, icon })
    }
}
impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            notify(self.win, self.icon, NIM_DELETE);
            SendMessageW(self.win, WM_SETICON, 0, 0);
            DestroyIcon(self.icon);
        }
    }
}
unsafe fn popup(w: Ptr) {
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return;
    }
    AppendMenuW(menu, 0, 1, wide("待办清单").as_ptr());
    AppendMenuW(menu, 0, 3, wide("设置").as_ptr());
    AppendMenuW(menu, 0, 2, wide("保存并退出糯米").as_ptr());
    let mut point = Pt::default();
    GetCursorPos(&mut point);
    SetForegroundWindow(w);
    // TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON
    let chosen = TrackPopupMenu(menu, 0x182, point.x, point.y, 0, w, null());
    DestroyMenu(menu);
    PostMessageW(w, 0, 0, 0);
    match chosen {
        1 => enqueue(Input::OpenTasks),
        2 => enqueue(Input::Close),
        3 => enqueue(Input::OpenSettings),
        _ => (),
    }
}
pub(super) unsafe fn handle(w: Ptr, id: u32, a: usize, b: isize) -> bool {
    if id == MESSAGE && a == ICON_ID as usize {
        // Both mouse buttons open the menu. The pet's own right click is
        // unaffected. NIN_KEYSELECT allows keyboard activation from the tray.
        if matches!(b as u32, 0x202 | 0x205 | 0x401) {
            popup(w)
        }
        return true;
    }
    if id >= 0xc000 && RESTART.get() == Some(&id) {
        let icon = SendMessageW(w, WM_GETICON, 0, 0) as Ptr;
        if !icon.is_null() {
            notify(w, icon, NIM_ADD);
        }
        return true;
    }
    false
}
