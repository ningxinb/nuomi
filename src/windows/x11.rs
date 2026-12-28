//! X11 window geometry only. No titles, contents or input events are read.
use super::{platforms, Frame};
use crate::{
    behavior::{Field, Ledge},
    draw::Ptr,
};
use std::{
    ffi::{c_long, c_ulong as Xid},
    mem::MaybeUninit,
    ptr::null_mut,
};
#[repr(C)]
struct Attributes {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    border: i32,
    depth: i32,
    visual: Ptr,
    root: Xid,
    class: i32,
    gravity: i32,
    win_gravity: i32,
    backing_store: i32,
    planes: Xid,
    pixel: Xid,
    save_under: i32,
    colormap: Xid,
    installed: i32,
    map_state: i32,
    all: c_long,
    client: c_long,
    propagate: c_long,
    override_redirect: i32,
    screen: Ptr,
}
extern "C" {
    fn gdk_display_get_default() -> Ptr;
    fn gdk_x11_display_get_xdisplay(display: Ptr) -> Ptr;
    fn gdk_x11_window_get_xid(window: Ptr) -> Xid;
    fn gdk_window_get_scale_factor(window: Ptr) -> i32;
    fn gdk_x11_display_error_trap_push(display: Ptr);
    fn gdk_x11_display_error_trap_pop_ignored(display: Ptr);
    fn XDefaultRootWindow(d: Ptr) -> Xid;
    fn XInternAtom(d: Ptr, name: *const i8, only_if_exists: i32) -> Xid;
    fn XGetWindowAttributes(d: Ptr, w: Xid, attrib: *mut Attributes) -> i32;
    fn XTranslateCoordinates(
        d: Ptr,
        w: Xid,
        root: Xid,
        x: i32,
        y: i32,
        dx: *mut i32,
        dy: *mut i32,
        child: *mut Xid,
    ) -> i32;
    fn XQueryTree(
        d: Ptr,
        w: Xid,
        root: *mut Xid,
        parent: *mut Xid,
        children: *mut *mut Xid,
        count: *mut u32,
    ) -> i32;
    fn XGetWindowProperty(
        d: Ptr,
        w: Xid,
        prop: Xid,
        offset: c_long,
        len: c_long,
        delete: i32,
        req: Xid,
        actual: *mut Xid,
        bits: *mut i32,
        n: *mut Xid,
        after: *mut Xid,
        data: *mut *mut u8,
    ) -> i32;
    fn XFree(p: Ptr) -> i32;
}

unsafe fn property(d: Ptr, w: Xid, atom: Xid, limit: c_long) -> Vec<Xid> {
    let (mut kind, mut bits, mut count, mut after) = (0, 0, 0, 0);
    let mut buf = null_mut();
    let result = XGetWindowProperty(
        d, w, atom, 0, limit, 0, 0, &mut kind, &mut bits, &mut count, &mut after, &mut buf,
    );
    // Xlib returns format-32 entries as native long even on LP64.
    let out = if result == 0 && !buf.is_null() && bits == 32 && count <= limit as Xid {
        std::slice::from_raw_parts(buf.cast::<Xid>(), count as usize).to_vec()
    } else {
        vec![]
    };
    if !buf.is_null() {
        XFree(buf.cast());
    }
    out
}
pub struct Scanner {
    d: Ptr,
    root: Xid,
    stack: Xid,
    kind: Xid,
    normal: Xid,
    ext: Xid,
    csd: Xid,
    desktop: Xid,
    current: Xid,
}
impl Scanner {
    pub fn new() -> Self {
        unsafe {
            let d = gdk_x11_display_get_xdisplay(gdk_display_get_default());
            let atom = |s: &[u8]| XInternAtom(d, s.as_ptr().cast(), 0);
            Self {
                d,
                root: XDefaultRootWindow(d),
                stack: atom(b"_NET_CLIENT_LIST_STACKING\0"),
                kind: atom(b"_NET_WM_WINDOW_TYPE\0"),
                normal: atom(b"_NET_WM_WINDOW_TYPE_NORMAL\0"),
                ext: atom(b"_NET_FRAME_EXTENTS\0"),
                csd: atom(b"_GTK_FRAME_EXTENTS\0"),
                desktop: atom(b"_NET_WM_DESKTOP\0"),
                current: atom(b"_NET_CURRENT_DESKTOP\0"),
            }
        }
    }
    unsafe fn stack(&self) -> Vec<Xid> {
        let mut ids = property(self.d, self.root, self.stack, 2048);
        if ids.is_empty() {
            // Unmanaged X displays (including Xvfb) have no EWMH stack.
            let (mut root, mut parent, mut n, mut buf) = (0, 0, 0, null_mut());
            if XQueryTree(self.d, self.root, &mut root, &mut parent, &mut buf, &mut n) != 0
                && !buf.is_null()
            {
                ids = std::slice::from_raw_parts(buf, n as usize).to_vec();
                XFree(buf.cast());
            }
        }
        ids
    }
    unsafe fn frame(&self, w: Xid, scale: f64, desktop: Option<Xid>) -> Option<Frame> {
        let mut a = MaybeUninit::<Attributes>::uninit();
        if XGetWindowAttributes(self.d, w, a.as_mut_ptr()) == 0 {
            return None;
        }
        let a = a.assume_init();
        if a.map_state != 2 || a.class != 1 || a.override_redirect != 0 || a.w < 40 || a.h < 24 {
            return None;
        }
        if let Some(now) = desktop {
            if property(self.d, w, self.desktop, 1)
                .first()
                .is_some_and(|&v| v != now && v as u32 != u32::MAX)
            {
                return None;
            }
        }
        let (mut x, mut y, mut child) = (0, 0, 0);
        if XTranslateCoordinates(self.d, w, self.root, 0, 0, &mut x, &mut y, &mut child) == 0 {
            return None;
        }
        let normal = property(self.d, w, self.kind, 1)
            .first()
            .map_or(true, |v| *v == self.normal);
        // CSD margins are transparent shadows inside the X window. Server
        // decorations, conversely, extend outside the client rectangle.
        let mut pad = [0.; 4];
        for (attr, sign) in [(self.ext, 1.), (self.csd, -1.)] {
            let vals = property(self.d, w, attr, 4);
            if vals.len() == 4 {
                for i in 0..4 {
                    pad[i] += sign * (vals[i].min(160) as f64)
                }
            }
        }
        Some(Frame {
            id: w,
            x: (x as f64 - pad[0]) / scale,
            y: (y as f64 - pad[2]) / scale,
            w: (a.w as f64 + pad[0] + pad[1]) / scale,
            h: (a.h as f64 + pad[2] + pad[3]) / scale,
            normal,
        })
    }
    pub fn scan(&self, own: Ptr, field: Field) -> Vec<Ledge> {
        unsafe {
            if own.is_null() {
                return vec![];
            }
            let display = gdk_display_get_default();
            let ignore = gdk_x11_window_get_xid(own);
            let scale = gdk_window_get_scale_factor(own).max(1) as f64;
            // A client can close between the stack snapshot and its geometry query.
            gdk_x11_display_error_trap_push(display);
            let current = property(self.d, self.root, self.current, 1)
                .first()
                .copied();
            let frames: Vec<_> = self
                .stack()
                .into_iter()
                .rev()
                .filter(|&id| id != ignore)
                .filter_map(|id| self.frame(id, scale, current))
                .collect();
            gdk_x11_display_error_trap_pop_ignored(display);
            platforms(&frames, field)
        }
    }
}
