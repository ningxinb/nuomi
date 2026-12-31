//! The current style is also the default for the next label.
use super::*;
const COLORS: [u32; 8] = [
    0xd02f38, 0xf07b20, 0xffcd36, 0x13835c, 0x2166df, 0x9049c9, 0x172327, 0xffffff,
];

#[derive(Clone, Copy)]
pub(super) struct Style {
    pub size: i32,
    pub color: u32,
}
impl Default for Style {
    fn default() -> Self {
        Self {
            size: 18,
            color: COLORS[0],
        }
    }
}
impl Style {
    pub fn height(self) -> i32 {
        self.size + self.size / 3
    }
}
pub fn outline(color: u32) -> u32 {
    if matches!(color, 0xffffff | 0xffcd36) {
        0x233938
    } else {
        0xfffafa
    }
}
impl Editor {
    fn style_bar(&self, a: Area) -> Area {
        let b = self.bar(a);
        let y = if b.y >= a.y && b.y + 96 <= self.screen.h {
            b.y + 52
        } else if b.y >= 52 {
            b.y - 52
        } else {
            b.y + 52
        };
        rect(b.x, y, b.w, 46)
    }
    fn style_buttons(b: Area) -> [(Tool, Area); 10] {
        std::array::from_fn(|i| {
            let (tool, x, w) = match i {
                0 => (Size(-2), 8, 30),
                1 => (Size(2), 80, 30),
                _ => (Shade(COLORS[i - 2]), 120 + 29 * (i as i32 - 2), 29),
            };
            (tool, rect(b.x + x * b.w / BAR, b.y + 7, w * b.w / BAR, 32))
        })
    }
    pub(super) fn style_hit(&self, a: Area, pt: Point) -> Option<Tool> {
        if !self.typing {
            return None;
        }
        let b = self.style_bar(a);
        if !inside(b, pt) {
            return None;
        }
        Some(
            Self::style_buttons(b)
                .into_iter()
                .find(|(_, r)| inside(*r, pt))
                .map_or(Blank, |v| v.0),
        )
    }
    pub(super) fn apply_style(&mut self, id: Tool) {
        match id {
            Size(step) => self.style.size = (self.style.size + step).clamp(10, 64),
            Shade(color) => self.style.color = color,
            _ => return,
        }
        if let (Some(i), Some(a)) = (self.active, self.area) {
            let n = &mut self.notes[i];
            let width = n.width.get() * self.style.size / n.style.size;
            n.style = self.style;
            (n.x, n.y) = a.contain((n.x, n.y), (width, n.style.height()));
        }
    }
    pub(super) fn paint_style(&self, c: &impl Painter, a: Area) {
        let b = self.style_bar(a);
        c.block(rect(b.x - 1, b.y - 1, b.w + 2, b.h + 2), 12, 0x8da7a2);
        c.block(b, 11, 0xfffdf8);
        c.text(
            rect(b.x + 38 * b.w / BAR, b.y + 5, 42 * b.w / BAR, 36),
            &self.style.size.to_string(),
            15,
            0x193e38,
            false,
        );
        c.block(rect(b.x + 115 * b.w / BAR, b.y + 12, 1, 22), 0, 0xd7e3de);
        for (id, r) in Self::style_buttons(b) {
            let hover = inside(r, self.mouse);
            match id {
                Size(step) => {
                    c.block(r, 7, if hover { 0xcfe7de } else { 0xe4f2ed });
                    c.text(r, if step < 0 { "−" } else { "+" }, 18, GREEN, false);
                }
                Shade(color) => {
                    let (x, y) = (r.x + r.w / 2, r.y + r.h / 2);
                    let selected = color == self.style.color;
                    if hover || selected {
                        c.block(
                            rect(x - 14, y - 14, 28, 28),
                            14,
                            if selected { GREEN } else { 0xc3d9d3 },
                        );
                        c.block(rect(x - 12, y - 12, 24, 24), 12, 0xfffdf8);
                    }
                    if color == 0xffffff {
                        c.block(rect(x - 11, y - 11, 22, 22), 11, 0xb3c5c0);
                    }
                    c.block(rect(x - 10, y - 10, 20, 20), 10, color);
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn click(e: &mut Editor, x: i32, y: i32) {
        e.press(x, y);
        e.release(x, y);
    }
    #[test]
    fn format_can_change_before_and_after_typing_per_label() {
        let mut e = Editor::new(1280, 900);
        e.area = Some(rect(27, 81, 527, 157));
        click(&mut e, 236, 272);
        click(&mut e, 280, 324);
        click(&mut e, 110, 190);
        e.insert("第一行");
        click(&mut e, 440, 324);
        assert_eq!(e.notes[0].style.size, 20);
        assert_eq!(e.notes[0].style.color, COLORS[4]);
        click(&mut e, 280, 144);
        e.insert("第二行");
        assert_eq!(e.notes[1].style.color, COLORS[4]);
        click(&mut e, 324, 324);
        click(&mut e, 110, 190);
        assert_eq!(e.style.color, COLORS[4]);
        for _ in 0..30 {
            click(&mut e, 280, 324);
        }
        assert_eq!(e.notes[0].style.size, 64);
        for _ in 0..30 {
            click(&mut e, 212, 324);
        }
        assert_eq!(e.notes[0].style.size, 10);
        assert_eq!(e.notes[1].style.size, 20);
        assert_eq!(e.notes[1].style.color, COLORS[0]);
        assert_eq!(e.result, None);
    }
}
