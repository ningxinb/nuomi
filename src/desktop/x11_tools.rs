//! X11 passive grabs only for the configured shortcuts. The selector
//! owns a frozen pixbuf only for the lifetime of the editor.
use super::*;
use crate::desktop::work::{
    selection::{Cursor, Editor, Finish, Painter},
    Image,
};
use std::ffi::c_ulong;

#[repr(C)]
struct Key {
    kind: i32,
    serial: c_ulong,
    sent: i32,
    display: Ptr,
    window: c_ulong,
    root: c_ulong,
    sub: c_ulong,
    time: c_ulong,
    x: i32,
    y: i32,
    rx: i32,
    ry: i32,
    state: u32,
    code: u32,
    same: i32,
}
extern "C" {
    fn XDefaultRootWindow(d: Ptr) -> c_ulong;
    fn XKeysymToKeycode(d: Ptr, k: c_ulong) -> u8;
    fn XGrabKey(
        d: Ptr,
        code: i32,
        mods: u32,
        window: c_ulong,
        owner: i32,
        pointer: i32,
        keyboard: i32,
    ) -> i32;
    fn XUngrabKey(d: Ptr, code: i32, mods: u32, window: c_ulong) -> i32;
    fn gdk_x11_display_get_xdisplay(d: Ptr) -> Ptr;
    fn gdk_x11_display_error_trap_push(d: Ptr);
    fn gdk_x11_display_error_trap_pop(d: Ptr) -> i32;
    fn gdk_window_add_filter(w: Ptr, cb: *const (), data: Ptr);
    fn gdk_window_remove_filter(w: Ptr, cb: *const (), data: Ptr);
    fn gdk_get_default_root_window() -> Ptr;
    fn gdk_window_get_width(w: Ptr) -> i32;
    fn gdk_window_get_height(w: Ptr) -> i32;
    fn gdk_window_get_scale_factor(w: Ptr) -> i32;
    fn gdk_pixbuf_get_from_window(w: Ptr, x: i32, y: i32, width: i32, height: i32) -> Ptr;
    fn gdk_pixbuf_new(space: i32, alpha: i32, bits: i32, width: i32, height: i32) -> Ptr;
    fn gdk_pixbuf_get_pixels(p: Ptr) -> *mut u8;
    fn gdk_pixbuf_get_rowstride(p: Ptr) -> i32;
    fn gdk_pixbuf_get_n_channels(p: Ptr) -> i32;
    fn gdk_pixbuf_get_width(p: Ptr) -> i32;
    fn gdk_pixbuf_get_height(p: Ptr) -> i32;
    fn gdk_cairo_set_source_pixbuf(c: Ptr, p: Ptr, x: f64, y: f64);
    fn gdk_cursor_new_from_name(d: Ptr, name: *const i8) -> Ptr;
    fn gdk_seat_grab(
        seat: Ptr,
        w: Ptr,
        cap: i32,
        owner: i32,
        cursor: Ptr,
        event: Ptr,
        prep: Ptr,
        data: Ptr,
    ) -> i32;
    fn gdk_seat_ungrab(seat: Ptr);
    fn gtk_widget_queue_draw(w: Ptr);
    fn gtk_widget_destroy(w: Ptr);
    fn gtk_widget_hide(w: Ptr);
    fn gtk_clipboard_get(atom: Ptr) -> Ptr;
    fn gtk_clipboard_set_image(c: Ptr, p: Ptr);
    fn gtk_clipboard_set_text(c: Ptr, text: *const i8, n: i32);
    fn gtk_window_set_accept_focus(w: Ptr, b: i32);
    fn gtk_label_new(t: *const i8) -> Ptr;
    fn gtk_label_set_markup(w: Ptr, t: *const i8);
    fn gtk_container_add(w: Ptr, a: Ptr);
    fn cairo_set_source_rgba(c: Ptr, r: f64, g: f64, b: f64, a: f64);
    fn cairo_rectangle(c: Ptr, x: f64, y: f64, w: f64, h: f64);
    fn cairo_set_line_width(c: Ptr, w: f64);
    fn cairo_stroke_preserve(c: Ptr);
    fn cairo_close_path(c: Ptr);
    fn cairo_new_path(c: Ptr);
    fn cairo_arc(c: Ptr, x: f64, y: f64, r: f64, a: f64, b: f64);
    fn cairo_image_surface_create_for_data(
        p: *mut u8,
        format: i32,
        w: i32,
        h: i32,
        stride: i32,
    ) -> Ptr;
    fn cairo_surface_flush(s: Ptr);
    fn cairo_surface_destroy(s: Ptr);
    fn cairo_create(s: Ptr) -> Ptr;
    fn cairo_destroy(c: Ptr);
    fn cairo_status(c: Ptr) -> i32;
    fn cairo_translate(c: Ptr, x: f64, y: f64);
    fn pango_cairo_layout_path(c: Ptr, l: Ptr);
    fn pango_font_description_new() -> Ptr;
    fn pango_font_description_set_family(d: Ptr, family: *const i8);
    fn pango_font_description_set_absolute_size(d: Ptr, sz: f64);
    fn pango_font_description_set_weight(d: Ptr, w: i32);
    fn pango_font_description_free(d: Ptr);
    fn pango_layout_set_font_description(l: Ptr, d: Ptr);
    fn pango_layout_get_pixel_size(l: Ptr, w: *mut i32, h: *mut i32);
    fn gdk_window_set_cursor(w: Ptr, c: Ptr);
    fn gtk_im_multicontext_new() -> Ptr;
    fn gtk_im_context_set_client_window(im: Ptr, w: Ptr);
    fn gtk_im_context_focus_in(im: Ptr);
    fn gtk_im_context_focus_out(im: Ptr);
    fn gtk_im_context_filter_keypress(im: Ptr, e: Ptr) -> i32;
    fn gtk_im_context_reset(im: Ptr);
    fn gtk_im_context_set_use_preedit(im: Ptr, b: i32);
    fn gtk_im_context_set_cursor_location(im: Ptr, a: *const Area);
    fn gtk_clipboard_wait_for_text(c: Ptr) -> *mut i8;
    fn gdk_keyval_to_unicode(key: u32) -> u32;
    fn g_free(p: Ptr);
    fn cairo_paint(c: Ptr);
    fn cairo_fill(c: Ptr);
    fn cairo_save(c: Ptr);
    fn cairo_restore(c: Ptr);
    fn cairo_scale(c: Ptr, x: f64, y: f64);
    fn cairo_clip(c: Ptr);
    fn cairo_move_to(c: Ptr, x: f64, y: f64);
    fn pango_cairo_create_layout(c: Ptr) -> Ptr;
    fn pango_layout_set_text(l: Ptr, t: *const i8, len: i32);
    fn pango_cairo_show_layout(c: Ptr, l: Ptr);
}
thread_local! {static KEYS:Cell<[u8;settings::SHORTCUTS.len()]>=const{Cell::new([0;settings::SHORTCUTS.len()])};}
unsafe extern "C" fn filter(x: *const Key, _event: Ptr, _data: Ptr) -> i32 {
    if !x.is_null() && (*x).kind == 2 && (*x).state & 0xcf == 12 {
        if let Some(i) = KEYS.with(|codes| {
            codes
                .get()
                .iter()
                .position(|v| *v != 0 && *v as u32 == (*x).code)
        }) {
            enqueue(Input::Tool(settings::SHORTCUTS[i].0));
            return 2;
        }
    }
    0
}
pub(crate) fn hotkeys(_: Ptr, enable: bool) -> u8 {
    unsafe {
        let display = gdk_display_get_default();
        let x = gdk_x11_display_get_xdisplay(display);
        let root = XDefaultRootWindow(x);
        let mut conflicts = 0;
        let mut codes = KEYS.with(|k| k.get());
        for (i, (_, key)) in settings::SHORTCUTS.iter().enumerate() {
            let code = if enable {
                XKeysymToKeycode(x, key.to_ascii_lowercase() as c_ulong)
            } else {
                codes[i]
            };
            if code == 0 {
                if enable {
                    conflicts |= 1 << i;
                }
                continue;
            }
            gdk_x11_display_error_trap_push(display);
            // CapsLock and NumLock are independent on most X11 desktops.
            for mods in [12, 14, 28, 30] {
                if enable {
                    XGrabKey(x, code as i32, mods, root, 0, 1, 1);
                } else {
                    XUngrabKey(x, code as i32, mods, root);
                }
            }
            codes[i] = if gdk_x11_display_error_trap_pop(display) != 0 {
                conflicts |= 1 << i;
                for mods in [12, 14, 28, 30] {
                    XUngrabKey(x, code as i32, mods, root);
                }
                0
            } else if enable {
                code
            } else {
                0
            };
        }
        KEYS.with(|k| k.set(codes));
        if enable {
            gdk_window_add_filter(null_mut(), filter as *const (), null_mut());
        } else {
            gdk_window_remove_filter(null_mut(), filter as *const (), null_mut());
        }
        conflicts
    }
}
unsafe fn clipboard() -> Ptr {
    gtk_clipboard_get(gdk_atom_intern_static_string(
        b"CLIPBOARD\0".as_ptr().cast(),
    ))
}
pub(crate) fn copy_text(_: Ptr, text: &str) -> bool {
    unsafe {
        gtk_clipboard_set_text(clipboard(), text.as_ptr().cast(), text.len() as i32);
    }
    true
}
pub(crate) fn copy_image(_: Ptr, img: &Image) -> bool {
    unsafe {
        let p = gdk_pixbuf_new(0, 1, 8, img.w, img.h);
        if p.is_null() {
            return false;
        }
        let data = gdk_pixbuf_get_pixels(p);
        let pitch = gdk_pixbuf_get_rowstride(p) as usize;
        for (i, row) in img.pixels.chunks_exact(img.w as usize * 4).enumerate() {
            let dst = std::slice::from_raw_parts_mut(data.add(i * pitch), row.len());
            for (s, d) in row.chunks_exact(4).zip(dst.chunks_exact_mut(4)) {
                d.copy_from_slice(&[s[2], s[1], s[0], 255]);
            }
        }
        gtk_clipboard_set_image(clipboard(), p);
        g_object_unref(p);
    }
    true
}
pub(crate) struct Hint(Ptr);
impl Drop for Hint {
    fn drop(&mut self) {
        unsafe { gtk_widget_destroy(self.0) }
    }
}
pub(crate) fn hint(_: Ptr, x: i32, y: i32, text: &str) -> Option<Hint> {
    let markup = CString::new(format!(
        r##"<span foreground="#246d61" weight="bold">{text}</span>"##
    ))
    .ok()?;
    unsafe {
        let win = gtk_window_new(1);
        gtk_window_set_accept_focus(win, 0);
        gtk_window_set_keep_above(win, 1);
        gtk_widget_set_size_request(win, 378, 40);
        let label = gtk_label_new(null());
        gtk_label_set_markup(label, markup.as_ptr());
        gtk_container_add(win, label);
        gtk_window_move(win, x, y);
        gtk_widget_show_all(win);
        let empty = cairo_region_create();
        gdk_window_input_shape_combine_region(gtk_widget_get_window(win), empty, 0, 0);
        cairo_region_destroy(empty);
        Some(Hint(win))
    }
}
struct Frame {
    win: Ptr,
    pix: Ptr,
    w: i32,
    h: i32,
    scale: i32,
    editor: Editor,
    im: Ptr,
    cursor: Option<Cursor>,
    pasting: bool,
}
pub(crate) struct Selector {
    win: Ptr,
    seat: Ptr,
    frame: Box<Frame>,
    result: ResultView,
}
struct Context(Ptr);
unsafe fn ink(c: Ptr, rgb: u32) {
    cairo_set_source_rgba(
        c,
        (rgb >> 16) as f64 / 255.,
        ((rgb >> 8) & 255) as f64 / 255.,
        (rgb & 255) as f64 / 255.,
        1.,
    );
}
impl Painter for Context {
    fn block(&self, a: Area, r: i32, color: u32) {
        unsafe {
            let c = self.0;
            let (x, y, w, h, r) = (a.x as f64, a.y as f64, a.w as f64, a.h as f64, r as f64);
            if r > 0. {
                let q = std::f64::consts::FRAC_PI_2;
                for (cx, cy, i) in [
                    (x + w - r, y + r, -1.),
                    (x + w - r, y + h - r, 0.),
                    (x + r, y + h - r, 1.),
                    (x + r, y + r, 2.),
                ] {
                    cairo_arc(c, cx, cy, r, q * i, q * (i + 1.));
                }
                cairo_close_path(c);
            } else {
                cairo_rectangle(c, x, y, w, h);
            }
            ink(c, color);
            cairo_fill(c);
        }
    }
    fn text(&self, a: Area, s: &str, px: i32, color: u32, annotation: bool) -> i32 {
        unsafe {
            let c = self.0;
            let layout = pango_cairo_create_layout(c);
            let desc = pango_font_description_new();
            pango_font_description_set_family(desc, b"Sans\0".as_ptr().cast());
            pango_font_description_set_absolute_size(desc, (px * 1024) as f64);
            pango_font_description_set_weight(desc, if annotation { 700 } else { 600 });
            pango_layout_set_font_description(layout, desc);
            pango_font_description_free(desc);
            pango_layout_set_text(layout, s.as_ptr().cast(), s.len() as i32);
            let (mut w, mut h) = (0, 0);
            pango_layout_get_pixel_size(layout, &mut w, &mut h);
            let x = if annotation { a.x } else { a.x + (a.w - w) / 2 };
            cairo_move_to(c, x as f64, (a.y + (a.h - h) / 2) as f64);
            if annotation {
                pango_cairo_layout_path(c, layout);
                ink(c, crate::desktop::work::selection::outline(color));
                cairo_set_line_width(c, 2.6);
                cairo_stroke_preserve(c);
                ink(c, color);
                cairo_fill(c);
            } else {
                ink(c, color);
                pango_cairo_show_layout(c, layout);
                cairo_new_path(c);
            }
            g_object_unref(layout);
            w
        }
    }
}
unsafe extern "C" fn paint_overlay(_: Ptr, c: Ptr, data: Ptr) -> i32 {
    let f = &*(data as *const Frame);
    cairo_save(c);
    cairo_scale(c, 1. / f.scale as f64, 1. / f.scale as f64);
    gdk_cairo_set_source_pixbuf(c, f.pix, 0., 0.);
    cairo_paint(c);
    cairo_restore(c);
    // Dim only the four strips outside the crop. The pixbuf is never edited.
    let a = f.editor.area.unwrap_or_default();
    cairo_set_source_rgba(c, 0.04, 0.11, 0.11, 0.42);
    for (x, y, w, h) in [
        (0, 0, f.w, a.y),
        (0, a.y + a.h, f.w, f.h - a.y - a.h),
        (0, a.y, a.x, a.h),
        (a.x + a.w, a.y, f.w - a.x - a.w, a.h),
    ] {
        cairo_rectangle(c, x as f64, y as f64, w as f64, h as f64);
    }
    cairo_fill(c);
    let ctx = Context(c);
    if f.editor.area.is_some() {
        cairo_save(c);
        cairo_rectangle(c, a.x as f64, a.y as f64, a.w as f64, a.h as f64);
        cairo_clip(c);
        f.editor.annotations(&ctx, true);
        cairo_restore(c);
    }
    f.editor.paint(&ctx, f.scale);
    1
}
unsafe extern "C" fn commit(_: Ptr, text: *const i8, data: Ptr) {
    let f = &mut *(data as *mut Frame);
    if !text.is_null() {
        f.editor
            .insert(&std::ffi::CStr::from_ptr(text).to_string_lossy());
        gtk_widget_queue_draw(f.win);
    }
}
unsafe fn keyboard(ptr: *mut Frame, e: Ptr, key: u32) {
    let mut state = 0;
    gdk_event_get_state(e, &mut state);
    match key {
        0xff1b => (*ptr).editor.finish(Finish::Cancel),
        0xff0d | 0xff8d => (*ptr).editor.finish(Finish::Picture),
        0x7a | 0x5a if state & 4 != 0 => (*ptr).editor.undo(),
        _ if !(*ptr).editor.typing() => {}
        0x76 | 0x56 if state & 4 != 0 => {
            // GTK can run a nested event loop while waiting for the clipboard.
            if (*ptr).pasting {
                return;
            }
            (*ptr).pasting = true;
            let text = gtk_clipboard_wait_for_text(clipboard());
            if !text.is_null() {
                commit(null_mut(), text, ptr.cast());
                g_free(text.cast());
            }
            (*ptr).pasting = false;
        }
        _ => {
            // The input method can synchronously call commit().
            if gtk_im_context_filter_keypress((*ptr).im, e) == 0 {
                if key == 0xff08 {
                    (*ptr).editor.backspace();
                } else if state & 12 == 0 {
                    if let Some(ch) = char::from_u32(gdk_keyval_to_unicode(key)) {
                        (*ptr).editor.insert(&ch.to_string());
                    }
                }
            }
        }
    }
}
unsafe extern "C" fn event(_: Ptr, e: Ptr, data: Ptr) -> i32 {
    let ptr = data as *mut Frame;
    let win = (*ptr).win;
    if (*ptr).editor.result.is_some() {
        return 1;
    }
    let (mut x, mut y, mut key) = (0., 0., 0);
    gdk_event_get_coords(e, &mut x, &mut y);
    let (x, y) = (x.round() as i32, y.round() as i32);
    let old = (*ptr).editor.typing();
    let mut redraw = true;
    match gdk_event_get_event_type(e) {
        5 | 6 => return 1,
        3 => redraw = (*ptr).editor.motion(x, y),
        kind @ (4 | 7) => {
            gdk_event_get_button(e, &mut key);
            match (key, kind) {
                (3, _) => (*ptr).editor.finish(Finish::Cancel),
                (1, 4) => (*ptr).editor.press(x, y),
                (1, 7) => (*ptr).editor.release(x, y),
                _ => return 1,
            }
        }
        8 => {
            gdk_event_get_keyval(e, &mut key);
            if (*ptr).editor.reader.editing() && key != 0xff1b {
                return 0;
            }
            keyboard(ptr, e, key);
        }
        9 if (*ptr).editor.reader.editing() => return 0,
        9 if old => {
            gtk_im_context_filter_keypress((*ptr).im, e);
        }
        9 => return 1,
        _ => (*ptr).editor.finish(Finish::Cancel),
    }
    let im = (*ptr).im;
    let typing = (*ptr).editor.typing();
    if old != typing {
        if typing {
            gtk_im_context_focus_in(im);
        } else {
            gtk_im_context_reset(im);
            gtk_im_context_focus_out(im);
        }
    }
    if (*ptr).editor.result.is_some() {
        gdk_seat_ungrab(gdk_display_get_default_seat(gdk_display_get_default()));
        gtk_widget_hide(win);
        return 1;
    }
    if typing {
        let (x, y) = (*ptr).editor.caret();
        gtk_im_context_set_cursor_location(im, &Area { x, y, w: 1, h: 2 });
    }
    let cursor = (*ptr).editor.cursor();
    if (*ptr).cursor != Some(cursor) {
        let name = match cursor {
            Cursor::Cross => "crosshair",
            Cursor::Hand => "pointer",
            Cursor::Move => "move",
            Cursor::Text => "text",
            Cursor::Horizontal => "ew-resize",
            Cursor::Vertical => "ns-resize",
            Cursor::Diagonal => "nwse-resize",
            Cursor::Opposite => "nesw-resize",
        };
        let name = CString::new(name).unwrap();
        let value = gdk_cursor_new_from_name(gdk_display_get_default(), name.as_ptr());
        gdk_window_set_cursor(gtk_widget_get_window(win), value);
        if !value.is_null() {
            g_object_unref(value);
        }
        (*ptr).cursor = Some(cursor);
    }
    if redraw {
        gtk_widget_queue_draw(win);
    }
    1
}
impl Selector {
    pub(crate) fn open() -> Result<Self, &'static str> {
        if std::env::var("XDG_SESSION_TYPE").ok().as_deref() == Some("wayland") {
            return Err("请在 X11 会话中使用框选工具");
        }
        unsafe {
            let root = gdk_get_default_root_window();
            let (w, h) = (gdk_window_get_width(root), gdk_window_get_height(root));
            let pix = gdk_pixbuf_get_from_window(root, 0, 0, w, h);
            if pix.is_null() {
                return Err("无法读取桌面，请检查截图权限");
            }
            let d = gdk_display_get_default();
            let seat = gdk_display_get_default_seat(d);
            let win = gtk_window_new(1);
            let mut frame = Box::new(Frame {
                win,
                pix,
                w,
                h,
                scale: gdk_window_get_scale_factor(root).max(1),
                editor: Editor::new(w, h),
                im: gtk_im_multicontext_new(),
                cursor: None,
                pasting: false,
            });
            let title = CString::new("糯米 · 框选区域").unwrap();
            gtk_window_set_title(win, title.as_ptr());
            gtk_window_set_keep_above(win, 1);
            gtk_widget_set_size_request(win, w, h);
            gtk_window_move(win, 0, 0);
            let fixed = gtk_fixed_new();
            gtk_container_add(win, fixed);
            let canvas = gtk_drawing_area_new();
            gtk_widget_set_size_request(canvas, w, h);
            gtk_fixed_put(fixed, canvas, 0, 0);
            gtk_widget_add_events(canvas, (1 << 2) | (1 << 8) | (1 << 9));
            gtk_widget_add_events(win, (1 << 10) | (1 << 11));
            for (name, cb) in [
                ("draw", paint_overlay as *const ()),
                ("button-press-event", event as *const ()),
                ("button-release-event", event as *const ()),
                ("motion-notify-event", event as *const ()),
                ("key-press-event", event as *const ()),
                ("key-release-event", event as *const ()),
                ("grab-broken-event", event as *const ()),
            ] {
                let widget = if name.starts_with("key-") || name == "grab-broken-event" {
                    win
                } else {
                    canvas
                };
                let name = CString::new(name).unwrap();
                g_signal_connect_data(
                    widget,
                    name.as_ptr(),
                    cb,
                    (&mut *frame as *mut Frame).cast(),
                    null(),
                    0,
                );
            }
            gtk_widget_show_all(win);
            let result = ResultView::new(fixed);
            let window = gtk_widget_get_window(win);
            gtk_im_context_set_client_window(frame.im, window);
            gtk_im_context_set_use_preedit(frame.im, 0);
            g_signal_connect_data(
                frame.im,
                b"commit\0".as_ptr().cast(),
                commit as *const (),
                (&mut *frame as *mut Frame).cast(),
                null(),
                0,
            );
            let ok = gdk_seat_grab(
                seat,
                window,
                9,
                1,
                null_mut(),
                null_mut(),
                null_mut(),
                null_mut(),
            ) == 0;
            if !ok {
                g_object_unref(frame.im);
                gtk_widget_destroy(win);
                g_object_unref(pix);
                return Err("无法开始框选，请关闭其他菜单重试");
            }
            Ok(Self {
                win,
                seat,
                frame,
                result,
            })
        }
    }
    pub(crate) fn done(&self) -> bool {
        self.frame.editor.result.is_some() && !self.frame.pasting
    }
    pub(crate) fn editor<T>(&mut self, f: impl FnOnce(&mut Editor) -> T) -> T {
        f(&mut self.frame.editor)
    }
    pub(crate) fn image(&self, annotated: bool) -> Option<Image> {
        let f = &self.frame;
        let r = f.editor.area?;
        let (x, y, w, h) = (r.x * f.scale, r.y * f.scale, r.w * f.scale, r.h * f.scale);
        unsafe {
            if x + w > gdk_pixbuf_get_width(f.pix) || y + h > gdk_pixbuf_get_height(f.pix) {
                return None;
            }
            let data = gdk_pixbuf_get_pixels(f.pix);
            let pitch = gdk_pixbuf_get_rowstride(f.pix) as usize;
            let n = gdk_pixbuf_get_n_channels(f.pix) as usize;
            let mut pixels = Vec::with_capacity(w as usize * h as usize * 4);
            for row in y..y + h {
                let p = data.add(row as usize * pitch + x as usize * n);
                for s in std::slice::from_raw_parts(p, w as usize * n).chunks_exact(n) {
                    pixels.extend([s[2], s[1], s[0], 255]);
                }
            }
            if annotated && f.editor.has_notes() {
                let surface =
                    cairo_image_surface_create_for_data(pixels.as_mut_ptr(), 0, w, h, 4 * w);
                let c = cairo_create(surface);
                cairo_scale(c, f.scale as f64, f.scale as f64);
                cairo_translate(c, -(r.x as f64), -(r.y as f64));
                f.editor.annotations(&Context(c), false);
                cairo_surface_flush(surface);
                let ok = cairo_status(c) == 0;
                cairo_destroy(c);
                cairo_surface_destroy(surface);
                if !ok {
                    return None;
                }
            }
            Some(Image { w, h, pixels })
        }
    }
}
impl Drop for Selector {
    fn drop(&mut self) {
        unsafe {
            if self.frame.editor.result.is_none() {
                gdk_seat_ungrab(self.seat);
            }
            gtk_im_context_set_client_window(self.frame.im, null_mut());
            g_object_unref(self.frame.im);
            gtk_widget_destroy(self.win);
            g_object_unref(self.frame.pix);
        }
    }
}

// Native text editing keeps IME, selection, scrolling and Ctrl+C on the host.
// GtkTextIter is caller-allocated, opaque and pointer-aligned.
#[repr(C)]
#[derive(Default)]
struct Iter([usize; 16]);
extern "C" {
    fn gtk_fixed_new() -> Ptr;
    fn gtk_fixed_put(fixed: Ptr, widget: Ptr, x: i32, y: i32);
    fn gtk_fixed_move(fixed: Ptr, widget: Ptr, x: i32, y: i32);
    fn gtk_drawing_area_new() -> Ptr;
    fn gtk_widget_grab_focus(widget: Ptr);
    fn gtk_scrolled_window_new(h: Ptr, v: Ptr) -> Ptr;
    fn gtk_scrolled_window_set_policy(sw: Ptr, h: i32, v: i32);
    fn gtk_text_view_new() -> Ptr;
    fn gtk_text_view_set_wrap_mode(view: Ptr, mode: i32);
    fn gtk_text_view_set_pixels_below_lines(view: Ptr, px: i32);
    fn gtk_text_view_get_buffer(view: Ptr) -> Ptr;
    fn gtk_text_buffer_set_text(buffer: Ptr, text: *const i8, len: i32);
    fn gtk_text_buffer_get_bounds(buffer: Ptr, a: *mut Iter, b: *mut Iter);
    fn gtk_text_buffer_get_selection_bounds(buffer: Ptr, a: *mut Iter, b: *mut Iter) -> i32;
    fn gtk_text_buffer_get_text(
        buffer: Ptr,
        a: *const Iter,
        b: *const Iter,
        hidden: i32,
    ) -> *mut i8;
    fn gtk_text_buffer_place_cursor(buffer: Ptr, it: *const Iter);
    fn gtk_text_view_scroll_to_iter(
        view: Ptr,
        it: *mut Iter,
        margin: f64,
        align: i32,
        x: f64,
        y: f64,
    ) -> i32;
    fn gtk_widget_get_style_context(widget: Ptr) -> Ptr;
    fn gtk_css_provider_new() -> Ptr;
    fn gtk_css_provider_load_from_data(
        provider: Ptr,
        css: *const i8,
        length: isize,
        error: *mut Ptr,
    ) -> i32;
    fn gtk_style_context_add_provider(ctx: Ptr, provider: Ptr, priority: u32);
}

struct ResultView {
    fixed: Ptr,
    scroll: Ptr,
    view: Ptr,
    buffer: Ptr,
    visible: bool,
}
impl ResultView {
    unsafe fn new(fixed: Ptr) -> Self {
        let scroll = gtk_scrolled_window_new(null_mut(), null_mut());
        gtk_scrolled_window_set_policy(scroll, 2, 1);
        let view = gtk_text_view_new();
        gtk_text_view_set_wrap_mode(view, 3);
        gtk_text_view_set_pixels_below_lines(view, 4);
        let css = gtk_css_provider_new();
        let style=b"textview, textview text { font: 16px Sans; color: #193e38; background-color: #fff; caret-color: #216e5e; } textview text selection { color: white; background-color: #216e5e; }";
        gtk_css_provider_load_from_data(
            css,
            style.as_ptr().cast(),
            style.len() as isize,
            null_mut(),
        );
        gtk_style_context_add_provider(gtk_widget_get_style_context(view), css, 700);
        g_object_unref(css);
        gtk_container_add(scroll, view);
        gtk_fixed_put(fixed, scroll, 0, 0);
        Self {
            fixed,
            scroll,
            view,
            buffer: gtk_text_view_get_buffer(view),
            visible: false,
        }
    }
}
impl Selector {
    pub(crate) fn set_text(&self, text: &str) {
        unsafe {
            let r = &self.result;
            gtk_text_buffer_set_text(r.buffer, text.as_ptr().cast(), text.len() as i32);
            let (mut a, mut b) = (Iter::default(), Iter::default());
            gtk_text_buffer_get_bounds(r.buffer, &mut a, &mut b);
            gtk_text_buffer_place_cursor(r.buffer, &a);
            gtk_text_view_scroll_to_iter(r.view, &mut a, 0., 1, 0., 0.);
        }
    }
    pub(crate) fn text(&self, selected: bool) -> String {
        unsafe {
            let buffer = self.result.buffer;
            let (mut a, mut b) = (Iter::default(), Iter::default());
            if selected {
                if gtk_text_buffer_get_selection_bounds(buffer, &mut a, &mut b) == 0 {
                    return String::new();
                }
            } else {
                gtk_text_buffer_get_bounds(buffer, &mut a, &mut b);
            }
            let ptr = gtk_text_buffer_get_text(buffer, &a, &b, 1);
            if ptr.is_null() {
                return String::new();
            }
            let value = std::ffi::CStr::from_ptr(ptr).to_string_lossy().into_owned();
            g_free(ptr.cast());
            value
        }
    }
    pub(crate) fn sync_result(&mut self, redraw: bool) {
        unsafe {
            let r = &mut self.result;
            let area = self.frame.editor.text_area();
            if r.visible != area.is_some() {
                if let Some(a) = area {
                    gtk_fixed_move(r.fixed, r.scroll, a.x, a.y);
                    gtk_widget_set_size_request(r.scroll, a.w, a.h);
                    gtk_widget_show_all(r.scroll);
                    gtk_widget_grab_focus(r.view);
                } else {
                    gtk_widget_hide(r.scroll);
                }
                r.visible = area.is_some();
            }
            if redraw {
                gtk_widget_queue_draw(self.win);
            }
        }
    }
}
