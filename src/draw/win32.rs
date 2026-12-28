//! The Rust renderer produces the premultiplied BGRA pixels expected by Windows.
use super::{Color, Ptr};
use crate::raster::Raster;
use std::{
    cell::RefCell,
    ptr::{null, null_mut},
};
pub struct Canvas {
    raster: RefCell<Raster>,
    w: i32,
    h: i32,
}
macro_rules! forward {
    ($method:ident($($arg:ident:$ty:ty),*)) => {
        pub fn $method(&self,$($arg:$ty),*) {
            self.raster.borrow_mut().$method($($arg),*)
        }
    }
}
impl Canvas {
    pub fn new(w: i32, h: i32) -> Self {
        Self {
            raster: RefCell::new(Raster::new(w as usize, h as usize)),
            w,
            h,
        }
    }
    pub fn desktop(w: i32, h: i32) -> Self {
        Self::new(w, h)
    }
    pub fn size(&self) -> (i32, i32) {
        (self.w, self.h)
    }
    pub fn with_pixels(&self, f: impl FnOnce(&[u32])) {
        f(self.raster.borrow().pixels())
    }
    forward!(clear());
    forward!(save());
    forward!(restore());
    forward!(at(x:f64,y:f64));
    forward!(scale(x:f64,y:f64));
    forward!(rotate(angle:f64));
    forward!(rgba(color:Color,alpha:f64));
    forward!(grad(y:f64,h:f64,a:Color,b:Color));
    forward!(path(x:f64,y:f64));
    forward!(to(x:f64,y:f64));
    forward!(curve(a:f64,b:f64,c:f64,d:f64,x:f64,y:f64));
    forward!(close());
    forward!(fill());
    forward!(clip());
    pub fn arc(&self, x: f64, y: f64, r: f64, start: f64, end: f64) {
        self.raster.borrow_mut().arc(x, y, r, start, end, false);
    }
    pub fn append_arc(&self, x: f64, y: f64, r: f64, start: f64, end: f64) {
        self.raster.borrow_mut().arc(x, y, r, start, end, true);
    }
    pub fn stroke(&self, color: Color, width: f64) {
        self.rgba(color, 1.);
        self.raster.borrow_mut().stroke(width)
    }
    pub fn border(&self, color: Color, width: f64) {
        self.fill();
        self.stroke(color, width);
    }
    pub fn layer(&self, alpha: f64, draw: impl FnOnce()) {
        if alpha <= 0.001 {
            return;
        }
        self.save();
        if alpha < 0.999 {
            self.raster.borrow_mut().push_layer();
        }
        draw();
        if alpha < 0.999 {
            self.raster.borrow_mut().pop_layer(alpha);
        }
        self.restore()
    }
    #[cfg(test)]
    pub fn edge_is_clear(&self) -> bool {
        let (w, h) = (self.w as usize, self.h as usize);
        let raster = self.raster.borrow();
        let p = raster.pixels();
        (0..w).all(|x| p[x] == 0 && p[(h - 1) * w + x] == 0)
            && (0..h).all(|y| p[y * w] == 0 && p[y * w + w - 1] == 0)
    }
    // GDI+ is only loaded for the optional --preview command.
    pub fn png(&self, path: &str) {
        let filename: Vec<_> = path.encode_utf16().chain([0]).collect();
        let (w, h) = self.size();
        let mut token = 0;
        let mut image = null_mut();
        let input = Startup {
            version: 1,
            callback: null_mut(),
            background: 0,
            codecs: 0,
        };
        let encoder = [0x557cf406u32, 0x11d31a04, 0x0000739a, 0x2ef31eF8];
        // CLSID 557cf406-1a04-11d3-9a73-0000f81ef32e, PixelFormat32bppPARGB.
        let mut buf = self.raster.borrow().pixels().to_vec();
        unsafe {
            assert_eq!(GdiplusStartup(&mut token, &input, null_mut()), 0);
            let mut result =
                GdipCreateBitmapFromScan0(w, h, 4 * w, 0xe200b, buf.as_mut_ptr(), &mut image);
            if result == 0 {
                result = GdipSaveImageToFile(image, filename.as_ptr(), encoder.as_ptr(), null());
                GdipDisposeImage(image);
            }
            GdiplusShutdown(token);
            assert_eq!(result, 0, "无法写入预览图");
        }
    }
}
#[repr(C)]
struct Startup {
    version: u32,
    callback: Ptr,
    background: i32,
    codecs: i32,
}
#[link(name = "gdiplus")]
extern "system" {
    fn GdiplusStartup(token: *mut usize, input: *const Startup, output: Ptr) -> i32;
    fn GdiplusShutdown(token: usize);
    fn GdipCreateBitmapFromScan0(
        w: i32,
        h: i32,
        stride: i32,
        format: i32,
        data: *mut u32,
        image: *mut Ptr,
    ) -> i32;
    fn GdipSaveImageToFile(
        image: Ptr,
        file: *const u16,
        encoder: *const u32,
        params: *const u8,
    ) -> i32;
    fn GdipDisposeImage(image: Ptr) -> i32;
}
