//! Lay out a score in staff spaces, the distance between adjacent staff lines.
#![forbid(unsafe_code)]
mod font;
mod layout;
mod marks;
mod musicxml;
mod mxl;
mod repair;
mod spacing;
mod svg;
mod tab;
mod views;

pub use mxl::decode;
pub use repair::repair_xml;
use views::Pitch;
pub use views::{LayoutOptions, NotationMode, Wind};

const TICKS_PER_QUARTER: u32 = 65_536;

/// A parsed score that reflows without rereading the MusicXML.
#[derive(Clone)]
pub struct Score {
    /// Repairs to the XML and MusicXML.
    pub warnings: Vec<String>,
    pub title: String,
    pub subtitle: String,
    pub composer: String,
    pub lyricist: String,
    /// Copyright line at the foot of the first page.
    pub rights: String,
    /// Staff spaces reserved on the first page for a figure the host draws.
    pub figure_height: f32,
    /// Chord diagrams: a name and each string's fret from the lowest, with -1 for a muted string.
    pub frames: Vec<(String, Vec<i16>)>,
    /// Capos and unusual tunings, one per line.
    pub tuning: String,
    names: Vec<String>,
    short: Vec<String>,
    groups: Vec<Group>,
    bars: Vec<Bar>,
}

// Staves joined by a bracket or brace at the left of each system.
#[derive(Clone)]
struct Group {
    staves: std::ops::RangeInclusive<usize>,
    symbol: String,
    barline: bool,
}

#[derive(Clone, Copy, Default, PartialEq)]
struct Staff {
    clef: u16,
    pitch: i16, // on the clef's line, in diatonic steps from C0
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
    size: f32,
}

#[derive(Clone, Default)]
struct Bar {
    ids: Vec<String>,
    number: String,
    staves: Vec<Staff>,
    clefs: Vec<(usize, u32, Staff)>,
    octaves: Vec<(usize, u32, f32)>,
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
    new_line: bool, // the file starts a line or a page here
    new_page: bool,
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
    line: LineEnd,
    color: Option<u32>,
    round: bool, // a ring around the words, not a box
}

// Set one end of a line apart from others of its kind.
#[derive(Clone, Copy, Default)]
struct LineEnd {
    number: u8,
    stroke: Option<Stroke>,
    hook: bool,
    star: bool, // the sign that lifts the pedal
}

#[derive(Clone, Copy, PartialEq)]
enum Stroke {
    Solid,
    Dashed,
    Wave,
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

// A tall brace stretches but grows no wider.
fn across(code: u16, scale: f32) -> f32 {
    if code == 0xe000 { scale.min(4.) } else { scale }
}

// A curve's ID, and whether it joins two staves.
type Link = (u32, bool);

#[derive(Clone)]
struct Span {
    link: Link,
    start: bool,
    side: Option<f32>,
    glissando: bool,
    stroke: Stroke,
}

#[derive(Clone)]
struct Tuplet {
    number: u8,
    text: String,
    end: Option<u32>,
    bracket: Option<bool>,
    below: Option<bool>,
}

#[derive(Clone, Copy, PartialEq)]
enum Arpeggio {
    Wave,
    Up,
    Down,
    Bracket,
}

#[derive(Clone)]
struct Lyric {
    verse: usize,
    text: String,
    hyphen: bool,
    dots: i8,
    extend: Option<bool>, // whether a line starts or stops here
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
    cue: bool,
    spans: Vec<Span>,
    polyphonic: bool,
    fan: Option<bool>, // beams that spread as the notes speed up, or close as they slow
    tremolo: u8,
    tremolo_start: Option<bool>, // one end of a two-note tremolo
    arpeggio: Option<Arpeggio>,
    marks: Vec<(u16, Option<f32>)>, // each sign, and the side the file asks for
    tuplet: Option<Tuplet>,
    lyrics: Vec<Lyric>,
    rest_y: Option<f32>,
    grace_slash: bool,
    dx: f32,
    dots_dx: f32, // past the heads of another voice
}

#[derive(Clone, Default)]
struct Head {
    pitch: Option<Pitch>,
    color: Option<u32>,
    id: String,
    y: f32,
    accidental: Option<u16>,
    enclosure: Option<u16>, // the left bracket of an accidental
    parentheses: bool,
    let_ring: bool,
    bends: Vec<Bend>,
    tie: (Option<Link>, Option<Link>), // start, stop
    tie_side: Option<f32>,
    dx: f32,
    accidental_x: f32,
    fret: Option<String>,
    slide: bool,
    symbol: Option<u16>,
}

// The pitch a guitar string reaches, in whole tones.
#[derive(Clone)]
struct Bend {
    to: f32,
    pre: bool,
    bar: bool,
}

/// A laid-out page, measured rightward and downward from the top left.
#[derive(Default)]
pub struct Page {
    pub large_print: bool,
    pub width: f32,
    pub height: f32,
    pub bars: Vec<Anchor>,
    pub items: Vec<Item>,
    /// Top and bottom of the ink in each system.
    pub systems: Vec<(f32, f32)>,
    /// Top and bottom of the title block.
    pub header: Option<(f32, f32)>,
    /// Top and bottom of the space for the host's figure.
    pub figure: Option<(f32, f32)>,
    /// Staves in each system.
    pub staves: usize,
    /// Each staff's item range, key and TAB string count.
    pub groups: Vec<(usize, usize, i8, u8)>,
}

/// One printed bar, from the top staff line of the first part to the bottom line of the last.
pub struct Anchor {
    /// Source measure IDs from every part and every bar of a multimeasure rest.
    pub ids: Vec<String>,
    /// Written bars this rectangle covers.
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
        /// Red, green and blue bytes.
        color: Option<u32>,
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
        width: f32,
        role: &'static str,
        /// Red, green and blue bytes.
        color: Option<u32>,
    },
    Dot,
}
