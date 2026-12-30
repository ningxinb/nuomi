//! Use the desktop's StatusNotifier host when present and the GTK XEmbed
//! tray on older desktops. Neither extension is required to start Nuomi.
use super::*;
use std::ffi::{c_char, CStr};

extern "C" {
    fn gtk_menu_new() -> Ptr;
    fn gtk_menu_item_new_with_label(text: *const c_char) -> Ptr;
    fn gtk_menu_shell_append(menu: Ptr, item: Ptr);
    fn gtk_menu_popup(
        menu: Ptr,
        parent: Ptr,
        item: Ptr,
        place: *const (),
        data: Ptr,
        button: u32,
        time: u32,
    );
    fn gtk_get_current_event_time() -> u32;
    fn gtk_status_icon_position_menu(
        menu: Ptr,
        x: *mut i32,
        y: *mut i32,
        push: *mut i32,
        data: Ptr,
    );
    fn gtk_status_icon_new_from_pixbuf(pixels: Ptr) -> Ptr;
    fn gtk_status_icon_set_tooltip_text(icon: Ptr, text: *const c_char);
    fn gtk_status_icon_is_embedded(icon: Ptr) -> i32;
    fn gtk_status_icon_set_visible(icon: Ptr, visible: i32);
    fn gtk_window_deiconify(win: Ptr);
    fn g_object_ref_sink(obj: Ptr) -> Ptr;
    fn g_get_user_cache_dir() -> *const c_char;
    fn dlopen(name: *const c_char, flags: i32) -> Ptr;
    fn dlsym(lib: Ptr, name: *const c_char) -> Ptr;
}
extern "C" fn tasks(_: Ptr, win: Ptr) {
    unsafe { gtk_window_deiconify(win) };
    enqueue(Input::OpenTasks);
}
extern "C" fn preferences(_: Ptr, win: Ptr) {
    unsafe { gtk_window_deiconify(win) };
    enqueue(Input::OpenSettings);
}
extern "C" fn exit(_: Ptr, _: Ptr) {
    // A minimized GTK window can stop receiving frame callbacks entirely.
    quit();
}
extern "C" fn popup(icon: Ptr, button: u32, time: u32, menu: Ptr) {
    unsafe {
        gtk_menu_popup(
            menu,
            null_mut(),
            null_mut(),
            gtk_status_icon_position_menu as *const (),
            icon,
            button,
            time,
        );
    }
}
extern "C" fn activate(icon: Ptr, menu: Ptr) {
    popup(icon, 0, unsafe { gtk_get_current_event_time() }, menu);
}
extern "C" fn connected(_: Ptr, active: i32, win: Ptr) {
    // Keep a usable dock/Alt-Tab entry if the panel is missing or restarts.
    unsafe {
        gtk_window_set_skip_taskbar_hint(win, active);
    }
}
extern "C" fn embedded(icon: Ptr, _: Ptr, win: Ptr) {
    connected(icon, unsafe { gtk_status_icon_is_embedded(icon) }, win);
}
unsafe fn signal(obj: Ptr, name: &str, cb: *const (), data: Ptr) {
    let name = CString::new(name).unwrap();
    g_signal_connect_data(obj, name.as_ptr(), cb, data, null(), 0);
}
type Status = unsafe extern "C" fn(Ptr, i32);
pub(super) struct Tray {
    icon: Ptr,
    menu: Ptr,
    status: Status,
}
impl Tray {
    pub(super) unsafe fn new(win: Ptr, pixels: Ptr, image: &Canvas) -> Self {
        let menu = g_object_ref_sink(gtk_menu_new());
        for (title, cb) in [
            ("待办清单", tasks as *const ()),
            ("设置", preferences as *const ()),
            ("保存并退出糯米", exit as *const ()),
        ] {
            let title = CString::new(title).unwrap();
            let item = gtk_menu_item_new_with_label(title.as_ptr());
            signal(item, "activate", cb, win);
            gtk_menu_shell_append(menu, item);
        }
        gtk_widget_show_all(menu);
        if let Some(tray) = Self::indicator(win, menu, image) {
            return tray;
        }
        let icon = gtk_status_icon_new_from_pixbuf(pixels);
        let tip = CString::new("糯米 · 桌面宠物").unwrap();
        gtk_status_icon_set_tooltip_text(icon, tip.as_ptr());
        signal(icon, "activate", activate as *const (), menu);
        signal(icon, "popup-menu", popup as *const (), menu);
        signal(icon, "notify::embedded", embedded as *const (), win);
        embedded(icon, null_mut(), win);
        gtk_status_icon_set_visible(icon, 1);
        Self {
            icon,
            menu,
            status: gtk_status_icon_set_visible,
        }
    }
    unsafe fn indicator(win: Ptr, menu: Ptr, image: &Canvas) -> Option<Self> {
        if std::env::var_os("DBUS_SESSION_BUS_ADDRESS").is_none() {
            return None;
        }
        // Keep the library loaded. Its GTypes and signals live for the process.
        let lib = ["libayatana-appindicator3.so.1", "libappindicator3.so.1"]
            .iter()
            .map(|name| {
                let libname = CString::new(*name).unwrap();
                dlopen(libname.as_ptr(), 2)
            })
            .find(|h| !h.is_null())?;
        macro_rules! symbol {
            ($name:literal, $t:ty) => {{
                let ptr = dlsym(lib, concat!($name, "\0").as_ptr().cast());
                if ptr.is_null() {
                    return None;
                }
                std::mem::transmute::<Ptr, $t>(ptr)
            }};
        }
        let new = symbol!(
            "app_indicator_new_with_path",
            unsafe extern "C" fn(*const c_char, *const c_char, i32, *const c_char) -> Ptr
        );
        let set_menu = symbol!("app_indicator_set_menu", unsafe extern "C" fn(Ptr, Ptr));
        let set_title = symbol!(
            "app_indicator_set_title",
            unsafe extern "C" fn(Ptr, *const c_char)
        );
        let status = symbol!("app_indicator_set_status", Status);
        // The shell loads a named icon from disk, independently of GTK.
        let dir =
            PathBuf::from(CStr::from_ptr(g_get_user_cache_dir()).to_str().ok()?).join("nuomi");
        std::fs::create_dir_all(&dir).ok()?;
        let path = dir.join("nuomi-cat.png");
        if !image.try_png(path.to_str()?) {
            return None;
        }
        let base = CString::new(dir.to_str()?).ok()?;
        let icon = new(
            b"nuomi\0".as_ptr().cast(),
            b"nuomi-cat\0".as_ptr().cast(),
            0,
            base.as_ptr(),
        );
        if icon.is_null() {
            return None;
        }
        signal(icon, "connection-changed", connected as *const (), win);
        let title = CString::new("糯米").unwrap();
        set_title(icon, title.as_ptr());
        set_menu(icon, menu);
        status(icon, 1);
        Some(Self { icon, menu, status })
    }
}
impl Drop for Tray {
    fn drop(&mut self) {
        unsafe {
            (self.status)(self.icon, 0);
            g_object_unref(self.icon);
            g_object_unref(self.menu);
        }
    }
}
