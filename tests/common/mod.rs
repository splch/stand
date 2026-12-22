#![allow(dead_code, reason = "each test file uses some of these")]
use stand_engraver::{Item, Page, Score, Shape};

pub fn part(measures: &str) -> Score {
    Score::parse(&format!(
        "<score-partwise><part>{measures}</part></score-partwise>"
    ))
    .unwrap()
}

pub fn glyphs(page: &Page, target: u16) -> impl Iterator<Item = &Item> + Clone {
    page.items
        .iter()
        .filter(move |i| matches!(i.shape, Shape::Glyph { code, .. } if code == target))
}

pub fn frets(page: &Page) -> Vec<&Item> {
    let fret = |i: &&Item| matches!(i.shape, Shape::Fret { .. });
    page.items.iter().filter(fret).collect()
}
