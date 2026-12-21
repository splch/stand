//! Lay out a written score in staff spaces. One space is the distance between staff lines.
#![forbid(unsafe_code)]
mod font;
mod layout;
mod marks;
mod musicxml;
mod spacing;
mod svg;
mod tab;

pub struct Score {
    pub title: String,
    pub composer: String,
    /// Vertical space reserved for a host-drawn first-page figure, in staff spaces.
    pub figure_height: f32,
    pub frames: Vec<(String, Vec<i16>)>,
    pub tuning: String,
    names: Vec<String>,
    short: Vec<String>,
    bars: Vec<Bar>,
}

#[derive(Clone, Copy, PartialEq)]
struct Staff {
    clef: u16,
    key: i8,
    line: u8,
    grand: bool,
    strings: u8,
    paired: bool,
}

#[derive(Default)]
struct Bar {
    ids: Vec<String>,
    staves: Vec<Staff>,
    clefs: Vec<(usize, u32, Staff)>,
    meter: Option<Meter>,
    notes: Vec<Note>,
    repeat: bool,
    end: String,
    ending: String,
    marks: Vec<Mark>,
    rests: usize,
    stop_ending: bool,
    styles: Vec<(u8, bool)>,
    duration: u32,
}

#[derive(Clone, Copy)]
enum Meter {
    Numbers(u8, u8),
    Symbol(u16),
}

struct Mark {
    staff: usize,
    time: u32,
    kind: String,
    text: String,
    below: bool,
}

struct Note {
    id: String,
    staff: usize,
    voice: u8,
    time: u32,
    value: u16,         // whole = 0, half = 1, quarter = 2, ...
    heads: Vec<Head>,   // empty for a rest
    stem: Option<bool>, // up
    beam: String,
    dots: usize,
    grace: bool,
    slur: (bool, bool),
    marks: Vec<u16>,
    tuplet: String,
    lyrics: Vec<(usize, String, i8)>,
    breve: bool,
    grace_slash: bool,
    dx: f32,
}

struct Head {
    id: String,
    y: f32,
    accidental: Option<u16>,
    tie: (bool, bool),
    dx: f32,
    accidental_x: f32,
    fret: Option<String>,
    slide: bool,
    symbol: Option<u16>,
}

#[derive(Default)]
pub struct Page {
    pub width: f32,
    pub height: f32,
    pub bars: Vec<Anchor>,
    pub items: Vec<Item>,
    /// Vertical ink bounds in page units, in system order.
    pub systems: Vec<(f32, f32)>,
    pub header: Option<(f32, f32)>,
    pub figure: Option<(f32, f32)>,
    pub staves: usize,
    /// Item ranges of staves with their key and TAB string count.
    pub groups: Vec<(usize, usize, i8, u8)>,
}

/// One box across all parts, from the first staff line to the last. Page-local units.
pub struct Anchor {
    pub ids: Vec<String>,
    pub count: usize,
    pub system: usize,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

pub struct Item {
    pub x: f32,
    pub y: f32,
    pub shape: Shape,
}

pub enum Shape {
    Fret {
        text: String,
        id: String,
    },
    Glyph {
        code: u16,
        scale: f32,
        id: String,
    },
    Line {
        dx: f32,
        dy: f32,
        weight: f32,
    },
    Arc {
        width: f32,
        rise: f32,
        dy: f32,
    },
    Text {
        text: String,
        size: f32,
        role: &'static str,
    },
    Dot,
}
