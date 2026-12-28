//! Walk top-level windows in Z-order. Only visible geometry is used.
use super::{platforms, Field, Frame, Ledge};
use crate::{
    desktop::platform::api::{DwmGetWindowAttribute, GetWindowLongW, GetWindowRect, Rect},
    draw::Ptr,
};
#[link(name = "user32")]
extern "system" {
    fn EnumWindows(callback: unsafe extern "system" fn(Ptr, isize) -> i32, data: isize) -> i32;
    fn IsWindowVisible(w: Ptr) -> i32;
    fn IsIconic(w: Ptr) -> i32;
}
struct Stack {
    own: Ptr,
    frames: Vec<Frame>,
}
unsafe extern "system" fn visit(w: Ptr, data: isize) -> i32 {
    let stack = &mut *(data as *mut Stack);
    if w == stack.own || IsWindowVisible(w) == 0 || IsIconic(w) != 0 {
        return 1;
    }
    let mut cloaked = 0u32;
    DwmGetWindowAttribute(w, 14, (&mut cloaked as *mut u32).cast(), 4);
    if cloaked != 0 {
        return 1;
    }
    let mut rect = Rect::default();
    // Prefer the visible frame over invisible resize margins.
    if DwmGetWindowAttribute(w, 9, (&mut rect as *mut Rect).cast(), 16) != 0
        && GetWindowRect(w, &mut rect) == 0
    {
        return 1;
    }
    let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
    if width >= 40 && height >= 24 {
        stack.frames.push(Frame {
            id: w as u64,
            x: rect.left as f64,
            y: rect.top as f64,
            w: width as f64,
            h: height as f64,
            normal: GetWindowLongW(w, -20) & 0x80 == 0,
        });
    }
    1
}
pub struct Scanner;
impl Scanner {
    pub fn new() -> Self {
        Self
    }
    pub fn scan(&self, own: Ptr, field: Field) -> Vec<Ledge> {
        let mut stack = Stack {
            own,
            frames: vec![],
        };
        unsafe {
            EnumWindows(visit, &mut stack as *mut Stack as isize);
        }
        platforms(&stack.frames, field)
    }
}
