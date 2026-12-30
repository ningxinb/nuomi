//! Saved indices follow this order. New breeds and palettes append to the lists.
use crate::draw::Color;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Breed {
    #[default]
    Tabby,
    British,
    Siamese,
    Ragdoll,
}
pub const BREEDS: [(Breed, &str); 4] = [
    (Breed::Tabby, "中华田园猫"),
    (Breed::British, "英国短毛猫"),
    (Breed::Siamese, "暹罗猫"),
    (Breed::Ragdoll, "布偶猫"),
];
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Appearance {
    pub breed: Breed,
    color: usize,
}

#[derive(Clone, Copy)]
pub struct Fur {
    pub name: &'static str,
    pub light: Color,
    pub base: Color,
    pub shadow: Color,
    pub mark: Color,
    pub point: Color,
}
impl Fur {
    const fn new(
        name: &'static str,
        light: Color,
        base: Color,
        shadow: Color,
        mark: Color,
        point: Color,
    ) -> Self {
        Self {
            name,
            light,
            base,
            shadow,
            mark,
            point,
        }
    }
}
pub const COLORS: [Fur; 6] = [
    Fur::new("蜜橘", 0xffc875, 0xffb054, 0xf68b44, 0xdc6c32, 0xa95232),
    Fur::new("蓝灰", 0xcedae9, 0x9dacbf, 0x8393ac, 0x64758e, 0x454e68),
    Fur::new("雪白", 0xfffefa, 0xf6f4ee, 0xe9e5de, 0xc3c2c0, 0x99989e),
    Fur::new("奶杏", 0xffedcf, 0xf3d1a6, 0xe2b886, 0xc69364, 0x955c41),
    Fur::new("可可", 0xd4ac96, 0xb1826d, 0x966957, 0x774c40, 0x543737),
    Fur::new("墨黑", 0x737683, 0x515463, 0x40404e, 0x2e2d37, 0x262530),
];
impl Appearance {
    pub fn new(breed: usize, color: usize) -> Self {
        Self {
            breed: BREEDS.get(breed).unwrap_or(&BREEDS[0]).0,
            color: if color < COLORS.len() { color } else { 0 },
        }
    }
    pub fn color(self) -> usize {
        self.color
    }
    pub fn fur(self) -> Fur {
        COLORS[self.color]
    }
    pub fn tabby(self) -> bool {
        self.breed == Breed::Tabby
    }
    pub fn pointed(self) -> bool {
        matches!(self.breed, Breed::Siamese | Breed::Ragdoll)
    }
    pub fn body(self) -> (Color, Color) {
        let f = self.fur();
        match self.breed {
            Breed::Siamese => (0xfff4de, tint(f.base, 0xffefd6, 0.70)),
            Breed::Ragdoll => (0xfffdf5, tint(f.light, 0xfff4e5, 0.47)),
            _ => (f.light, f.shadow),
        }
    }
    pub fn leg(self) -> Color {
        if self.pointed() {
            self.fur().mark
        } else {
            self.fur().base
        }
    }
}
pub fn tint(a: Color, b: Color, t: f64) -> Color {
    let channel = |i: u32| {
        (crate::motion::mix(((a >> i) & 255) as f64, ((b >> i) & 255) as f64, t) as u32) << i
    };
    channel(16) | channel(8) | channel(0)
}
