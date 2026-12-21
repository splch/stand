//! Lay out a written score in staff spaces. One space is the distance between staff lines.
#![forbid(unsafe_code)]
mod font;
mod layout;
mod marks;
mod musicxml;
mod repair;
mod spacing;
mod svg;
mod tab;
mod views;

pub use repair::repair_xml;
use views::Pitch;
pub use views::{LayoutOptions, NotationMode, Wind};

const TICKS_PER_QUARTER: u32 = 65_536;

/// A parsed score that can reflow without rereading the MusicXML.
#[derive(Clone)]
pub struct Score {
    /// Warnings from XML and MusicXML repairs.
    pub warnings: Vec<String>,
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
    hide_clef: bool,
    hide_key: bool,
    lines: u8,
    minor: bool,
    custom: [Option<i8>; 7],
    mode: NotationMode,
    key: i8,
    line: u8,
    grand: bool,
    strings: u8,
    paired: bool,
}

#[derive(Clone, Default)]
struct Bar {
    ids: Vec<String>,
    staves: Vec<Staff>,
    clefs: Vec<(usize, u32, Staff)>,
    meters: Vec<(usize, Meter)>,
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

#[derive(Clone)]
enum Meter {
    Numbers(Vec<(String, String)>),
    Symbol(u16),
}

#[derive(Clone)]
struct Mark {
    dx: f32,
    staff: usize,
    time: u32,
    kind: String,
    text: String,
    nashville: Option<String>,
    below: bool,
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Beam {
    #[default]
    None,
    Begin,
    Continue,
    End,
    Forward,
    Backward,
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Curve {
    Tie(u32, i16, u8),
    Slur(u8),
}

#[derive(Clone)]
struct Span {
    number: u8,
    start: bool,
    side: Option<f32>,
    glissando: bool,
}

#[derive(Clone, Default)]
struct Note {
    id: String,
    staff: usize,
    voice: u32,
    time: u32,
    value: i8,          // whole = 0, half = 1, quarter = 2, ...
    heads: Vec<Head>,   // empty for a rest
    stem: Option<bool>, // up
    stemless: bool,
    beams: [Beam; 8],
    dots: usize,
    grace: bool,
    spans: Vec<Span>,
    polyphonic: bool,
    tremolo: u8,
    arpeggio: Option<i8>,
    marks: Vec<u16>,
    tuplet: String,
    lyrics: Vec<(usize, String, i8)>,
    rest_y: Option<f32>,
    grace_slash: bool,
    dx: f32,
}

#[derive(Clone)]
struct Head {
    pitch: Option<Pitch>,
    color: Option<u8>,
    id: String,
    y: f32,
    accidental: Option<u16>,
    tie: (bool, bool),
    tie_side: Option<f32>,
    tie_number: u8,
    dx: f32,
    accidental_x: f32,
    fret: Option<String>,
    slide: bool,
    symbol: Option<u16>,
}

/// A rendered page. Coordinates start at the top left and increase rightward and downward.
#[derive(Default)]
pub struct Page {
    pub large_print: bool,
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

/// One printed bar across all parts, from the top staff line to the bottom one.
pub struct Anchor {
    /// Source measure IDs for all parts and all bars in a multimeasure rest.
    pub ids: Vec<String>,
    /// Number of written bars this rectangle covers.
    pub count: usize,
    /// Zero-based index into [`Page::systems`].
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
    Digit {
        text: String,
        id: String,
    },
    Fret {
        text: String,
        id: String,
    },
    Glyph {
        code: u16,
        color: Option<u8>,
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
