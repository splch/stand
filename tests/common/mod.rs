#![allow(dead_code, reason = "each test file uses some of these")]
use stand_engraver::{Item, LayoutOptions, NotationMode, Page, Score, Shape};

pub const BACK: &str = "<backup><duration>4</duration></backup>";

pub fn score(head: &str, measures: &str) -> Score {
    let xml = format!("<score-partwise>{head}<part>{measures}</part></score-partwise>");
    Score::parse(&xml).unwrap()
}

pub fn part(measures: &str) -> Score {
    score("", measures)
}

pub fn measures(bodies: &[&str]) -> String {
    let measure = |b| format!("<measure>{b}</measure>");
    bodies.iter().map(measure).collect()
}

/// Lay out one bar per line.
pub fn bars(bodies: &[&str]) -> Page {
    part(&measures(bodies)).excerpt(58., 1)
}

/// A note such as `F#4` that lasts one, two or four quarters.
pub fn note(pitch: &str, quarters: usize, extra: &str) -> String {
    let value = ["", "quarter", "half", "", "whole"][quarters];
    let (step, octave) = (&pitch[..1], &pitch[pitch.len() - 1..]);
    let alter = u8::from(pitch.contains('#'));
    format!(
        "<note><pitch><step>{step}</step><alter>{alter}</alter><octave>{octave}</octave></pitch>
        <duration>{quarters}</duration><type>{value}</type>{extra}</note>"
    )
}

/// Middle C with any note value.
pub fn valued(value: &str, extra: &str) -> String {
    note("C4", 1, extra).replace("quarter", value)
}

pub fn in_chord(note: &str) -> String {
    note.replacen("<note>", "<note><chord/>", 1)
}

pub fn direction(types: &str) -> String {
    let types = types.replace('|', "</direction-type><direction-type>");
    format!(r#"<direction placement="above"><direction-type>{types}</direction-type></direction>"#)
}

pub fn view(mode: NotationMode) -> LayoutOptions {
    LayoutOptions {
        mode,
        ..Default::default()
    }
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

pub fn arcs(page: &Page) -> Vec<(&Item, f32)> {
    let items = page.items.iter();
    let arcs = items.filter_map(|i| match i.shape {
        Shape::Arc { rise, .. } => Some((i, rise)),
        _ => None,
    });
    arcs.collect()
}

/// Each straight line with its run, its rise and its weight.
pub fn strokes(page: &Page) -> impl Iterator<Item = (&Item, f32, f32, f32)> {
    page.items.iter().filter_map(|i| match i.shape {
        Shape::Line { dx, dy, weight } => Some((i, dx, dy, weight)),
        _ => None,
    })
}

pub fn texts(page: &Page) -> Vec<(&str, &'static str, &Item)> {
    let items = page.items.iter();
    let texts = items.filter_map(|i| match &i.shape {
        Shape::Text { text, role, .. } => Some((text.as_str(), *role, i)),
        _ => None,
    });
    texts.collect()
}

pub fn find<'a>(page: &'a Page, target: &str) -> &'a Item {
    texts(page).iter().find(|t| t.0 == target).unwrap().2
}

pub fn assert_clear(page: &Page) {
    let labels: Vec<_> = texts(page).iter().map(|t| t.2.bounds()).collect();
    for (i, [l, t, r, b]) in labels.iter().enumerate() {
        assert!(*l >= 0. && *r <= page.width && *t >= 0. && *b <= page.height);
        for [x, y, u, v] in &labels[..i] {
            assert!(l >= u || r <= x || t >= v || b <= y);
        }
    }
}
