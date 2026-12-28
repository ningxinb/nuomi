//! Small-surface vector renderer for the live pet. All geometry is transformed
//! before scan conversion. Integrate each edge over pixel rows, then take a
//! prefix sum to recover antialiased coverage. No supersampled frame buffer.
use crate::draw::Color;
use std::f32::consts::{PI, TAU};
use std::ops::{Add, Mul, Sub};

#[derive(Clone, Copy, Default, Debug)]
struct P {
    x: f32,
    y: f32,
}
impl Add for P {
    type Output = Self;
    fn add(self, b: Self) -> Self {
        Self {
            x: self.x + b.x,
            y: self.y + b.y,
        }
    }
}
impl Sub for P {
    type Output = Self;
    fn sub(self, b: Self) -> Self {
        Self {
            x: self.x - b.x,
            y: self.y - b.y,
        }
    }
}
impl Mul<f32> for P {
    type Output = Self;
    fn mul(self, s: f32) -> Self {
        Self {
            x: self.x * s,
            y: self.y * s,
        }
    }
}
impl P {
    fn new(x: f64, y: f64) -> Self {
        Self {
            x: x as f32,
            y: y as f32,
        }
    }
    fn dot(self, b: Self) -> f32 {
        self.x * b.x + self.y * b.y
    }
    fn cross(self, b: Self) -> f32 {
        self.x * b.y - self.y * b.x
    }
    fn length(self) -> f32 {
        self.dot(self).sqrt()
    }
    fn left(self) -> Self {
        Self {
            x: -self.y,
            y: self.x,
        }
    }
}

#[derive(Clone, Copy)]
struct Transform {
    x: P,
    y: P,
    origin: P,
}
impl Transform {
    fn vector(self, v: P) -> P {
        self.x * v.x + self.y * v.y
    }
    fn map(self, v: P) -> P {
        self.origin + self.vector(v)
    }
    fn scale(self) -> f32 {
        self.x.length().max(self.y.length())
    }
    // Only directions are needed. The common magnitude cancels on normalizing.
    fn inverse_direction(self, v: P) -> P {
        P {
            x: v.cross(self.y),
            y: self.x.cross(v),
        } * self.x.cross(self.y).signum()
    }
}

const OPAQUE: u32 = 0xff00_0000;

// Blend two premultiplied pixels, two channels at a time. Weights sum to 256.
#[inline]
fn mix(a: u32, b: u32, t: u32) -> u32 {
    const MASK: u32 = 0x00ff00ff;
    let pair = |x: u32, y: u32| (((x & MASK) * (256 - t) + (y & MASK) * t) >> 8) & MASK;
    pair(a, b) | (pair(a >> 8, b >> 8) << 8)
}

#[derive(Clone, Copy)]
enum Ink {
    Flat(u32, u32),
    // Device-space linear gradient, measured in units of 1/256.
    Ramp { a: u32, b: u32, slope: P, bias: f32 },
}
#[derive(Clone, Copy)]
struct State {
    matrix: Transform,
    ink: Ink,
    clips: usize,
}

fn flatten(out: &mut Vec<P>, a: P, b: P, c: P, d: P, depth: u8) {
    // Control-point deviation from a straight cubic. This test
    // also subdivides loops and cubics whose endpoints coincide.
    let u = b * 3. - a * 2. - d;
    let v = c * 3. - d * 2. - a;
    if depth == 0 || u.dot(u).max(v.dot(v)) < 0.16 {
        out.push(d);
        return;
    }
    let ab = (a + b) * 0.5;
    let bc = (b + c) * 0.5;
    let cd = (c + d) * 0.5;
    let left = (ab + bc) * 0.5;
    let right = (bc + cd) * 0.5;
    let mid = (left + right) * 0.5;
    flatten(out, a, ab, left, mid, depth - 1);
    flatten(out, mid, right, cd, d, depth - 1);
}

fn steps(radius: f32, angle: f32) -> usize {
    // Bound sagitta at ~0.08 screen pixels, even on large curved paws.
    (angle * (radius * 1.6).sqrt()).ceil().clamp(1., 512.) as usize
}

fn arc(out: &mut Vec<P>, transform: Transform, center: P, mut delta: P, angle: f32) {
    let n = steps(delta.length() * transform.scale(), angle);
    let (s, c) = (angle / n as f32).sin_cos();
    for _ in 0..n {
        delta = delta * c + delta.left() * s;
        out.push(center + transform.vector(delta));
    }
}

#[derive(Default)]
struct Path {
    points: Vec<P>,
    closed: bool,
    // Scratch space for building the two sides of a stroked path.
    sides: [Vec<P>; 2],
    outline: Vec<P>,
}
impl Path {
    fn start(&mut self, p: P) {
        self.points.clear();
        self.closed = false;
        self.points.push(p);
    }

    fn stroke(&mut self, transform: Transform, radius: f32) -> &[P] {
        self.outline.clear();
        let points = &mut self.points;
        points.dedup_by(|a, b| (*a - *b).length() < 0.0001);
        if points.len() < 2 {
            return &[];
        }
        let looped = (points[0] - *points.last().unwrap()).length() < 0.001;
        let closed = self.closed || looped;
        if looped {
            points.pop();
        }
        let n = points.len();
        if n < 2 {
            return &[];
        }
        let normal = |a: P, b: P| {
            let v = transform.inverse_direction(b - a);
            v.left() * (radius / v.length().max(1e-12))
        };
        let first = normal(points[0], points[1]);
        let mut prev = if closed {
            normal(points[n - 1], points[0])
        } else {
            first
        };
        let scale = transform.scale() * radius;
        let [left, right] = &mut self.sides;
        left.clear();
        right.clear();
        for i in 0..n {
            let p = points[i];
            let next = if i + 1 < n {
                normal(p, points[i + 1])
            } else if closed {
                normal(p, points[0])
            } else {
                prev
            };
            let cosine = prev.dot(next) / (radius * radius);
            let bisector = (prev + next) * (1. / (1. + cosine).max(0.25));
            if (1. - cosine) * scale < 0.28 && cosine > 0.5 {
                let offset = transform.vector(bisector);
                left.push(p + offset);
                right.push(p - offset);
            } else {
                // Only the outside of a bend gets a round join.
                let turn = prev.cross(next);
                let (outer, inner, sign) = if turn < 0. {
                    (&mut *left, &mut *right, 1.)
                } else {
                    (&mut *right, &mut *left, -1.)
                };
                inner.push(p - transform.vector(bisector) * sign);
                outer.push(p + transform.vector(prev) * sign);
                let angle = cosine.clamp(-1., 1.).acos();
                let steps = steps(scale, angle);
                let (sin, cos) = (-sign * angle / steps as f32).sin_cos();
                let mut v = prev * sign;
                for _ in 1..steps {
                    v = v * cos + v.left() * sin;
                    outer.push(p + transform.vector(v));
                }
                outer.push(p + transform.vector(next) * sign);
            }
            prev = next;
        }
        let out = &mut self.outline;
        out.extend_from_slice(right);
        if closed {
            out.push(right[0]);
            out.push(left[0]);
        } else {
            arc(out, transform, points[n - 1], prev * -1., PI);
        }
        out.extend(left.iter().rev());
        if !closed {
            arc(out, transform, points[0], first, PI);
        }
        out
    }
}

#[derive(Clone, Copy)]
struct Span {
    start: usize,
    end: usize,
}
impl Span {
    const EMPTY: Self = Self {
        start: usize::MAX,
        end: 0,
    };
    fn include(&mut self, start: usize, end: usize) {
        self.start = self.start.min(start);
        self.end = self.end.max(end);
    }
}

// A signed area has 20 fractional bits. Keep the extra precision while
// summing the edges of a row, then round once for eight-bit output.
#[inline]
fn coverage(value: i32) -> u32 {
    ((value.unsigned_abs() + 2048) >> 12).min(256)
}

// The horizontal integral of a directed edge is a ramp from zero to its
// signed height. Store differences so long, flat interiors need no edge work.
#[inline]
fn deposit(row: &mut [i32], a: f32, b: f32, height: f32) {
    let height = height * 1_048_576.;
    let left = a.min(b);
    let right = a.max(b);
    let i = left as usize;
    let j = right as usize;
    let x = left - i as f32;
    if i == j {
        let part = height * (x + (right - left) * 0.5);
        row[i] += (height - part) as i32;
        row[i + 1] += part as i32;
    } else {
        let k = height / (right - left);
        let y = right - j as f32;
        let start = 0.5 * k * (1. - x) * (1. - x);
        let end = 0.5 * k * y * y;
        row[i] += start as i32;
        if j == i + 1 {
            row[j] += (height - start - end) as i32;
        } else {
            row[i + 1] += (k * (1. - 0.5 * x * x)) as i32;
            for v in &mut row[i + 2..j] {
                *v += k as i32;
            }
            row[j] += (k * (0.5 + y) - end) as i32;
        }
        row[j + 1] += end as i32;
    }
}

struct Coverage {
    w: usize,
    // Two sentinel cells per row for edges touching the right boundary.
    area: Vec<i32>,
    rows: Vec<Span>,
    active: Span,
}
impl Coverage {
    fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            area: vec![0; (w + 2) * h],
            rows: vec![Span::EMPTY; h],
            active: Span::EMPTY,
        }
    }

    fn trace(&mut self, points: &[P]) {
        let Some(mut a) = points.last().copied() else {
            return;
        };
        let w = self.w;
        let h = self.rows.len();
        for &b in points {
            let (low, high, sign) = if a.y < b.y { (a, b, 1.) } else { (b, a, -1.) };
            a = b;
            let dy = high.y - low.y;
            if dy < 0.00001 {
                continue;
            }
            let from = (low.y as usize).min(h);
            let to = (high.y.ceil() as usize).min(h);
            if to <= from {
                continue;
            }
            self.active.include(from, to);
            let slope = (high.x - low.x) / dy;
            let mut y0 = low.y.max(0.);
            let mut x0 = (low.x + (y0 - low.y) * slope).clamp(0., w as f32);
            for y in from..to {
                let y1 = high.y.min((y + 1) as f32);
                let x1 = (low.x + (y1 - low.y) * slope).clamp(0., w as f32);
                self.rows[y].include(x0.min(x1) as usize, x0.max(x1) as usize + 2);
                let idx = y * (w + 2);
                deposit(&mut self.area[idx..idx + w + 2], x0, x1, sign * (y1 - y0));
                x0 = x1;
                y0 = y1;
            }
        }
    }

    fn scan(&mut self, mut emit: impl FnMut(usize, usize, &[i32])) {
        let w = self.w;
        for y in self.active.start..self.active.end {
            let span = std::mem::replace(&mut self.rows[y], Span::EMPTY);
            if span.end == 0 {
                continue;
            }
            let offset = y * (w + 2);
            let row = &mut self.area[offset + span.start..offset + span.end];
            let len = row.len().min(w - span.start);
            emit(y, span.start, &row[..len]);
            row.fill(0);
        }
        self.active = Span::EMPTY;
    }
}

// Run the inner loop with the brush and clip specialized at compile time.
fn blend_row(
    dst: &mut [u32],
    areas: &[i32],
    alpha: u32,
    clip: impl Fn(usize) -> u32,
    color: impl Fn(usize) -> u32,
) {
    let mut winding = 0i32;
    for (i, (d, &v)) in dst.iter_mut().zip(areas).enumerate() {
        winding += v;
        let coverage = coverage(winding);
        if coverage == 0 {
            continue;
        }
        let t = (coverage * alpha * clip(i) + 32768) >> 16;
        if t != 0 {
            let pixel = color(i);
            *d = if t == 256 { pixel } else { mix(*d, pixel, t) };
        }
    }
}

pub struct Raster {
    state: State,
    saved: Vec<State>,
    path: Path,
    coverage: Coverage,
    masks: Vec<Vec<u16>>,
    layers: Vec<Vec<u32>>,
    layer: usize,
    dirty: bool,
    // Extent of every path, including translucent shadows and soft edges.
    extent: [Span; 2],
}

impl Raster {
    pub fn new(w: usize, h: usize) -> Self {
        Self {
            state: State {
                matrix: Transform {
                    x: P { x: 1., y: 0. },
                    y: P { x: 0., y: 1. },
                    origin: P::default(),
                },
                ink: Ink::Flat(OPAQUE, 256),
                clips: 0,
            },
            saved: vec![],
            path: Path::default(),
            coverage: Coverage::new(w, h),
            masks: vec![],
            layers: vec![vec![0; w * h]],
            layer: 0,
            dirty: false,
            extent: [Span::EMPTY; 2],
        }
    }
    #[cfg(unix)]
    pub fn bounds(&self) -> Option<(i32, i32, i32, i32)> {
        let [x, y] = self.extent;
        (x.end > x.start && y.end > y.start).then(|| {
            (
                x.start as i32,
                y.start as i32,
                (x.end - x.start) as i32,
                (y.end - y.start) as i32,
            )
        })
    }
    pub fn clear(&mut self) {
        self.extent = [Span::EMPTY; 2];
        self.layers[self.layer].fill(0);
        self.dirty = true;
    }
    #[cfg(windows)]
    pub fn pixels(&self) -> &[u32] {
        &self.layers[0]
    }
    #[cfg(unix)]
    pub fn changed_pixels(&mut self) -> Option<&[u32]> {
        if !self.dirty {
            return None;
        }
        self.dirty = false;
        Some(&self.layers[0])
    }
    pub fn save(&mut self) {
        self.saved.push(self.state);
    }
    pub fn restore(&mut self) {
        self.state = self.saved.pop().expect("unbalanced canvas restore");
    }
    pub fn push_layer(&mut self) {
        self.layer += 1;
        if self.layer == self.layers.len() {
            self.layers.push(vec![0; self.layers[0].len()]);
        } else {
            self.layers[self.layer].fill(0);
        }
    }
    pub fn pop_layer(&mut self, alpha: f64) {
        let (dst, src) = self.layers.split_at_mut(self.layer);
        self.layer -= 1;
        let opacity = (alpha * 256.).round() as u32;
        for (d, &s) in dst[self.layer].iter_mut().zip(&src[0]) {
            if s == 0 {
                continue;
            }
            let a = ((s >> 24) * opacity + 127) / 255;
            *d = mix(*d, 0, a) + mix(0, s, opacity);
        }
    }
    pub fn at(&mut self, x: f64, y: f64) {
        let m = &mut self.state.matrix;
        m.origin = m.map(P::new(x, y));
    }
    pub fn scale(&mut self, x: f64, y: f64) {
        let m = &mut self.state.matrix;
        m.x = m.x * x as f32;
        m.y = m.y * y as f32;
    }
    pub fn rotate(&mut self, angle: f64) {
        let (s, c) = (angle as f32).sin_cos();
        let m = &mut self.state.matrix;
        (m.x, m.y) = (m.x * c + m.y * s, m.y * c - m.x * s);
    }
    pub fn rgba(&mut self, k: Color, a: f64) {
        self.state.ink = Ink::Flat(OPAQUE | k, (a.clamp(0., 1.) * 256.).round() as u32);
    }
    pub fn grad(&mut self, y: f64, h: f64, a: Color, b: Color) {
        let m = self.state.matrix;
        let factor = m.x.cross(m.y) * h as f32;
        let slope = if factor.abs() > 1e-10 {
            m.x.left() * (256. / factor)
        } else {
            P::default()
        };
        let bias = (P { x: 0.5, y: 0.5 } - m.map(P::new(0., y))).dot(slope);
        self.state.ink = Ink::Ramp {
            a: OPAQUE | a,
            b: OPAQUE | b,
            slope,
            bias,
        };
    }

    pub fn path(&mut self, x: f64, y: f64) {
        self.path.start(self.state.matrix.map(P::new(x, y)));
    }
    pub fn to(&mut self, x: f64, y: f64) {
        self.path.points.push(self.state.matrix.map(P::new(x, y)));
    }
    pub fn curve(&mut self, a: f64, b: f64, c: f64, d: f64, x: f64, y: f64) {
        let m = self.state.matrix;
        let start = *self
            .path
            .points
            .last()
            .expect("curve needs a starting point");
        flatten(
            &mut self.path.points,
            start,
            m.map(P::new(a, b)),
            m.map(P::new(c, d)),
            m.map(P::new(x, y)),
            12,
        );
    }
    pub fn close(&mut self) {
        self.path.closed = true;
    }
    pub fn arc(&mut self, x: f64, y: f64, r: f64, start: f64, end: f64, append: bool) {
        let (s, c) = (start as f32).sin_cos();
        let m = self.state.matrix;
        let center = m.map(P::new(x, y));
        let v = P { x: c, y: s } * r as f32;
        let first = center + m.vector(v);
        if append {
            self.path.points.push(first);
        } else {
            self.path.start(first);
        }
        let mut sweep = (end - start) as f32;
        if sweep < 0. {
            sweep = sweep.rem_euclid(TAU);
        }
        arc(&mut self.path.points, m, center, v, sweep);
    }

    pub fn clip(&mut self) {
        let index = self.state.clips;
        if index == self.masks.len() {
            self.masks.push(vec![0; self.layers[0].len()]);
        }
        let (previous, output) = self.masks.split_at_mut(index);
        let out = &mut output[0];
        out.fill(0);
        let w = self.coverage.w;
        self.coverage.trace(&self.path.points);
        self.coverage.scan(|y, x, row| {
            let base = y * w + x;
            let mut area = 0;
            for (i, &v) in row.iter().enumerate() {
                area += v;
                let cov = coverage(area);
                let parent = previous.last().map_or(256, |m| m[base + i] as u32);
                out[base + i] = ((cov * parent + 128) >> 8) as u16;
            }
        });
        self.state.clips += 1;
    }
    pub fn fill(&mut self) {
        self.coverage.trace(&self.path.points);
        self.composite();
    }
    pub fn stroke(&mut self, width: f64) {
        if width <= 0. {
            return;
        }
        self.coverage
            .trace(self.path.stroke(self.state.matrix, width as f32 * 0.5));
        self.composite();
    }
    fn composite(&mut self) {
        self.dirty = true;
        let w = self.coverage.w;
        let mask = self.state.clips.checked_sub(1).map(|i| &self.masks[i]);
        let pixels = &mut self.layers[self.layer];
        let active = self.coverage.active;
        self.extent[1].include(active.start, active.end);
        let mut ramp = [0; 257];
        if let Ink::Ramp { a, b, .. } = self.state.ink {
            for (i, rgb) in ramp.iter_mut().enumerate() {
                *rgb = mix(a, b, i as u32);
            }
        }
        self.coverage.scan(|y, x, row| {
            let base = y * w + x;
            self.extent[0].include(x, x + row.len());
            let dst = &mut pixels[base..base + row.len()];
            let clipped = |i: usize| mask.unwrap()[base + i] as u32;
            match self.state.ink {
                Ink::Flat(color, alpha) => {
                    if mask.is_some() {
                        blend_row(dst, row, alpha, clipped, |_| color);
                    } else {
                        blend_row(dst, row, alpha, |_| 256, |_| color);
                    }
                }
                Ink::Ramp { slope, bias, .. } => {
                    let start = bias + slope.x * x as f32 + slope.y * y as f32;
                    let start = ((start + 0.5) * 65536.).clamp(-1e12, 1e12) as i64;
                    let dx = (slope.x * 65536.).clamp(-1e12, 1e12) as i64;
                    let color =
                        |i: usize| ramp[((start + dx * i as i64) >> 16).clamp(0, 256) as usize];
                    if mask.is_some() {
                        blend_row(dst, row, 256, clipped, color);
                    } else {
                        blend_row(dst, row, 256, |_| 256, color);
                    }
                }
            }
        });
    }
}
