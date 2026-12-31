//! OCR-only preprocessing. Never touch the color bitmap used by "确定".
use super::Image;

// Interpolate at pixel centres with a cubic kernel. Its negative lobes
// retain narrow strokes and punctuation better than nearest-neighbour zoom.
fn sample(at: usize, n: usize, zoom: usize) -> [(usize, f32); 4] {
    let pos = (at as f32 + 0.5) / zoom as f32 - 0.5;
    let base = pos.floor() as i32;
    let t = pos - base as f32;
    let t2 = t * t;
    let t3 = t2 * t;
    let weight = [
        -0.5 * t + t2 - 0.5 * t3,
        1. - 2.5 * t2 + 1.5 * t3,
        0.5 * t + 2. * t2 - 1.5 * t3,
        0.5 * (t3 - t2),
    ];
    std::array::from_fn(|i| {
        (
            (base + i as i32 - 1).clamp(0, n as i32 - 1) as usize,
            weight[i],
        )
    })
}

fn percentile(hist: &[usize; 256], rank: usize) -> u8 {
    let mut n = 0;
    hist.iter()
        .position(|&v| {
            n += v;
            n > rank
        })
        .unwrap_or(255) as u8
}

// Full-height colour transitions usually separate panes, or bound a table
// rule. Split there so a bright sidebar cannot invert its dark neighbour.
fn normalize(img: Image) -> Vec<u8> {
    let (w, h) = (img.w as usize, img.h as usize);
    let mut seams = vec![0usize; w];
    if w >= 64 && h >= 18 {
        for row in img.pixels.chunks_exact(w * 4) {
            let mut previous = row[1];
            for (p, count) in row.chunks_exact(4).zip(&mut seams) {
                // Green carries most of the luminance in desktop themes.
                *count += usize::from(p[1].abs_diff(previous) >= 8);
                previous = p[1];
            }
        }
    }
    let mut cuts: Vec<_> = (1..w).filter(|&x| seams[x] * 10 >= h * 9).collect();
    if cuts.is_empty() || cuts.len() > 32 {
        return panel(&img, 0, w);
    }
    cuts.push(w);
    let mut paper = vec![255; w * h];
    let mut start = 0;
    for end in cuts {
        let width = end - start;
        if width > 3 {
            let strip = panel(&img, start, width);
            for (row, part) in paper.chunks_exact_mut(w).zip(strip.chunks_exact(width)) {
                row[start..end].copy_from_slice(part);
            }
        }
        start = end;
    }
    paper
}

fn luminance(p: &[u8]) -> u8 {
    ((29 * p[0] as u32 + 150 * p[1] as u32 + 77 * p[2] as u32 + 128) >> 8) as u8
}

fn panel(img: &Image, x: usize, w: usize) -> Vec<u8> {
    let h = img.h as usize;
    let rows = || {
        img.pixels
            .chunks_exact(4 * img.w as usize)
            .map(|r| &r[4 * x..4 * (x + w)])
    };
    let mut gray = Vec::with_capacity(w * h);
    let mut backgrounds = Vec::with_capacity(h);
    let mut global = [0; 256];
    let mut flat = 0;
    for row in rows() {
        let mut hist = [0; 256];
        for p in row.chunks_exact(4) {
            let value = luminance(p);
            gray.push(value);
            hist[value as usize] += 1;
            global[value as usize] += 1;
        }
        let mode = (0..256).max_by_key(|&i| hist[i]).unwrap();
        flat += usize::from(hist[mode] * 3 >= w);
        // Several adjacent Han characters can share a horizontal stroke.
        // Prefer the common colour at both margins over that isolated row.
        let edge = gray[gray.len() - w];
        let bg = if edge == gray[gray.len() - 1] && hist[edge as usize] * 5 >= w {
            edge
        } else {
            mode as u8
        };
        backgrounds.push(bg);
    }
    // Use one stretch for photos and tight labels: a stroke spanning a
    // short crop can be more common than the background of an individual row.
    let trim = gray.len() / 500;
    let lo = percentile(&global, trim);
    let hi = percentile(&global, gray.len() - 1 - trim);
    if (flat * 4 < h * 3 || (w < 72 && h < 52)) && hi - lo >= 8 {
        let dark = percentile(&global, gray.len() / 2) < lo + (hi - lo) / 2;
        for g in &mut gray {
            let v = ((*g).clamp(lo, hi) - lo) as u16 * 255 / (hi - lo) as u16;
            *g = if dark { 255 - v as u8 } else { v as u8 };
        }
        return gray;
    }

    for ((row, pixels), bg) in gray.chunks_exact_mut(w).zip(rows()).zip(backgrounds) {
        // Two strongly coloured UI elements may have identical luminance.
        // Retain chromatic contrast without boosting minor subpixel fringes.
        let anchor = row.iter().position(|&v| v == bg).unwrap() * 4;
        let paper = &pixels[anchor..anchor + 3];
        for (g, p) in row.iter_mut().zip(pixels.chunks_exact(4)) {
            let color = (0..3).map(|k| p[k].abs_diff(paper[k])).max().unwrap();
            *g = g.abs_diff(bg).max(color / 2);
        }
    }
    // Stretch each line independently; normal body text must not wash out
    // a grey caption. Keep the anti-aliased stroke edges for small type.
    let mut start = 0;
    let mut hist = [0; 256];
    for y in 0..=h {
        let i = y * w;
        if y < h && gray[i..i + w].iter().any(|&v| v >= 5) {
            for &v in &gray[i..i + w] {
                hist[v as usize] += 1;
            }
            continue;
        }
        if i > start {
            let n = i - start;
            let peak = percentile(&hist, n - 1 - (n - hist[0]) / 100).max(8) as u16;
            for v in &mut gray[start..i] {
                *v = 255 - ((*v as u16 * 255 / peak).min(255) as u8);
            }
            hist.fill(0);
        }
        if y < h {
            gray[i..i + w].fill(255);
        }
        start = i + w;
    }
    gray
}

// Keep one byte per pixel throughout scaling and Linux OCR. Only the
// Windows bitmap decoder needs an expanded colour buffer.
pub(super) struct Page {
    pub w: usize,
    pub h: usize,
    pub gray: Vec<u8>,
    #[cfg(any(test, unix))]
    pub single: bool,
}

#[cfg(any(test, windows))]
impl Page {
    pub fn bitmap(self) -> Image {
        Image {
            w: self.w as i32,
            h: self.h as i32,
            pixels: self.gray.into_iter().flat_map(|v| [v, v, v, 255]).collect(),
        }
    }
}

pub(super) fn prepare(img: Image) -> Option<Page> {
    if img.w <= 0 || img.h <= 0 || img.w as usize * img.h as usize * 4 != img.pixels.len() {
        return None;
    }
    let (mut w, mut h) = (img.w as usize, img.h as usize);
    let mut mono = normalize(img);
    let first = mono.iter().position(|&v| v < 240)?;
    // Avoid spending the enlargement budget on blank margins in a large
    // selection. Leave a small guard around the ink before interpolation.
    if w * h > 600_000 || w.max(h) > 1500 {
        let top = (first / w).saturating_sub(2);
        let bottom = (mono.iter().rposition(|&v| v < 240)? / w + 3).min(h);
        let (mut left, mut right) = (w, 0);
        for row in mono[top * w..bottom * w].chunks_exact(w) {
            if let Some(x) = row.iter().position(|&v| v < 240) {
                left = left.min(x.saturating_sub(2));
                right = right.max((row.iter().rposition(|&v| v < 240)? + 3).min(w));
            }
        }
        for y in top..bottom {
            mono.copy_within(y * w + left..y * w + right, (y - top) * (right - left));
        }
        w = right - left;
        h = bottom - top;
        mono.truncate(w * h);
    }
    // Estimate glyph height from runs of rows with ink. Avoid a huge
    // expansion of full-screen captures or already large headings.
    let mut bands = Vec::new();
    let mut run = 0;
    for row in mono.chunks_exact(w) {
        if row.iter().filter(|&&x| x < 171).count() > w / 500 {
            run += 1;
        } else {
            if run >= 4 {
                bands.push(run);
            }
            run = 0;
        }
    }
    if run >= 4 {
        bands.push(run);
    }
    bands.sort_unstable();
    let height = bands
        .get(bands.len().saturating_sub(1) / 2)
        .copied()
        .unwrap_or(16);
    let desired = match height {
        0..=16 => 3,
        17..=28 => 2,
        _ => 1,
    };
    let zoom = (1..=desired)
        .rev()
        .find(|&n| w * h * n * n <= 6_000_000 && w.max(h) * n <= 4800)
        .unwrap_or(1);
    let margin = 14;
    let (width, height) = (w * zoom + 2 * margin, h * zoom + 2 * margin);
    let mut out = vec![255; width * height];
    let xs: Vec<_> = (0..w * zoom).map(|x| sample(x, w, zoom)).collect();
    for y in 0..h * zoom {
        let ys = sample(y, h, zoom);
        let start = (margin + y) * width + margin;
        for (x, weights) in xs.iter().enumerate() {
            let gray = if zoom == 1 {
                mono[y * w + x]
            } else {
                let mut v = 0.;
                for (row, vw) in ys {
                    let mut h = 0.;
                    for &(col, hw) in weights {
                        h += mono[row * w + col] as f32 * hw;
                    }
                    v += h * vw;
                }
                v.round() as u8
            };
            out[start + x] = gray;
        }
    }
    Some(Page {
        w: width,
        h: height,
        gray: out,
        #[cfg(any(test, unix))]
        single: bands.len() == 1,
    })
}

pub(super) fn tidy(text: &str) -> String {
    // Some recognizers delimit every Chinese word with spaces. Preserve
    // Latin word breaks, indentation, punctuation and line boundaries.
    let cjk =
        |c| matches!(c,'\u{3400}'..='\u{9fff}'|'\u{3000}'..='\u{303f}'|'\u{ff01}'..='\u{ff65}');
    let mut result = String::with_capacity(text.len());
    let mut it = text
        .trim_start_matches('\u{feff}')
        .trim()
        .chars()
        .peekable();
    let mut prev = '\0';
    while let Some(c) = it.next() {
        if c == ' ' && cjk(prev) && it.peek().is_some_and(|&n| cjk(n)) {
            continue;
        }
        result.push(c);
        prev = c;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture(w: i32, h: i32, color: impl Fn(i32, i32) -> [u8; 3]) -> Image {
        let mut pixels = Vec::new();
        for y in 0..h {
            for x in 0..w {
                pixels.extend(color(x, y));
                pixels.push(255);
            }
        }
        Image { w, h, pixels }
    }
    #[test]
    fn line_contrast_is_local_and_rules_do_not_link_rows() {
        let img = fixture(128, 72, |x, y| {
            if x == 0 || y == 24 || y == 48 {
                return [120; 3];
            }
            let (paper, ink) = [(255, 20), (255, 228), (24, 36)][y as usize / 24];
            [if (20..30).contains(&x) && (6..17).contains(&(y % 24)) {
                ink
            } else {
                paper
            }; 3]
        });
        let mono = normalize(img);
        for y in [10, 34, 58] {
            assert_eq!(mono[128 * y + 23], 0);
            assert_eq!(mono[128 * y + 45], 255);
        }
        assert!(mono[24 * 128..25 * 128].iter().all(|&p| p == 255));
        assert!(mono.chunks_exact(128).all(|row| row[0] == 255));
    }
    #[test]
    fn dark_and_light_panes_and_equal_brightness_ink() {
        let img = fixture(240, 36, |x, y| {
            let ink = (9..24).contains(&y) && (11..22).contains(&(x % 80));
            match (x / 80, ink) {
                (0, true) | (1, false) => [255; 3],
                (0, false) | (1, true) => [20; 3],
                (_, true) => [0, 0, 150],
                (_, false) => [0, 77, 0],
            }
        });
        let m = normalize(img);
        for x in [0, 80, 160] {
            assert_eq!(m[240 * 18 + x + 15], 0);
            assert_eq!(m[240 * 18 + x + 45], 255);
        }
    }
    #[test]
    fn aligned_horizontal_strokes_are_not_background() {
        let m = normalize(fixture(100, 30, |x, y| {
            [if y == 15 && (12..88).contains(&x) && x % 12 != 0 {
                0
            } else {
                255
            }; 3]
        }));
        assert_eq!(m[1500], 255);
        assert_eq!(m[1550], 0);
    }
    #[test]
    fn blank_regions_skip_ocr_and_large_margins_do_not_shrink_text() {
        assert!(prepare(fixture(80, 42, |_, _| [25; 3])).is_none());
        let page = prepare(fixture(1600, 70, |x, y| {
            [if (1520..1540).contains(&x) && (48..58).contains(&y) {
                0
            } else {
                255
            }; 3]
        }))
        .unwrap();
        assert_eq!((page.w, page.h), (24 * 3 + 28, 14 * 3 + 28));
        assert!(page.single);
        assert_eq!(page.gray[page.h / 2 * page.w + page.w / 2], 0);
    }
    #[test]
    fn chinese_spacing_preserves_words_and_lines() {
        assert_eq!(
            tidy("\u{feff}日 常 工 作 。\nRust GUI 2026\n"),
            "日常工作。\nRust GUI 2026"
        );
    }
    #[test]
    fn reverse_video_keeps_the_ink_and_adds_white_margins() {
        let mut pixels = vec![24; 20 * 12 * 4];
        for y in 2..10 {
            for x in 8..12 {
                pixels[(y * 20 + x) * 4..(y * 20 + x + 1) * 4].fill(216);
            }
        }
        let page = prepare(Image {
            w: 20,
            h: 12,
            pixels,
        })
        .unwrap();
        assert!(page.single);
        let img = page.bitmap();
        assert_eq!((img.w, img.h), (88, 64));
        assert_eq!(img.pixels[0], 255);
        assert_eq!(img.pixels[4 * (32 * 88 + 44)], 0);
    }
}
