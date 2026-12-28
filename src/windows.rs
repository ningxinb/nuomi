//! Occlusion-aware landing strips shared by X11 and Win32.
use crate::behavior::{Field, Ledge};
#[cfg(unix)]
mod x11;
#[cfg(unix)]
pub use x11::Scanner;
#[cfg(windows)]
mod win32;
#[cfg(windows)]
pub use win32::Scanner;
#[derive(Clone, Copy)]
struct Frame {
    id: u64,
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    normal: bool,
}
// Only expose stretches wide enough to land on, from front to back.
fn platforms(frames: &[Frame], field: Field) -> Vec<Ledge> {
    let mut out = vec![];
    let margin = 97. * field.scale;
    for (i, f) in frames.iter().enumerate() {
        if !f.normal || f.h < 60. || f.w < margin * 2. {
            continue;
        }
        let lower = f.y < field.top;
        let y = if lower { f.y + f.h } else { f.y };
        if y < field.top || y > field.bottom - 12. * field.scale {
            continue;
        }
        let mut segments = vec![(f.x, f.x + f.w)];
        for front in &frames[..i] {
            if front.y > y + 3. || front.y + front.h < y - 8. {
                continue;
            }
            let mut clear = Vec::new();
            for (l, r) in segments {
                if l < front.x {
                    clear.push((l, r.min(front.x)))
                }
                if r > front.x + front.w {
                    clear.push((l.max(front.x + front.w), r))
                }
            }
            segments = clear;
            if segments.is_empty() {
                break;
            }
        }
        for (l, r) in segments {
            let lo = (l + margin).max(field.left);
            let hi = (r - margin).min(field.right);
            if hi >= lo {
                out.push(Ledge {
                    window: f.id,
                    lo,
                    hi,
                    y,
                    lower,
                });
            }
        }
    }
    out.sort_by_key(|s| s.lower);
    out
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn prefers_uncovered_top_and_rejects_fullscreen() {
        let f = Field {
            left: 124.,
            right: 1156.,
            top: 230.,
            bottom: 882.,
            scale: 1.,
        };
        let rear = Frame {
            id: 5,
            x: 50.,
            y: 300.,
            w: 980.,
            h: 450.,
            normal: true,
        };
        let cover = Frame {
            id: 6,
            x: 370.,
            y: 90.,
            w: 540.,
            h: 540.,
            normal: true,
        };
        let v = platforms(&[cover, rear], f);
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].window, 5);
        assert!(v[0].hi <= 273.);
        assert_eq!(v[1].y, 630.);
        let full = Frame {
            x: 0.,
            y: 0.,
            w: 1280.,
            h: 900.,
            ..cover
        };
        assert!(platforms(&[full, rear], f).is_empty());
    }
}
