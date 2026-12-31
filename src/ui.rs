//! Only the silhouette and deliberately summoned play objects are painted.
//! There are no panels, labels, hints, controls, or full-size mouse catchers.
use crate::{
    app::{App, SPOTS},
    art::{self, Icon},
    draw::*,
    game::{self, Board},
    kitten,
};
use std::f64::consts::{PI, TAU};

pub fn draw(c: &Canvas, a: &App) {
    c.clear();
    c.save();
    let z = c.size().0 as f64 / if a.game.is_some() { 404. } else { 248. };
    c.scale(z, z);
    if let Some(g) = &a.game {
        kitten::cat(c, 200., 128., 0.56, &a.motion, a.pet.hat);
        if a.paused {
            for x in [188., 216.] {
                c.line(x, 234., x, 276., 0xffc461, 13.)
            }
        } else {
            match &g.board {
                Board::Catch { basket, items, .. } => {
                    for it in items {
                        if it.bad {
                            for (x, y) in [(-7., 0.), (0., -4.), (7., 0.)] {
                                c.dot(it.x + x, it.y + y, 8., 0x4d475f)
                            }
                            c.poly(&[
                                (it.x - 2., it.y),
                                (it.x + 5., it.y),
                                (it.x, it.y + 6.),
                                (it.x + 4., it.y + 6.),
                                (it.x - 4., it.y + 14.),
                                (it.x - 1., it.y + 8.),
                                (it.x - 6., it.y + 8.),
                            ]);
                            c.paint(0xffdf6b)
                        } else {
                            art::star(c, it.x, it.y, 13., 0xffe778, 0xba6d27)
                        }
                    }
                    c.round(*basket - 34., 438., 68., 27., 11.);
                    c.outlined(0xffb460, LINE, 2.);
                    c.round(*basket - 37., 435., 74., 9., 4.5);
                    c.outlined(0xffdf9b, LINE, 2.);
                    art::paw(c, *basket, 454., 8., LINE);
                }
                Board::Pairs {
                    cards,
                    found,
                    first,
                    miss,
                    ..
                } => {
                    for (i, n) in cards.iter().enumerate() {
                        if found & (1 << i) != 0 {
                            continue;
                        }
                        let (x, y) = game::card(i);
                        let up = *first == Some(i) || miss.is_some_and(|(j, _)| j == i);
                        c.oval(x, y, 35., 35.);
                        c.outlined(if up { 0xffefcf } else { 0x7f75b4 }, LINE, 2.2);
                        if up {
                            art::treasure(c, [1, 2, 3, 4, 6, 7][*n as usize], x, y, 24.)
                        } else {
                            art::paw(c, x, y, 17., 0xeae6ff)
                        }
                    }
                }
                Board::Fishing {
                    pos,
                    target,
                    attempts,
                    hits,
                    wait,
                    good,
                } => {
                    let x = 40. + 324. * pos;
                    let w = 324. * game::zone(*hits);
                    c.line(40., 300., 364., 300., LINE, 13.);
                    c.line(40., 300., 364., 300., 0xffe1a9, 9.);
                    c.rect(40. + 324. * target - w, 285., w * 2., 30., 14., 0x41b881);
                    c.line(x, 259., x, 286., LINE, 2.);
                    let y = if *wait > 0. && *good { 210. } else { 260. };
                    art::icon(c, Icon::Fish, x, y, 21.);
                    c.oval(x, 300., 8., 19.);
                    c.outlined(0xff7952, LINE, 2.);
                    for i in *attempts..10 {
                        c.dot(94. + 24. * i as f64, 360., 6., 0xffb84f)
                    }
                }
            }
            let time = g.left / [30., 60., 40.][g.id];
            c.arc(301., 79., 13., -PI / 2., -PI / 2. + time * TAU);
            c.stroke(0xfab452, 4.);
        }
    } else {
        if a.clock.visible() && a.hunt.is_none() {
            a.clock.draw(c, a);
        } else {
            let (dx, dy) = a.motion.subpixel;
            kitten::cat(c, 124. + dx, 230. + dy, 1., &a.motion, a.pet.hat);
        }
        if let Some(h) = &a.hunt {
            let (x, y) = SPOTS[h.star];
            let left = (h.end - a.motion.t) / 12.;
            c.arc(x, y, 20., -PI / 2., -PI / 2. + left * TAU);
            c.stroke(0xffc250, 2.5);
            art::star(c, x, y, 16. + (a.motion.t * 5.).sin(), 0xffdd59, 0xad5923)
        }
    }
    c.restore()
}
