//! GTK 3 and X11 display integration.
#[path = "indicator.rs"]
mod indicator;
#[path = "x11_tools.rs"]
pub(super) mod tools;
use super::*;
use crate::kitten;
use std::{
    ffi::CString,
    os::{fd::AsRawFd, unix::fs::FileExt},
    ptr::{null, null_mut},
};
extern "C" {
    fn gdk_set_allowed_backends(s: *const i8);
    fn gtk_init_check(argc: *mut i32, argv: *mut *mut *mut i8) -> i32;
    fn gtk_main();
    fn gtk_main_quit();
    fn gtk_window_new(t: i32) -> Ptr;
    fn gtk_window_set_title(w: Ptr, title: *const i8);
    fn gtk_window_set_icon(w: Ptr, icon: Ptr);
    fn gtk_window_set_decorated(w: Ptr, b: i32);
    fn gdk_x11_screen_supports_net_wm_hint(screen: Ptr, atom: Ptr) -> i32;
    fn gdk_atom_intern_static_string(name: *const i8) -> Ptr;
    fn gdk_window_get_state(w: Ptr) -> u32;
    fn gdk_window_set_keep_above(w: Ptr, above: i32);
    fn gdk_window_raise(w: Ptr);
    fn gtk_window_set_resizable(w: Ptr, b: i32);
    fn gtk_window_set_keep_above(w: Ptr, b: i32);
    fn gtk_window_set_skip_taskbar_hint(w: Ptr, b: i32);
    fn gtk_window_set_skip_pager_hint(w: Ptr, b: i32);
    fn gtk_window_set_focus_on_map(w: Ptr, b: i32);
    fn gdk_display_get_default_seat(d: Ptr) -> Ptr;
    fn gdk_seat_get_pointer(seat: Ptr) -> Ptr;
    fn gdk_device_get_position(device: Ptr, screen: *mut Ptr, x: *mut i32, y: *mut i32);
    fn gtk_window_move(w: Ptr, x: i32, y: i32);
    fn gtk_window_resize(w: Ptr, x: i32, y: i32);
    fn gtk_window_get_position(w: Ptr, x: *mut i32, y: *mut i32);
    fn gtk_widget_set_size_request(w: Ptr, x: i32, y: i32);
    fn gtk_widget_get_screen(w: Ptr) -> Ptr;
    fn gtk_widget_get_window(w: Ptr) -> Ptr;
    fn gtk_widget_set_visual(w: Ptr, v: Ptr);
    fn gtk_widget_set_app_paintable(w: Ptr, b: i32);
    fn gtk_widget_add_events(w: Ptr, bits: i32);
    fn gtk_widget_show_all(w: Ptr);
    fn gtk_widget_queue_draw_area(w: Ptr, x: i32, y: i32, width: i32, height: i32);
    fn gdk_screen_get_rgba_visual(s: Ptr) -> Ptr;
    fn gdk_screen_is_composited(s: Ptr) -> i32;
    fn gdk_display_get_default() -> Ptr;
    fn gdk_display_get_primary_monitor(d: Ptr) -> Ptr;
    fn gdk_display_get_monitor_at_point(d: Ptr, x: i32, y: i32) -> Ptr;
    fn gdk_monitor_get_workarea(m: Ptr, work: *mut Area);
    fn gdk_event_get_coords(e: Ptr, x: *mut f64, y: *mut f64) -> i32;
    fn gdk_event_get_root_coords(e: Ptr, x: *mut f64, y: *mut f64) -> i32;
    fn gdk_event_get_event_type(e: Ptr) -> i32;
    fn gdk_event_get_button(e: Ptr, b: *mut u32) -> i32;
    fn gdk_event_get_keyval(e: Ptr, b: *mut u32) -> i32;
    fn gdk_event_get_state(e: Ptr, b: *mut u32) -> i32;
    fn cairo_region_create_rectangles(rects: *const Area, count: i32) -> Ptr;
    fn gdk_window_input_shape_combine_region(w: Ptr, reg: Ptr, x: i32, y: i32);
    fn gtk_widget_shape_combine_region(w: Ptr, reg: Ptr);
    fn gdk_pixbuf_get_from_surface(s: Ptr, x: i32, y: i32, w: i32, h: i32) -> Ptr;
    fn cairo_region_create() -> Ptr;
    fn cairo_region_subtract_rectangle(region: Ptr, rect: *const Area) -> i32;
    fn cairo_region_destroy(r: Ptr);
    fn g_object_unref(obj: Ptr);
    fn g_signal_connect_data(
        obj: Ptr,
        name: *const i8,
        cb: *const (),
        data: Ptr,
        destroy: *const (),
        flags: u32,
    ) -> usize;
    fn gtk_widget_add_tick_callback(
        widget: Ptr,
        callback: extern "C" fn(Ptr, Ptr, Ptr) -> i32,
        data: Ptr,
        notify: Ptr,
    ) -> u32;
    fn gtk_widget_remove_tick_callback(widget: Ptr, id: u32);
    fn gdk_frame_clock_get_frame_time(clock: Ptr) -> i64;
    fn g_date_time_new_now_local() -> Ptr;
    fn g_date_time_unref(dt: Ptr);
    fn g_date_time_get_hour(dt: Ptr) -> i32;
    fn g_date_time_get_year(dt: Ptr) -> i32;
    fn g_date_time_get_month(dt: Ptr) -> i32;
    fn g_date_time_get_day_of_month(dt: Ptr) -> i32;
    fn flock(fd: i32, operation: i32) -> i32;
}
pub(super) fn calendar() -> (u64, u8) {
    unsafe {
        let dt = g_date_time_new_now_local();
        let n = g_date_time_get_year(dt) * 10000
            + g_date_time_get_month(dt) * 100
            + g_date_time_get_day_of_month(dt);
        let hour = g_date_time_get_hour(dt) as u8;
        g_date_time_unref(dt);
        (n as u64, hour)
    }
}
pub(super) fn area(pt: Option<(i32, i32)>) -> Area {
    unsafe {
        let d = gdk_display_get_default();
        let mut m = match pt {
            Some((x, y)) => gdk_display_get_monitor_at_point(d, x, y),
            None => gdk_display_get_primary_monitor(d),
        };
        if m.is_null() {
            m = gdk_display_get_monitor_at_point(d, 0, 0)
        }
        let mut work = Area::default();
        gdk_monitor_get_workarea(m, &mut work);
        work
    }
}

fn silhouette(canvas: &mut Canvas, spans: &mut Vec<Area>) -> Ptr {
    spans.clear();
    canvas.opaque_spans(|x, y, w| spans.push(Area { x, y, w, h: 1 }));
    unsafe { cairo_region_create_rectangles(spans.as_ptr(), spans.len() as i32) }
}

thread_local! {    static HOST:RefCell<Option<Desktop>>=const{RefCell::new(None)};
}
fn pointer(e: Ptr, kind: u8) -> i32 {
    unsafe {
        let (mut x, mut y, mut u, mut v, mut button) = (0., 0., 0., 0., 0);
        gdk_event_get_coords(e, &mut x, &mut y);
        gdk_event_get_root_coords(e, &mut u, &mut v);
        if kind != 0 {
            gdk_event_get_button(e, &mut button);
        }
        enqueue(Input::Pointer {
            kind,
            button,
            local: (x, y),
            root: (u as i32, v as i32),
        });
        1
    }
}
extern "C" fn motion(_: Ptr, e: Ptr, _: Ptr) -> i32 {
    pointer(e, 0)
}
extern "C" fn press(_: Ptr, e: Ptr, _: Ptr) -> i32 {
    // GTK emits an extra double/triple-press after the physical press.
    if unsafe { gdk_event_get_event_type(e) } == 4 {
        pointer(e, 1)
    } else {
        1
    }
}
extern "C" fn release(_: Ptr, e: Ptr, _: Ptr) -> i32 {
    pointer(e, 2)
}
extern "C" fn leave(_: Ptr, _: Ptr, _: Ptr) -> i32 {
    enqueue(Input::Leave);
    0
}
extern "C" fn blur(_: Ptr, _: Ptr, _: Ptr) -> i32 {
    enqueue(Input::Blur);
    0
}
extern "C" fn close(_: Ptr, _: Ptr, _: Ptr) -> i32 {
    quit();
    1
}
extern "C" fn down(_: Ptr, e: Ptr, _: Ptr) -> i32 {
    key(e, true)
}
extern "C" fn up(_: Ptr, e: Ptr, _: Ptr) -> i32 {
    key(e, false)
}
fn key(e: Ptr, down: bool) -> i32 {
    unsafe {
        let (mut k, mut state) = (0, 0);
        gdk_event_get_keyval(e, &mut k);
        gdk_event_get_state(e, &mut state);
        enqueue(Input::Key(k, down, state & 4 != 0));
        1
    }
}
extern "C" fn paint(_: Ptr, c: Ptr, _: Ptr) -> i32 {
    HOST.with(|cell| {
        if let Ok(host) = cell.try_borrow() {
            if let Some(d) = host.as_ref() {
                unsafe { d.canvas.blit(c) }
                // Test-only counter. Expose events can paint the same animation
                // frame repeatedly while the window is moving.
                if let Some(last) = &d.trace_frame {
                    if last.replace(d.frame.0) != d.frame.0 {
                        let _ = io::Write::write_all(&mut io::stdout(), b"f\n");
                    }
                }
            }
        }
    });
    1
}
extern "C" fn tick(_: Ptr, clock: Ptr, _: Ptr) -> i32 {
    let time = unsafe { gdk_frame_clock_get_frame_time(clock) };
    HOST.with(|cell| {
        if let Some(d) = cell.borrow_mut().as_mut() {
            d.update(time);
        }
    });
    1
}

impl Desktop {
    pub(super) fn redraw(&mut self) {
        let (x0, y0, w0, h0) = self.canvas.bounds();
        if self.capturing() {
            self.canvas.clear();
        } else {
            ui::draw(&self.canvas, &self.app);
        }
        let (x1, y1, w1, h1) = self.canvas.bounds();
        unsafe {
            let w = gtk_widget_get_window(self.win);
            if !w.is_null() {
                let composited = gdk_screen_is_composited(gtk_widget_get_screen(self.win)) != 0;
                let pounce = self.brain.pouncing();
                let ready = self.app.motion.cat.ready;
                let reach = ready.abs() > 0.01 && self.app.game.is_none();
                // On a compositor a pouncing cat needs only an empty hit
                // region. Otherwise the window also needs a visible outline.
                let r = if pounce && composited {
                    cairo_region_create()
                } else {
                    silhouette(&mut self.canvas, &mut self.spans)
                };
                if !composited {
                    gtk_widget_shape_combine_region(self.win, r);
                }
                if pounce && !composited {
                    let empty = cairo_region_create();
                    gdk_window_input_shape_combine_region(w, empty, 0, 0);
                    cairo_region_destroy(empty);
                } else if composited || reach {
                    // A raised paw should not catch clicks on the mouse target.
                    if reach && !pounce {
                        let z = self.app.scale();
                        let area = Area {
                            x: if ready > 0. { (178. * z) as i32 } else { 0 },
                            y: (143. * z) as i32,
                            w: (71. * z).ceil() as i32,
                            h: (106. * z).ceil() as i32,
                        };
                        cairo_region_subtract_rectangle(r, &area);
                    }
                    gdk_window_input_shape_combine_region(w, r, 0, 0);
                } else if self.custom_input {
                    // X11 already clips ordinary input to the bounding shape.
                    gdk_window_input_shape_combine_region(w, null_mut(), 0, 0);
                }
                self.custom_input = composited || reach || pounce;
                cairo_region_destroy(r);
            }
            // Repaint the previous location as well so the tip of the
            // moving tail never leaves a trail on a composited display.
            let (x, y) = (x0.min(x1), y0.min(y1));
            gtk_widget_queue_draw_area(
                self.win,
                x,
                y,
                (x0 + w0).max(x1 + w1) - x,
                (y0 + h0).max(y1 + h1) - y,
            );
        }
    }
    pub(super) fn keep_above(&mut self, force: bool) {
        // Raising an X11 window does not give it keyboard focus. Leave the
        // transient editor alone, and avoid restacking when the WM already
        // advertises ABOVE. Unmanaged desktops need an occasional raise.
        const GDK_WINDOW_STATE_ABOVE: u32 = 1 << 5;
        if self.app.panel_open || !force && self.app.motion.t < self.layer_at {
            return;
        }
        self.layer_at = self.app.motion.t + 0.85;
        unsafe {
            let w = gtk_widget_get_window(self.win);
            if w.is_null() {
                return;
            }
            let above = gdk_atom_intern_static_string(b"_NET_WM_STATE_ABOVE\0".as_ptr().cast());
            let supported =
                gdk_x11_screen_supports_net_wm_hint(gtk_widget_get_screen(self.win), above) != 0;
            if force || gdk_window_get_state(w) & GDK_WINDOW_STATE_ABOVE == 0 {
                gdk_window_set_keep_above(w, 1);
                gdk_window_raise(w);
            } else if !supported {
                // With no window manager the GDK flag only describes the request.
                gdk_window_raise(w);
            }
        }
    }
    pub(super) fn cursor() -> Option<Point> {
        unsafe {
            let seat = gdk_display_get_default_seat(gdk_display_get_default());
            if seat.is_null() {
                return None;
            }
            let device = gdk_seat_get_pointer(seat);
            if device.is_null() {
                return None;
            }
            let (mut x, mut y) = (0, 0);
            gdk_device_get_position(device, null_mut(), &mut x, &mut y);
            Some(Point::new(x as f64, y as f64))
        }
    }
}
pub(super) fn move_window(win: Ptr, pos: (i32, i32)) {
    unsafe { gtk_window_move(win, pos.0, pos.1) }
}
pub(super) fn resize(win: Ptr, w: i32, h: i32) {
    unsafe {
        gtk_widget_set_size_request(win, w, h);
        gtk_window_resize(win, w, h);
    }
}
pub(super) fn position(win: Ptr, pos: &mut (i32, i32)) {
    unsafe { gtk_window_get_position(win, &mut pos.0, &mut pos.1) }
}
pub(super) fn native_window(win: Ptr) -> Ptr {
    unsafe { gtk_widget_get_window(win) }
}
pub(crate) fn quit() {
    unsafe { gtk_main_quit() }
}
pub(super) fn lock_file(path: &std::path::Path) -> io::Result<File> {
    std::fs::create_dir_all(path.parent().unwrap())?;
    let f = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .open(path.with_extension("lock"))?;
    if unsafe { flock(f.as_raw_fd(), 2 | 4) } != 0 {
        return Err(io::Error::new(
            io::ErrorKind::WouldBlock,
            "糯米已经在运行了",
        ));
    }
    Ok(f)
}
pub fn run() -> io::Result<()> {
    // Cairo paints every pixel on the CPU. Avoid loading an unused GL
    // context (and possibly a software GPU driver) on GTK startup.
    if std::env::var_os("GDK_GL").is_none() {
        std::env::set_var("GDK_GL", "disable");
    }
    // XWayland exposes positioning, transparent input regions and above hints.
    unsafe {
        gdk_set_allowed_backends(b"x11\0".as_ptr().cast());
        if gtk_init_check(null_mut(), null_mut()) == 0 {
            return Err(io::Error::new(
                io::ErrorKind::NotConnected,
                "请在支持 X11 或 XWayland 的图形桌面下启动糯米",
            ));
        }
    }
    unsafe {
        let win = gtk_window_new(0);
        let mut host = Desktop::open(win)?;
        let (w, h) = host.canvas.size();
        let pos = host.pos;
        let title = CString::new("糯米 · 桌面宠物").unwrap();
        gtk_window_set_title(win, title.as_ptr());
        gtk_window_set_decorated(win, 0);
        gtk_window_set_skip_taskbar_hint(win, 0);
        gtk_window_set_skip_pager_hint(win, 1);
        gtk_window_set_focus_on_map(win, 0);
        gtk_window_set_resizable(win, 0);
        gtk_window_set_keep_above(win, host.app.pet.top as i32);
        let visual = gdk_screen_get_rgba_visual(gtk_widget_get_screen(win));
        if !visual.is_null() && gdk_screen_is_composited(gtk_widget_get_screen(win)) != 0 {
            gtk_widget_set_visual(win, visual)
        }
        gtk_widget_set_app_paintable(win, 1);
        gtk_widget_set_size_request(win, w, h);
        gtk_window_move(win, pos.0, pos.1);
        let ic = kitten::avatar(64);
        let pix = gdk_pixbuf_get_from_surface(ic.surface(), 0, 0, 64, 64);
        gtk_window_set_icon(win, pix);
        let _tray = indicator::Tray::new(win, pix, &ic);
        g_object_unref(pix);
        gtk_widget_add_events(
            win,
            (1 << 2)
                | (1 << 8)
                | (1 << 9)
                | (1 << 10)
                | (1 << 11)
                | (1 << 12)
                | (1 << 13)
                | (1 << 14),
        );
        for (name, cb) in [
            ("draw", paint as *const ()),
            ("button-press-event", press as *const ()),
            ("button-release-event", release as *const ()),
            ("motion-notify-event", motion as *const ()),
            ("enter-notify-event", motion as *const ()),
            ("leave-notify-event", leave as *const ()),
            ("focus-out-event", blur as *const ()),
            ("delete-event", close as *const ()),
            ("key-press-event", down as *const ()),
            ("key-release-event", up as *const ()),
        ] {
            let name = CString::new(name).unwrap();
            g_signal_connect_data(win, name.as_ptr(), cb, null_mut(), null(), 0);
        }
        gtk_widget_show_all(win);
        host.redraw();
        host.keep_above(true);
        host.remember();
        host.save();
        HOST.with(|cell| *cell.borrow_mut() = Some(host));
        let callback = gtk_widget_add_tick_callback(win, tick, null_mut(), null_mut());
        gtk_main();
        gtk_widget_remove_tick_callback(win, callback);
        if let Some(mut host) = HOST.with(|cell| cell.borrow_mut().take()) {
            host.shutdown();
        }
    }
    Ok(())
}

pub(super) fn live_activity() -> Option<String> {
    let file = File::open(pet::save_path().with_extension("lock")).ok()?;
    if unsafe { flock(file.as_raw_fd(), 1 | 4) } == 0
        || io::Error::last_os_error().kind() != io::ErrorKind::WouldBlock
    {
        return None;
    }
    let mut data = [0; 96];
    let n = file.read_at(&mut data, 0).ok()?;
    let label = std::str::from_utf8(&data[..n]).ok()?;
    (!label.is_empty() && !label.chars().any(char::is_control)).then(|| label.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn spans_match_gdk_transparency() {
        extern "C" {
            fn gdk_cairo_region_create_from_surface(s: Ptr) -> Ptr;
            fn cairo_region_equal(a: Ptr, b: Ptr) -> i32;
        }
        let mut spans = Vec::new();
        for size in [198, 248, 310, 404] {
            let mut c = Canvas::desktop(size, size);
            for pass in 0..4 {
                match pass {
                    0 => c.clear(),
                    1 => {
                        c.rect(0., 0., size as f64, size as f64, 0., 0x123456);
                    }
                    2..=3 => {
                        c.clear();
                        let z = size as f64 / 248.;
                        kitten::cat(
                            &c,
                            124. * z,
                            230. * z,
                            z,
                            &crate::motion::Motion::default(),
                            1,
                        );
                    }
                    _ => unreachable!(),
                }
                unsafe {
                    let expected = gdk_cairo_region_create_from_surface(c.surface());
                    let actual = silhouette(&mut c, &mut spans);
                    let same = cairo_region_equal(expected, actual);
                    cairo_region_destroy(expected);
                    cairo_region_destroy(actual);
                    assert_ne!(same, 0, "size {size} pass {pass}");
                }
            }
        }
    }
}
