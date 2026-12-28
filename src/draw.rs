//! Shared shape vocabulary for the animated kitten.
use std::{
    f64::consts::{PI, TAU},
    ffi::c_void,
};
pub type Ptr = *mut c_void;
pub type Color = u32;
pub const WHITE: Color = 0xffffff;
pub const LINE: Color = 0x573530;

#[cfg_attr(unix, path = "draw/cairo.rs")]
#[cfg_attr(windows, path = "draw/win32.rs")]
mod backend;
pub use backend::Canvas;
impl Canvas {
    pub fn start(&self, x: f64, y: f64, z: f64) {
        self.save();
        self.at(x, y);
        self.scale(z.max(0.0001), z.max(0.0001))
    }
    pub fn paint(&self, k: Color) {
        self.rgba(k, 1.);
        self.fill()
    }
    pub fn outlined(&self, k: Color, l: Color, w: f64) {
        self.rgba(k, 1.);
        self.border(l, w)
    }
    pub fn line(&self, x: f64, y: f64, u: f64, v: f64, k: Color, w: f64) {
        self.path(x, y);
        self.to(u, v);
        self.stroke(k, w)
    }
    pub fn oval(&self, x: f64, y: f64, w: f64, h: f64) {
        self.save();
        self.at(x, y);
        self.scale(w.max(0.01), h.max(0.01));
        self.arc(0., 0., 1., 0., TAU);
        self.restore()
    }
    pub fn dot(&self, x: f64, y: f64, r: f64, k: Color) {
        self.arc(x, y, r, 0., TAU);
        self.paint(k)
    }
    pub fn ellipse(&self, x: f64, y: f64, w: f64, h: f64, k: Color) {
        self.oval(x, y, w, h);
        self.paint(k)
    }
    pub fn round(&self, x: f64, y: f64, w: f64, h: f64, r: f64) {
        let r = r.min(w / 2.).min(h / 2.);
        self.arc(x + w - r, y + r, r, -PI / 2., 0.);
        self.append_arc(x + w - r, y + h - r, r, 0., PI / 2.);
        self.append_arc(x + r, y + h - r, r, PI / 2., PI);
        self.append_arc(x + r, y + r, r, PI, PI * 1.5);
        self.close()
    }
    pub fn rect(&self, x: f64, y: f64, w: f64, h: f64, r: f64, k: Color) {
        self.round(x, y, w, h, r);
        self.paint(k)
    }
    pub fn poly(&self, p: &[(f64, f64)]) {
        self.path(p[0].0, p[0].1);
        for &(x, y) in &p[1..] {
            self.to(x, y)
        }
        self.close()
    }
}
