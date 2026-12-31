//! Shared settings layout. The platform hosts put real keyboard-accessible
//! buttons above the vector artwork and render text with their native fonts.
use crate::{
    appearance::{Appearance, BREEDS, COLORS},
    art,
    draw::{Canvas, Color, WHITE},
    kitten,
    motion::Motion,
};

mod pages;
pub use pages::*;
pub const WIDTH: i32 = 378;
pub const HEIGHT: i32 = 454;
pub const CANCEL: usize = 1;
pub const SAVE: usize = 2;
const RESET: usize = 3;
const BREED: usize = 10;
const SHADE: usize = 20;
pub const INK: Color = 0x413a35;
pub const GREEN: Color = 0x246d61;
pub const MUTED: Color = 0x71665c;
pub const PAPER: Color = 0xfffcf6;

pub struct Label {
    pub area: [i32; 4],
    pub text: String,
    pub px: i32,
    pub color: Color,
    pub bold: bool,
    pub center: bool,
}
pub struct Button {
    pub id: usize,
    pub area: [i32; 4],
    pub title: String,
}
pub struct Sheet {
    pub art: Canvas,
    pub labels: Vec<Label>,
    pub buttons: Vec<Button>,
}
impl Sheet {
    pub fn new(height: i32) -> Self {
        let art = Canvas::new(WIDTH, height);
        // Both native hosts clip to a rounded region. The Win32 backing
        // store is opaque, so antialias the outline against the paper.
        art.rect(0., 0., WIDTH as f64, height as f64, 0., PAPER);
        art.round(0.5, 0.5, WIDTH as f64 - 1., height as f64 - 1., 18.);
        art.outlined(PAPER, 0xe6dbcc, 1.);
        Self {
            art,
            labels: vec![],
            buttons: vec![],
        }
    }
    pub fn label(
        &mut self,
        area: [i32; 4],
        text: &str,
        px: i32,
        color: Color,
        bold: bool,
        center: bool,
    ) {
        self.labels.push(Label {
            area,
            text: text.to_owned(),
            px,
            color,
            bold,
            center,
        });
    }
    pub fn hit(&mut self, id: usize, area: [i32; 4], title: &str) {
        self.buttons.push(Button {
            id,
            area,
            title: title.to_owned(),
        })
    }
    pub fn button(&mut self, id: usize, area: [i32; 4], title: &str, primary: bool) {
        let [x, y, w, h] = area;
        self.art.rect(
            x as f64,
            y as f64,
            w as f64,
            h as f64,
            11.,
            if primary { GREEN } else { 0xeeebe2 },
        );
        self.label(
            area,
            title,
            14,
            if primary { WHITE } else { INK },
            true,
            true,
        );
        self.hit(id, area, title);
    }
}
pub fn choose(look: &mut Appearance, id: usize) {
    if (BREED..BREED + BREEDS.len()).contains(&id) {
        *look = Appearance::new(id - BREED, look.color());
    } else if (SHADE..SHADE + COLORS.len()).contains(&id) {
        *look = Appearance::new(look.breed as usize, id - SHADE);
    } else if id == RESET {
        *look = Appearance::default();
    }
}

pub fn render(look: Appearance, hat: usize, error: bool) -> Sheet {
    let mut s = pages::header(LOOK);
    let breed = look.breed as usize;
    let fur = look.fur();

    s.label([264, 12, 96, 36], "恢复默认", 13, GREEN, false, true);
    s.hit(RESET, [264, 12, 96, 36], "恢复默认");
    let c = &s.art;
    c.save();
    c.round(19., 58., 340., 121., 15.);
    c.clip();
    c.round(19., 58., 340., 121., 15.);
    c.grad(58., 121., 0xe3f2ed, 0xcfe7dd);
    c.fill();
    c.dot(265., 133., 84., 0xeaf6ec);
    c.ellipse(116., 220., 170., 64., 0xc6e2d6);
    c.ellipse(326., 201., 123., 61., 0xb4d9ca);
    art::twinkle(c, 192., 94., 6., WHITE);
    art::twinkle(c, 330., 85., 8., WHITE);
    art::twinkle(c, 316., 73., 3., WHITE);
    let mut m = Motion::default();
    m.look = look;
    m.gaze = (-0.35, 0.);
    kitten::cat(c, 252., 164., if hat == 6 { 0.46 } else { 0.535 }, &m, hat);
    c.restore();
    s.label(
        [39, 81, 149, 33],
        BREEDS[breed].1,
        20,
        0x214e47,
        true,
        false,
    );
    s.art.rect(39., 120., 78., 26., 13., WHITE);
    s.art.dot(55., 133., 7., fur.base);
    s.label([63, 120, 46, 26], fur.name, 13, GREEN, true, true);
    s.label([20, 186, 140, 32], "猫咪品种", 14, INK, true, false);
    for (i, (_, title)) in BREEDS.iter().enumerate() {
        let x = 19 + 87 * i as i32;
        let sel = breed == i;
        let c = &s.art;
        c.round(x as f64 + 1., 222., 77., 76., 12.);
        c.outlined(
            if sel { 0xe6f3ec } else { WHITE },
            if sel { GREEN } else { 0xe6dbcc },
            if sel { 1.8 } else { 1. },
        );
        kitten::portrait(
            c,
            x as f64 + 39.5,
            252.,
            0.328,
            Appearance::new(i, look.color()),
            0,
        );
        s.label(
            [x, 271, 79, 23],
            title,
            12,
            if sel { GREEN } else { MUTED },
            sel,
            true,
        );
        s.hit(BREED + i, [x, 221, 79, 78], title);
    }
    s.label([20, 306, 140, 31], "毛色", 14, INK, true, false);
    for (i, shade) in COLORS.iter().enumerate() {
        let x = 19 + 58 * i as i32;
        let sel = look.color() == i;
        let cx = x as f64 + 25.;
        let c = &s.art;
        c.dot(
            cx,
            356.,
            if sel { 20. } else { 16. },
            if sel { GREEN } else { 0xdbd6cd },
        );
        c.dot(cx, 356., 18. - if sel { 0. } else { 2.5 }, WHITE);
        c.oval(cx, 356., 15., 15.);
        c.grad(341., 30., shade.light, shade.shadow);
        c.fill();
        if sel {
            let ink = if i >= 4 { WHITE } else { 0x284d45 };
            c.line(cx - 6., 356., cx - 1., 361., ink, 2.6);
            c.line(cx - 1., 361., cx + 7., 351., ink, 2.6);
        }
        s.label(
            [x, 376, 50, 22],
            shade.name,
            12,
            if sel { GREEN } else { MUTED },
            sel,
            true,
        );
        s.hit(SHADE + i, [x, 335, 50, 64], shade.name);
    }
    s.art.line(19., 402., 359., 402., 0xebe3d8, 1.);
    s.label(
        [19, 410, 162, 34],
        if error {
            "保存失败，请重试"
        } else {
            ""
        },
        12,
        0xae4737,
        false,
        false,
    );
    s.button(CANCEL, [192, 410, 76, 34], "取消", false);
    s.button(SAVE, [277, 410, 82, 34], "保存", true);
    s
}
pub fn badge(c: &Canvas, look: Appearance) {
    c.save();
    c.dot(20., 20., 20., 0xffebce);
    c.oval(20., 20., 20., 20.);
    c.clip();
    let mut m = Motion::default();
    m.look = look;
    kitten::cat(c, 20., 47., 0.237, &m, 1);
    c.restore();
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn each_breed_and_color_can_be_selected_independently() {
        let mut look = Appearance::default();
        let c = Canvas::new(248, 248);
        for breed in 0..BREEDS.len() {
            for color in 0..COLORS.len() {
                choose(&mut look, SHADE + color);
                choose(&mut look, BREED + breed);
                assert_eq!(look, Appearance::new(breed, color));
                let mut m = Motion::default();
                m.look = look;
                for i in 0..12 {
                    c.clear();
                    m.cat = crate::instinct::Language::scratching(
                        0.25 * i as f64,
                        if i % 2 == 0 { -1. } else { 1. },
                    );
                    kitten::cat(&c, 124., 230., 1., &m, 6);
                    assert!(c.edge_is_clear(), "clipped: {look:?}, {i}");
                }
            }
        }
        choose(&mut look, RESET);
        assert_eq!(look, Appearance::default());
    }
    #[test]
    fn no_overlapping_or_unreachable_controls() {
        let s = render(Appearance::default(), 1, false);
        assert_eq!(s.buttons.len(), BREEDS.len() + COLORS.len() + 6);
        check(&s);
        let mut p = Pages::default();
        let mut a = crate::app::App::new(crate::pet::Pet::new(0, 1), 0);
        for id in [TOOLS, HELP, GUIDE, GUIDE + 1, GUIDE + 2, GUIDE + 3] {
            p.select(id);
            check(&p.sheet(&a));
        }
        a.hit(crate::app::Action::Focus(25));
        p.select(TOOLS);
        check(&p.sheet(&a));
    }
    fn check(s: &Sheet) {
        for (i, b) in s.buttons.iter().enumerate() {
            let [x, y, w, h] = b.area;
            assert!(x >= 0 && y >= 0 && x + w <= WIDTH && y + h <= HEIGHT);
            for other in &s.buttons[..i] {
                let [a, bx, c, d] = other.area;
                assert_ne!(b.id, other.id);
                assert!(a + c <= x || bx + d <= y || x + w <= a || y + h <= bx);
            }
        }
    }
}
