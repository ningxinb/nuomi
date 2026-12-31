//! Lazy, undecorated GTK editor. All signal handlers enqueue actions only.
//! The entry is native for IME composition, selection and clipboard support.
use crate::{
    appearance::Appearance,
    draw::{Canvas, Ptr},
    kitten,
    motion::Motion,
    settings::Sheet,
    tasks::{Change, List},
};
use std::{
    cell::{Cell, RefCell},
    ffi::{CStr, CString},
    path::PathBuf,
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
extern "C" {
    fn gtk_widget_set_focus_on_click(w: Ptr, enabled: i32);
    fn gtk_window_set_focus(w: Ptr, focus: Ptr);
    fn gtk_fixed_new() -> Ptr;
    fn gtk_fixed_put(fixed: Ptr, w: Ptr, x: i32, y: i32);
    fn gtk_image_set_from_pixbuf(w: Ptr, pix: Ptr);
    fn gtk_window_new(t: i32) -> Ptr;
    fn gtk_window_set_title(w: Ptr, s: *const i8);
    fn gtk_window_set_transient_for(w: Ptr, parent: Ptr);
    fn gtk_window_set_decorated(w: Ptr, b: i32);
    fn gtk_window_set_resizable(w: Ptr, b: i32);
    fn gtk_window_set_keep_above(w: Ptr, b: i32);
    fn gtk_window_set_skip_taskbar_hint(w: Ptr, b: i32);
    fn gtk_window_set_skip_pager_hint(w: Ptr, b: i32);
    fn gtk_window_move(w: Ptr, x: i32, y: i32);
    fn gtk_window_present(w: Ptr);
    fn gtk_window_is_active(w: Ptr) -> i32;
    fn gtk_grab_get_current() -> Ptr;
    fn gtk_widget_get_window(w: Ptr) -> Ptr;
    fn gtk_widget_get_allocated_width(w: Ptr) -> i32;
    fn gtk_widget_get_allocated_height(w: Ptr) -> i32;
    fn gdk_display_get_default() -> Ptr;
    fn gdk_display_get_default_seat(display: Ptr) -> Ptr;
    fn gdk_seat_get_pointer(seat: Ptr) -> Ptr;
    fn gdk_window_get_device_position(
        w: Ptr,
        p: Ptr,
        x: *mut i32,
        y: *mut i32,
        mask: *mut u32,
    ) -> Ptr;
    fn gdk_event_get_state(e: Ptr, state: *mut u32) -> i32;
    fn gtk_editable_get_position(e: Ptr) -> i32;
    fn gtk_editable_get_selection_bounds(e: Ptr, start: *mut i32, end: *mut i32) -> i32;
    fn gtk_entry_set_icon_from_icon_name(e: Ptr, position: i32, icon: *const i8);
    fn gtk_css_provider_new() -> Ptr;
    fn gtk_css_provider_load_from_data(
        provider: Ptr,
        css: *const i8,
        length: isize,
        error: *mut Ptr,
    ) -> i32;
    fn gtk_style_context_add_provider_for_screen(screen: Ptr, provider: Ptr, priority: u32);
    fn gtk_widget_get_screen(w: Ptr) -> Ptr;
    fn gtk_widget_set_size_request(w: Ptr, x: i32, y: i32);
    fn gtk_widget_set_name(w: Ptr, name: *const i8);
    fn gtk_widget_set_tooltip_text(w: Ptr, s: *const i8);
    fn gtk_widget_set_valign(w: Ptr, align: i32);
    fn gtk_widget_has_focus(w: Ptr) -> i32;
    fn gtk_widget_grab_focus(w: Ptr);
    fn gtk_widget_show_all(w: Ptr);
    fn gtk_widget_hide(w: Ptr);
    fn gtk_widget_destroy(w: Ptr);
    fn gtk_widget_shape_combine_region(w: Ptr, region: Ptr);
    fn gdk_cairo_region_create_from_surface(s: Ptr) -> Ptr;
    fn cairo_region_destroy(r: Ptr);
    fn gtk_box_new(direction: i32, gap: i32) -> Ptr;
    fn gtk_box_pack_start(parent: Ptr, child: Ptr, expand: i32, fill: i32, pad: u32);
    fn gtk_container_add(parent: Ptr, child: Ptr);
    fn gtk_label_new(s: *const i8) -> Ptr;
    fn gtk_label_set_text(w: Ptr, s: *const i8);
    fn gtk_label_set_markup(w: Ptr, s: *const i8);
    fn gtk_label_set_xalign(w: Ptr, x: f32);
    fn gtk_label_set_max_width_chars(w: Ptr, n: i32);
    fn gtk_label_set_line_wrap(w: Ptr, b: i32);
    fn gtk_label_set_line_wrap_mode(w: Ptr, mode: i32);
    fn gtk_button_new() -> Ptr;
    fn gtk_button_new_with_label(s: *const i8) -> Ptr;
    fn gtk_button_set_label(w: Ptr, s: *const i8);
    fn gtk_button_new_from_icon_name(s: *const i8, size: i32) -> Ptr;
    fn gtk_entry_new() -> Ptr;
    fn gtk_entry_set_placeholder_text(e: Ptr, text: *const i8);
    fn gtk_entry_set_max_length(e: Ptr, n: i32);
    fn gtk_entry_set_text(e: Ptr, text: *const i8);
    fn gtk_entry_get_text(e: Ptr) -> *const i8;
    fn gtk_editable_select_region(w: Ptr, start: i32, end: i32);
    fn gtk_scrolled_window_new(x: Ptr, y: Ptr) -> Ptr;
    fn gtk_scrolled_window_set_policy(w: Ptr, x: i32, y: i32);
    fn gtk_scrolled_window_get_vadjustment(w: Ptr) -> Ptr;
    fn gtk_adjustment_set_value(w: Ptr, v: f64);
    fn gtk_progress_bar_new() -> Ptr;
    fn gtk_progress_bar_set_fraction(w: Ptr, f: f64);
    fn gtk_image_new_from_pixbuf(pix: Ptr) -> Ptr;
    fn gdk_pixbuf_get_from_surface(s: Ptr, x: i32, y: i32, w: i32, h: i32) -> Ptr;
    fn g_object_unref(obj: Ptr);
    fn gdk_event_get_keyval(e: Ptr, b: *mut u32) -> i32;
    fn g_signal_connect_data(
        w: Ptr,
        name: *const i8,
        cb: *const (),
        data: Ptr,
        destroy: *const (),
        flags: u32,
    ) -> usize;
}

fn cs(s: &str) -> CString {
    CString::new(s).expect("GTK string")
}
const CLOSE: usize = 1;
const COMMIT: usize = 2;
const CANCEL: usize = 3;

const UNDO: usize = 4;
const EXIT: usize = 5;
const ROW: usize = 6;
thread_local! {
    static QUEUE:RefCell<Vec<usize>>=const{RefCell::new(Vec::new())};
    static COMPOSING:Cell<bool>=const{Cell::new(false)};
}
fn enqueue(id: usize) {
    QUEUE.with(|q| q.borrow_mut().push(id));
}
extern "C" fn activate(_: Ptr, code: Ptr) {
    if code as usize == EXIT {
        crate::desktop::platform::quit();
    } else {
        enqueue(code as usize)
    }
}
extern "C" fn delete(_: Ptr, _: Ptr, _: Ptr) -> i32 {
    enqueue(CLOSE);
    1
}
extern "C" fn preedit(_: Ptr, value: *const i8, _: Ptr) {
    COMPOSING.with(|c| c.set(!value.is_null() && unsafe { *value != 0 }));
}
extern "C" fn key(_: Ptr, event: Ptr, _: Ptr) -> i32 {
    let mut k = 0;
    let mut state = 0;
    unsafe {
        gdk_event_get_keyval(event, &mut k);
        gdk_event_get_state(event, &mut state);
    }
    if state & 4 != 0 && matches!(k, 81 | 113) {
        crate::desktop::platform::quit();
        return 1;
    }
    // Leave the first Escape to an active input method.
    if k == 0xff1b && !COMPOSING.with(Cell::get) || state & 4 != 0 && matches!(k, 87 | 119) {
        enqueue(CLOSE);
        1
    } else {
        0
    }
}
unsafe fn connect(w: Ptr, name: &str, cb: *const (), code: usize) {
    g_signal_connect_data(w, cs(name).as_ptr(), cb, code as Ptr, null(), 0);
}
unsafe fn named(w: Ptr, s: &str) -> Ptr {
    gtk_widget_set_name(w, cs(s).as_ptr());
    w
}
unsafe fn add(parent: Ptr, w: Ptr, grow: bool) -> Ptr {
    gtk_box_pack_start(parent, w, grow as i32, 1, 0);
    w
}
unsafe fn text(s: &str, name: &str) -> Ptr {
    named(gtk_label_new(cs(s).as_ptr()), name)
}
unsafe fn action(button: Ptr, name: &str, tip: &str, id: usize) -> Ptr {
    named(button, name);
    gtk_widget_set_valign(button, 3);
    gtk_widget_set_tooltip_text(button, cs(tip).as_ptr());
    connect(button, "clicked", activate as *const (), id);
    button
}
unsafe fn icon(name: &str, style: &str, tip: &str, id: usize) -> Ptr {
    action(
        gtk_button_new_from_icon_name(cs(name).as_ptr(), 1),
        style,
        tip,
        id,
    )
}
unsafe fn image(c: &Canvas) -> Ptr {
    let (width, height) = c.size();
    let px = gdk_pixbuf_get_from_surface(c.surface(), 0, 0, width, height);
    let w = gtk_image_new_from_pixbuf(px);
    g_object_unref(px);
    w
}
#[repr(C)]
struct Allocation {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}
extern "C" fn shape(w: Ptr, a: *const Allocation, _: Ptr) {
    unsafe {
        let (width, height) = ((*a).width, (*a).height);
        if width <= 1 || height <= 1 {
            return;
        }
        let c = Canvas::new(width, height);
        c.rect(0., 0., width as f64, height as f64, 18., 0xffffff);
        let r = gdk_cairo_region_create_from_surface(c.surface());
        gtk_widget_shape_combine_region(w, r);
        cairo_region_destroy(r);
    }
}
pub const WIDTH: i32 = 378;
pub const HEIGHT: i32 = 384;
unsafe fn window(parent: Ptr, title: &str, height: i32) -> Ptr {
    let win = named(gtk_window_new(0), "notebook");
    gtk_window_set_title(win, cs(title).as_ptr());
    gtk_window_set_decorated(win, 0);
    gtk_window_set_resizable(win, 0);
    gtk_window_set_transient_for(win, parent);
    gtk_window_set_keep_above(win, 1);
    gtk_window_set_skip_taskbar_hint(win, 1);
    gtk_window_set_skip_pager_hint(win, 1);
    gtk_widget_set_size_request(win, WIDTH, height);
    static CSS: std::sync::Once = std::sync::Once::new();
    CSS.call_once(|| {
        let provider = gtk_css_provider_new();
        let css = include_str!("notebook.css");
        gtk_css_provider_load_from_data(
            provider,
            css.as_ptr().cast(),
            css.len() as isize,
            null_mut(),
        );
        gtk_style_context_add_provider_for_screen(gtk_widget_get_screen(win), provider, 800);
        g_object_unref(provider);
    });
    connect(win, "delete-event", delete as *const (), 0);
    connect(win, "key-press-event", key as *const (), 0);
    connect(win, "size-allocate", shape as *const (), 0);
    win
}
unsafe fn set_image(widget: Ptr, canvas: &Canvas) {
    let (w, h) = canvas.size();
    let pixels = gdk_pixbuf_get_from_surface(canvas.surface(), 0, 0, w, h);
    gtk_image_set_from_pixbuf(widget, pixels);
    g_object_unref(pixels);
}

pub struct Preferences {
    win: Ptr,
    picture: Ptr,
    fixed: Ptr,
    widgets: Vec<Ptr>,
    buttons: Vec<(usize, Ptr)>,
}
impl Preferences {
    pub unsafe fn new(parent: Ptr, x: i32, y: i32, s: &Sheet) -> Option<Self> {
        QUEUE.with(|q| q.borrow_mut().clear());
        COMPOSING.with(|c| c.set(false));
        let win = window(parent, "糯米 · 外观设置", crate::settings::HEIGHT);
        let fixed = gtk_fixed_new();
        gtk_container_add(win, fixed);
        let picture = image(&s.art);
        gtk_fixed_put(fixed, picture, 0, 0);
        let mut panel = Self {
            win,
            picture,
            fixed,
            widgets: vec![],
            buttons: vec![],
        };
        panel.refresh(s);
        gtk_window_move(win, x, y);
        gtk_widget_show_all(win);
        gtk_window_present(win);
        gtk_window_set_focus(win, null_mut());
        Some(panel)
    }
    pub fn events(&self) -> Vec<usize> {
        QUEUE.with(|q| std::mem::take(&mut *q.borrow_mut()))
    }
    pub fn refresh(&mut self, s: &Sheet) {
        unsafe {
            set_image(self.picture, &s.art);
            let focused = self
                .buttons
                .iter()
                .find(|(_, b)| gtk_widget_has_focus(*b) != 0)
                .map(|b| b.0);
            for widget in self.widgets.drain(..) {
                gtk_widget_destroy(widget);
            }
            let changed = self.buttons.len() != s.buttons.len()
                || self
                    .buttons
                    .iter()
                    .zip(&s.buttons)
                    .any(|((id, _), b)| *id != b.id);
            if changed {
                for (_, widget) in self.buttons.drain(..) {
                    gtk_widget_destroy(widget);
                }
            }
            for label in &s.labels {
                let [x, y, w, h] = label.area;
                let widget = text("", "caption");
                gtk_label_set_xalign(widget, if label.center { 0.5 } else { 0. });
                gtk_widget_set_size_request(widget, w, h);
                gtk_fixed_put(self.fixed, widget, x, y);
                self.widgets.push(widget);
                let markup = format!(
                    r##"<span foreground="#{:06x}" size="{}" weight="{}">{}</span>"##,
                    label.color,
                    label.px * 768,
                    if label.bold { "bold" } else { "normal" },
                    label.text
                );
                gtk_label_set_markup(widget, cs(&markup).as_ptr());
            }
            for (i, b) in s.buttons.iter().enumerate() {
                if changed {
                    let [x, y, w, h] = b.area;
                    let widget = action(gtk_button_new(), "choice", &b.title, b.id);
                    gtk_widget_set_size_request(widget, w, h);
                    gtk_widget_set_focus_on_click(widget, 0);
                    gtk_fixed_put(self.fixed, widget, x, y);
                    self.buttons.push((b.id, widget));
                } else {
                    gtk_widget_set_tooltip_text(self.buttons[i].1, cs(&b.title).as_ptr());
                }
            }
            gtk_widget_show_all(self.fixed);
            if let Some((_, b)) = self.buttons.iter().find(|(id, _)| Some(*id) == focused) {
                gtk_widget_grab_focus(*b);
            }
        }
    }
}
impl Drop for Preferences {
    fn drop(&mut self) {
        unsafe { gtk_widget_destroy(self.win) }
    }
}
pub struct Notebook {
    face: Ptr,
    look: Appearance,
    win: Ptr,
    entry: Ptr,
    commit: Ptr,
    cancel: Ptr,
    counter: Ptr,
    bar: Ptr,
    viewport: Ptr,
    rows: Vec<Ptr>,
    listbox: Ptr,
    note: Ptr,
    undo: Ptr,
    path: PathBuf,
    list: List,
    editing: Option<usize>,
    draft: String,
    readable: bool,
    had_focus: bool,
    lost_focus: Option<Instant>,
    button_down: bool,
    selection: (i32, i32),
}
impl Notebook {
    // A single top-level and its children live for the GTK main-loop lifetime.
    // Rebuilding rows destroys only widgets whose callbacks carry integer IDs.
    pub unsafe fn new(parent: Ptr, path: PathBuf) -> Option<Self> {
        let win = window(parent, "糯米 · 待办清单", HEIGHT);
        let paper = named(gtk_box_new(1, 11), "paper");
        gtk_container_add(win, paper);
        let header = add(paper, gtk_box_new(0, 9), false);
        let face = add(header, image(&Canvas::new(40, 40)), false);
        let heading = add(header, text("待办清单", "heading"), true);
        gtk_label_set_xalign(heading, 0.);
        let counter = add(header, text("", "counter"), false);
        gtk_widget_set_valign(counter, 3);
        add(
            header,
            action(
                gtk_button_new_with_label(cs("收起  ×").as_ptr()),
                "close",
                "收起清单  Esc",
                CLOSE,
            ),
            false,
        );
        let bar = add(paper, gtk_progress_bar_new(), false);
        let input = add(paper, gtk_box_new(0, 7), false);
        let entry = add(input, gtk_entry_new(), true);
        gtk_entry_set_max_length(entry, 300);
        gtk_entry_set_icon_from_icon_name(entry, 0, cs("list-add-symbolic").as_ptr());
        connect(entry, "preedit-changed", preedit as *const (), 0);
        gtk_entry_set_placeholder_text(entry, cs("记下一件事…").as_ptr());
        connect(entry, "activate", activate as *const (), COMMIT);
        let cancel = add(
            input,
            action(
                gtk_button_new_with_label(cs("取消").as_ptr()),
                "cancel",
                "取消本次修改",
                CANCEL,
            ),
            false,
        );
        let commit = add(
            input,
            action(
                gtk_button_new_with_label(cs("添加").as_ptr()),
                "commit",
                "回车确认",
                COMMIT,
            ),
            false,
        );
        let viewport = add(paper, gtk_scrolled_window_new(null_mut(), null_mut()), true);
        gtk_scrolled_window_set_policy(viewport, 2, 1);
        let listbox = gtk_box_new(1, 0);
        gtk_container_add(viewport, listbox);
        let foot = add(paper, named(gtk_box_new(0, 6), "foot"), false);
        add(
            foot,
            action(
                gtk_button_new_with_label(cs("退出糯米").as_ptr()),
                "exit",
                "保存并退出糯米  Ctrl+Q",
                EXIT,
            ),
            false,
        );
        let note = add(foot, text("", "note"), true);
        gtk_label_set_xalign(note, 1.);
        gtk_widget_set_size_request(note, -1, 28);
        let undo = add(
            foot,
            action(
                gtk_button_new_with_label(cs("撤销删除").as_ptr()),
                "undo",
                "还原上次删除的事项",
                UNDO,
            ),
            false,
        );
        let data = List::load(&path);
        let readable = data.is_ok();
        Some(Self {
            face,
            look: Appearance::default(),
            win,
            entry,
            commit,
            cancel,
            counter,
            bar,
            viewport,
            listbox,
            rows: vec![],
            note,
            undo,
            list: data.unwrap_or_default(),
            path,
            editing: None,
            draft: String::new(),
            readable,
            had_focus: false,
            lost_focus: None,
            button_down: true,
            selection: (0, 0),
        })
    }
    unsafe fn row(&self, i: usize) -> Ptr {
        let task = &self.list.items[i];
        let buttons = ROW + i * 3;
        let row = named(
            gtk_box_new(0, 3),
            if self.editing == Some(i) {
                "editing"
            } else {
                "task"
            },
        );
        let mark = if task.done {
            icon("object-select-symbolic", "checked", "标记为未完成", buttons)
        } else {
            action(gtk_button_new(), "mark", "标记完成", buttons)
        };
        add(row, mark, false);
        let label = text(&task.text, "item");
        if task.done {
            let escaped = task
                .text
                .replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;");
            gtk_label_set_markup(label, cs(&format!("<s>{escaped}</s>")).as_ptr());
        }
        gtk_label_set_xalign(label, 0.);
        gtk_label_set_line_wrap(label, 1);
        gtk_label_set_line_wrap_mode(label, 2);
        gtk_label_set_max_width_chars(label, 20);
        let title = action(
            gtk_button_new(),
            if task.done { "finished" } else { "title" },
            "编辑事项",
            buttons + 1,
        );
        gtk_container_add(title, label);
        add(row, title, true);
        add(
            row,
            icon("document-edit-symbolic", "edit", "编辑", buttons + 1),
            false,
        );
        add(
            row,
            icon("edit-delete-symbolic", "delete", "删除", buttons + 2),
            false,
        );
        row
    }
    unsafe fn hint(&self, msg: &str, error: bool) {
        named(self.note, if error { "error" } else { "note" });
        gtk_label_set_text(self.note, cs(msg).as_ptr());
    }
    unsafe fn clear_rows(&mut self) {
        for row in self.rows.drain(..) {
            gtk_widget_destroy(row)
        }
    }
    unsafe fn refresh(&mut self) {
        self.clear_rows();
        let n = self.list.items.len();
        let done = self.list.items.iter().filter(|t| t.done).count();
        gtk_label_set_text(self.counter, cs(&format!("已完成  {done} / {n}")).as_ptr());
        gtk_progress_bar_set_fraction(self.bar, done as f64 / n.max(1) as f64);
        if n == 0 && self.readable {
            let empty = add(self.listbox, gtk_box_new(1, 8), true);
            gtk_widget_set_valign(empty, 3);
            let c = Canvas::new(124, 86);
            let mut m = Motion::default();
            m.rest = 1.;
            m.look = self.look;
            kitten::cat(&c, 62., 78., 0.56, &m, 0);
            add(empty, image(&c), false);
            add(empty, text("清单空空，先伸个懒腰吧", "empty"), false);
            self.rows.push(empty);
        }
        for done in [false, true] {
            for (i, _) in self
                .list
                .items
                .iter()
                .enumerate()
                .filter(|(_, t)| t.done == done)
            {
                self.rows.push(add(self.listbox, self.row(i), false));
            }
        }
        gtk_entry_set_icon_from_icon_name(
            self.entry,
            0,
            cs(if self.editing.is_some() {
                "document-edit-symbolic"
            } else {
                "list-add-symbolic"
            })
            .as_ptr(),
        );
        gtk_button_set_label(
            self.commit,
            cs(if self.editing.is_some() {
                "保存"
            } else {
                "添加"
            })
            .as_ptr(),
        );
        if !self.readable {
            self.hint("读取失败，已保护原文件", true);
        } else if self.editing.is_some() {
            self.hint("回车保存  ·  收起留草稿", false);
        } else if done == n && n > 0 {
            self.hint("今天的待办都完成啦", false);
        } else {
            self.hint("回车添加  ·  Esc 收起", false);
        }
        gtk_widget_show_all(self.win);
        if self.editing.is_none() {
            gtk_widget_hide(self.cancel)
        }
        if self.list.removed.is_none() {
            gtk_widget_hide(self.undo)
        }
    }
    pub fn open(&mut self, x: i32, y: i32, look: Appearance) {
        self.look = look;
        unsafe {
            let badge = Canvas::new(40, 40);
            crate::settings::badge(&badge, look);
            set_image(self.face, &badge);
        }
        QUEUE.with(|q| q.borrow_mut().clear());
        COMPOSING.with(|c| c.set(false));
        self.had_focus = false;
        self.lost_focus = None;
        self.button_down = true;
        unsafe {
            gtk_window_move(self.win, x, y);
            self.refresh();
            gtk_window_present(self.win);
            gtk_widget_grab_focus(self.entry);
            gtk_editable_select_region(self.entry, self.selection.0, self.selection.1);
        }
    }
    pub fn hide(&mut self) {
        unsafe {
            let (mut a, mut b) = (0, 0);
            let caret = gtk_editable_get_position(self.entry);
            self.selection = if gtk_editable_get_selection_bounds(self.entry, &mut a, &mut b) != 0 {
                if caret == a {
                    (b, a)
                } else {
                    (a, b)
                }
            } else {
                (caret, caret)
            };
            gtk_widget_hide(self.win);
            // open() rebuilds every row anyway. Keep the entry and list
            // model alive for unfinished edits, selection and undo.
            self.clear_rows();
        }
    }
    // Focus changes handle application switching. A desktop background
    // sometimes takes no focus at all. While open, sample only the button
    // mask and whether the pointer is inside. No input grab or click replay.
    unsafe fn dismissed(&mut self) -> bool {
        if !gtk_grab_get_current().is_null() {
            self.lost_focus = None;
            self.button_down = true;
            return false;
        }
        if gtk_window_is_active(self.win) != 0 {
            self.had_focus = true;
            self.lost_focus = None;
        } else if self.had_focus {
            let since = self.lost_focus.get_or_insert_with(Instant::now);
            if since.elapsed() >= Duration::from_millis(145) {
                return true;
            }
        }
        let seat = gdk_display_get_default_seat(gdk_display_get_default());
        if seat.is_null() {
            return false;
        }
        let device = gdk_seat_get_pointer(seat);
        let win = gtk_widget_get_window(self.win);
        if device.is_null() || win.is_null() {
            return false;
        }
        let (mut x, mut y, mut mask) = (0, 0, 0);
        gdk_window_get_device_position(win, device, &mut x, &mut y, &mut mask);
        let down = mask & (7 << 8) != 0;
        let pressed = down && !self.button_down;
        self.button_down = down;
        pressed
            && (x < 0
                || y < 0
                || x >= gtk_widget_get_allocated_width(self.win)
                || y >= gtk_widget_get_allocated_height(self.win))
    }
    unsafe fn value(&self) -> String {
        CStr::from_ptr(gtk_entry_get_text(self.entry))
            .to_string_lossy()
            .into_owned()
    }
    unsafe fn finish_edit(&mut self) {
        self.editing = None;
        gtk_entry_set_text(self.entry, cs(&self.draft).as_ptr());
        self.draft.clear();
    }
    // All queued row actions refer to the same snapshot. Stop after the
    // first mutation so a double click never deletes the next row too.
    pub fn update(&mut self) -> bool {
        let actions = QUEUE.with(|q| std::mem::take(&mut *q.borrow_mut()));
        for code in actions {
            unsafe {
                if code == CLOSE {
                    return false;
                }
                if !self.readable {
                    continue;
                }
                if code == CANCEL {
                    self.finish_edit();
                    self.refresh();
                    gtk_widget_grab_focus(self.entry);
                    continue;
                }
                let change = if code == COMMIT {
                    let text = self.value();
                    if text.trim().is_empty() {
                        self.hint("请先输入待办内容", true);
                        gtk_widget_grab_focus(self.entry);
                        continue;
                    }
                    Change::Put(self.editing, text)
                } else if code == UNDO {
                    Change::Undo
                } else if code >= ROW {
                    let i = (code - ROW) / 3;
                    let Some(task) = self.list.items.get(i) else {
                        continue;
                    };
                    match (code - ROW) % 3 {
                        0 => Change::Check(i),
                        1 => {
                            if self.editing.is_some() && self.editing != Some(i) {
                                self.hint("请先保存或取消当前编辑", true);
                                continue;
                            }
                            if self.editing.is_none() {
                                self.draft = self.value();
                                self.editing = Some(i);
                                gtk_entry_set_text(self.entry, cs(&task.text).as_ptr());
                                self.refresh();
                            }
                            gtk_widget_grab_focus(self.entry);
                            gtk_editable_select_region(self.entry, 0, -1);
                            continue;
                        }
                        _ => Change::Remove(i),
                    }
                } else {
                    continue;
                };
                if self.editing.is_some() && !matches!(change, Change::Put(..) | Change::Check(_)) {
                    self.hint("请先保存或取消当前编辑", true);
                    continue;
                }
                let new = matches!(change, Change::Put(None, _));
                if self.list.apply(change, &self.path).is_err() {
                    self.hint("保存失败，请检查本地存储", true);
                    continue;
                }
                if code == COMMIT {
                    self.finish_edit();
                }
                self.refresh();
                if new {
                    gtk_adjustment_set_value(gtk_scrolled_window_get_vadjustment(self.viewport), 0.)
                }
                gtk_widget_grab_focus(self.entry);
                break;
            }
        }
        unsafe { !self.dismissed() }
    }
}
