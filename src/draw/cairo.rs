//! Owned transparent Cairo surface.
//! Opaque handles never leave this module except for synchronous display calls.
use super::{Color, Ptr};
use crate::raster::Raster;
use std::{cell::RefCell, ffi::CString};
extern "C" {
    fn cairo_surface_flush(s: Ptr);
    fn cairo_image_surface_get_data(s: Ptr) -> *mut u32;
    fn cairo_surface_mark_dirty(s: Ptr);
    fn cairo_image_surface_get_stride(s: Ptr) -> i32;
    fn cairo_image_surface_create(format: i32, w: i32, h: i32) -> Ptr;
    fn cairo_create(s: Ptr) -> Ptr;
    fn cairo_destroy(c: Ptr);
    fn cairo_surface_destroy(s: Ptr);
    fn cairo_surface_write_to_png(s: Ptr, name: *const i8) -> i32;
    fn cairo_set_source_surface(c: Ptr, s: Ptr, x: f64, y: f64);
    fn cairo_set_operator(c: Ptr, op: i32);
    fn cairo_paint(c: Ptr);
    fn cairo_push_group(c: Ptr);
    fn cairo_pop_group_to_source(c: Ptr);
    fn cairo_paint_with_alpha(c: Ptr, alpha: f64);
    fn cairo_save(c: Ptr);
    fn cairo_restore(c: Ptr);
    fn cairo_translate(c: Ptr, x: f64, y: f64);
    fn cairo_scale(c: Ptr, x: f64, y: f64);
    fn cairo_rotate(c: Ptr, r: f64);
    fn cairo_set_source_rgba(c: Ptr, r: f64, g: f64, b: f64, a: f64);
    fn cairo_set_source(c: Ptr, p: Ptr);
    fn cairo_pattern_create_linear(x: f64, y: f64, x2: f64, y2: f64) -> Ptr;
    fn cairo_pattern_add_color_stop_rgb(p: Ptr, n: f64, r: f64, g: f64, b: f64);
    fn cairo_pattern_destroy(p: Ptr);
    fn cairo_set_line_width(c: Ptr, w: f64);
    fn cairo_set_line_join(c: Ptr, j: i32);
    fn cairo_set_line_cap(c: Ptr, j: i32);
    fn cairo_arc(c: Ptr, x: f64, y: f64, r: f64, start: f64, end: f64);
    fn cairo_close_path(c: Ptr);
    fn cairo_new_path(c: Ptr);
    fn cairo_move_to(c: Ptr, x: f64, y: f64);
    fn cairo_line_to(c: Ptr, x: f64, y: f64);
    fn cairo_curve_to(c: Ptr, x1: f64, y1: f64, x2: f64, y2: f64, x: f64, y: f64);
    fn cairo_fill(c: Ptr);
    fn cairo_fill_preserve(c: Ptr);
    fn cairo_stroke(c: Ptr);
    fn cairo_clip(c: Ptr);
}
fn rgb(k: Color) -> (f64, f64, f64) {
    (
        (k >> 16 & 255) as f64 / 255.,
        (k >> 8 & 255) as f64 / 255.,
        (k & 255) as f64 / 255.,
    )
}

pub struct Canvas {
    s: Ptr,
    c: Ptr,
    raster: Option<RefCell<Raster>>,
    w: i32,
    h: i32,
}
impl Drop for Canvas {
    fn drop(&mut self) {
        unsafe {
            cairo_destroy(self.c);
            cairo_surface_destroy(self.s);
        }
    }
}
impl Canvas {
    pub fn new(w: i32, h: i32) -> Self {
        unsafe {
            let s = cairo_image_surface_create(0, w, h);
            let c = cairo_create(s);
            cairo_set_line_cap(c, 1);
            cairo_set_line_join(c, 1);
            Self {
                s,
                c,
                w,
                h,
                raster: None,
            }
        }
    }
    // Keep dimensions tied to the allocation used by opaque_spans.
    pub fn size(&self) -> (i32, i32) {
        (self.w, self.h)
    }
    pub fn bounds(&self) -> (i32, i32, i32, i32) {
        self.raster
            .as_ref()
            .and_then(|r| r.borrow().bounds())
            .unwrap_or((0, 0, self.w, self.h))
    }
    pub fn desktop(w: i32, h: i32) -> Self {
        let mut canvas = Self::new(w, h);
        canvas.raster = Some(RefCell::new(Raster::new(w as usize, h as usize)));
        canvas
    }
    // The desktop renderer owns its pixels. Copy once into the reusable
    // Cairo surface before either GTK or the input mask reads the frame.
    fn sync(&self) {
        if let Some(raster) = &self.raster {
            if let Some(pixels) = raster.borrow_mut().changed_pixels() {
                unsafe {
                    cairo_surface_flush(self.s);
                    let data = cairo_image_surface_get_data(self.s);
                    if data.is_null() {
                        return;
                    }
                    // cairo_image_surface_create uses tightly packed ARGB32.
                    assert_eq!(cairo_image_surface_get_stride(self.s), self.w * 4);
                    std::ptr::copy_nonoverlapping(pixels.as_ptr(), data, pixels.len());
                    cairo_surface_mark_dirty(self.s);
                }
            }
        }
    }
    // Our image surfaces are native-endian ARGB32. GDK uses the high
    // alpha bit for its one-bit mask. Emit whole horizontal spans instead
    // of allocating an intermediate bitmap and unioning rects one by one.
    pub fn opaque_spans(&mut self, mut span: impl FnMut(i32, i32, i32)) {
        self.sync();
        unsafe {
            cairo_surface_flush(self.s);
            let data = cairo_image_surface_get_data(self.s);
            if data.is_null() {
                return;
            }
            let stride = cairo_image_surface_get_stride(self.s) as usize / 4;
            for y in 0..self.h {
                let row =
                    std::slice::from_raw_parts(data.add(y as usize * stride), self.w as usize);
                let mut x = 0;
                while x < row.len() {
                    while x < row.len() && row[x] < 0x8000_0000 {
                        x += 1;
                    }
                    let start = x;
                    while x < row.len() && row[x] >= 0x8000_0000 {
                        x += 1;
                    }
                    if x > start {
                        span(start as i32, y, (x - start) as i32);
                    }
                }
            }
        }
    }
    pub fn png(&self, path: &str) {
        assert!(self.try_png(path), "无法写入预览图");
    }
    pub fn try_png(&self, path: &str) -> bool {
        self.sync();
        let Ok(name) = CString::new(path) else {
            return false;
        };
        unsafe { cairo_surface_write_to_png(self.s, name.as_ptr()) == 0 }
    }
    pub fn surface(&self) -> Ptr {
        self.sync();
        self.s
    }
    pub unsafe fn blit(&self, ctx: Ptr) {
        self.sync();
        cairo_set_operator(ctx, 1);
        cairo_set_source_surface(ctx, self.s, 0., 0.);
        cairo_paint(ctx)
    }
    pub fn clear(&self) {
        if let Some(cpu) = &self.raster {
            return cpu.borrow_mut().clear();
        }
        unsafe {
            cairo_set_operator(self.c, 0);
            cairo_paint(self.c);
            cairo_set_operator(self.c, 2);
        }
    }
    pub fn save(&self) {
        if let Some(cpu) = &self.raster {
            return cpu.borrow_mut().save();
        }
        unsafe { cairo_save(self.c) }
    }
    pub fn restore(&self) {
        if let Some(cpu) = &self.raster {
            return cpu.borrow_mut().restore();
        }
        unsafe { cairo_restore(self.c) }
    }
    // Fade the whole limb as a unit so overlapping strokes stay seamless.
    pub fn layer(&self, alpha: f64, draw: impl FnOnce()) {
        if alpha <= 0.001 {
            return;
        }
        self.save();
        if alpha >= 0.999 {
            draw();
        } else {
            if let Some(raster) = &self.raster {
                raster.borrow_mut().push_layer();
                draw();
                raster.borrow_mut().pop_layer(alpha);
            } else {
                unsafe { cairo_push_group(self.c) }
                draw();
                unsafe {
                    cairo_pop_group_to_source(self.c);
                    cairo_paint_with_alpha(self.c, alpha);
                }
            }
        }
        self.restore();
    }
    pub fn at(&self, x: f64, y: f64) {
        if let Some(cpu) = &self.raster {
            return cpu.borrow_mut().at(x, y);
        }
        unsafe { cairo_translate(self.c, x, y) }
    }
    pub fn scale(&self, x: f64, y: f64) {
        if let Some(cpu) = &self.raster {
            return cpu.borrow_mut().scale(x, y);
        }
        unsafe { cairo_scale(self.c, x, y) }
    }
    pub fn rotate(&self, r: f64) {
        if let Some(cpu) = &self.raster {
            return cpu.borrow_mut().rotate(r);
        }
        unsafe { cairo_rotate(self.c, r) }
    }
    pub fn rgba(&self, k: Color, a: f64) {
        if let Some(cpu) = &self.raster {
            return cpu.borrow_mut().rgba(k, a);
        }
        let (r, g, b) = rgb(k);
        unsafe { cairo_set_source_rgba(self.c, r, g, b, a) }
    }
    pub fn grad(&self, y: f64, h: f64, a: Color, b: Color) {
        if let Some(cpu) = &self.raster {
            return cpu.borrow_mut().grad(y, h, a, b);
        }
        unsafe {
            let p = cairo_pattern_create_linear(0., y, 0., y + h);
            for (n, k) in [(0., a), (1., b)] {
                let (r, g, b) = rgb(k);
                cairo_pattern_add_color_stop_rgb(p, n, r, g, b)
            }
            cairo_set_source(self.c, p);
            cairo_pattern_destroy(p)
        }
    }
    pub fn path(&self, x: f64, y: f64) {
        if let Some(cpu) = &self.raster {
            return cpu.borrow_mut().path(x, y);
        }
        unsafe {
            cairo_new_path(self.c);
            cairo_move_to(self.c, x, y)
        }
    }
    pub fn to(&self, x: f64, y: f64) {
        if let Some(cpu) = &self.raster {
            return cpu.borrow_mut().to(x, y);
        }
        unsafe { cairo_line_to(self.c, x, y) }
    }
    pub fn curve(&self, a: f64, b: f64, d: f64, e: f64, x: f64, y: f64) {
        if let Some(cpu) = &self.raster {
            return cpu.borrow_mut().curve(a, b, d, e, x, y);
        }
        unsafe { cairo_curve_to(self.c, a, b, d, e, x, y) }
    }
    pub fn close(&self) {
        if let Some(cpu) = &self.raster {
            return cpu.borrow_mut().close();
        }
        unsafe { cairo_close_path(self.c) }
    }
    pub fn fill(&self) {
        if let Some(cpu) = &self.raster {
            return cpu.borrow_mut().fill();
        }
        unsafe { cairo_fill(self.c) }
    }
    pub fn border(&self, k: Color, w: f64) {
        if self.raster.is_some() {
            self.fill();
        } else {
            unsafe { cairo_fill_preserve(self.c) }
        }
        self.stroke(k, w)
    }
    pub fn stroke(&self, k: Color, w: f64) {
        self.rgba(k, 1.);
        if let Some(r) = &self.raster {
            return r.borrow_mut().stroke(w);
        }
        unsafe {
            cairo_set_line_width(self.c, w);
            cairo_stroke(self.c)
        }
    }
    pub fn clip(&self) {
        if let Some(cpu) = &self.raster {
            return cpu.borrow_mut().clip();
        }
        unsafe { cairo_clip(self.c) }
    }
    pub fn append_arc(&self, x: f64, y: f64, r: f64, start: f64, end: f64) {
        if let Some(cpu) = &self.raster {
            return cpu.borrow_mut().arc(x, y, r, start, end, true);
        }
        unsafe { cairo_arc(self.c, x, y, r, start, end) }
    }
    pub fn arc(&self, x: f64, y: f64, r: f64, start: f64, end: f64) {
        if let Some(cpu) = &self.raster {
            return cpu.borrow_mut().arc(x, y, r, start, end, false);
        }
        unsafe {
            cairo_new_path(self.c);
            cairo_arc(self.c, x, y, r, start, end)
        }
    }
}

#[cfg(test)]
impl Canvas {
    pub fn edge_is_clear(&self) -> bool {
        self.sync();
        unsafe {
            cairo_surface_flush(self.s);
            let data = cairo_image_surface_get_data(self.s);
            let stride = cairo_image_surface_get_stride(self.s) as usize / 4;
            let w = self.w as usize;
            let h = self.h as usize;
            let blank = |x: usize, y: usize| *data.add(y * stride + x) == 0;
            (0..w).all(|x| blank(x, 0) && blank(x, h - 1))
                && (0..h).all(|y| blank(0, y) && blank(w - 1, y))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        app::{Action, App},
        instinct::Language,
        motion::Motion,
        pet::Pet,
        ui,
    };

    fn pixels(canvas: &Canvas) -> Vec<u32> {
        let s = canvas.surface();
        unsafe {
            cairo_surface_flush(s);
            assert_eq!(cairo_image_surface_get_stride(s), canvas.w * 4);
            let data = cairo_image_surface_get_data(s);
            assert!(!data.is_null());
            std::slice::from_raw_parts(data, (canvas.w * canvas.h) as usize).to_vec()
        }
    }

    fn check_frame(live: &Canvas, reference: &Canvas, app: &App) {
        ui::draw(reference, app);
        ui::draw(live, app);
        let (mut visible, mut total, mut large) = (0, 0, 0);
        for (a, b) in pixels(live).into_iter().zip(pixels(reference)) {
            if a | b == 0 {
                continue;
            }
            visible += 1;
            let delta = a
                .to_ne_bytes()
                .into_iter()
                .zip(b.to_ne_bytes())
                .map(|(x, y)| x.abs_diff(y))
                .max()
                .unwrap();
            total += delta as usize;
            large += usize::from(delta > 64);
        }
        // Compare premultiplied pixels, including alpha. Allow small
        // differences in edge coverage between the two rasterizers.
        assert!(
            visible > 0 && total < visible * 3,
            "channel error {total}/{visible}"
        );
        assert!(large * 500 < visible, "large deviations {large}/{visible}");
    }

    #[test]
    fn animated_frames_match_vector_reference() {
        let mut app = App::new(Pet::new(0, 1), 0);
        for size in [198, 248, 310] {
            let live = Canvas::desktop(size, size);
            let reference = Canvas::new(size, size);
            for i in 0..12 {
                app.pet.hat = i % 7;
                let mut m = Motion::default();
                m.t = 0.4 * i as f64;
                match i {
                    0 => (),
                    1 => m.rest = 1.,
                    2 => m.held = 1.,
                    3 => m.perch = 0.95,
                    4..=7 => {
                        for _ in 0..(i - 3) * 6 {
                            m.drive(1. / 60., 260., 0., 260. / 60.);
                        }
                    }
                    _ => {
                        m.cat = Language::scratching(
                            (i - 7) as f64 * 0.64,
                            if i % 2 == 0 { 1. } else { -1. },
                        )
                    }
                }
                app.motion = m;
                check_frame(&live, &reference, &app);
            }
        }
    }
    #[test]
    fn games_match_vector_reference() {
        for i in 0..4 {
            let mut app = App::new(Pet::new(0, 1), 0);
            app.hit(Action::Start(i));
            app.tick(0.1, 0, 1);
            let (w, h) = app.dimensions();
            check_frame(&Canvas::desktop(w, h), &Canvas::new(w, h), &app);
        }
    }
}
