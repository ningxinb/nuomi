//! Short games use elapsed time, independent of the GTK render rate.
pub const GAMES: [(&str, &str); 3] = [
    ("接星星", "移动鼠标或按左右键，避开乌云"),
    ("记忆翻牌", "翻开相同的两张，配对所有卡片"),
    ("湖畔钓鱼", "浮标进入绿色区间时点击或按空格"),
];
pub struct Rng(pub u64);
impl Rng {
    pub fn next(&mut self) -> u32 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1);
        (self.0 >> 32) as u32
    }
    fn unit(&mut self) -> f64 {
        f64::from(self.next()) / f64::from(u32::MAX)
    }
}
pub struct DropItem {
    pub x: f64,
    pub y: f64,
    pub speed: f64,
    pub bad: bool,
}
pub enum Board {
    Catch {
        basket: f64,
        items: Vec<DropItem>,
        spawn: f64,
        combo: u32,
    },
    Pairs {
        cards: [u8; 12],
        found: u16,
        first: Option<usize>,
        miss: Option<(usize, f64)>,
        moves: u32,
    },
    Fishing {
        target: f64,
        pos: f64,
        attempts: u32,
        hits: u32,
        wait: f64,
        good: bool,
    },
}
pub struct Game {
    pub board: Board,
    pub id: usize,
    pub left: f64,
    pub score: u32,
    pub elapsed: f64,
}
impl Game {
    pub fn new(id: usize, rng: &mut Rng) -> Self {
        let board = match id {
            0 => Board::Catch {
                basket: 202.,
                items: vec![],
                spawn: 0.,
                combo: 0,
            },
            1 => {
                let mut cards = [0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5];
                for i in (1..12).rev() {
                    cards.swap(i, rng.next() as usize % (i + 1))
                }
                Board::Pairs {
                    cards,
                    found: 0,
                    first: None,
                    miss: None,
                    moves: 0,
                }
            }
            _ => Board::Fishing {
                target: 0.66,
                pos: 0.,
                attempts: 0,
                hits: 0,
                wait: 0.,
                good: false,
            },
        };
        Self {
            board,
            id,
            score: 0,
            left: [30., 60., 40.][id],
            elapsed: 0.,
        }
    }
    pub fn motion(&mut self, x: f64) {
        if let Board::Catch { basket, .. } = &mut self.board {
            *basket = x.clamp(58., 346.)
        }
    }
    pub fn click(&mut self, x: f64, y: f64, rng: &mut Rng) {
        if self.left <= 0. {
            return;
        }
        match &mut self.board {
            Board::Catch { .. } => self.motion(x),
            Board::Pairs {
                cards,
                found,
                first,
                miss,
                moves,
            } => {
                if miss.is_some() {
                    return;
                }
                for i in 0..12 {
                    let (u, v) = card(i);
                    if (u - x).abs() > 39.
                        || (v - y).abs() > 47.
                        || *found & (1 << i) != 0
                        || *first == Some(i)
                    {
                        continue;
                    }
                    if let Some(j) = *first {
                        *moves += 1;
                        if cards[j] == cards[i] {
                            *found |= (1 << i) | (1 << j);
                            *first = None;
                            self.score += 12;
                            if *found == 4095 {
                                self.score += self.left.ceil() as u32;
                                self.left = 0.
                            }
                        } else {
                            *miss = Some((i, 0.7))
                        }
                    } else {
                        *first = Some(i)
                    }
                    break;
                }
            }
            Board::Fishing {
                pos,
                attempts,
                hits,
                wait,
                good,
                target,
            } => {
                if *wait > 0. {
                    return;
                }
                *attempts += 1;
                let d = (*pos - *target).abs();
                *good = d <= zone(*hits);
                if *good {
                    *hits += 1;
                    self.score += if d < 0.03 { 15 } else { 10 }
                }
                *wait = 0.62;
                if *attempts >= 10 {
                    self.left = 0.
                } else {
                    *target = 0.15 + rng.unit() * 0.7
                }
            }
        }
    }
    pub fn step(&mut self, dt: f64, direction: f64, rng: &mut Rng) {
        if self.left <= 0. {
            return;
        }
        self.left = (self.left - dt).max(0.);
        self.elapsed += dt;
        match &mut self.board {
            Board::Catch {
                basket,
                items,
                spawn,
                combo,
            } => {
                *basket = (*basket + direction * 360. * dt).clamp(58., 346.);
                *spawn -= dt;
                if *spawn <= 0. {
                    *spawn = 0.37 + self.left * 0.01;
                    items.push(DropItem {
                        x: 42. + 320. * rng.unit(),
                        y: 153.,
                        speed: 140. + rng.unit() * 55. + self.elapsed * 3.,
                        bad: rng.next() % 5 == 0,
                    });
                }
                items.retain_mut(|it| {
                    let prev = it.y;
                    it.y += it.speed * dt;
                    if prev <= 454. && it.y >= 430. && (it.x - *basket).abs() < 43. {
                        if it.bad {
                            self.score = self.score.saturating_sub(6);
                            *combo = 0
                        } else {
                            *combo += 1;
                            self.score += 2 + (*combo / 4).min(3)
                        }
                        return false;
                    }
                    if it.y >= 490. && !it.bad {
                        *combo = 0
                    }
                    it.y < 490.
                })
            }
            Board::Pairs { first, miss, .. } => {
                if let Some((_, t)) = miss {
                    *t -= dt;
                    if *t <= 0. {
                        *first = None;
                        *miss = None
                    }
                }
            }
            Board::Fishing {
                pos,
                attempts,
                wait,
                ..
            } => {
                *wait = (*wait - dt).max(0.);
                *pos = 0.5 + 0.5 * (self.elapsed * (2.2 + *attempts as f64 * 0.18)).sin();
            }
        }
    }
}
pub fn zone(hits: u32) -> f64 {
    0.137 - hits as f64 * 0.006
}
pub fn card(i: usize) -> (f64, f64) {
    (68.5 + 89. * (i % 4) as f64, 217. + 107. * (i / 4) as f64)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn play_pairs() {
        let mut r = Rng(77);
        let mut g = Game::new(1, &mut r);
        let Board::Pairs { cards, .. } = g.board else {
            unreachable!()
        };
        for k in 0..6 {
            for (i, &n) in cards.iter().enumerate() {
                if n == k {
                    let (x, y) = card(i);
                    g.click(x, y, &mut r)
                }
            }
        }
        assert_eq!(g.left, 0.);
        assert_eq!(g.score, 132);
    }
    #[test]
    fn catch_and_penalty() {
        let mut r = Rng(7);
        let mut g = Game::new(0, &mut r);
        for bad in [false, true] {
            if let Board::Catch { items, .. } = &mut g.board {
                items.push(DropItem {
                    x: 202.,
                    y: 429.,
                    speed: 220.,
                    bad,
                })
            }
            g.step(0.04, 0., &mut r);
            assert_eq!(g.score, if bad { 0 } else { 2 })
        }
    }
    #[test]
    fn fishing_cooldown() {
        let mut r = Rng(7);
        let mut g = Game::new(2, &mut r);
        if let Board::Fishing { pos, .. } = &mut g.board {
            *pos = 0.66;
        }
        for _ in 0..10 {
            g.click(0., 0., &mut r)
        }
        assert_eq!(g.score, 15);
        assert!(g.left > 0.);
    }
}
